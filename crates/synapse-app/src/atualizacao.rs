//! Atualizações integradas pelo GitHub Releases, no espírito do ArtCraft Launcher,
//! e instalação verificada do yt-dlp.
//!
//! Princípios:
//! - versão instalada conhecida e comparação semver estrita (nunca oferece downgrade);
//! - consulta condicional com ETag e respeito a `Retry-After` em caso de rate limit;
//! - seleção determinística do pacote para o sistema operacional, arquitetura e forma
//!   de instalação desta cópia;
//! - SHA-256 obrigatório (do `digest` do asset ou de `SHA256SUMS.txt`), baixado em
//!   `.part` e promovido somente após conferência;
//! - aviso no topo da interface com ações claras, progresso e cancelamento.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui;
use serde_json::Value;
use sha2::{Digest, Sha256};
use synapse_core::deps::pasta_ferramentas;
use synapse_core::version::{VERSAO_APP, comparar_versoes, normalizar_versao};

const RELEASES: &str = "https://api.github.com/repos/DuanLeeDom/Synapse-Rust/releases?per_page=20";
const YTDLP: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";
const DOWNLOAD_PREFIX: &str = "https://github.com/DuanLeeDom/Synapse-Rust/releases/download/";
const INTERVALO: Duration = Duration::from_secs(6 * 3600);
const COALESCE: Duration = Duration::from_secs(4 * 60);
const JUST_UPDATED_FOR: Duration = Duration::from_secs(24 * 3600);
const PRETEND_VAR: &str = "SYNAPSE_PRETEND_VERSION";

#[derive(Clone)]
struct Pacote {
  url: String,
  nome: String,
  sha256: String,
  tamanho: Option<u64>,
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
  progresso: String,
  mensagem: String,
  recarregar: bool,
  fechar: bool,
  cancelar: Option<Arc<AtomicBool>>,
}

type Checagem = Result<(Option<Nova>, Option<String>), (String, Option<Duration>)>;

pub struct Atualizacao {
  dados: Arc<Mutex<Dados>>,
  verificado_em: Option<Instant>,
  dispensada: Option<String>,
  etag: Option<String>,
  bloqueada_ate: Option<Instant>,
  versao_atual: String,
  tx: std::sync::mpsc::Sender<Checagem>,
  rx: std::sync::mpsc::Receiver<Checagem>,
}

impl Default for Atualizacao {
  fn default() -> Self {
    let (tx, rx) = std::sync::mpsc::channel();
    Self {
      dados: Arc::new(Mutex::new(Dados::default())),
      verificado_em: None,
      dispensada: None,
      etag: None,
      bloqueada_ate: None,
      versao_atual: versao_instalada(),
      tx,
      rx,
    }
  }
}

fn versao_instalada() -> String {
  normalizar_versao(&std::env::var(PRETEND_VAR).unwrap_or_else(|_| VERSAO_APP.to_string()))
}

enum ErroApi {
  Msg(String),
  RateLimit(String, Duration),
}

impl From<String> for ErroApi {
  fn from(s: String) -> Self {
    Self::Msg(s)
  }
}

fn cliente(timeout: Duration) -> Result<reqwest::blocking::Client, ErroApi> {
  reqwest::blocking::Client::builder()
    .user_agent(format!("Synapse/{VERSAO_APP}"))
    .connect_timeout(Duration::from_secs(10))
    .timeout(timeout)
    .build()
    .map_err(|e| ErroApi::Msg(e.to_string()))
}

struct RespostaJson {
  valor: Value,
  etag: Option<String>,
}

/// Consulta condicional (If-None-Match) e devolve `None` em 304 (sem alterações).
fn json_condicional(url: &str, etag: Option<&str>) -> Result<Option<RespostaJson>, ErroApi> {
  let c = cliente(Duration::from_secs(30))?;
  let mut req = c.get(url);
  if let Some(tag) = etag.filter(|t| t.starts_with('"') && t.len() <= 256) {
    req = req.header("If-None-Match", tag);
  }
  let resp = req.send().map_err(|e| e.to_string())?;
  if resp.status() == reqwest::StatusCode::NOT_MODIFIED {
    return Ok(None);
  }
  if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS
    || resp.status() == reqwest::StatusCode::FORBIDDEN
  {
    let espera = resp
      .headers()
      .get("retry-after")
      .and_then(|v| v.to_str().ok())
      .and_then(|v| v.parse::<u64>().ok())
      .unwrap_or(3600)
      .min(6 * 3600);
    return Err(ErroApi::RateLimit(
      format!("limite da API do GitHub atingido; nova tentativa em {espera}s"),
      Duration::from_secs(espera),
    ));
  }
  let novo_etag = resp
    .headers()
    .get("etag")
    .and_then(|v| v.to_str().ok())
    .map(str::to_string);
  let status = resp.status();
  let texto = resp.text().map_err(|e| e.to_string())?;
  if !status.is_success() {
    return Err(ErroApi::Msg(format!("GitHub respondeu {status}")));
  }
  let valor: Value = serde_json::from_str(&texto).map_err(|e| e.to_string())?;
  Ok(Some(RespostaJson {
    valor,
    etag: novo_etag,
  }))
}

fn sha_hex(s: &str) -> Option<String> {
  let h = s.trim().to_ascii_lowercase();
  (h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())).then_some(h)
}

/// Só aceita URLs de download oficiais do repositório e nomes de arquivo seguros.
fn url_valida(url: &str, tag: &str, nome: &str) -> bool {
  if !nome
    .chars()
    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
    || nome.starts_with('.')
    || !tag
      .chars()
      .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
  {
    return false;
  }
  url == format!("{DOWNLOAD_PREFIX}{tag}/{nome}")
}

fn sha_de_sums(release: &Value, nome: &str) -> Option<String> {
  let sums = release["assets"].as_array()?.iter().find(|a| {
    a["name"]
      .as_str()
      .is_some_and(|n| n.eq_ignore_ascii_case("SHA256SUMS.txt"))
  })?;
  let url = sums["browser_download_url"].as_str()?;
  let texto = cliente(Duration::from_secs(30))
    .ok()?
    .get(url)
    .send()
    .ok()?
    .error_for_status()
    .ok()?
    .text()
    .ok()?;
  for linha in texto.lines() {
    let Some((hash, arquivo)) = linha.split_once(char::is_whitespace) else {
      continue;
    };
    let arquivo = arquivo.trim().trim_start_matches('*');
    if arquivo == nome {
      return sha_hex(hash);
    }
  }
  None
}

fn pacote(release: &Value, tag: &str, serve: impl Fn(&str) -> bool) -> Option<Pacote> {
  release["assets"].as_array()?.iter().find_map(|a| {
    let nome = a["name"].as_str().filter(|n| serve(n))?;
    let url = a["browser_download_url"].as_str()?;
    if !url_valida(url, tag, nome) {
      return None;
    }
    let sha256 = a["digest"]
      .as_str()
      .and_then(|d| d.strip_prefix("sha256:"))
      .and_then(sha_hex)
      .or_else(|| sha_de_sums(release, nome))?;
    Some(Pacote {
      nome: nome.to_string(),
      url: url.to_string(),
      sha256,
      tamanho: a["size"].as_u64(),
    })
  })
}

/// Detecta execução a partir de uma árvore de build Cargo (sem instalador próprio).
fn em_build_cargo() -> bool {
  if std::env::var_os("SYNAPSE_UPDATE_DEV").is_some() {
    return false;
  }
  let Ok(exe) = std::env::current_exe() else {
    return false;
  };
  exe
    .ancestors()
    .take(5)
    .any(|dir| dir.join(".rustc_info.json").is_file() || dir.join("CACHEDIR.TAG").is_file())
}

/// Formato de pacote que esta cópia sabe aplicar, conforme SO, arquitetura e instalação.
fn pacote_esperado() -> Option<(String, String)> {
  if em_build_cargo() {
    return None;
  }
  let arch = std::env::consts::ARCH;
  let os = std::env::consts::OS;

  if cfg!(all(windows, target_arch = "x86_64")) {
    // Inno Setup (unins000.exe) → setup.exe; cópia portátil → zip portátil.
    let exe = std::env::current_exe().ok()?;
    let pasta = exe.parent()?;
    if pasta.join("unins000.exe").is_file() {
      return Some((
        "-windows-x64-setup.exe".into(),
        "Synapse-{v}-windows-x64-setup.exe".into(),
      ));
    }
    return Some((
      "-windows-x64-portable.zip".into(),
      "Synapse-{v}-windows-x64-portable.zip".into(),
    ));
  }
  if os == "macos" {
    let a = if arch == "aarch64" { "arm64" } else { "x86_64" };
    return Some((
      format!("-macos-{a}.dmg"),
      format!("Synapse-{{v}}-macos-{a}.dmg"),
    ));
  }
  if os == "linux" && std::env::var_os("APPIMAGE").is_some() {
    return Some((
      format!("-linux-{arch}.AppImage"),
      format!("Synapse-{{v}}-linux-{arch}.AppImage"),
    ));
  }
  // Demais instalações não têm substituição automática implementada.
  None
}

/// Baixa para `.part`, conferindo SHA-256 em fluxo; só promove se conferir.
fn baixar(
  p: &Pacote,
  destino: &Path,
  cancel: &AtomicBool,
  progresso: &dyn Fn(String),
) -> Result<(), String> {
  let parcial = destino.with_extension("part");
  let resultado = (|| -> Result<(), String> {
    let mut resposta = cliente(Duration::from_secs(900))
      .map_err(|e| match e {
        ErroApi::Msg(m) | ErroApi::RateLimit(m, _) => m,
      })?
      .get(&p.url)
      .send()
      .and_then(reqwest::blocking::Response::error_for_status)
      .map_err(|e| e.to_string())?;
    let mut arquivo = std::fs::File::create(&parcial).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut bloco = vec![0_u8; 64 * 1024];
    let mut recebido: u64 = 0;
    loop {
      if cancel.load(Ordering::Relaxed) {
        return Err("download cancelado".into());
      }
      let n = resposta.read(&mut bloco).map_err(|e| e.to_string())?;
      if n == 0 {
        break;
      }
      hash.update(&bloco[..n]);
      arquivo.write_all(&bloco[..n]).map_err(|e| e.to_string())?;
      recebido += n as u64;
      if let Some(total) = p.tamanho {
        if let Some(pct) = recebido.saturating_mul(100).checked_div(total) {
          progresso(format!(
            "Baixando {} de {} ({pct}%)",
            bytes(recebido),
            bytes(total)
          ));
        }
      } else {
        progresso(format!("Baixando {}…", bytes(recebido)));
      }
    }
    progresso("Verificando assinatura SHA-256…".into());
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

fn bytes(n: u64) -> String {
  if n >= 1024 * 1024 {
    format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
  } else if n >= 1024 {
    format!("{:.0} KB", n as f64 / 1024.0)
  } else {
    format!("{n} B")
  }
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

fn marker_path() -> Option<PathBuf> {
  pasta_ferramentas().map(|p| p.join("synapse-self-update.txt"))
}

fn marcar_atualizacao(versao: &str) {
  if let Some(p) = marker_path() {
    let agora = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .map(|d| d.as_secs())
      .unwrap_or(0);
    let _ = std::fs::write(p, format!("{versao}\n{agora}\n"));
  }
}

fn recem_atualizada(versao: &str) -> bool {
  let Some(p) = marker_path() else { return false };
  let Ok(texto) = std::fs::read_to_string(p) else {
    return false;
  };
  let mut linhas = texto.lines();
  let (Some(v), Some(secs)) = (linhas.next(), linhas.next()) else {
    return false;
  };
  let Ok(agora) = SystemTime::now().duration_since(UNIX_EPOCH) else {
    return false;
  };
  let Ok(quando) = secs.parse::<u64>() else {
    return false;
  };
  v == versao && agora.as_secs().saturating_sub(quando) < JUST_UPDATED_FOR.as_secs()
}

fn instalar(
  p: &Pacote,
  versao: &str,
  cancel: &AtomicBool,
  progresso: &dyn Fn(String),
) -> Result<(String, bool), String> {
  if let Some(atual) = std::env::var_os("APPIMAGE").map(PathBuf::from) {
    let novo = atual.with_extension("novo");
    baixar(p, &novo, cancel, progresso)?;
    executavel(&novo)?;
    std::fs::copy(&atual, atual.with_extension("anterior")).map_err(|e| e.to_string())?;
    std::fs::rename(&novo, &atual).map_err(|e| e.to_string())?;
    marcar_atualizacao(versao);
    return Ok((
      "Atualizado. Reabra o Synapse para usar a nova versão.".into(),
      false,
    ));
  }
  let destino = std::env::temp_dir().join(&p.nome);
  baixar(p, &destino, cancel, progresso)?;
  marcar_atualizacao(versao);
  if cfg!(windows) && p.nome.ends_with(".exe") {
    std::process::Command::new(&destino)
      .spawn()
      .map_err(|e| e.to_string())?;
    Ok(("Instalador aberto.".into(), true))
  } else {
    open::that(&destino).map_err(|e| e.to_string())?;
    Ok((
      "Arraste o Synapse para Aplicativos para concluir.".into(),
      false,
    ))
  }
}

fn instalar_ytdlp(cancel: &AtomicBool, progresso: &dyn Fn(String)) -> Result<(), String> {
  let nome = match (std::env::consts::OS, std::env::consts::ARCH) {
    ("windows", "x86_64") => "yt-dlp.exe",
    ("macos", _) => "yt-dlp_macos",
    ("linux", "x86_64") => "yt-dlp_linux",
    ("linux", "aarch64") => "yt-dlp_linux_aarch64",
    _ => return Err("não há yt-dlp pronto para esta plataforma".into()),
  };
  let resp = json_condicional(YTDLP, None)
    .map_err(|e| match e {
      ErroApi::Msg(m) | ErroApi::RateLimit(m, _) => m,
    })?
    .ok_or("sem resposta do GitHub para yt-dlp")?;
  let p =
    pacote(&resp.valor, "", |n| n == nome).ok_or("pacote do yt-dlp indisponível ou sem SHA-256")?;
  let pasta = pasta_ferramentas().ok_or("pasta de dados do usuário não encontrada")?;
  std::fs::create_dir_all(&pasta).map_err(|e| e.to_string())?;
  let destino = pasta.join(if cfg!(windows) {
    "yt-dlp.exe"
  } else {
    "yt-dlp"
  });
  baixar(&p, &destino, cancel, progresso)?;
  executavel(&destino)
}

fn verificar(versao_atual: &str, etag: Option<&str>) -> Checagem {
  // A lista inclui pré-lançamentos; /releases/latest não os mostra.
  let Some(resp) = json_condicional(RELEASES, etag).map_err(|e| match e {
    ErroApi::Msg(m) => (m, None),
    ErroApi::RateLimit(m, d) => (m, Some(d)),
  })?
  else {
    return Ok((None, etag.map(str::to_string)));
  };
  let pacote_esperado = pacote_esperado();
  let mut melhor: Option<Nova> = None;
  for r in resp.valor.as_array().into_iter().flatten() {
    let Some(tag) = r["tag_name"].as_str() else {
      continue;
    };
    let versao = normalizar_versao(tag);
    if versao.is_empty() || r["draft"].as_bool() == Some(true) {
      continue;
    }
    let base = melhor.as_ref().map_or(versao_atual, |m| m.versao.as_str());
    if !comparar_versoes(&versao, base).is_gt() {
      continue;
    }
    let pacote = pacote_esperado.as_ref().and_then(|(sufixo, modelo)| {
      pacote(r, tag, |n| {
        n.ends_with(sufixo) && n.starts_with(&modelo.replace("{v}", &versao))
      })
    });
    melhor = Some(Nova {
      versao,
      pagina: r["html_url"].as_str().unwrap_or_default().to_string(),
      pacote,
    });
  }
  let nova = melhor.filter(|n| !recem_atualizada(&n.versao));
  Ok((nova, resp.etag))
}

impl Atualizacao {
  fn checar(&mut self, ctx: &egui::Context, forcar: bool) {
    let agora = Instant::now();
    if !forcar && self.bloqueada_ate.is_some_and(|t| agora < t) {
      return;
    }
    if !forcar
      && self
        .verificado_em
        .is_some_and(|t| agora.duration_since(t) < COALESCE)
    {
      return;
    }
    self.verificado_em = Some(agora);
    self.dispensada = None;
    let versao = self.versao_atual.clone();
    let etag = self.etag.clone();
    let tx = self.tx.clone();
    let ctx2 = ctx.clone();
    std::thread::spawn(move || {
      let _ = tx.send(verificar(&versao, etag.as_deref()));
      ctx2.request_repaint();
    });
  }

  fn drenar_checagens(&mut self) {
    while let Ok(resultado) = self.rx.try_recv() {
      match resultado {
        Ok((nova, novo_etag)) => {
          self.dados.lock().expect("atualizacao").nova = nova;
          if let Some(tag) = novo_etag {
            self.etag = Some(tag);
          }
        }
        Err((erro, espera)) => {
          self.dados.lock().expect("atualizacao").mensagem = erro;
          if let Some(d) = espera {
            self.bloqueada_ate = Some(Instant::now() + d);
          }
        }
      }
    }
  }

  /// Desenha o aviso no topo. Devolve `true` quando as dependências devem ser relidas.
  pub fn painel(
    &mut self,
    ctx: &egui::Context,
    falta_ytdlp: bool,
    processando: bool,
    verificar_auto: bool,
  ) -> bool {
    self.drenar_checagens();
    if verificar_auto && self.verificado_em.is_none_or(|t| t.elapsed() >= INTERVALO) {
      self.checar(ctx, false);
      ctx.request_repaint_after(INTERVALO);
    }

    let (nova, ocupado, progresso, mensagem, recarregar, fechar) = {
      let mut d = self.dados.lock().expect("atualizacao");
      let recarregar = std::mem::take(&mut d.recarregar);
      (
        d.nova.clone(),
        d.ocupado,
        d.progresso.clone(),
        d.mensagem.clone(),
        recarregar,
        d.fechar,
      )
    };
    if fechar {
      ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
    let nova = nova.filter(|n| self.dispensada.as_deref() != Some(n.versao.as_str()));
    if nova.is_none() && !falta_ytdlp && mensagem.is_empty() && !ocupado && !verificar_auto {
      return recarregar;
    }
    if nova.is_none() && !falta_ytdlp && mensagem.is_empty() && !ocupado {
      return recarregar;
    }

    egui::TopBottomPanel::top("avisos").show(ctx, |ui| {
      ui.add_space(4.0);
      ui.horizontal_wrapped(|ui| {
        if ocupado {
          ui.spinner();
          ui.label(if progresso.is_empty() {
            "Baixando e verificando…".to_string()
          } else {
            progresso
          });
          if let Some(cancel) = self.dados.lock().expect("atualizacao").cancelar.clone()
            && ui.button("Cancelar").clicked()
          {
            cancel.store(true, Ordering::Relaxed);
          }
          return;
        }
        if let Some(n) = &nova {
          ui.strong(format!("Nova versão {} disponível", n.versao));
          ui.label(format!("(você usa {})", self.versao_atual));
          ui.hyperlink_to("Novidades", &n.pagina);
          if let Some(p) = &n.pacote {
            let botao = ui.add_enabled(!processando, egui::Button::new("Atualizar agora"));
            if botao
              .on_disabled_hover_text("Aguarde o processamento terminar.")
              .on_hover_text("Baixa, verifica o SHA-256 e aplica a atualização")
              .clicked()
            {
              let p = p.clone();
              let versao = n.versao.clone();
              self.iniciar(ctx, move |cancel, progresso| {
                instalar(&p, &versao, &cancel, progresso.as_ref())
                  .map(|(m, f)| Fim::Atualizado(m, f))
              });
            }
          } else {
            ui.label("Sem atualização automática para esta instalação: baixe em Novidades.");
          }
          if ui
            .button("Depois")
            .on_hover_text("Ocultar este aviso por enquanto")
            .clicked()
          {
            self.dispensada = Some(n.versao.clone());
          }
        }
        if ui
          .button("Verificar agora")
          .on_hover_text("Consultar o GitHub Releases")
          .clicked()
        {
          self.checar(ctx, true);
        }
        if falta_ytdlp {
          ui.label("O yt-dlp não foi encontrado.");
          if ui.button("Instalar yt-dlp").clicked() {
            self.iniciar(ctx, |cancel, progresso| {
              instalar_ytdlp(&cancel, progresso.as_ref()).map(|()| Fim::Ferramenta)
            });
          }
        }
        ui.label(&mensagem);
      });
      ui.add_space(4.0);
    });
    recarregar
  }

  /// Executa sem travar a interface, com cancelamento e progresso.
  fn iniciar(
    &self,
    ctx: &egui::Context,
    tarefa: impl FnOnce(Arc<AtomicBool>, Arc<dyn Fn(String) + Send + Sync>) -> Result<Fim, String>
    + Send
    + 'static,
  ) {
    let cancel = Arc::new(AtomicBool::new(false));
    {
      let mut d = self.dados.lock().expect("atualizacao");
      d.ocupado = true;
      d.mensagem.clear();
      d.progresso.clear();
      d.cancelar = Some(Arc::clone(&cancel));
    }
    let (dados, ctx2) = (Arc::clone(&self.dados), ctx.clone());
    std::thread::spawn(move || {
      let progresso: Arc<dyn Fn(String) + Send + Sync> = {
        let dados = Arc::clone(&dados);
        let ctx3 = ctx2.clone();
        Arc::new(move |texto: String| {
          dados.lock().expect("atualizacao").progresso = texto;
          ctx3.request_repaint();
        })
      };
      let resultado = tarefa(Arc::clone(&cancel), Arc::clone(&progresso));
      let mut d = dados.lock().expect("atualizacao");
      d.ocupado = false;
      d.cancelar = None;
      d.progresso.clear();
      match resultado {
        Ok(Fim::Atualizado(mensagem, fechar)) => {
          d.mensagem = mensagem;
          d.fechar = fechar;
          d.nova = None;
        }
        Ok(Fim::Ferramenta) => d.recarregar = true,
        Err(e) if cancel.load(Ordering::Relaxed) => d.mensagem = format!("Cancelado: {e}"),
        Err(e) => d.mensagem = format!("Falhou: {e}. Nada foi substituído; tente novamente."),
      }
      ctx2.request_repaint();
    });
  }
}
