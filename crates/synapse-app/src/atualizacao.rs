//! Atualizações pelo GitHub Releases e instalação verificada do yt-dlp.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use serde_json::Value;
use sha2::{Digest, Sha256};
use synapse_core::deps::pasta_ferramentas;
use synapse_core::version::{VERSAO_APP, comparar_versoes};

const RELEASES: &str = "https://api.github.com/repos/DuanLeeDom/Synapse-Rust/releases?per_page=10";
const YTDLP: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";
const INTERVALO: Duration = Duration::from_secs(6 * 3600);

#[derive(Clone)]
struct Pacote {
  url: String,
  nome: String,
  sha256: String,
}

#[derive(Clone)]
struct Nova {
  versao: String,
  pagina: String,
  pacote: Option<Pacote>,
}

enum Fim {
  Atualizado(String, bool),
  Ferramenta,
}

#[derive(Default)]
struct Dados {
  nova: Option<Nova>,
  ocupado: bool,
  mensagem: String,
  recarregar: bool,
  fechar: bool,
}

#[derive(Default)]
pub struct Atualizacao {
  dados: Arc<Mutex<Dados>>,
  verificado_em: Option<Instant>,
  dispensada: bool,
}

fn cliente() -> Result<reqwest::blocking::Client, String> {
  reqwest::blocking::Client::builder()
    .user_agent(concat!("Synapse/", env!("CARGO_PKG_VERSION")))
    .connect_timeout(Duration::from_secs(10))
    .timeout(Duration::from_secs(900))
    .build()
    .map_err(|e| e.to_string())
}

fn json(url: &str) -> Result<Value, String> {
  let texto = cliente()?
    .get(url)
    .send()
    .and_then(reqwest::blocking::Response::error_for_status)
    .and_then(reqwest::blocking::Response::text)
    .map_err(|e| e.to_string())?;
  serde_json::from_str(&texto).map_err(|e| e.to_string())
}

/// Escolhe o arquivo pelo nome; sem SHA-256 publicado, não há instalação.
fn pacote(release: &Value, serve: impl Fn(&str) -> bool) -> Option<Pacote> {
  release["assets"].as_array()?.iter().find_map(|a| {
    let nome = a["name"].as_str().filter(|n| serve(n))?;
    Some(Pacote {
      nome: nome.to_string(),
      url: a["browser_download_url"].as_str()?.to_string(),
      sha256: a["digest"].as_str()?.strip_prefix("sha256:")?.to_string(),
    })
  })
}

/// Sufixo do pacote que este tipo de instalação consegue aplicar.
fn sufixo() -> Option<String> {
  let arch = std::env::consts::ARCH;
  if cfg!(all(windows, target_arch = "x86_64")) {
    let instalado = std::env::current_exe().ok()?.parent()?.join("unins000.exe").is_file();
    instalado.then(|| "-windows-x64-setup.exe".into())
  } else if cfg!(target_os = "macos") {
    let arch = if arch == "aarch64" { "arm64" } else { arch };
    Some(format!("-macos-{arch}.dmg"))
  } else if cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some() {
    Some(format!("-linux-{arch}.AppImage"))
  } else {
    None
  }
}

/// Baixa para um arquivo .part e só o promove se o SHA-256 conferir.
fn baixar(p: &Pacote, destino: &Path) -> Result<(), String> {
  let parcial = destino.with_extension("part");
  let resultado = (|| -> Result<(), String> {
    let mut resposta = cliente()?
      .get(&p.url)
      .send()
      .and_then(reqwest::blocking::Response::error_for_status)
      .map_err(|e| e.to_string())?;
    let mut arquivo = std::fs::File::create(&parcial).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut bloco = vec![0_u8; 64 * 1024];
    loop {
      let n = resposta.read(&mut bloco).map_err(|e| e.to_string())?;
      if n == 0 {
        break;
      }
      hash.update(&bloco[..n]);
      arquivo.write_all(&bloco[..n]).map_err(|e| e.to_string())?;
    }
    let obtido: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if !obtido.eq_ignore_ascii_case(&p.sha256) {
      return Err("o arquivo baixado não passou na verificação de integridade".into());
    }
    std::fs::rename(&parcial, destino).map_err(|e| e.to_string())
  })();
  if resultado.is_err() {
    let _ = std::fs::remove_file(&parcial);
  }
  resultado
}

fn executavel(caminho: &Path) -> Result<(), String> {
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(caminho, std::fs::Permissions::from_mode(0o755))
      .map_err(|e| e.to_string())?;
  }
  let _ = caminho;
  Ok(())
}

fn instalar(p: &Pacote) -> Result<(String, bool), String> {
  if let Some(atual) = std::env::var_os("APPIMAGE").map(PathBuf::from) {
    // Mesma pasta: a troca é atômica e a versão anterior fica como reserva.
    let novo = atual.with_extension("novo");
    baixar(p, &novo)?;
    executavel(&novo)?;
    std::fs::copy(&atual, atual.with_extension("anterior")).map_err(|e| e.to_string())?;
    std::fs::rename(&novo, &atual).map_err(|e| e.to_string())?;
    return Ok(("Atualizado. Reabra o Synapse para usar a nova versão.".into(), false));
  }
  let destino = std::env::temp_dir().join(&p.nome);
  baixar(p, &destino)?;
  if cfg!(windows) {
    std::process::Command::new(&destino).spawn().map_err(|e| e.to_string())?;
    Ok(("Instalador aberto.".into(), true))
  } else {
    open::that(&destino).map_err(|e| e.to_string())?;
    Ok(("Arraste o Synapse para Aplicativos para concluir.".into(), false))
  }
}

fn instalar_ytdlp() -> Result<(), String> {
  let nome = match (std::env::consts::OS, std::env::consts::ARCH) {
    ("windows", "x86_64") => "yt-dlp.exe",
    ("macos", _) => "yt-dlp_macos",
    ("linux", "x86_64") => "yt-dlp_linux",
    ("linux", "aarch64") => "yt-dlp_linux_aarch64",
    _ => return Err("não há yt-dlp pronto para esta plataforma".into()),
  };
  let p = pacote(&json(YTDLP)?, |n| n == nome).ok_or("pacote do yt-dlp indisponível")?;
  let pasta = pasta_ferramentas().ok_or("pasta de dados do usuário não encontrada")?;
  std::fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
  let destino = pasta.join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
  baixar(&p, &destino)?;
  executavel(&destino)
}

fn verificar() -> Result<Option<Nova>, String> {
  // A lista inclui pré-lançamentos, que /releases/latest ignora.
  let lista = json(RELEASES)?;
  let mut melhor: Option<Nova> = None;
  for r in lista.as_array().into_iter().flatten() {
    let Some(tag) = r["tag_name"].as_str() else { continue };
    let versao = tag.trim_start_matches('v').to_string();
    let base = melhor.as_ref().map_or(VERSAO_APP, |m| m.versao.as_str());
    if r["draft"].as_bool() == Some(true) || !comparar_versoes(base, &versao).is_lt() {
      continue;
    }
    melhor = Some(Nova {
      versao,
      pagina: r["html_url"].as_str().unwrap_or_default().to_string(),
      pacote: sufixo().and_then(|s| pacote(r, |n| n.ends_with(&s))),
    });
  }
  Ok(melhor)
}

impl Atualizacao {
  fn em_segundo_plano(&self, ctx: &egui::Context, tarefa: impl FnOnce(&Mutex<Dados>) + Send + 'static) {
    let (dados, ctx) = (Arc::clone(&self.dados), ctx.clone());
    std::thread::spawn(move || {
      tarefa(&dados);
      ctx.request_repaint();
    });
  }

  /// Desenha os avisos no topo. Devolve `true` quando as dependências devem ser relidas.
  pub fn painel(&mut self, ctx: &egui::Context, falta_ytdlp: bool, processando: bool) -> bool {
    if self.verificado_em.is_none_or(|t| t.elapsed() >= INTERVALO) {
      self.verificado_em = Some(Instant::now());
      self.dispensada = false;
      self.em_segundo_plano(ctx, |d| {
        // Sem rede, tenta de novo no próximo intervalo sem incomodar.
        if let Ok(nova) = verificar() {
          d.lock().expect("atualizacao").nova = nova;
        }
      });
    }
    ctx.request_repaint_after(INTERVALO);

    let (nova, ocupado, mensagem, recarregar, fechar) = {
      let mut d = self.dados.lock().expect("atualizacao");
      let recarregar = std::mem::take(&mut d.recarregar);
      (d.nova.clone(), d.ocupado, d.mensagem.clone(), recarregar, d.fechar)
    };
    if fechar {
      ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
    let nova = nova.filter(|_| !self.dispensada);
    if nova.is_none() && !falta_ytdlp && mensagem.is_empty() && !ocupado {
      return recarregar;
    }

    egui::TopBottomPanel::top("avisos").show(ctx, |ui| {
      ui.add_space(4.0);
      ui.horizontal_wrapped(|ui| {
        if ocupado {
          ui.spinner();
          ui.label("Baixando e verificando…");
          return;
        }
        if let Some(n) = &nova {
          ui.strong(format!("Nova versão {} disponível", n.versao));
          ui.label(format!("(você usa {VERSAO_APP})"));
          ui.hyperlink_to("Novidades", &n.pagina);
          if let Some(p) = &n.pacote {
            let botao = ui.add_enabled(!processando, egui::Button::new("Atualizar agora"));
            if botao.on_disabled_hover_text("Aguarde o processamento terminar.").clicked() {
              let p = p.clone();
              self.iniciar(ctx, move || instalar(&p).map(|(m, f)| Fim::Atualizado(m, f)));
            }
          } else {
            ui.label("Sem atualização automática para esta instalação: baixe em Novidades.");
          }
          if ui.button("Depois").clicked() {
            self.dispensada = true;
          }
        }
        if falta_ytdlp {
          ui.label("O yt-dlp não foi encontrado.");
          if ui.button("Instalar yt-dlp").clicked() {
            self.iniciar(ctx, || instalar_ytdlp().map(|()| Fim::Ferramenta));
          }
        }
        ui.label(&mensagem);
      });
      ui.add_space(4.0);
    });
    recarregar
  }

  /// Executa sem travar a interface; o resultado é aplicado ao terminar.
  fn iniciar(&self, ctx: &egui::Context, tarefa: impl FnOnce() -> Result<Fim, String> + Send + 'static) {
    {
      let mut d = self.dados.lock().expect("atualizacao");
      d.ocupado = true;
      d.mensagem.clear();
    }
    self.em_segundo_plano(ctx, move |dados| {
      let resultado = tarefa();
      let mut d = dados.lock().expect("atualizacao");
      d.ocupado = false;
      match resultado {
        Ok(Fim::Atualizado(mensagem, fechar)) => {
          d.mensagem = mensagem;
          d.fechar = fechar;
          d.nova = None;
        }
        Ok(Fim::Ferramenta) => d.recarregar = true,
        Err(e) => d.mensagem = format!("Falhou: {e}. Nada foi substituído; tente novamente."),
      }
    });
  }
}
