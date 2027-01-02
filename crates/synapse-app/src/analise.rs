//! Análise prévia de uma ou várias URLs antes de entrar na fila.
//!
//! Reutiliza o mesmo probe `yt-dlp --dump-single-json` e os mesmos serviços de
//! miniatura/favicon da fila (`queue.rs`), com cache por URL (escopado pelos cookies),
//! debounce na interface e pool limitado de trabalhadores para não disparar dezenas
//! de processos ao mesmo tempo.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use eframe::egui;
use serde_json::Value;
use synapse_core::catalog::{CodecAudio, Container};
use synapse_core::download_model::{self, EscolhaNome, MetodoDownload, ModoConteudo};

use crate::queue::{self, Preview};

const MAX_TRABALHADORES: usize = 3;

static CACHE: OnceLock<Mutex<HashMap<String, Resultado>>> = OnceLock::new();
static POOL: OnceLock<Mutex<Sender<Pedido>>> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TipoMidia {
  Video,
  Audio,
  Playlist,
  Desconhecido,
}

impl TipoMidia {
  pub fn rotulo(self) -> &'static str {
    match self {
      Self::Video => "Vídeo",
      Self::Audio => "Áudio",
      Self::Playlist => "Playlist",
      Self::Desconhecido => "Mídia",
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoAnalise {
  Pendente,
  Analisando,
  Pronto,
  Erro(String),
}

/// Ajustes individuais opcionais aplicados sobre as configurações padrão do conjunto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AjusteItem {
  pub modo_conteudo: Option<ModoConteudo>,
  pub container: Option<Container>,
  pub escolha_nome: Option<EscolhaNome>,
  pub nome: String,
}

impl AjusteItem {
  pub fn tem_override(&self) -> bool {
    self.modo_conteudo.is_some()
      || self.container.is_some()
      || self.escolha_nome.is_some()
      || !self.nome.trim().is_empty()
  }
}

/// Resultado da separação e validação sintática do texto de entrada.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntradaUrls {
  pub validas: Vec<String>,
  pub invalidas: Vec<String>,
  pub duplicatas: usize,
}

/// Resultado estruturado de um probe `yt-dlp --dump-single-json`.
#[derive(Debug, Clone)]
pub struct Metadados {
  pub titulo: Option<String>,
  pub _type: Option<String>,
  pub ext: Option<String>,
  pub vcodec: Option<String>,
  pub acodec: Option<String>,
  pub width: Option<i32>,
  pub height: Option<i32>,
  pub fps: Option<f64>,
  pub duration: Option<f64>,
  pub uploader: Option<String>,
  pub id: Option<String>,
  pub availability: Option<String>,
  pub extractor: Option<String>,
  pub is_live: Option<bool>,
  pub thumbnail: Option<String>,
  pub miniaturas: Vec<String>,
  pub entradas: usize,
  pub playlist_count: Option<usize>,
  pub formatos_video: usize,
  pub formatos_audio: usize,
  pub tamanho_bytes: Option<u64>,
  pub tamanho_aproximado_bytes: Option<u64>,
}

fn codec_presente(valor: Option<&str>) -> bool {
  valor.is_some_and(|c| !c.trim().is_empty() && !c.eq_ignore_ascii_case("none"))
}

fn extensao_somente_audio(ext: Option<&str>) -> bool {
  ext.is_some_and(|e| {
    matches!(
      e.to_ascii_lowercase().as_str(),
      "mp3" | "m4a" | "opus" | "ogg" | "oga" | "flac" | "wav" | "aac" | "mka" | "weba"
    )
  })
}

impl Metadados {
  /// Texto curto "(titulo, WxH · M:SS)" usado na fila (`Item::info`).
  pub fn resumo_origem(&self) -> (String, String) {
    let titulo = self.titulo.clone().unwrap_or_default();
    let mut partes = Vec::new();
    match self.tipo() {
      TipoMidia::Playlist => {
        let total = self.playlist_count.unwrap_or(self.entradas);
        if total > 0 {
          partes.push(format!("{total} itens"));
        }
      }
      TipoMidia::Audio => {
        partes.push("Áudio".to_string());
      }
      _ => {
        if let (Some(l), Some(a)) = (self.width, self.height) {
          partes.push(format!("{l}×{a}"));
        }
      }
    }
    if self.is_live == Some(true) {
      partes.push("Ao vivo".to_string());
    } else if let Some(d) = self.duration {
      partes.push(formatar_duracao(d));
    }
    (titulo, partes.join(" · "))
  }

  pub fn tipo(&self) -> TipoMidia {
    if self._type.as_deref() == Some("playlist")
      || self.entradas > 1
      || self.playlist_count.is_some_and(|c| c > 1)
    {
      return TipoMidia::Playlist;
    }
    let tem_video = codec_presente(self.vcodec.as_deref())
      || (self.width.unwrap_or(0) > 0 && self.height.unwrap_or(0) > 0)
      || self.formatos_video > 0;
    let tem_audio = codec_presente(self.acodec.as_deref()) || self.formatos_audio > 0;
    match (tem_video, tem_audio) {
      (true, _) => TipoMidia::Video,
      (false, true) => TipoMidia::Audio,
      (false, false) => {
        if extensao_somente_audio(self.ext.as_deref()) {
          TipoMidia::Audio
        } else {
          TipoMidia::Desconhecido
        }
      }
    }
  }

  pub fn formato_info(&self) -> String {
    let mut p = Vec::new();
    if self.tipo() == TipoMidia::Playlist {
      let total = self.playlist_count.unwrap_or(self.entradas);
      if total > 0 {
        p.push(format!("{total} itens"));
      }
    }
    if let (Some(l), Some(a)) = (self.width, self.height) {
      let mut dim = format!("{l}×{a}");
      if let Some(fps) = self.fps
        && fps > 0.0
      {
        dim.push_str(&format!(" {:.0}fps", fps));
      }
      p.push(dim);
    }
    if self.is_live == Some(true) {
      p.push("Ao vivo".to_string());
    } else if let Some(d) = self.duration {
      p.push(formatar_duracao(d));
    }
    if let Some(e) = &self.ext
      && !e.is_empty()
    {
      p.push(e.to_ascii_uppercase());
    }
    if let Some(u) = &self.uploader
      && !u.is_empty()
    {
      p.push(u.clone());
    }
    p.join(" · ")
  }
}

fn formatar_duracao(segundos: f64) -> String {
  let total = segundos.max(0.0) as u64;
  let h = total / 3600;
  let m = (total % 3600) / 60;
  let s = total % 60;
  if h > 0 {
    format!("{h}:{m:02}:{s:02}")
  } else {
    format!("{m}:{s:02}")
  }
}

fn ler_texto(obj: &Value, chave: &str) -> Option<String> {
  obj
    .get(chave)
    .and_then(Value::as_str)
    .map(str::trim)
    .filter(|s| !s.is_empty())
    .map(str::to_string)
}

fn ler_numero(obj: &Value, chave: &str) -> Option<f64> {
  obj.get(chave).and_then(Value::as_f64)
}

fn ler_tamanho(obj: &Value) -> (Option<u64>, Option<u64>) {
  let exato = obj
    .get("filesize")
    .and_then(Value::as_u64)
    .or_else(|| obj.get("filesize_approx").and_then(Value::as_u64));
  let aprox = obj.get("filesize_approx").and_then(Value::as_u64).or(exato);
  (exato, aprox)
}

#[derive(Debug, Clone, Default)]
pub struct EstimativaTamanho {
  pub origem_bytes: Option<u64>,
  pub origem_aproximado: bool,
  pub final_bytes: Option<u64>,
  pub final_aproximado: bool,
  pub observacao: String,
}

/// Estima tamanhos (origem/final) com base nos metadados e nas opções efetivas.
pub fn estimar_tamanhos(
  meta: Option<&Metadados>,
  opcoes: &download_model::DownloadOpcoes,
) -> EstimativaTamanho {
  let origem_bytes = meta.and_then(|m| m.tamanho_bytes.or(m.tamanho_aproximado_bytes));
  let origem_aproximado =
    meta.is_some_and(|m| m.tamanho_bytes.is_none() && m.tamanho_aproximado_bytes.is_some());
  let dur = meta.and_then(|m| m.duration).filter(|d| *d > 0.0);
  estimar_tamanhos_dados(origem_bytes, origem_aproximado, dur, opcoes)
}

/// Variante usada quando só temos origem/duração (ex.: item da fila).
pub fn estimar_tamanhos_dados(
  origem_bytes: Option<u64>,
  origem_aproximado: bool,
  dur: Option<f64>,
  opcoes: &download_model::DownloadOpcoes,
) -> EstimativaTamanho {

  // Final: quando não há recodificação, tende a acompanhar a origem.
  let remux_sem_recodificar = !opcoes.exige_ffmpeg()
    || (opcoes.metodo == MetodoDownload::YtDlpFfmpeg
      && opcoes.modo_conteudo == ModoConteudo::Video
      && opcoes.codec_video == synapse_core::catalog::CodecVideo::Original
      && opcoes.codec_audio == synapse_core::catalog::CodecAudio::Original
      && matches!(opcoes.resolucao, download_model::EscolhaResolucao::Original)
      && matches!(opcoes.fps, download_model::EscolhaFps::Original));

  if remux_sem_recodificar {
    return EstimativaTamanho {
      origem_bytes,
      origem_aproximado,
      final_bytes: origem_bytes,
      final_aproximado: true,
      observacao: if opcoes.exige_ffmpeg() { "final ~ origem (remux/cópia)".into() } else { "final = origem (sem recodificação)".into() },
    };
  }

  // CBR por taxa de bits (vídeo) quando duração conhecida.
  if let Some(dur) = dur {
    if opcoes.modo_conteudo == ModoConteudo::Audio || opcoes.modo_perfil() && opcoes.perfil_formato_ref().somente_audio {
      // áudio-only: estimar por bitrate de áudio quando definido
      if let Some((_, _, _)) = synapse_core::catalog::faixa_audio(opcoes.codec_audio) {
        let kbps = opcoes.qualidade_audio.max(0) as f64;
        if kbps > 0.0 && opcoes.qualidade_audio_definida {
          let bytes = ((kbps * 1000.0 / 8.0) * dur) as u64;
          return EstimativaTamanho { origem_bytes, origem_aproximado, final_bytes: Some(bytes), final_aproximado: true, observacao: "estimativa por bitrate de áudio".into() };
        }
      }
    } else if opcoes.modo_qualidade_video == download_model::ModoQualidadeVideo::TaxaBits && opcoes.taxa_bits_video > 0 {
      let v_kbps = opcoes.taxa_bits_video as f64;
      let a_kbps = if opcoes.qualidade_audio_definida { opcoes.qualidade_audio.max(0) as f64 } else { 192.0 };
      let bytes = (((v_kbps + a_kbps) * 1000.0 / 8.0) * dur) as u64;
      return EstimativaTamanho { origem_bytes, origem_aproximado, final_bytes: Some(bytes), final_aproximado: true, observacao: "estimativa por taxa de bits".into() };
    }

    // Perfil de editor: áudio-only já tratado; para vídeo mezzanine/CRF é variável.
    if opcoes.modo_perfil() {
      let f = opcoes.perfil_formato_ref();
      if f.somente_audio {
        // tentar pelo caption/params
        let a = opcoes.perfil_audio_ref();
        let kbps = extrair_kbps_de_texto(a.params).or_else(|| extrair_kbps_de_texto(a.caption));
        if let Some(kbps) = kbps {
          let bytes = ((kbps * 1000.0 / 8.0) * dur) as u64;
          return EstimativaTamanho { origem_bytes, origem_aproximado, final_bytes: Some(bytes), final_aproximado: true, observacao: "estimativa por bitrate do perfil".into() };
        }
        // WAV PCM
        if a.params.contains("pcm_s16le") {
          let bytes = (dur * 192_000.0) as u64; // 48kHz stereo 16-bit approx
          return EstimativaTamanho { origem_bytes, origem_aproximado, final_bytes: Some(bytes), final_aproximado: true, observacao: "estimativa PCM (aprox.)".into() };
        }
        if a.params.contains("pcm_s24le") {
          let bytes = (dur * 288_000.0) as u64;
          return EstimativaTamanho { origem_bytes, origem_aproximado, final_bytes: Some(bytes), final_aproximado: true, observacao: "estimativa PCM (aprox.)".into() };
        }
        if a.params.contains("flac") {
          let bytes = (dur * 96_000.0) as u64;
          return EstimativaTamanho { origem_bytes, origem_aproximado, final_bytes: Some(bytes), final_aproximado: true, observacao: "estimativa FLAC (aprox.)".into() };
        }
      }
      return EstimativaTamanho { origem_bytes, origem_aproximado, final_bytes: None, final_aproximado: true, observacao: "final varia (perfil/codec de edição)".into() };
    }
  }

  EstimativaTamanho {
    origem_bytes,
    origem_aproximado,
    final_bytes: None,
    final_aproximado: true,
    observacao: if dur.is_none() { "duração desconhecida".into() } else { "final varia (CRF/qualidade)".into() },
  }
}

fn extrair_kbps_de_texto(texto: &str) -> Option<f64> {
  let lower = texto.to_ascii_lowercase();
  // procura padrões como "320k", "192k"
  for token in lower.replace('/', " ").replace('-', " ").split_whitespace() {
    if let Some(num) = token.strip_suffix('k') {
      if let Ok(v) = num.parse::<f64>() {
        if (32.0..=5000.0).contains(&v) { return Some(v); }
      }
    }
  }
  None
}

/// Interpreta a saída JSON do probe `yt-dlp --dump-single-json`.
/// Fonte única para análise prévia e fila.
pub fn interpretar_json(bytes: &[u8]) -> Result<Metadados, String> {
  let valor: Value = serde_json::from_slice(bytes)
    .map_err(|_| "yt-dlp não retornou metadados válidos.".to_string())?;
  if !valor.is_object() {
    return Err("Formato de metadados inesperado do yt-dlp.".into());
  }

  let entradas = valor
    .get("entries")
    .and_then(Value::as_array)
    .map_or(0, Vec::len);
  let playlist_count = valor
    .get("playlist_count")
    .and_then(Value::as_u64)
    .map(|n| n as usize);

  // Coleta miniaturas na ordem de preferência (thumbnail principal, depois por maior área).
  let mut miniaturas: Vec<String> = Vec::new();
  if let Some(u) = ler_texto(&valor, "thumbnail") {
    miniaturas.push(u);
  }
  if let Some(arr) = valor.get("thumbnails").and_then(Value::as_array) {
    let mut ordenadas: Vec<(u64, &str)> = arr
      .iter()
      .filter_map(|t| {
        let url = t.get("url")?.as_str()?;
        let area = t.get("width").and_then(Value::as_f64).unwrap_or(0.0)
          * t.get("height").and_then(Value::as_f64).unwrap_or(0.0);
        Some((area as u64, url))
      })
      .collect();
    ordenadas.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, u) in ordenadas {
      if !miniaturas.iter().any(|m| m == u) {
        miniaturas.push(u.to_string());
      }
    }
  }
  if miniaturas.is_empty()
    && let Some(entry) = valor
      .get("entries")
      .and_then(Value::as_array)
      .and_then(|e| e.first())
  {
    if let Some(u) = ler_texto(entry, "thumbnail") {
      miniaturas.push(u);
    } else if let Some(arr) = entry.get("thumbnails").and_then(Value::as_array)
      && let Some(u) = arr.last().and_then(|t| ler_texto(t, "url"))
    {
      miniaturas.push(u);
    }
  }
  miniaturas.retain(|u| u.starts_with("http://") || u.starts_with("https://"));

  // Quando o yt-dlp combina fluxos separados (ex.: YouTube), vcodec/acodec/width/height
  // podem vir nulos na raiz e preenchidos em `requested_formats` ou `formats`.
  let mut vcodec = ler_texto(&valor, "vcodec");
  let mut acodec = ler_texto(&valor, "acodec");
  let mut width = ler_numero(&valor, "width").map(|n| n as i32);
  let mut height = ler_numero(&valor, "height").map(|n| n as i32);
  let mut fps = ler_numero(&valor, "fps");

  if let Some(req) = valor.get("requested_formats").and_then(Value::as_array) {
    for f in req {
      let vc = ler_texto(f, "vcodec");
      let ac = ler_texto(f, "acodec");
      if !codec_presente(vcodec.as_deref()) && codec_presente(vc.as_deref()) {
        vcodec = vc;
      }
      if !codec_presente(acodec.as_deref()) && codec_presente(ac.as_deref()) {
        acodec = ac;
      }
      if width.is_none()
        && let Some(w) = ler_numero(f, "width").map(|n| n as i32)
      {
        width = Some(w);
      }
      if height.is_none()
        && let Some(h) = ler_numero(f, "height").map(|n| n as i32)
      {
        height = Some(h);
      }
      if fps.is_none()
        && let Some(fr) = ler_numero(f, "fps")
      {
        fps = Some(fr);
      }
    }
  }

  let mut formatos_video = 0usize;
  let mut formatos_audio = 0usize;
  if let Some(formats) = valor.get("formats").and_then(Value::as_array) {
    for f in formats {
      let vc = f.get("vcodec").and_then(Value::as_str);
      let ac = f.get("acodec").and_then(Value::as_str);
      let tem_v = codec_presente(vc)
        || (f.get("width").and_then(Value::as_f64).unwrap_or(0.0) > 0.0
          && f.get("height").and_then(Value::as_f64).unwrap_or(0.0) > 0.0);
      let tem_a = codec_presente(ac);
      if tem_v {
        formatos_video += 1;
      } else if tem_a {
        formatos_audio += 1;
      }
    }
  }

  // Normaliza "none" para None para exibição limpa na UI.
  let vcodec = vcodec.filter(|c| codec_presente(Some(c)));
  let acodec = acodec.filter(|c| codec_presente(Some(c)));

  let (tamanho_bytes, mut tamanho_aproximado_bytes) = ler_tamanho(&valor);
  if tamanho_bytes.is_none() && tamanho_aproximado_bytes.is_none() {
    // Tenta requested_formats/formats para obter um tamanho útil quando a raiz não traz.
    if let Some(req) = valor.get("requested_formats").and_then(Value::as_array) {
      let mut soma: u64 = 0;
      let mut algum = false;
      for f in req {
        let (e, a) = ler_tamanho(f);
        if let Some(v) = e.or(a) {
          soma = soma.saturating_add(v);
          algum = true;
        }
      }
      if algum {
        tamanho_aproximado_bytes = Some(soma);
      }
    }
    if tamanho_bytes.is_none() && tamanho_aproximado_bytes.is_none() {
      if let Some(formats) = valor.get("formats").and_then(Value::as_array) {
        let melhor = formats
          .iter()
          .filter_map(|f| {
            let (e, a) = ler_tamanho(f);
            e.or(a)
          })
          .max();
        tamanho_aproximado_bytes = melhor;
      }
    }
  }

  Ok(Metadados {
    titulo: ler_texto(&valor, "title"),
    _type: ler_texto(&valor, "_type"),
    ext: ler_texto(&valor, "ext"),
    vcodec,
    acodec,
    width,
    height,
    fps,
    duration: ler_numero(&valor, "duration"),
    uploader: ler_texto(&valor, "uploader").or_else(|| ler_texto(&valor, "channel")),
    id: ler_texto(&valor, "id").or_else(|| ler_texto(&valor, "display_id")),
    availability: ler_texto(&valor, "availability"),
    extractor: ler_texto(&valor, "extractor_key").or_else(|| ler_texto(&valor, "extractor")),
    is_live: valor.get("is_live").and_then(Value::as_bool),
    thumbnail: miniaturas.first().cloned(),
    miniaturas,
    entradas,
    playlist_count,
    formatos_video,
    formatos_audio,
    tamanho_bytes,
    tamanho_aproximado_bytes,
  })
}

/// Classifica falhas comuns do yt-dlp em mensagens úteis para a interface.
pub fn classificar_erro(stderr: &str) -> String {
  let s = stderr.to_ascii_lowercase();
  if s.contains("confirm your age") || s.contains("age-restricted") {
    "Conteúdo com restrição de idade. Configure cookies autenticados em Preferências.".into()
  } else if s.contains("sign in")
    || s.contains("login")
    || s.contains("cookies")
    || s.contains("not a bot")
    || s.contains("members-only")
    || s.contains("member")
  {
    "Este conteúdo exige autenticação ou cookies. Configure os cookies em Preferências.".into()
  } else if s.contains("not available in your country") || s.contains("geo") {
    "Conteúdo indisponível na sua região.".into()
  } else if s.contains("drm") {
    "Conteúdo protegido por DRM (não suportado).".into()
  } else if s.contains("private video")
    || s.contains("video unavailable")
    || s.contains("not available")
    || s.contains("has been removed")
    || s.contains("http error 404")
  {
    "Conteúdo indisponível, removido ou privado.".into()
  } else if s.contains("unsupported url") || s.contains("no video formats found") {
    "Site ou formato não suportado pelo yt-dlp.".into()
  } else if s.contains("http error 403") || s.contains("http error 429") {
    "Acesso bloqueado ou limite de requisições atingido. Tente novamente ou use cookies.".into()
  } else if s.contains("unable to download webpage")
    || s.contains("timed out")
    || s.contains("network")
    || s.contains("name resolution")
    || s.contains("ssl")
  {
    "Não foi possível acessar o site (rede, timeout ou bloqueio).".into()
  } else if s.contains("requested format") {
    "Não há formato disponível com as opções atuais.".into()
  } else {
    let detalhe = ultima_linha_erro(stderr);
    if detalhe.is_empty() {
      "Não foi possível identificar esta URL.".into()
    } else {
      format!("Falha ao identificar: {detalhe}")
    }
  }
}

fn ultima_linha_erro(stderr: &str) -> String {
  let linhas: Vec<&str> = stderr
    .lines()
    .map(str::trim)
    .filter(|l| !l.is_empty())
    .collect();
  linhas
    .iter()
    .rev()
    .find(|l| l.to_ascii_lowercase().starts_with("error:"))
    .or_else(|| linhas.last())
    .copied()
    .unwrap_or_default()
    .to_string()
}

/// Separa o campo de texto em URLs HTTP/HTTPS válidas (sem duplicatas), inválidas e contagem de duplicatas.
pub fn analisar_entrada(texto: &str) -> EntradaUrls {
  let mut vistas = HashSet::new();
  let mut saida = EntradaUrls::default();
  for linha in texto.lines() {
    let linha = linha.trim().trim_matches('"').trim_matches('\'').trim();
    if linha.is_empty() {
      continue;
    }
    for parte in linha.split_whitespace() {
      let candidato = parte
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim_end_matches([',', ';']);
      if candidato.is_empty() {
        continue;
      }
      let valida = reqwest::Url::parse(candidato)
        .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some());
      if valida {
        if vistas.insert(candidato.to_string()) {
          saida.validas.push(candidato.to_string());
        } else {
          saida.duplicatas += 1;
        }
      } else {
        saida.invalidas.push(candidato.to_string());
      }
    }
  }
  saida
}

/// Divide o campo de texto em URLs individuais válidas, sem duplicatas.
pub fn dividir_urls(texto: &str) -> Vec<String> {
  analisar_entrada(texto).validas
}

/// Nome original estimado a partir dos metadados (sem inventar extensão quando ausente).
pub fn nome_original(m: &Metadados) -> Option<String> {
  let base = m
    .titulo
    .as_deref()
    .map(download_model::sem_acento)
    .filter(|t| !t.is_empty())?;
  match m.ext.as_deref().map(str::trim).filter(|e| !e.is_empty()) {
    Some(extensao) => Some(format!("{base}.{extensao}")),
    None => Some(base),
  }
}

#[derive(Debug, Clone)]
pub struct Resultado {
  pub url: String,
  pub estado: EstadoAnalise,
  pub meta: Option<Metadados>,
  pub site: String,
  /// Mensagem técnica original do yt-dlp (quando houver erro), exibida nos detalhes.
  pub detalhe_erro: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecursoAsset {
  Miniatura,
  Favicon,
}

enum Tarefa {
  Metadados {
    url: String,
    ytdlp: PathBuf,
    cookies: Vec<String>,
  },
  Imagem {
    url: String,
    recurso: RecursoAsset,
    miniaturas: Vec<String>,
  },
}

struct Pedido {
  geracao: u64,
  tarefa: Tarefa,
  tx: Sender<EventoAnalise>,
}

enum EventoAnalise {
  Iniciada {
    geracao: u64,
    url: String,
  },
  Resultado {
    geracao: u64,
    resultado: Resultado,
  },
  Imagem {
    geracao: u64,
    url: String,
    recurso: RecursoAsset,
    bytes: Option<Vec<u8>>,
  },
}

/// Inicia (uma vez) o pool limitado de trabalhadores de análise.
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
        let guarda = rx.lock().expect("fila de analise");
        guarda.recv()
      };
      let Ok(pedido) = pedido else { break };
      let geracao = pedido.geracao;
      let evento = match pedido.tarefa {
        Tarefa::Metadados {
          url,
          ytdlp,
          cookies,
        } => {
          let _ = pedido.tx.send(EventoAnalise::Iniciada {
            geracao,
            url: url.clone(),
          });
          EventoAnalise::Resultado {
            geracao,
            resultado: consultar(&ytdlp, &url, &cookies),
          }
        }
        Tarefa::Imagem {
          url,
          recurso,
          miniaturas,
        } => {
          let bytes = match recurso {
            RecursoAsset::Miniatura => queue::baixar_imagem_de_urls(
              miniaturas.iter().take(6).map(String::as_str),
              queue::MAX_PREVIEW_BYTES,
            ),
            RecursoAsset::Favicon => queue::baixar_favicon(&url).ok(),
          };
          EventoAnalise::Imagem {
            geracao,
            url,
            recurso,
            bytes,
          }
        }
      };
      let _ = pedido.tx.send(evento);
    });
  }
  let _ = POOL.set(Mutex::new(tx));
  POOL.get().ok_or("não foi possível iniciar a análise".into())
}

fn chave_cache(url: &str, cookies: &[String]) -> String {
  if cookies.is_empty() {
    url.to_string()
  } else {
    format!("{}|{url}", cookies.join("\u{1f}"))
  }
}

/// Consulta uma URL com o mesmo comando usado pela fila.
pub fn consultar(ytdlp: &Path, url: &str, cookies: &[String]) -> Resultado {
  let site = queue::dominio(url);
  let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
  let ckey = chave_cache(url, cookies);
  if let Some(entrada) = cache.lock().ok().and_then(|g| g.get(&ckey).cloned()) {
    return entrada;
  }
  let mut comando = queue::comando_preview(ytdlp.to_path_buf(), url, cookies.to_vec());
  let saida = match comando.output() {
    Ok(s) => s,
    Err(e) => {
      return Resultado {
        url: url.to_string(),
        estado: EstadoAnalise::Erro(format!("Não foi possível executar yt-dlp: {e}")),
        meta: None,
        site,
        detalhe_erro: Some(e.to_string()),
      };
    }
  };
  let resultado = if saida.status.success() {
    match interpretar_json(&saida.stdout) {
      Ok(meta) => Resultado {
        url: url.to_string(),
        estado: EstadoAnalise::Pronto,
        meta: Some(meta),
        site,
        detalhe_erro: None,
      },
      Err(e) => Resultado {
        url: url.to_string(),
        estado: EstadoAnalise::Erro(e),
        meta: None,
        site,
        detalhe_erro: None,
      },
    }
  } else {
    let stderr = String::from_utf8_lossy(&saida.stderr).trim().to_string();
    let detalhe = (!stderr.is_empty()).then(|| ultima_linha_erro(&stderr));
    Resultado {
      url: url.to_string(),
      estado: EstadoAnalise::Erro(classificar_erro(&stderr)),
      meta: None,
      site,
      detalhe_erro: detalhe,
    }
  };
  if matches!(resultado.estado, EstadoAnalise::Pronto)
    && let Ok(mut guarda) = cache.lock()
  {
    guarda.insert(ckey, resultado.clone());
  }
  resultado
}

/// Estado da análise prévia mantido no `App`.
pub struct Analise {
  pub resultados: Vec<Resultado>,
  pub em_andamento: usize,
  pub(crate) miniatura: HashMap<String, Preview>,
  pub(crate) favicon: HashMap<String, Preview>,
  pub expandidos: HashSet<String>,
  pub ajustes: HashMap<String, AjusteItem>,
  rx: Receiver<EventoAnalise>,
  tx: Sender<EventoAnalise>,
  pendentes: Vec<String>,
  imagens_pendentes: usize,
  ultima_chave_cookies: String,
  geracao: u64,
}

impl Default for Analise {
  fn default() -> Self {
    let (tx, rx) = mpsc::channel();
    Self {
      resultados: Vec::new(),
      em_andamento: 0,
      miniatura: HashMap::new(),
      favicon: HashMap::new(),
      expandidos: HashSet::new(),
      ajustes: HashMap::new(),
      rx,
      tx,
      pendentes: Vec::new(),
      imagens_pendentes: 0,
      ultima_chave_cookies: String::new(),
      geracao: 1,
    }
  }
}

impl Analise {
  /// Limpa todo o estado visível da análise (sem apagar o cache global).
  pub fn limpar(&mut self) {
    self.geracao = self.geracao.wrapping_add(1);
    self.resultados.clear();
    self.miniatura.clear();
    self.favicon.clear();
    self.expandidos.clear();
    self.ajustes.clear();
    self.pendentes.clear();
    self.em_andamento = 0;
    self.imagens_pendentes = 0;
  }

  /// Remove uma única URL da prévia.
  pub fn remover_url(&mut self, url: &str) {
    self.resultados.retain(|r| r.url != url);
    self.miniatura.remove(url);
    self.favicon.remove(url);
    self.expandidos.remove(url);
    self.ajustes.remove(url);
    self.recalcular_andamento();
  }

  /// Verifica se os cookies mudaram desde a última consulta e, se sim, invalida
  /// os resultados e dispara nova análise para as URLs atuais.
  pub fn sincronizar_cookies(
    &mut self,
    urls: &[String],
    ytdlp: Option<&Path>,
    cookies: &[String],
  ) -> bool {
    let chave = cookies.join("\u{1f}");
    if chave == self.ultima_chave_cookies {
      return false;
    }
    self.ultima_chave_cookies = chave;
    self.geracao = self.geracao.wrapping_add(1);
    self.resultados.clear();
    self.miniatura.clear();
    self.favicon.clear();
    self.pendentes.clear();
    self.imagens_pendentes = 0;
    if urls.is_empty() {
      self.em_andamento = 0;
      return false;
    }
    self.atualizar_urls(urls, ytdlp, cookies)
  }

  /// Atualiza a lista de URLs a analisar; devolve `true` se foi disparada nova consulta.
  pub fn atualizar_urls(
    &mut self,
    urls: &[String],
    ytdlp: Option<&Path>,
    cookies: &[String],
  ) -> bool {
    let chave = cookies.join("\u{1f}");
    if chave != self.ultima_chave_cookies {
      self.ultima_chave_cookies = chave;
      self.geracao = self.geracao.wrapping_add(1);
      self.resultados.clear();
      self.miniatura.clear();
      self.favicon.clear();
      self.imagens_pendentes = 0;
    }
    self.resultados.retain(|r| urls.iter().any(|u| u == &r.url));
    self.miniatura.retain(|u, _| urls.iter().any(|x| x == u));
    self.favicon.retain(|u, _| urls.iter().any(|x| x == u));
    self.expandidos.retain(|u| urls.iter().any(|x| x == u));
    self.ajustes.retain(|u, _| urls.iter().any(|x| x == u));
    self.pendentes.clear();

    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut disparados = false;
    let mut prontos_cache = Vec::new();
    let mut novas_para_favicon = Vec::new();
    for url in urls {
      if !self.resultados.iter().any(|r| &r.url == url) {
        let ckey = chave_cache(url, cookies);
        let cached = cache.lock().ok().and_then(|g| g.get(&ckey).cloned());
        if let Some(r) = cached {
          self.resultados.push(r);
          prontos_cache.push(url.clone());
        } else {
          self.resultados.push(Resultado {
            url: url.clone(),
            estado: EstadoAnalise::Pendente,
            meta: None,
            site: queue::dominio(url),
            detalhe_erro: None,
          });
          self.pendentes.push(url.clone());
          novas_para_favicon.push(url.clone());
          disparados = true;
        }
      }
    }
    for url in prontos_cache {
      self.despachar_imagens(&url);
    }
    // Busca o favicon imediatamente (não depende do yt-dlp) para o ícone do site
    // aparecer logo no início da análise, inclusive se a extração falhar.
    for url in novas_para_favicon {
      self.despachar_favicon(&url);
    }
    if disparados {
      self.despachar(ytdlp, cookies);
    }
    self.recalcular_andamento();
    disparados
  }

  /// Reanalisa uma URL específica ignorando o cache.
  pub fn reanalisar_url(&mut self, url: &str, ytdlp: Option<&Path>, cookies: &[String]) {
    if let Some(cache) = CACHE.get()
      && let Ok(mut g) = cache.lock()
    {
      g.remove(&chave_cache(url, cookies));
    }
    self.miniatura.remove(url);
    self.favicon.remove(url);
    if let Some(r) = self.resultados.iter_mut().find(|r| r.url == url) {
      r.estado = EstadoAnalise::Pendente;
      r.meta = None;
      r.detalhe_erro = None;
      self.pendentes.push(url.to_string());
      self.despachar_favicon(url);
      self.despachar(ytdlp, cookies);
      self.recalcular_andamento();
    }
  }

  /// Reanalisa todas as URLs atuais ignorando o cache.
  pub fn reanalisar_todas(&mut self, urls: &[String], ytdlp: Option<&Path>, cookies: &[String]) {
    if let Some(cache) = CACHE.get()
      && let Ok(mut g) = cache.lock()
    {
      for url in urls {
        g.remove(&chave_cache(url, cookies));
      }
    }
    self.geracao = self.geracao.wrapping_add(1);
    self.resultados.clear();
    self.miniatura.clear();
    self.favicon.clear();
    self.pendentes.clear();
    self.imagens_pendentes = 0;
    self.atualizar_urls(urls, ytdlp, cookies);
  }

  /// Se `yt-dlp` acabou de ser localizado, reenvia URLs que falharam apenas por falta dele.
  pub fn retentar_sem_ytdlp(&mut self, ytdlp: &Path, cookies: &[String]) {
    let urls: Vec<String> = self
      .resultados
      .iter()
      .filter(|r| matches!(&r.estado, EstadoAnalise::Erro(msg) if msg == "yt-dlp não localizado."))
      .map(|r| r.url.clone())
      .collect();
    for url in urls {
      self.reanalisar_url(&url, Some(ytdlp), cookies);
    }
  }

  fn recalcular_andamento(&mut self) {
    self.em_andamento = self
      .resultados
      .iter()
      .filter(|r| matches!(r.estado, EstadoAnalise::Pendente | EstadoAnalise::Analisando))
      .count();
  }

  fn enviar(&self, tarefa: Tarefa) -> bool {
    let Ok(pool) = pool() else { return false };
    let pool = pool.lock().expect("pool de analise");
    pool
      .send(Pedido {
        geracao: self.geracao,
        tarefa,
        tx: self.tx.clone(),
      })
      .is_ok()
  }

  fn despachar(&mut self, ytdlp: Option<&Path>, cookies: &[String]) {
    let pendentes: Vec<String> = self.pendentes.drain(..).collect();
    let Some(ytdlp) = ytdlp else {
      for url in pendentes {
        if let Some(r) = self.resultados.iter_mut().find(|r| r.url == url) {
          r.estado = EstadoAnalise::Erro("yt-dlp não localizado.".into());
          r.detalhe_erro = None;
        }
      }
      return;
    };
    for url in pendentes {
      let enviado = self.enviar(Tarefa::Metadados {
        url: url.clone(),
        ytdlp: ytdlp.to_path_buf(),
        cookies: cookies.to_vec(),
      });
      if !enviado {
        if let Some(r) = self.resultados.iter_mut().find(|r| r.url == url) {
          r.estado = EstadoAnalise::Erro("Não foi possível iniciar a análise.".into());
        }
        break;
      }
    }
  }

  fn despachar_favicon(&mut self, url: &str) {
    if !self.favicon.contains_key(url) {
      self.favicon.insert(url.to_string(), Preview::Loading);
      if self.enviar(Tarefa::Imagem {
        url: url.to_string(),
        recurso: RecursoAsset::Favicon,
        miniaturas: Vec::new(),
      }) {
        self.imagens_pendentes += 1;
      } else {
        self
          .favicon
          .insert(url.to_string(), Preview::Unavailable("Sem ícone".into()));
      }
    }
  }

  fn despachar_imagens(&mut self, url: &str) {
    let miniaturas = self
      .resultados
      .iter()
      .find(|r| r.url == url)
      .and_then(|r| r.meta.as_ref())
      .map(|m| m.miniaturas.clone())
      .unwrap_or_default();
    if !miniaturas.is_empty() && !self.miniatura.contains_key(url) {
      self.miniatura.insert(url.to_string(), Preview::Loading);
      if self.enviar(Tarefa::Imagem {
        url: url.to_string(),
        recurso: RecursoAsset::Miniatura,
        miniaturas,
      }) {
        self.imagens_pendentes += 1;
      } else {
        self
          .miniatura
          .insert(url.to_string(), Preview::Unavailable("Sem imagem".into()));
      }
    }
    self.despachar_favicon(url);
  }

  /// Drena resultados e dispara buscas de imagem; devolve `true` se houve mudança.
  pub fn drenar(&mut self, ctx: &egui::Context) -> bool {
    let mut mudou = false;
    let mut novos_prontos = Vec::new();
    while let Ok(evento) = self.rx.try_recv() {
      match evento {
        EventoAnalise::Iniciada { geracao, url } => {
          if geracao != self.geracao {
            continue;
          }
          if let Some(entrada) = self.resultados.iter_mut().find(|x| x.url == url)
            && matches!(entrada.estado, EstadoAnalise::Pendente)
          {
            entrada.estado = EstadoAnalise::Analisando;
            mudou = true;
          }
        }
        EventoAnalise::Resultado { geracao, resultado } => {
          if geracao != self.geracao {
            continue;
          }
          if let Some(entrada) = self.resultados.iter_mut().find(|x| x.url == resultado.url) {
            if matches!(resultado.estado, EstadoAnalise::Pronto) {
              novos_prontos.push(resultado.url.clone());
            }
            *entrada = resultado;
            mudou = true;
          }
        }
        EventoAnalise::Imagem {
          geracao,
          url,
          recurso,
          bytes,
        } => {
          if geracao != self.geracao {
            continue;
          }
          self.imagens_pendentes = self.imagens_pendentes.saturating_sub(1);
          if !self.resultados.iter().any(|r| r.url == url) {
            continue;
          }
          let preview = match bytes {
            Some(bytes) => queue::carregar_textura(
              ctx,
              &bytes,
              format!("analise-{recurso:?}-{url}"),
            )
            .map(Preview::Ready)
            .unwrap_or(Preview::Unavailable("Imagem não suportada".into())),
            None => Preview::Unavailable("Sem imagem".into()),
          };
          let mapa = match recurso {
            RecursoAsset::Miniatura => &mut self.miniatura,
            RecursoAsset::Favicon => &mut self.favicon,
          };
          mapa.insert(url, preview);
          mudou = true;
        }
      }
    }
    for url in novos_prontos {
      self.despachar_imagens(&url);
    }
    self.recalcular_andamento();
    if mudou {
      ctx.request_repaint();
    }
    mudou
  }

  pub fn pendentes(&self) -> bool {
    self.em_andamento > 0 || self.imagens_pendentes > 0
  }

  pub fn resultado(&self, url: &str) -> Option<&Resultado> {
    self.resultados.iter().find(|r| r.url == url)
  }

  /// Calcula as opções finais para uma URL, combinando padrão do conjunto,
  /// tipo detectado (quando não houver override) e ajustes individuais.
  pub fn opcoes_efetivas(
    &self,
    url: &str,
    padrao: &download_model::DownloadOpcoes,
  ) -> download_model::DownloadOpcoes {
    let mut o = padrao.clone();
    o.url = url.to_string();
    let ajuste = self.ajustes.get(url);
    if let Some(modo) = ajuste.and_then(|a| a.modo_conteudo) {
      o.modo_conteudo = modo;
    } else if self
      .resultado(url)
      .and_then(|r| r.meta.as_ref())
      .is_some_and(|m| m.tipo() == TipoMidia::Audio)
    {
      o.modo_conteudo = ModoConteudo::Audio;
    }
    if let Some(cont) = ajuste.and_then(|a| a.container) {
      o.container = cont;
    }
    if let Some(esc) = ajuste.and_then(|a| a.escolha_nome) {
      o.escolha_nome = esc;
    }
    if let Some(a) = ajuste
      && o.escolha_nome == EscolhaNome::Definir
      && !a.nome.trim().is_empty()
    {
      o.nome = a.nome.clone();
    }
    o.harmonizar();
    o
  }

  /// Nome previsto de saída para uma URL analisada com as opções efetivas.
  pub fn nome_saida(&self, url: &str, padrao: &download_model::DownloadOpcoes) -> String {
    let opcoes = self.opcoes_efetivas(url, padrao);
    let meta = self.resultado(url).and_then(|r| r.meta.as_ref());
    let mantem_audio_origem = opcoes.metodo == MetodoDownload::YtDlp
      && opcoes.modo_conteudo == ModoConteudo::Audio
      && opcoes.codec_audio == CodecAudio::Original;
    let ext_final = opcoes.extensao_final();
    let extensao = if mantem_audio_origem {
      meta.and_then(|m| m.ext.as_deref()).unwrap_or("origem")
    } else {
      &ext_final
    };
    let base = match opcoes.escolha_nome {
      EscolhaNome::YtDlp => match meta {
        Some(m) => {
          let titulo = m
            .titulo
            .as_deref()
            .map(download_model::sem_acento)
            .filter(|t| !t.is_empty());
          match (titulo, m.id.as_deref()) {
            (Some(t), Some(id)) => format!("{t} [{id}]"),
            (Some(t), None) => t,
            _ => "%(title)s [%(id)s]".into(),
          }
        }
        None => "%(title)s [%(id)s]".into(),
      },
      EscolhaNome::Padrao => download_model::sem_acento(&opcoes.nome_base()),
      EscolhaNome::Definir => {
        let limpo = download_model::sem_acento(&opcoes.nome);
        if limpo.is_empty() {
          "sem_nome".into()
        } else {
          limpo
        }
      }
    };
    format!("{base}.{extensao}")
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use download_model::DownloadOpcoes;

  #[test]
  fn divide_varias_urls_separa_invalidas_e_duplicatas() {
    let texto = "https://youtu.be/abc\ninvalida.com\nhttps://vimeo.com/1 https://youtu.be/abc, https://x.com/a\n";
    let res = analisar_entrada(texto);
    assert_eq!(
      res.validas,
      vec!["https://youtu.be/abc", "https://vimeo.com/1", "https://x.com/a"]
    );
    assert_eq!(res.invalidas, vec!["invalida.com"]);
    assert_eq!(res.duplicatas, 1);
  }

  #[test]
  fn classifica_audio_video_playlist_e_desconhecido() {
    let audio_json = r#"{"title":"Música","_type":"video","vcodec":"none","acodec":"opus","ext":"webm","duration":180,"width":null,"height":null}"#.as_bytes();
    let m = interpretar_json(audio_json).unwrap();
    assert_eq!(m.tipo(), TipoMidia::Audio);
    assert_eq!(nome_original(&m).unwrap(), "Musica.webm");
    assert_eq!(m.resumo_origem().1, "Áudio · 3:00");

    let playlist_json = r#"{"title":"Coleção","playlist_count":5,"entries":[{"id":"1"},{"id":"2"}]}"#.as_bytes();
    let mp = interpretar_json(playlist_json).unwrap();
    assert_eq!(mp.tipo(), TipoMidia::Playlist);
    assert_eq!(mp.resumo_origem().1, "5 itens");

    let unknown_json = br#"{"title":"Item sem codecs"}"#;
    let mu = interpretar_json(unknown_json).unwrap();
    assert_eq!(mu.tipo(), TipoMidia::Desconhecido);
    assert_eq!(nome_original(&mu).as_deref(), Some("Item sem codecs"));
  }

  #[test]
  fn detecta_video_via_requested_formats_quando_raiz_nula() {
    let json = br#"{
      "title": "Demo",
      "id": "xyz",
      "ext": "mkv",
      "vcodec": null,
      "acodec": null,
      "requested_formats": [
        {"vcodec": "avc1.640028", "acodec": "none", "width": 1920, "height": 1080, "fps": 60},
        {"vcodec": "none", "acodec": "mp4a.40.2"}
      ]
    }"#;
    let m = interpretar_json(json).unwrap();
    assert_eq!(m.tipo(), TipoMidia::Video);
    assert_eq!((m.width, m.height), (Some(1920), Some(1080)));
    assert_eq!(m.fps, Some(60.0));
    assert!(m.formato_info().contains("1920×1080 60fps"));
  }

  #[test]
  fn detecta_audio_via_formats_quando_raiz_sem_codecs() {
    let json = br#"{
      "title": "Podcast",
      "formats": [
        {"vcodec": "none", "acodec": "opus", "ext": "webm"}
      ]
    }"#;
    let m = interpretar_json(json).unwrap();
    assert_eq!(m.tipo(), TipoMidia::Audio);
  }

  #[test]
  fn encontra_miniatura_dentro_de_entrada_de_playlist() {
    let json = br#"{"entries":[{"id":"first","thumbnail":"https://i.ytimg.com/first.jpg"},{"id":"second","thumbnail":"https://i.ytimg.com/second.jpg"}]}"#;
    let m = interpretar_json(json).unwrap();
    assert_eq!(m.thumbnail.as_deref(), Some("https://i.ytimg.com/first.jpg"));
  }

  #[test]
  fn ordena_miniaturas_alternativas_e_ignora_file() {
    let json = br#"{
      "thumbnail": "https://i.ytimg.com/preferida.jpg",
      "thumbnails": [
        {"url": "https://i.ytimg.com/baixa.jpg", "width": 120, "height": 90},
        {"url": "https://i.ytimg.com/alta.jpg", "width": 1280, "height": 720},
        {"url": "file:///miniatura.jpg"}
      ]
    }"#;
    let m = interpretar_json(json).unwrap();
    assert_eq!(
      m.miniaturas,
      vec![
        "https://i.ytimg.com/preferida.jpg",
        "https://i.ytimg.com/alta.jpg",
        "https://i.ytimg.com/baixa.jpg"
      ]
    );
  }

  #[test]
  fn classifica_erros_conhecidos() {
    assert!(classificar_erro("ERROR: Sign in to confirm you're not a bot").contains("autenticação"));
    assert!(classificar_erro("ERROR: Sign in to confirm your age").contains("idade"));
    assert!(classificar_erro("ERROR: Private video").contains("privado"));
    assert!(classificar_erro("ERROR: Unsupported URL").contains("não suportado"));
    assert!(classificar_erro("ERROR: Video not available in your country").contains("região"));
    assert!(classificar_erro("ERROR: HTTP Error 403: Forbidden").contains("bloqueado"));
    assert!(classificar_erro("ERROR: DRM protected").contains("DRM"));
  }

  #[test]
  fn opcoes_efetivas_respeitam_tipo_detectado_e_override_individual() {
    let mut analise = Analise::default();
    let url = "https://example.org/musica";
    analise.resultados.push(Resultado {
      url: url.into(),
      estado: EstadoAnalise::Pronto,
      meta: Some(
        interpretar_json(
          br#"{"title":"Faixa","id":"m1","vcodec":"none","acodec":"opus","ext":"opus"}"#,
        )
        .unwrap(),
      ),
      site: "example.org".into(),
      detalhe_erro: None,
    });
    let padrao = DownloadOpcoes::default();
    let efetiva = analise.opcoes_efetivas(url, &padrao);
    assert_eq!(efetiva.modo_conteudo, ModoConteudo::Audio);

    analise.ajustes.insert(
      url.into(),
      AjusteItem {
        modo_conteudo: Some(ModoConteudo::Video),
        container: Some(Container::Mp4),
        ..Default::default()
      },
    );
    let override_op = analise.opcoes_efetivas(url, &padrao);
    assert_eq!(override_op.modo_conteudo, ModoConteudo::Video);
    assert_eq!(override_op.container, Container::Mp4);
    assert_eq!(analise.nome_saida(url, &padrao), "Faixa [m1].mp4");
  }

  #[test]
  fn nome_saida_mantem_extensao_origem_para_audio_somente_ytdlp() {
    let mut analise = Analise::default();
    let url = "https://example.org/audio";
    analise.resultados.push(Resultado {
      url: url.into(),
      estado: EstadoAnalise::Pronto,
      meta: Some(
        interpretar_json(br#"{"title":"Faixa","id":"a1","vcodec":"none","acodec":"opus","ext":"opus"}"#)
          .unwrap(),
      ),
      site: "example.org".into(),
      detalhe_erro: None,
    });
    let padrao = DownloadOpcoes {
      metodo: MetodoDownload::YtDlp,
      modo_conteudo: ModoConteudo::Audio,
      codec_audio: CodecAudio::Original,
      ..Default::default()
    };
    assert_eq!(analise.nome_saida(url, &padrao), "Faixa [a1].opus");
  }
}
