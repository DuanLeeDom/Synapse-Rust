//! Miniaturas, metadados locais e modos de visualização da fila de Imagens.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use eframe::egui;

const MAX_TRABALHADORES: usize = 2;
const THUMB_MAX: u32 = 360;
const MAX_ARQUIVO_BYTES: u64 = 64 * 1024 * 1024;

static POOL: OnceLock<Mutex<Sender<Pedido>>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModoImagens {
  #[default]
  Lista,
  Grade2,
  Grade4,
}

impl ModoImagens {
  /// Número ideal de colunas para o modo atual considerando a largura disponível.
  pub fn colunas(self, largura: f32) -> usize {
    match self {
      Self::Lista => 1,
      Self::Grade2 => {
        if largura >= 300.0 {
          2
        } else {
          1
        }
      }
      Self::Grade4 => {
        if largura >= 560.0 {
          4
        } else if largura >= 400.0 {
          3
        } else if largura >= 240.0 {
          2
        } else {
          1
        }
      }
    }
  }
}

pub(crate) enum Miniatura {
  Carregando,
  Pronta(egui::TextureHandle),
  Indisponivel,
}

pub(crate) struct EntradaImagem {
  pub miniatura: Miniatura,
  pub dimensoes: Option<(u32, u32)>,
  pub tamanho_bytes: Option<u64>,
}

struct Pedido {
  caminho: PathBuf,
  tx: Sender<ResultadoImagem>,
}

struct ResultadoImagem {
  caminho: PathBuf,
  tamanho_bytes: Option<u64>,
  dimensoes: Option<(u32, u32)>,
  rgba: Option<(usize, usize, Vec<u8>)>,
}

fn pool() -> Result<&'static Mutex<Sender<Pedido>>, String> {
  if let Some(p) = POOL.get() {
    return Ok(p);
  }
  let (tx, rx) = mpsc::channel::<Pedido>();
  let rx = Arc::new(Mutex::new(rx));
  for _ in 0..MAX_TRABALHADORES {
    let rx = Arc::clone(&rx);
    thread::spawn(move || loop {
      let pedido = {
        let guarda = rx.lock().expect("pool de miniaturas");
        guarda.recv()
      };
      let Ok(pedido) = pedido else { break };
      let resultado = carregar_arquivo(pedido.caminho);
      let _ = pedido.tx.send(resultado);
    });
  }
  let _ = POOL.set(Mutex::new(tx));
  POOL
    .get()
    .ok_or_else(|| "não foi possível iniciar o pool de miniaturas".into())
}

fn carregar_arquivo(caminho: PathBuf) -> ResultadoImagem {
  let tamanho_bytes = std::fs::metadata(&caminho).ok().map(|m| m.len());
  if tamanho_bytes.is_some_and(|t| t > MAX_ARQUIVO_BYTES) {
    return ResultadoImagem {
      caminho,
      tamanho_bytes,
      dimensoes: None,
      rgba: None,
    };
  }
  let Ok(bytes) = std::fs::read(&caminho) else {
    return ResultadoImagem {
      caminho,
      tamanho_bytes,
      dimensoes: None,
      rgba: None,
    };
  };
  let Ok(img) = image::load_from_memory(&bytes) else {
    return ResultadoImagem {
      caminho,
      tamanho_bytes,
      dimensoes: None,
      rgba: None,
    };
  };
  let dimensoes = Some((img.width(), img.height()));
  let thumb = img.thumbnail(THUMB_MAX, THUMB_MAX).to_rgba8();
  let (w, h) = (thumb.width() as usize, thumb.height() as usize);
  ResultadoImagem {
    caminho,
    tamanho_bytes,
    dimensoes,
    rgba: Some((w, h, thumb.into_raw())),
  }
}

pub struct CacheImagens {
  entradas: HashMap<PathBuf, EntradaImagem>,
  pendentes: HashSet<PathBuf>,
  tx: Sender<ResultadoImagem>,
  rx: Receiver<ResultadoImagem>,
}

impl Default for CacheImagens {
  fn default() -> Self {
    let (tx, rx) = mpsc::channel();
    Self {
      entradas: HashMap::new(),
      pendentes: HashSet::new(),
      tx,
      rx,
    }
  }
}

impl CacheImagens {
  /// Garante que apenas os arquivos ainda presentes na fila permaneçam em memória
  /// e dispara carregamento assíncrono para os novos.
  pub fn sincronizar(&mut self, caminhos: &[PathBuf]) {
    let ativos: HashSet<&PathBuf> = caminhos.iter().collect();
    self.entradas.retain(|k, _| ativos.contains(k));
    self.pendentes.retain(|k| ativos.contains(k));

    for caminho in caminhos {
      if self.entradas.contains_key(caminho) {
        continue;
      }
      self.entradas.insert(
        caminho.clone(),
        EntradaImagem {
          miniatura: Miniatura::Carregando,
          dimensoes: None,
          tamanho_bytes: std::fs::metadata(caminho).ok().map(|m| m.len()),
        },
      );
      if let Ok(p) = pool()
        && let Ok(guarda) = p.lock()
        && guarda
          .send(Pedido {
            caminho: caminho.clone(),
            tx: self.tx.clone(),
          })
          .is_ok()
      {
        self.pendentes.insert(caminho.clone());
      } else if let Some(entry) = self.entradas.get_mut(caminho) {
        entry.miniatura = Miniatura::Indisponivel;
      }
    }
  }

  /// Drena resultados concluídos e cria texturas egui.
  pub fn drenar(&mut self, ctx: &egui::Context) -> bool {
    let mut mudou = false;
    while let Ok(res) = self.rx.try_recv() {
      self.pendentes.remove(&res.caminho);
      let Some(entrada) = self.entradas.get_mut(&res.caminho) else {
        continue;
      };
      if res.tamanho_bytes.is_some() {
        entrada.tamanho_bytes = res.tamanho_bytes;
      }
      entrada.dimensoes = res.dimensoes;
      entrada.miniatura = match res.rgba {
        Some((w, h, raw)) => {
          let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &raw);
          let tex = ctx.load_texture(
            format!("img-queue-{}", res.caminho.display()),
            img,
            egui::TextureOptions::LINEAR,
          );
          Miniatura::Pronta(tex)
        }
        None => Miniatura::Indisponivel,
      };
      mudou = true;
    }
    if mudou {
      ctx.request_repaint();
    }
    mudou
  }

  pub(crate) fn obter(&self, caminho: &Path) -> Option<&EntradaImagem> {
    self.entradas.get(caminho)
  }

  pub fn tem_pendentes(&self) -> bool {
    !self.pendentes.is_empty()
  }
}

/// Verifica se o arquivo corresponde ao filtro de busca (nome, extensão ou pasta).
pub fn corresponde_busca(caminho: &Path, filtro: &str) -> bool {
  let q = filtro.trim().to_ascii_lowercase();
  if q.is_empty() {
    return true;
  }
  let texto = caminho.to_string_lossy().to_ascii_lowercase();
  texto.contains(&q)
}

/// Formata tamanho de arquivo em unidade legível (B, KB, MB, GB).
pub fn formatar_tamanho(bytes: u64) -> String {
  const KB: f64 = 1024.0;
  const MB: f64 = KB * 1024.0;
  const GB: f64 = MB * 1024.0;
  let b = bytes as f64;
  if b >= GB {
    format!("{:.2} GB", b / GB)
  } else if b >= MB {
    format!("{:.1} MB", b / MB)
  } else if b >= KB {
    format!("{:.0} KB", b / KB)
  } else {
    format!("{bytes} B")
  }
}

/// Texto resumido de metadados locais ("1920×1080 · 2.4 MB").
pub(crate) fn resumo_meta(entrada: Option<&EntradaImagem>) -> String {
  let Some(e) = entrada else {
    return String::new();
  };
  let mut partes = Vec::new();
  if let Some((w, h)) = e.dimensoes {
    partes.push(format!("{w}×{h}"));
  }
  if let Some(b) = e.tamanho_bytes {
    partes.push(formatar_tamanho(b));
  }
  partes.join(" · ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnidadeRedim {
  #[default]
  Pixels,
  Porcentagem,
}

/// Ajustes individuais de conversão/redimensionamento para um arquivo da fila.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AjusteImagem {
  pub redimensionar: bool,
  pub unidade: UnidadeRedim,
  pub largura: i32,
  pub altura: i32,
  pub percentual: i32,
  pub manter_proporcao: bool,
  pub qualidade: Option<i32>,
  pub remover_metadados: Option<bool>,
}

impl Default for AjusteImagem {
  fn default() -> Self {
    Self {
      redimensionar: false,
      unidade: UnidadeRedim::Pixels,
      largura: 0,
      altura: 0,
      percentual: 50,
      manter_proporcao: true,
      qualidade: None,
      remover_metadados: None,
    }
  }
}

impl AjusteImagem {
  pub fn tem_override(&self) -> bool {
    self.redimensionar || self.qualidade.is_some() || self.remover_metadados.is_some()
  }

  /// Calcula a altura proporcional para uma nova largura.
  pub fn calcular_altura(orig: (u32, u32), nova_largura: i32) -> i32 {
    if orig.0 == 0 || nova_largura <= 0 {
      return 0;
    }
    ((nova_largura as f64) * (orig.1 as f64) / (orig.0 as f64))
      .round()
      .max(1.0) as i32
  }

  /// Calcula a largura proporcional para uma nova altura.
  pub fn calcular_largura(orig: (u32, u32), nova_altura: i32) -> i32 {
    if orig.1 == 0 || nova_altura <= 0 {
      return 0;
    }
    ((nova_altura as f64) * (orig.0 as f64) / (orig.1 as f64))
      .round()
      .max(1.0) as i32
  }

  /// Estima as dimensões finais após o redimensionamento individual.
  pub fn dimensoes_previstas(&self, orig: Option<(u32, u32)>) -> Option<(u32, u32)> {
    if !self.redimensionar {
      return None;
    }
    match self.unidade {
      UnidadeRedim::Porcentagem => {
        let (ow, oh) = orig?;
        let fator = self.percentual.clamp(1, 1000) as f64 / 100.0;
        Some((
          ((ow as f64) * fator).round().max(1.0) as u32,
          ((oh as f64) * fator).round().max(1.0) as u32,
        ))
      }
      UnidadeRedim::Pixels => {
        let w = self.largura.max(0) as u32;
        let h = self.altura.max(0) as u32;
        if w == 0 && h == 0 {
          return None;
        }
        if !self.manter_proporcao {
          return match orig {
            Some((ow, oh)) => Some((if w > 0 { w } else { ow }, if h > 0 { h } else { oh })),
            None if w > 0 && h > 0 => Some((w, h)),
            None => None,
          };
        }
        let Some((ow, oh)) = orig else {
          return (w > 0 && h > 0).then_some((w, h));
        };
        if ow == 0 || oh == 0 {
          return None;
        }
        let escala_w = if w > 0 { w as f64 / ow as f64 } else { f64::MAX };
        let escala_h = if h > 0 { h as f64 / oh as f64 } else { f64::MAX };
        // Mesmo comportamento de `>` do ImageMagick: não amplia acima do original.
        let escala = escala_w.min(escala_h).min(1.0);
        Some((
          ((ow as f64) * escala).round().max(1.0) as u32,
          ((oh as f64) * escala).round().max(1.0) as u32,
        ))
      }
    }
  }

  /// Texto curto descrevendo o redimensionamento individual ativo.
  pub fn resumo_redim(&self, orig: Option<(u32, u32)>) -> Option<String> {
    if !self.redimensionar {
      return None;
    }
    match self.unidade {
      UnidadeRedim::Porcentagem => match self.dimensoes_previstas(orig) {
        Some((w, h)) => Some(format!("{}% ({w}×{h})", self.percentual)),
        None => Some(format!("{}%", self.percentual)),
      },
      UnidadeRedim::Pixels => match self.dimensoes_previstas(orig) {
        Some((w, h)) => Some(format!("{w}×{h} px")),
        None if self.largura > 0 || self.altura > 0 => {
          let w = if self.largura > 0 {
            self.largura.to_string()
          } else {
            "auto".into()
          };
          let h = if self.altura > 0 {
            self.altura.to_string()
          } else {
            "auto".into()
          };
          Some(format!("{w}×{h} px"))
        }
        None => None,
      },
    }
  }
}

fn remover_flag_com_valor(args: &mut Vec<String>, flag: &str) {
  let mut i = 0;
  while i < args.len() {
    if args[i] == flag {
      args.remove(i);
      if i < args.len() {
        args.remove(i);
      }
    } else {
      i += 1;
    }
  }
}

/// Aplica os ajustes individuais sobre os argumentos base do ImageMagick.
pub fn aplicar_ajuste_args(args: &mut Vec<String>, ajuste: &AjusteImagem) {
  if ajuste.redimensionar {
    remover_flag_com_valor(args, "-resize");
    match ajuste.unidade {
      UnidadeRedim::Porcentagem => {
        args.push("-resize".into());
        args.push(format!("{}%", ajuste.percentual.clamp(1, 1000)));
      }
      UnidadeRedim::Pixels if ajuste.largura > 0 || ajuste.altura > 0 => {
        let w = if ajuste.largura > 0 {
          ajuste.largura.to_string()
        } else {
          String::new()
        };
        let h = if ajuste.altura > 0 {
          ajuste.altura.to_string()
        } else {
          String::new()
        };
        let sufixo = if ajuste.manter_proporcao { '>' } else { '!' };
        args.push("-resize".into());
        args.push(format!("{w}x{h}{sufixo}"));
      }
      UnidadeRedim::Pixels => {}
    }
  }
  if let Some(q) = ajuste.qualidade {
    remover_flag_com_valor(args, "-quality");
    args.push("-quality".into());
    args.push(q.clamp(1, 100).to_string());
  }
  if let Some(strip) = ajuste.remover_metadados {
    args.retain(|a| a != "-strip");
    if strip {
      args.push("-strip".into());
    }
  }
}

/// Calcula o caminho final de exportação preservando sempre o arquivo original.
pub fn caminho_saida(entrada: &Path, pasta_destino: &Path, ext: &str) -> PathBuf {
  let stem = entrada
    .file_stem()
    .filter(|s| !s.is_empty())
    .unwrap_or_else(|| std::ffi::OsStr::new("imagem"));
  let base_dir = if pasta_destino.as_os_str().is_empty() {
    entrada.parent().unwrap_or_else(|| Path::new("."))
  } else {
    pasta_destino
  };
  let mut saida = base_dir.join(stem);
  saida.set_extension(ext);
  if saida == entrada {
    saida.set_extension(format!("synapse.{ext}"));
  }
  saida
}

/// Nome previsto do arquivo após conversão (usado na prévia da fila).
pub fn nome_saida_previsto(entrada: &Path, pasta_destino: &Path, ext: &str) -> String {
  caminho_saida(entrada, pasta_destino, ext)
    .file_name()
    .and_then(|n| n.to_str())
    .unwrap_or("imagem")
    .to_string()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn colunas_adaptam_a_largura_disponivel() {
    assert_eq!(ModoImagens::Lista.colunas(900.0), 1);
    assert_eq!(ModoImagens::Grade2.colunas(600.0), 2);
    assert_eq!(ModoImagens::Grade2.colunas(240.0), 1);
    assert_eq!(ModoImagens::Grade4.colunas(700.0), 4);
    assert_eq!(ModoImagens::Grade4.colunas(460.0), 3);
    assert_eq!(ModoImagens::Grade4.colunas(300.0), 2);
    assert_eq!(ModoImagens::Grade4.colunas(200.0), 1);
  }

  #[test]
  fn filtro_busca_nome_extensao_e_pasta() {
    let p = Path::new("C:/Fotos/Viagem/praia_sol.PNG");
    assert!(corresponde_busca(p, ""));
    assert!(corresponde_busca(p, "praia"));
    assert!(corresponde_busca(p, "png"));
    assert!(corresponde_busca(p, "viagem"));
    assert!(!corresponde_busca(p, "montanha"));
  }

  #[test]
  fn formata_tamanhos_legiveis() {
    assert_eq!(formatar_tamanho(512), "512 B");
    assert_eq!(formatar_tamanho(2048), "2 KB");
    assert_eq!(formatar_tamanho(3 * 1024 * 1024), "3.0 MB");
  }

  #[test]
  fn caminho_saida_usa_pasta_destino_e_preserva_original() {
    let orig = Path::new("C:/Origem/foto.png");
    let dest = Path::new("C:/Destino");
    assert_eq!(
      caminho_saida(orig, dest, "webp"),
      PathBuf::from("C:/Destino/foto.webp")
    );
    assert_eq!(nome_saida_previsto(orig, dest, "webp"), "foto.webp");
    assert_eq!(
      caminho_saida(orig, Path::new("C:/Origem"), "png"),
      PathBuf::from("C:/Origem/foto.synapse.png")
    );
  }

  #[test]
  fn redimensionamento_preserva_proporcao_em_pixels_e_percentual() {
    let orig = (4000, 3000);
    assert_eq!(AjusteImagem::calcular_altura(orig, 2000), 1500);
    assert_eq!(AjusteImagem::calcular_largura(orig, 900), 1200);

    let px = AjusteImagem {
      redimensionar: true,
      unidade: UnidadeRedim::Pixels,
      largura: 1600,
      altura: 0,
      manter_proporcao: true,
      ..Default::default()
    };
    assert_eq!(px.dimensoes_previstas(Some(orig)), Some((1600, 1200)));

    let pct = AjusteImagem {
      redimensionar: true,
      unidade: UnidadeRedim::Porcentagem,
      percentual: 25,
      ..Default::default()
    };
    assert_eq!(pct.dimensoes_previstas(Some(orig)), Some((1000, 750)));
    assert_eq!(pct.resumo_redim(Some(orig)).as_deref(), Some("25% (1000×750)"));

    let mut args = vec!["-quality".into(), "80".into(), "-resize".into(), "800x600>".into(), "-strip".into()];
    let override_item = AjusteImagem {
      redimensionar: true,
      unidade: UnidadeRedim::Porcentagem,
      percentual: 50,
      qualidade: Some(92),
      remover_metadados: Some(false),
      ..Default::default()
    };
    aplicar_ajuste_args(&mut args, &override_item);
    assert!(args.contains(&"50%".to_string()));
    assert!(!args.contains(&"800x600>".to_string()));
    assert!(args.contains(&"92".to_string()));
    assert!(!args.contains(&"-strip".to_string()));
  }
}
