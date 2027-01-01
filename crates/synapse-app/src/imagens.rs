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
  Lista,
  #[default]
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
}
