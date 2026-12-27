//! Fila de downloads: um item por vez; os demais continuam editáveis.
use crate::andamento;
use crate::widgets::{Icon, icon_button, paint_icon};
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;
use std::{
  collections::{HashMap, HashSet},
  io::Read,
};
use synapse_core::catalog::{codec_audio, codec_video, container, resolucao};
use synapse_core::download_model::{
  EscolhaFps, EscolhaResolucao, ModoConteudo, ModoQualidadeVideo,
};

const MAX_PREVIEW_BYTES: u64 = 8 * 1024 * 1024;
const MAX_FAVICON_BYTES: u64 = 1024 * 1024;
const MAX_PAGE_BYTES: u64 = 1024 * 1024;
static NEXT_ASSET_REQUEST_ID: AtomicU64 = AtomicU64::new(0);
static FAVICON_CACHE: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();

use eframe::egui::{self, Ui};
use synapse_core::deps::Dependencia;
use synapse_core::download_model::DownloadOpcoes;

use crate::App;
use crate::theme::Tokens;
use crate::widgets::{self, Tone};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
  Pendente,
  Baixando,
  Feito,
  Falhou,
}

pub struct Item {
  pub id: u64,
  pub opcoes: DownloadOpcoes,
  pub status: Status,
  preview: Preview,
  /// Título e dados da origem, informados pelo yt-dlp.
  info: Arc<OnceLock<(String, String)>>,
  erro: String,
  fase: u8,
  detalhes: bool,
  favicon: Preview,
  preview_request_id: u64,
}

enum Preview {
  Loading,
  Ready(egui::TextureHandle),
  Unavailable(String),
}

#[derive(Clone, Copy, Debug)]
enum Recurso {
  Miniatura,
  Favicon,
}

type ResultadoRecurso = (u64, u64, Recurso, Result<Vec<u8>, String>);

pub struct Fila {
  pub itens: Vec<Item>,
  pub rodando: bool,
  pub editando: Option<u64>,
  ativo: Option<u64>,
  proximo_id: u64,
  rascunho_original: Option<DownloadOpcoes>,
  preview_tx: Sender<ResultadoRecurso>,
  preview_rx: Receiver<ResultadoRecurso>,
}

impl Default for Fila {
  fn default() -> Self {
    let (preview_tx, preview_rx) = mpsc::channel();
    Self {
      itens: Vec::new(),
      rodando: false,
      editando: None,
      ativo: None,
      proximo_id: 0,
      rascunho_original: None,
      preview_tx,
      preview_rx,
    }
  }
}

pub fn dominio(url: &str) -> String {
  reqwest::Url::parse(url)
    .ok()
    .and_then(|url| url.host_str().map(str::to_owned))
    .map(|host| host.strip_prefix("www.").unwrap_or(&host).to_owned())
    .unwrap_or_else(|| "origem desconhecida".into())
}

impl App {
  pub fn adicionar_a_fila(&mut self) {
    if let Err(e) = self.cfg.validar_cookies() {
      self.aviso = e;
      self.sucesso.clear();
      return;
    }
    let mut o = self.download.clone();
    if let Err(e) = o.validar(self.dep_localizada(Dependencia::Ffmpeg)) {
      self.aviso = e;
      self.sucesso.clear();
      return;
    }
    o.harmonizar();
    self.aviso.clear();
    self.fila.proximo_id += 1;
    let id = self.fila.proximo_id;
    let url = o.url.clone();
    self.fila.itens.push(Item {
      id,
      opcoes: o,
      status: Status::Pendente,
      preview: Preview::Loading,
      info: Default::default(),
      erro: String::new(),
      fase: 0,
      detalhes: false,
      favicon: Preview::Loading,
      preview_request_id: 0,
    });
    self.solicitar_preview(
      id,
      url,
      self.dep_caminho(Dependencia::YtDlp),
      self.cfg.comando_cookies(),
    );
    self.download.url.clear();
  }

  pub fn iniciar_edicao_fila(&mut self, id: u64) {
    let Some(item) = self.fila.itens.iter().find(|item| item.id == id) else {
      return;
    };
    if item.status == Status::Baixando {
      return;
    }
    if self.fila.rascunho_original.is_none() {
      self.fila.rascunho_original = Some(self.download.clone());
    }
    self.fila.editando = Some(id);
    self.download = item.opcoes.clone();
    self.pasta_download_text = self.download.pasta.to_string_lossy().into_owned();
    self.aviso.clear();
  }

  pub fn cancelar_edicao_fila(&mut self) {
    self.fila.editando = None;
    if let Some(original) = self.fila.rascunho_original.take() {
      self.download = original;
      self.pasta_download_text = self.download.pasta.to_string_lossy().into_owned();
    }
  }

  pub fn salvar_edicao_fila(&mut self) {
    let Some(id) = self.fila.editando else {
      return;
    };
    let mut opcoes = self.download.clone();
    if let Err(e) = opcoes.validar(self.dep_localizada(Dependencia::Ffmpeg)) {
      self.aviso = e;
      return;
    }
    opcoes.harmonizar();
    let url_atualizada = {
      let Some(item) = self.fila.itens.iter_mut().find(|item| item.id == id) else {
        self.cancelar_edicao_fila();
        return;
      };
      if item.status == Status::Baixando {
        self.aviso = "Não é possível editar um item que já está baixando.".into();
        return;
      }
      let url_atualizada = (item.opcoes.url != opcoes.url).then(|| opcoes.url.clone());
      item.opcoes = opcoes.clone();
      item.status = Status::Pendente;
      if url_atualizada.is_some() {
        item.preview = Preview::Loading;
        item.info = Default::default();
        item.favicon = Preview::Loading;
      }
      url_atualizada
    };
    self.download = opcoes;
    self.fila.editando = None;
    self.fila.rascunho_original = None;
    self.aviso.clear();
    if let Some(url) = url_atualizada {
      self.solicitar_preview(
        id,
        url,
        self.dep_caminho(Dependencia::YtDlp),
        self.cfg.comando_cookies(),
      );
    }
  }

  fn solicitar_preview(
    &mut self,
    id: u64,
    url: String,
    ytdlp: Option<PathBuf>,
    cookies: Vec<String>,
  ) {
    let request_id = NEXT_ASSET_REQUEST_ID.fetch_add(1, Ordering::Relaxed);
    if let Some(item) = self.fila.itens.iter_mut().find(|item| item.id == id) {
      item.preview_request_id = request_id;
    }
    if let Some(ytdlp) = ytdlp {
      let tx = self.fila.preview_tx.clone();
      let media_url = url.clone();
      let info = self
        .fila
        .itens
        .iter()
        .find(|item| item.id == id)
        .map(|item| Arc::clone(&item.info))
        .unwrap_or_default();
      thread::spawn(move || {
        let resultado = baixar_preview(ytdlp, &media_url, cookies, &info);
        let _ = tx.send((id, request_id, Recurso::Miniatura, resultado));
      });
    } else if let Some(item) = self.fila.itens.iter_mut().find(|item| item.id == id) {
      item.preview = Preview::Unavailable("yt-dlp não localizado.".into());
    }

    let tx = self.fila.preview_tx.clone();
    thread::spawn(move || {
      let resultado = baixar_favicon(&url);
      let _ = tx.send((id, request_id, Recurso::Favicon, resultado));
    });
  }

  pub fn atualizar_previews(&mut self, ctx: &egui::Context) {
    while let Ok((id, request_id, recurso, bytes)) = self.fila.preview_rx.try_recv() {
      let Some(item) = self.fila.itens.iter_mut().find(|item| item.id == id) else {
        continue;
      };
      if item.preview_request_id != request_id {
        continue;
      }
      let preview = match bytes {
        Ok(bytes) => match image::load_from_memory(&bytes) {
          Ok(imagem) => {
            let imagem = imagem.thumbnail(360, 360).to_rgba8();
            let tamanho = [imagem.width() as usize, imagem.height() as usize];
            let colorida = egui::ColorImage::from_rgba_unmultiplied(tamanho, imagem.as_raw());
            Preview::Ready(ctx.load_texture(
              format!("queue-{recurso:?}-{id}"),
              colorida,
              egui::TextureOptions::LINEAR,
            ))
          }
          Err(e) => Preview::Unavailable(format!("Formato de miniatura não suportado: {e}")),
        },
        Err(e) => Preview::Unavailable(e),
      };
      match recurso {
        Recurso::Miniatura => item.preview = preview,
        Recurso::Favicon => item.favicon = preview,
      }
      ctx.request_repaint();
    }
  }

  pub fn tentar_previa_fila(&mut self, id: u64) {
    if let Err(erro) = self.cfg.validar_cookies() {
      self.aviso = erro;
      return;
    }
    let Some(item) = self.fila.itens.iter_mut().find(|item| item.id == id) else {
      return;
    };
    if item.status == Status::Baixando {
      return;
    }
    item.preview = Preview::Loading;
    let url = item.opcoes.url.clone();
    self.aviso.clear();
    self.solicitar_preview(
      id,
      url,
      self.dep_caminho(Dependencia::YtDlp),
      self.cfg.comando_cookies(),
    );
  }

  pub fn recarregar_previews_com_cookies(&mut self) {
    if let Err(erro) = self.cfg.validar_cookies() {
      self.aviso = erro;
      return;
    }
    let itens: Vec<(u64, String)> = self
      .fila
      .itens
      .iter_mut()
      .filter_map(|item| {
        if matches!(&item.preview, Preview::Unavailable(_) | Preview::Loading) {
          item.preview = Preview::Loading;
          Some((item.id, item.opcoes.url.clone()))
        } else {
          None
        }
      })
      .collect();
    for (id, url) in itens {
      self.solicitar_preview(
        id,
        url,
        self.dep_caminho(Dependencia::YtDlp),
        self.cfg.comando_cookies(),
      );
    }
  }

  pub fn tem_previews_pendentes(&self) -> bool {
    self.fila.itens.iter().any(|item| {
      matches!(item.preview, Preview::Loading) || matches!(item.favicon, Preview::Loading)
    })
  }

  /// Chamado a cada quadro: registra o resultado do item atual e inicia o próximo.
  pub fn avancar_fila(&mut self) {
    if self.estado.ocupado {
      return;
    }
    if let Some(id) = self.fila.ativo.take() {
      let mensagem = self.estado.status_texto.clone();
      let fase = self.estado.andamento.fase;
      let cancelado = self.estado.cancelar.load(Ordering::Relaxed);
      let erro = self.estado.ultimo_erro;
      // Item removido em andamento não é encontrado: a fila segue para o próximo.
      if let Some(item) = self.fila.itens.iter_mut().find(|i| i.id == id) {
        item.fase = fase;
        item.erro = if erro && !cancelado {
          mensagem
        } else {
          String::new()
        };
        item.status = if cancelado {
          self.fila.rodando = false;
          Status::Pendente
        } else if erro {
          Status::Falhou
        } else {
          Status::Feito
        };
      }
    }
    if !self.fila.rodando {
      return;
    }
    let Some(item) = self
      .fila
      .itens
      .iter()
      .find(|i| i.status == Status::Pendente)
    else {
      self.fila.rodando = false;
      return;
    };
    let (id, opcoes) = (item.id, item.opcoes.clone());
    if self.iniciar_download(opcoes) {
      self.fila.ativo = Some(id);
      if let Some(item) = self.fila.itens.iter_mut().find(|i| i.id == id) {
        item.status = Status::Baixando;
      }
    } else {
      self.fila.rodando = false;
    }
  }

  fn parar_atual(&self) {
    self.estado.cancelar.store(true, Ordering::Relaxed);
  }
}

fn baixar_preview(
  ytdlp: PathBuf,
  url: &str,
  cookies: Vec<String>,
  info: &OnceLock<(String, String)>,
) -> Result<Vec<u8>, String> {
  let saida = comando_preview(ytdlp, url, cookies)
    .output()
    .map_err(|e| format!("Não foi possível consultar os dados da prévia: {e}"))?;
  let metadados: serde_json::Value = match serde_json::from_slice(&saida.stdout) {
    Ok(metadados) => metadados,
    Err(_) if !saida.status.success() => return Err(erro_previa_ytdlp(&saida.stderr)),
    Err(e) => {
      return Err(format!(
        "yt-dlp retornou metadados inválidos para a prévia: {e}"
      ));
    }
  };
  let _ = info.set(resumo_origem(&metadados));
  let cliente = reqwest::blocking::Client::builder()
    .timeout(Duration::from_secs(10))
    .build()
    .map_err(|e| format!("Não foi possível preparar a captura da miniatura: {e}"))?;
  let mut falha = if saida.status.success() {
    "yt-dlp não retornou uma miniatura para esta mídia.".to_string()
  } else {
    erro_previa_ytdlp(&saida.stderr)
  };
  for endereco in urls_miniaturas(&metadados).take(6) {
    let bytes = cliente
      .get(endereco)
      .send()
      .and_then(reqwest::blocking::Response::error_for_status)
      .map_err(|e| e.to_string())
      .and_then(|r| resposta_limitada(r, MAX_PREVIEW_BYTES).map_err(|e| e.to_string()));
    match bytes {
      Ok(bytes) if image::guess_format(&bytes).is_ok() => return Ok(bytes),
      Ok(_) => falha = "A URL não retornou uma imagem compatível.".into(),
      Err(e) => falha = format!("Não foi possível buscar a miniatura: {e}"),
    }
  }
  Err(falha)
}

fn resumo_origem(m: &serde_json::Value) -> (String, String) {
  let numero = |chave: &str| m.get(chave).and_then(serde_json::Value::as_f64);
  let mut partes = Vec::new();
  if let (Some(l), Some(a)) = (numero("width"), numero("height")) {
    partes.push(format!("{l:.0}×{a:.0}"));
  }
  if let Some(d) = numero("duration") {
    let d = d as u64;
    partes.push(format!("{}:{:02}", d / 60, d % 60));
  }
  let titulo = m
    .get("title")
    .and_then(serde_json::Value::as_str)
    .unwrap_or("");
  (titulo.to_string(), partes.join(" · "))
}

fn urls_miniaturas(metadados: &serde_json::Value) -> impl Iterator<Item = &str> {
  let alternativas = metadados
    .get("thumbnails")
    .and_then(serde_json::Value::as_array);
  url_miniatura(metadados)
    .into_iter()
    .chain(
      alternativas
        .into_iter()
        .flatten()
        .rev()
        .filter_map(|imagem| imagem.get("url").and_then(serde_json::Value::as_str)),
    )
    .filter(|url| {
      reqwest::Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
    })
}

fn erro_previa_ytdlp(stderr: &[u8]) -> String {
  let detalhe = String::from_utf8_lossy(stderr);
  let detalhe = detalhe.trim();
  if detalhe.is_empty() {
    "yt-dlp não conseguiu consultar os dados da prévia.".into()
  } else {
    format!("yt-dlp não conseguiu consultar os dados da prévia: {detalhe}")
  }
}

fn url_miniatura(metadados: &serde_json::Value) -> Option<&str> {
  fn no_item(item: &serde_json::Value) -> Option<&str> {
    item
      .get("thumbnail")
      .and_then(serde_json::Value::as_str)
      .filter(|url| !url.is_empty())
      .or_else(|| {
        item
          .get("thumbnails")
          .and_then(serde_json::Value::as_array)
          .and_then(|imagens| {
            imagens
              .iter()
              .max_by_key(|imagem| {
                imagem
                  .get("width")
                  .and_then(serde_json::Value::as_u64)
                  .unwrap_or(0)
                  .saturating_mul(
                    imagem
                      .get("height")
                      .and_then(serde_json::Value::as_u64)
                      .unwrap_or(0),
                  )
              })
              .and_then(|imagem| imagem.get("url"))
              .and_then(serde_json::Value::as_str)
              .filter(|url| !url.is_empty())
          })
      })
  }

  no_item(metadados).or_else(|| {
    metadados
      .get("entries")
      .and_then(serde_json::Value::as_array)
      .and_then(|entradas| entradas.iter().find_map(no_item))
  })
}

fn comando_preview(ytdlp: PathBuf, url: &str, cookies: Vec<String>) -> Command {
  let mut comando = Command::new(ytdlp);
  #[cfg(windows)]
  std::os::windows::process::CommandExt::creation_flags(&mut comando, 0x0800_0000);
  comando
    .args(cookies)
    .args([
      "--dump-single-json",
      "--skip-download",
      "--ignore-no-formats-error",
      "--no-playlist",
      "--no-warnings",
      "--socket-timeout",
      "10",
    ])
    .arg("--")
    .arg(url);
  comando
}

fn cliente_origem(host: String) -> Result<reqwest::blocking::Client, String> {
  let subdominio = format!(".{host}");
  reqwest::blocking::Client::builder()
    .timeout(Duration::from_secs(4))
    .redirect(reqwest::redirect::Policy::custom(move |attempt| {
      let atual = attempt
        .url()
        .host_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
      if attempt.previous().len() >= 4 {
        attempt.stop()
      } else if atual == host || atual.ends_with(&subdominio) {
        attempt.follow()
      } else {
        attempt.stop()
      }
    }))
    .build()
    .map_err(|e| format!("Não foi possível preparar a busca do ícone: {e}"))
}

fn resposta_limitada(
  resposta: reqwest::blocking::Response,
  limite: u64,
) -> Result<Vec<u8>, String> {
  if resposta
    .content_length()
    .is_some_and(|tamanho| tamanho > limite)
  {
    return Err("A resposta excede o limite permitido.".into());
  }
  let mut bytes = Vec::new();
  resposta
    .take(limite + 1)
    .read_to_end(&mut bytes)
    .map_err(|e| format!("Não foi possível ler a resposta do site: {e}"))?;
  if bytes.len() as u64 > limite {
    return Err("A resposta excede o limite permitido.".into());
  }
  Ok(bytes)
}

fn atributo(tag: &str, nome: &str) -> Option<String> {
  let tag_lower = tag.to_ascii_lowercase();
  for (inicio, _) in tag_lower.match_indices(nome) {
    let bytes = tag_lower.as_bytes();
    if inicio > 0 && !bytes[inicio - 1].is_ascii_whitespace() {
      continue;
    }
    let mut valor = inicio + nome.len();
    while bytes.get(valor).is_some_and(u8::is_ascii_whitespace) {
      valor += 1;
    }
    if bytes.get(valor) != Some(&b'=') {
      continue;
    }
    valor += 1;
    while bytes.get(valor).is_some_and(u8::is_ascii_whitespace) {
      valor += 1;
    }
    let Some(primeiro) = bytes.get(valor).copied() else {
      return None;
    };
    if primeiro == b'\'' || primeiro == b'"' {
      let inicio_valor = valor + 1;
      let aspas = primeiro as char;
      let fim = tag[inicio_valor..].find(aspas)? + inicio_valor;
      return Some(tag[inicio_valor..fim].to_owned());
    }
    let fim = tag[valor..]
      .find(|caractere: char| caractere.is_ascii_whitespace() || caractere == '>')
      .map(|fim| fim + valor)
      .unwrap_or(tag.len());
    return Some(tag[valor..fim].trim_end_matches('/').to_owned());
  }
  None
}

fn fim_tag(html: &str, inicio: usize) -> Option<usize> {
  let mut aspas = None;
  for (offset, caractere) in html[inicio..].char_indices() {
    if Some(caractere) == aspas {
      aspas = None;
    } else if aspas.is_none() && matches!(caractere, '\'' | '"') {
      aspas = Some(caractere);
    } else if aspas.is_none() && caractere == '>' {
      return Some(inicio + offset);
    }
  }
  None
}

fn links_de_icone(html: &str, base: &reqwest::Url) -> Vec<reqwest::Url> {
  let minusculo = html.to_ascii_lowercase();
  let mut encontrados = Vec::new();
  let mut vistos = HashSet::new();
  let mut cursor = 0;
  while let Some(posicao) = minusculo[cursor..].find("<link") {
    let inicio = cursor + posicao;
    let depois = inicio + "<link".len();
    if minusculo
      .as_bytes()
      .get(depois)
      .is_some_and(|b| !b.is_ascii_whitespace() && *b != b'>' && *b != b'/')
    {
      cursor = depois;
      continue;
    }
    let Some(fim) = fim_tag(html, inicio) else {
      break;
    };
    let tag = &html[inicio..=fim];
    let rel = atributo(tag, "rel")
      .unwrap_or_default()
      .to_ascii_lowercase();
    let href = atributo(tag, "href")
      .unwrap_or_default()
      .replace("&amp;", "&");
    let tipo = atributo(tag, "type")
      .unwrap_or_default()
      .to_ascii_lowercase();
    if rel.split_ascii_whitespace().any(|parte| parte == "icon")
      && !href.is_empty()
      && !tipo.contains("svg")
      && !href
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase()
        .ends_with(".svg")
      && let Ok(icone) = base.join(&href)
      && matches!(icone.scheme(), "http" | "https")
      && icone.host_str() == base.host_str()
      && vistos.insert(icone.as_str().to_owned())
    {
      encontrados.push(icone);
    }
    cursor = fim + 1;
  }
  encontrados
}

fn baixar_favicon(url: &str) -> Result<Vec<u8>, String> {
  let pagina =
    reqwest::Url::parse(url).map_err(|e| format!("URL inválida para buscar o ícone: {e}"))?;
  if !matches!(pagina.scheme(), "http" | "https") {
    return Err("A URL não usa HTTP ou HTTPS.".into());
  }
  let mut raiz = pagina;
  raiz.set_path("/");
  raiz.set_query(None);
  raiz.set_fragment(None);
  let chave_cache = raiz.origin().ascii_serialization();
  if let Some(bytes) = FAVICON_CACHE
    .get_or_init(|| Mutex::new(HashMap::new()))
    .lock()
    .expect("cache de ícones")
    .get(&chave_cache)
    .cloned()
  {
    return Ok(bytes);
  }
  let host = raiz
    .host_str()
    .ok_or_else(|| "A URL não contém um domínio válido.".to_owned())?
    .to_ascii_lowercase();
  let cliente = cliente_origem(host)?;
  let mut icones = Vec::new();
  let mut ultimo_erro = String::new();

  match cliente
    .get(raiz.clone())
    .header(reqwest::header::USER_AGENT, "Synapse/1.0")
    .send()
    .and_then(reqwest::blocking::Response::error_for_status)
  {
    Ok(resposta) => {
      let base = resposta.url().clone();
      match resposta_limitada(resposta, MAX_PAGE_BYTES) {
        Ok(bytes) => {
          icones.extend(links_de_icone(&String::from_utf8_lossy(&bytes), &base));
        }
        Err(erro) => ultimo_erro = erro,
      }
    }
    Err(erro) => ultimo_erro = format!("Não foi possível consultar a página: {erro}"),
  }

  for caminho in ["favicon.ico", "favicon.png"] {
    if let Ok(icone) = raiz.join(caminho)
      && !icones.iter().any(|existente| existente == &icone)
    {
      icones.push(icone);
    }
  }

  for icone in icones.into_iter().take(5) {
    let resposta = cliente
      .get(icone)
      .header(reqwest::header::USER_AGENT, "Synapse/1.0")
      .send()
      .and_then(reqwest::blocking::Response::error_for_status);
    let bytes = match resposta {
      Ok(resposta) => resposta_limitada(resposta, MAX_FAVICON_BYTES),
      Err(erro) => Err(format!("Não foi possível obter o ícone: {erro}")),
    };
    match bytes {
      Ok(bytes) => match image::guess_format(&bytes) {
        Ok(_) => {
          FAVICON_CACHE
            .get_or_init(|| Mutex::new(HashMap::new()))
            .lock()
            .expect("cache de ícones")
            .insert(chave_cache, bytes.clone());
          return Ok(bytes);
        }
        Err(erro) => ultimo_erro = format!("Formato de ícone não suportado: {erro}"),
      },
      Err(erro) => ultimo_erro = erro,
    }
  }
  Err(if ultimo_erro.is_empty() {
    "O site não forneceu um ícone compatível.".into()
  } else {
    ultimo_erro
  })
}

enum Acao {
  Editar,
  Remover,
  Previa,
  Abrir,
}

const BOTAO: f32 = 28.0;
const MINIATURA: egui::Vec2 = egui::vec2(112.0, 63.0);

fn etapas(ui: &mut Ui, t: &Tokens, converte: bool, fase: u8, atual: Option<&andamento::Andamento>) {
  let nomes = [
    "Identificar",
    "Baixar",
    if converte { "Converter" } else { "Finalizar" },
  ];
  let posicao = match fase {
    andamento::CONVERTENDO => 2,
    andamento::FINALIZANDO if converte => 1,
    outra => usize::from(outra),
  };
  ui.horizontal(|ui| {
    for (indice, nome) in nomes.into_iter().enumerate() {
      if indice > 0 {
        ui.weak("—");
      }
      let (area, _) = ui.allocate_exact_size(egui::Vec2::splat(8.0), egui::Sense::hover());
      let cor = if indice <= posicao {
        ui.visuals().strong_text_color()
      } else {
        t.muted
      };
      if indice < posicao {
        ui.painter().circle_filled(area.center(), 4.0, cor);
      } else {
        ui.painter().circle_stroke(
          area.center(),
          3.5,
          egui::Stroke::new(if indice == posicao { 2.0_f32 } else { 1.0_f32 }, cor),
        );
      }
      let texto = egui::RichText::new(nome).small();
      ui.label(if indice == posicao {
        texto.strong()
      } else {
        texto.weak()
      });
    }
    let Some(atual) = atual else {
      return;
    };
    let Some(fracao) = atual.fracao else {
      ui.spinner();
      ui.small(if fase == andamento::FINALIZANDO {
        "finalizando"
      } else {
        "em andamento"
      });
      return;
    };
    let restante = atual
      .restante
      .as_ref()
      .map_or(String::new(), |restante| format!(" · falta {restante}"));
    let texto = format!("{:.0}%{restante}", fracao * 100.0);
    ui.add(
      egui::ProgressBar::new(fracao)
        .desired_height(14.0)
        .text(texto),
    );
  });
}

/// Item compacto: essencial sempre visível, técnico sob demanda.
fn linha(
  ui: &mut Ui,
  t: &Tokens,
  item: &mut Item,
  indice: usize,
  atual: &andamento::Andamento,
) -> Option<Acao> {
  let mut acao = None;
  let Item {
    id,
    opcoes: o,
    status,
    preview,
    favicon,
    info,
    erro,
    fase,
    detalhes,
    ..
  } = item;
  let (nome_status, tom) = match status {
    Status::Pendente => ("Na fila", Tone::Neutral),
    Status::Baixando => ("Baixando", Tone::Warn),
    Status::Feito => ("Concluído", Tone::Good),
    Status::Falhou => ("Falhou", Tone::Bad),
  };
  let (titulo, origem) = info
    .get()
    .map_or(("", ""), |(a, b)| (a.as_str(), b.as_str()));
  let titulo = if titulo.is_empty() {
    o.url.as_str()
  } else {
    titulo
  };

  ui.horizontal(|ui| {
    ui.dnd_drag_source(egui::Id::new(("fila_arrastar", *id)), *id, |ui| {
      let (area, resposta) = ui.allocate_exact_size(egui::vec2(16.0, BOTAO), egui::Sense::hover());
      paint_icon(ui.painter(), area, Icon::List, t.muted);
      resposta.on_hover_text("Arraste para reordenar");
    });
    ui.weak(format!("{:02}", indice + 1));
    ui.allocate_ui_with_layout(
      MINIATURA,
      egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
      |ui| {
        ui.set_min_size(MINIATURA);
        match preview {
          Preview::Loading => {
            ui.spinner();
          }
          Preview::Ready(textura) => {
            let original = textura.size_vec2();
            let escala = (MINIATURA.x / original.x).min(MINIATURA.y / original.y);
            ui.add(egui::Image::new((textura.id(), original * escala)));
          }
          Preview::Unavailable(falha) => {
            let dica = format!("{falha}\nClique para tentar novamente.");
            if ui.small_button("Sem prévia").on_hover_text(dica).clicked() {
              acao = Some(Acao::Previa);
            }
          }
        }
      },
    );
    ui.vertical(|ui| {
      ui.spacing_mut().item_spacing.y = 3.0;
      // Status e ações primeiro, à direita; o título ocupa o restante.
      ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
          // Todas as ações usam o mesmo botão quadrado, com ícone desenhado.
          if icon_button(ui, t, Icon::Trash, false, BOTAO, "Remover").clicked() {
            acao = Some(Acao::Remover);
          }
          if icon_button(ui, t, Icon::Folder, false, BOTAO, "Abrir pasta de destino").clicked() {
            acao = Some(Acao::Abrir);
          }
          ui.add_enabled_ui(*status != Status::Baixando, |ui| {
            if icon_button(ui, t, Icon::Edit, false, BOTAO, "Editar").clicked() {
              acao = Some(Acao::Editar);
            }
          });
          if *status == Status::Falhou
            && icon_button(ui, t, Icon::Refresh, false, BOTAO, "Tentar novamente").clicked()
          {
            *status = Status::Pendente;
          }
          let (seta, dica) = if *detalhes {
            (Icon::ChevronUp, "Ocultar detalhes")
          } else {
            (Icon::ChevronDown, "Ver detalhes")
          };
          if icon_button(ui, t, seta, *detalhes, BOTAO, dica).clicked() {
            *detalhes = !*detalhes;
          }
          widgets::status_pill(ui, t, nome_status, tom);
          ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(egui::RichText::new(titulo).strong()).truncate());
          });
        });
      });

      let video = o.modo_conteudo == ModoConteudo::Video;
      let ffmpeg = o.exige_ffmpeg();
      let formato = if ffmpeg {
        container(o.container).rotulo
      } else {
        "Formato original"
      };
      let resolucao_saida = match o.resolucao {
        _ if !video => "Somente áudio".to_string(),
        EscolhaResolucao::Original => "Resolução original".to_string(),
        EscolhaResolucao::Predefinida => resolucao(o.indice_res).rotulo.to_string(),
        EscolhaResolucao::Personalizada => format!("{}×{}", o.largura, o.altura),
      };
      let por_taxa = video
        && o.modo_qualidade_video == ModoQualidadeVideo::TaxaBits
        && codec_video(o.codec_video).aceita_taxa_bits;
      let qualidade = if !ffmpeg {
        "Qualidade original".to_string()
      } else if por_taxa {
        format!("{} kbps", o.taxa_bits_video)
      } else if video && o.qualidade_video_definida {
        format!("Qualidade {}", o.qualidade_video)
      } else if !video && o.qualidade_audio_definida {
        format!("Qualidade {}", o.qualidade_audio)
      } else {
        "Qualidade padrão".to_string()
      };
      ui.horizontal(|ui| {
        ui.label(format!("{formato}  •  {resolucao_saida}  •  {qualidade}"));
        if !origem.is_empty() {
          ui.weak(format!("Origem: {origem}"));
        }
      });
      ui.horizontal(|ui| {
        match favicon {
          Preview::Ready(icone) => {
            ui.add(egui::Image::new((icone.id(), egui::vec2(14.0, 14.0))));
          }
          Preview::Loading | Preview::Unavailable(_) => {}
        }
        ui.weak(dominio(&o.url));
        let (area, _) = ui.allocate_exact_size(egui::Vec2::splat(14.0), egui::Sense::hover());
        paint_icon(ui.painter(), area, Icon::Folder, t.muted);
        let destino = o.pasta.display().to_string();
        ui.add(egui::Label::new(egui::RichText::new(destino).weak().small()).truncate());
      });
      match status {
        Status::Baixando => etapas(ui, t, o.exige_ffmpeg(), atual.fase, Some(atual)),
        Status::Falhou => etapas(ui, t, o.exige_ffmpeg(), *fase, None),
        _ => {}
      }
      if *status == Status::Falhou && !erro.is_empty() {
        ui.colored_label(ui.visuals().error_fg_color, erro.as_str());
      }
    });
  });

  if *detalhes {
    ui.separator();
    egui::Grid::new(("fila_detalhes", *id))
      .num_columns(2)
      .spacing([16.0, 3.0])
      .show(ui, |ui| {
        let mut campo = |nome: &str, valor: String| {
          ui.weak(nome);
          ui.add(egui::Label::new(valor).truncate());
          ui.end_row();
        };
        campo("Link", o.url.clone());
        if o.exige_ffmpeg() {
          campo("Contêiner", container(o.container).rotulo.into());
          if o.modo_conteudo == ModoConteudo::Video {
            campo("Codec de vídeo", codec_video(o.codec_video).rotulo.into());
          }
          campo("Codec de áudio", codec_audio(o.codec_audio).rotulo.into());
          if o.qualidade_audio_definida {
            campo("Qualidade de áudio", o.qualidade_audio.to_string());
          }
        } else {
          campo("Processamento", "Somente yt-dlp, sem conversão".into());
        }
        if o.fps == EscolhaFps::Personalizado {
          campo("Quadros por segundo", o.fps_valor.to_string());
        }
      });
    ui.hyperlink_to("Abrir link", &o.url);
  }
  acao
}

pub fn painel(app: &mut App, ui: &mut Ui, t: &Tokens) {
  let atual = app.estado.andamento.clone();
  let mut abrir = None;
  widgets::card(ui, t, |ui| {
    let titulo = format!("Fila de downloads ({})", app.fila.itens.len());
    widgets::card_title(
      ui,
      t,
      &titulo,
      Some("Arraste pelo ícone para mudar a ordem. Os downloads começam de cima para baixo."),
    );
    ui.add_space(8.0);
    ui.horizontal(|ui| {
      let pendentes = app.fila.itens.iter().any(|i| i.status == Status::Pendente);
      if app.fila.rodando {
        if ui.button("⏹ Parar").clicked() {
          app.fila.rodando = false;
          if app.fila.ativo.is_some() {
            app.parar_atual();
          }
        }
      } else if ui
        .add_enabled(pendentes, egui::Button::new("▶ Iniciar fila"))
        .clicked()
      {
        app.fila.rodando = true;
      }
      if ui.button("Limpar concluídos").clicked() {
        if app.fila.editando.is_some_and(|id| {
          app
            .fila
            .itens
            .iter()
            .any(|item| item.id == id && item.status == Status::Feito)
        }) {
          app.cancelar_edicao_fila();
        }
        app.fila.itens.retain(|i| i.status != Status::Feito);
      }
    });

    if let Some(id) = app.fila.editando {
      ui.add_space(4.0);
      ui.label(format!(
        "Editando o item #{id}. Ajuste os parâmetros no formulário acima e salve para atualizar a fila."
      ));
    }

    if app.fila.itens.is_empty() {
      ui.add_space(12.0);
      ui.label("A fila está vazia. Configure uma mídia e use “Adicionar à fila”.");
    }

    let mut remover = None;
    let mut editar_item = None;
    let mut tentar_previa = None;
    let mut mover_item = None;
    let total = app.fila.itens.len();
    for indice in 0..total {
      let item = &mut app.fila.itens[indice];
      let id = item.id;
      let (zona, payload) = ui
        .push_id(("fila_item", id), |ui| {
          ui.dnd_drop_zone::<u64, _>(egui::Frame::group(ui.style()), |ui| {
            match linha(ui, t, item, indice, &atual) {
              Some(Acao::Editar) => editar_item = Some(id),
              Some(Acao::Remover) => remover = Some(id),
              Some(Acao::Previa) => tentar_previa = Some(id),
              Some(Acao::Abrir) => abrir = Some(item.opcoes.pasta.clone()),
              None => {}
            }
          })
        })
        .inner;
      if let Some(origem) = payload {
        let depois = ui
          .ctx()
          .pointer_interact_pos()
          .is_some_and(|pos| pos.y > zona.response.rect.center().y);
        mover_item = Some((*origem, indice, depois));
      }
    }

    if let Some(pasta) = abrir
      && let Err(erro) = open::that(&pasta)
    {
      app.aviso = format!("Não foi possível abrir {}: {erro}", pasta.display());
    }
    if let Some(id) = remover {
      if app.fila.ativo == Some(id) {
        app.parar_atual();
      }
      app.fila.itens.retain(|i| i.id != id);
      if app.fila.editando == Some(id) {
        app.cancelar_edicao_fila();
      }
    }
    if let Some(id) = editar_item {
      app.iniciar_edicao_fila(id);
    }
    if let Some(id) = tentar_previa {
      app.tentar_previa_fila(id);
    }
    if let Some((origem, alvo, depois)) = mover_item
      && let Some(de) = app.fila.itens.iter().position(|item| item.id == origem)
    {
      let mut para = alvo + usize::from(depois);
      if de < para {
        para -= 1;
      }
      if !app.fila.itens.is_empty() {
        para = para.min(app.fila.itens.len() - 1);
        if de != para {
          let item = app.fila.itens.remove(de);
          app.fila.itens.insert(para, item);
        }
      }
    }
  });
}

#[cfg(test)]
mod tests {
  use super::{
    comando_preview, dominio, links_de_icone, resumo_origem, url_miniatura, urls_miniaturas,
  };
  use std::path::PathBuf;

  #[test]
  fn identifica_dominio_dinamicamente_sem_classificar_marcas() {
    assert_eq!(
      dominio("https://www.youtube.com/watch?v=clip"),
      "youtube.com"
    );
    assert_eq!(
      dominio("https://youtube.com.example.org/clip"),
      "youtube.com.example.org"
    );
  }

  #[test]
  fn encontra_favicon_relativo_e_ignora_origens_externas() {
    let base = reqwest::Url::parse("https://example.org/watch").unwrap();
    let html = r#"
      <LINK href="/assets/site.png" sizes="32x32" REL="shortcut icon">
      <link rel="icon" href="https://cdn.example.net/site.png">
      <link rel="icon" href="/assets/site.svg" type="image/svg+xml">
    "#;
    let icones = links_de_icone(html, &base);
    assert_eq!(icones.len(), 1);
    assert_eq!(icones[0].as_str(), "https://example.org/assets/site.png");
  }

  #[test]
  fn comando_da_previa_inclui_o_arquivo_de_cookies_antes_da_url() {
    let comando = comando_preview(
      PathBuf::from("yt-dlp"),
      "https://youtube.com/watch?v=abc",
      vec!["--cookies".into(), "cookies.txt".into()],
    );
    let argumentos: Vec<String> = comando
      .get_args()
      .map(|argumento| argumento.to_string_lossy().into_owned())
      .collect();
    assert_eq!(&argumentos[..2], ["--cookies", "cookies.txt"]);
    assert!(argumentos.contains(&"--dump-single-json".into()));
    assert!(argumentos.contains(&"--ignore-no-formats-error".into()));
    assert_eq!(
      argumentos.last().unwrap(),
      "https://youtube.com/watch?v=abc"
    );
  }

  #[test]
  fn encontra_miniatura_dentro_de_entrada_de_playlist() {
    let metadados = serde_json::json!({
      "entries": [
        {"id": "first", "thumbnail": "https://i.ytimg.com/first.jpg"},
        {"id": "second", "thumbnail": "https://i.ytimg.com/second.jpg"}
      ]
    });
    assert_eq!(
      url_miniatura(&metadados),
      Some("https://i.ytimg.com/first.jpg")
    );
  }

  #[test]
  fn encontra_miniaturas_alternativas_http() {
    let metadados = serde_json::json!({
      "thumbnail": "https://i.ytimg.com/preferida.jpg",
      "thumbnails": [
        {"url": "https://i.ytimg.com/baixa.jpg"},
        {"url": "https://i.ytimg.com/alta.jpg"},
        {"url": "file:///miniatura.jpg"}
      ]
    });
    assert_eq!(
      urls_miniaturas(&metadados).collect::<Vec<_>>(),
      [
        "https://i.ytimg.com/preferida.jpg",
        "https://i.ytimg.com/alta.jpg",
        "https://i.ytimg.com/baixa.jpg"
      ]
    );
  }

  #[test]
  fn resume_titulo_resolucao_e_duracao_da_origem() {
    let metadados = serde_json::json!({
      "title": "Vídeo de teste",
      "width": 1920,
      "height": 1080,
      "duration": 125
    });
    assert_eq!(
      resumo_origem(&metadados),
      ("Vídeo de teste".into(), "1920×1080 · 2:05".into())
    );
  }
}
