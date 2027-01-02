use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use eframe::egui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoMidiaPipeline {
  Video,
  Imagem,
}

impl TipoMidiaPipeline {
  pub fn rotulo(self) -> &'static str {
    match self {
      Self::Video => "VÍDEO",
      Self::Imagem => "IMAGEM",
    }
  }
}

#[derive(Debug, Clone)]
pub struct ItemPipeline {
  pub caminho: PathBuf,
  pub tipo: TipoMidiaPipeline,
  pub selecionado: bool,
  /// Override de formato de imagem (chave do catálogo de imagens). Quando None, usa o padrão do pipeline.
  pub formato_imagem: Option<String>,
  /// Override do índice de formato do perfil de editor para vídeo. None = usa o formato selecionado no painel.
  pub formato_video: Option<usize>,
  /// Override do índice de áudio do perfil para vídeo. None = usa o áudio selecionado no painel.
  pub audio_video: Option<usize>,
}

impl ItemPipeline {
  pub fn novo(caminho: PathBuf) -> Option<Self> {
    let tipo = tipo_por_extensao(&caminho)?;
    Some(Self {
      caminho,
      tipo,
      selecionado: true,
      formato_imagem: None,
      formato_video: None,
      audio_video: None,
    })
  }
}

pub fn tipo_por_extensao(path: &Path) -> Option<TipoMidiaPipeline> {
  let ext = path
    .extension()
    .and_then(|e| e.to_str())
    .unwrap_or("")
    .to_ascii_lowercase();
  if ext.is_empty() {
    return None;
  }
  if eh_video_ext(&ext) {
    return Some(TipoMidiaPipeline::Video);
  }
  if eh_imagem_ext(&ext) {
    return Some(TipoMidiaPipeline::Imagem);
  }
  None
}

pub fn eh_video_ext(ext: &str) -> bool {
  matches!(
    ext,
    "mp4"
      | "mkv"
      | "mov"
      | "webm"
      | "avi"
      | "m4v"
      | "mpg"
      | "mpeg"
      | "ts"
      | "m2ts"
      | "mts"
      | "wmv"
      | "flv"
      | "3gp"
      | "ogv"
      | "mxf"
  )
}

pub fn eh_imagem_ext(ext: &str) -> bool {
  matches!(
    ext,
    "png"
      | "jpg"
      | "jpeg"
      | "webp"
      | "bmp"
      | "tif"
      | "tiff"
      | "gif"
      | "avif"
      | "heic"
      | "heif"
      | "jxl"
      | "psd"
      | "psb"
      | "tga"
      | "ico"
      | "exr"
      | "hdr"
      | "dpx"
      | "svg"
      | "qoi"
      | "jp2"
      | "dds"
      | "ppm"
      | "pgm"
      | "pbm"
      | "pnm"
      | "icb"
      | "vda"
      | "vst"
      | "sgi"
      | "xpm"
      | "pcx"
  )
}

/// Gera um caminho de saída preservando o nome original e evitando sobrescrever.
/// Se o caminho destino já existir (ou for o mesmo arquivo), adiciona sufixo numérico.
pub fn caminho_saida_unico(entrada: &Path, pasta_destino: &Path, ext: &str) -> std::path::PathBuf {
  let stem = entrada
    .file_stem()
    .filter(|s| !s.is_empty())
    .unwrap_or_else(|| std::ffi::OsStr::new("arquivo"));
  let base_dir = if pasta_destino.as_os_str().is_empty() {
    entrada.parent().unwrap_or_else(|| Path::new("."))
  } else {
    pasta_destino
  };
  let mut candidato = base_dir.join(stem);
  candidato.set_extension(ext);

  if !conflita_saida(entrada, &candidato) {
    return candidato;
  }

  for i in 2..10_000 {
    let mut nome = stem.to_os_string();
    nome.push(format!(" ({i})"));
    let mut c = base_dir.join(nome);
    c.set_extension(ext);
    if !conflita_saida(entrada, &c) {
      return c;
    }
  }

  // Fallback extremo: usa sufixo synapse.
  let mut fallback = base_dir.join(stem);
  fallback.set_extension(format!("synapse.{ext}"));
  fallback
}

fn conflita_saida(entrada: &Path, saida: &Path) -> bool {
  if saida == entrada {
    return true;
  }
  saida.exists()
}

#[allow(dead_code)]
pub fn nome_arquivo(path: &Path) -> String {
  path
    .file_name()
    .and_then(|n| n.to_str())
    .unwrap_or("arquivo")
    .to_string()
}

// -----------------------------
// Miniaturas de vídeo (ffmpeg)
// -----------------------------

const THUMB_MAX: u32 = 360;
const MAX_TRABALHADORES: usize = 2;
static POOL_VID: OnceLock<Mutex<Sender<PedidoVideo>>> = OnceLock::new();

struct PedidoVideo {
  caminho: PathBuf,
  ffmpeg: Option<PathBuf>,
  tx: Sender<ResultadoVideo>,
}

struct ResultadoVideo {
  caminho: PathBuf,
  rgba: Option<(usize, usize, Vec<u8>)>,
}

pub(crate) enum MiniaturaVideo {
  Carregando,
  Pronta(egui::TextureHandle),
  Indisponivel,
}

pub(crate) struct EntradaVideo {
  pub miniatura: MiniaturaVideo,
}

pub struct CacheVideos {
  entradas: HashMap<PathBuf, EntradaVideo>,
  pendentes: HashSet<PathBuf>,
  tx: Sender<ResultadoVideo>,
  rx: Receiver<ResultadoVideo>,
  ffmpeg: Option<PathBuf>,
}

impl Default for CacheVideos {
  fn default() -> Self {
    let (tx, rx) = mpsc::channel();
    Self {
      entradas: HashMap::new(),
      pendentes: HashSet::new(),
      tx,
      rx,
      ffmpeg: None,
    }
  }
}

fn pool_video() -> Result<&'static Mutex<Sender<PedidoVideo>>, String> {
  if let Some(p) = POOL_VID.get() {
    return Ok(p);
  }
  let (tx, rx) = mpsc::channel::<PedidoVideo>();
  let rx = Arc::new(Mutex::new(rx));
  for _ in 0..MAX_TRABALHADORES {
    let rx = Arc::clone(&rx);
    thread::spawn(move || loop {
      let pedido = {
        let guarda = rx.lock().expect("pool de miniaturas de vídeo");
        guarda.recv()
      };
      let Ok(pedido) = pedido else { break };
      let rgba = gerar_thumb_video(&pedido.caminho, pedido.ffmpeg.as_deref());
      let _ = pedido.tx.send(ResultadoVideo { caminho: pedido.caminho, rgba });
    });
  }
  let _ = POOL_VID.set(Mutex::new(tx));
  POOL_VID.get().ok_or_else(|| "não foi possível iniciar o pool de miniaturas de vídeo".into())
}

fn gerar_thumb_video(caminho: &Path, ffmpeg: Option<&Path>) -> Option<(usize, usize, Vec<u8>)> {
  let ffmpeg = ffmpeg?;
  // Saída temporária única.
  let mut tmp = std::env::temp_dir();
  let nome = format!(
    "synapse-thumb-{}-{}.jpg",
    std::process::id(),
    caminho.file_name().and_then(|n| n.to_str()).unwrap_or("vid").chars().filter(|c| c.is_ascii_alphanumeric()).take(24).collect::<String>()
  );
  tmp.push(nome);

  // Tenta capturar frame em 1s; se falhar (vídeo curto), tenta no início.
  let out = std::process::Command::new(ffmpeg)
    .args([
      "-hide_banner", "-loglevel", "error",
      "-ss", "00:00:01",
      "-i",
    ])
    .arg(caminho)
    .args(["-frames:v", "1", "-vf", &format!("scale={THUMB_MAX}:-1:force_original_aspect_ratio=decrease"), "-y"])
    .arg(&tmp)
    .stdin(std::process::Stdio::null())
    .stdout(std::process::Stdio::null())
    .stderr(std::process::Stdio::null())
    .output()
    .ok();

  let ok = out.as_ref().is_some_and(|o| o.status.success()) && tmp.exists();
  if !ok {
    let _ = std::process::Command::new(ffmpeg)
      .args(["-hide_banner", "-loglevel", "error", "-i"]) 
      .arg(caminho)
      .args(["-frames:v", "1", "-vf", &format!("scale={THUMB_MAX}:-1:force_original_aspect_ratio=decrease"), "-y"])
      .arg(&tmp)
      .stdin(std::process::Stdio::null())
      .stdout(std::process::Stdio::null())
      .stderr(std::process::Stdio::null())
      .output();
  }

  let bytes = std::fs::read(&tmp).ok()?;
  let _ = std::fs::remove_file(&tmp);
  let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
  let (w, h) = (img.width() as usize, img.height() as usize);
  Some((w, h, img.into_raw()))
}

impl CacheVideos {
  pub fn definir_ffmpeg(&mut self, ffmpeg: Option<PathBuf>) {
    self.ffmpeg = ffmpeg;
  }

  pub fn sincronizar(&mut self, caminhos: &[PathBuf]) {
    let ativos: HashSet<&PathBuf> = caminhos.iter().collect();
    self.entradas.retain(|k, _| ativos.contains(k));
    self.pendentes.retain(|k| ativos.contains(k));

    for caminho in caminhos {
      if self.entradas.contains_key(caminho) { continue; }
      self.entradas.insert(caminho.clone(), EntradaVideo { miniatura: MiniaturaVideo::Carregando });
      if let Ok(p) = pool_video()
        && let Ok(guarda) = p.lock()
        && guarda
          .send(PedidoVideo {
            caminho: caminho.clone(),
            ffmpeg: self.ffmpeg.clone(),
            tx: self.tx.clone(),
          })
          .is_ok()
      {
        self.pendentes.insert(caminho.clone());
      } else if let Some(entry) = self.entradas.get_mut(caminho) {
        entry.miniatura = MiniaturaVideo::Indisponivel;
      }
    }
  }

  pub fn drenar(&mut self, ctx: &egui::Context) -> bool {
    let mut mudou = false;
    while let Ok(res) = self.rx.try_recv() {
      self.pendentes.remove(&res.caminho);
      let Some(entrada) = self.entradas.get_mut(&res.caminho) else { continue; };
      entrada.miniatura = match res.rgba {
        Some((w, h, raw)) => {
          let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &raw);
          let tex = ctx.load_texture(format!("vid-thumb-{}", res.caminho.display()), img, egui::TextureOptions::LINEAR);
          MiniaturaVideo::Pronta(tex)
        }
        None => MiniaturaVideo::Indisponivel,
      };
      mudou = true;
    }
    if mudou { ctx.request_repaint(); }
    mudou
  }

  pub(crate) fn obter(&self, caminho: &Path) -> Option<&EntradaVideo> {
    self.entradas.get(caminho)
  }
}
