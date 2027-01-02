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

pub(crate) const MAX_PREVIEW_BYTES: u64 = 8 * 1024 * 1024;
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

#[derive(Clone, Debug, Default)]
pub struct TamanhoInfo {
  pub origem_bytes: Option<u64>,
  pub origem_aproximado: bool,
  pub duracao_seg: Option<f64>,
}

pub struct Item {
  pub id: u64,
  pub opcoes: DownloadOpcoes,
  pub status: Status,
  preview: Preview,
  /// Título e dados da origem, informados pelo yt-dlp.
  info: Arc<OnceLock<(String, String)>>,
  /// Tamanhos e duração estimados (preenchidos pela análise/prévia).
  tamanho: Arc<OnceLock<TamanhoInfo>>,
  erro: String,
  fase: u8,
  detalhes: bool,
  favicon: Preview,
  preview_request_id: u64,
}

pub(crate) enum Preview {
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
    let url = self.download.url.trim().to_string();
    let o = self.analise.opcoes_efetivas(&url, &self.download);
    if let Err(e) = o.validar(self.dep_localizada(Dependencia::Ffmpeg)) {
      self.aviso = e;
      self.sucesso.clear();
      return;
    }
    let previa = self.extrair_previa_analise(&url);
    self.adicionar_item_com_previa(o, previa.0, previa.1, previa.2, previa.3);
    self.download.url.clear();
    self.url_texto.clear();
    self.analise.limpar();
    self.analise_debounce = None;
  }

  fn extrair_previa_analise(
    &mut self,
    url: &str,
  ) -> (
    Option<(String, String)>,
    Option<Preview>,
    Option<Preview>,
    Option<TamanhoInfo>,
  ) {
    let meta = self
      .analise
      .resultado(url)
      .and_then(|r| r.meta.as_ref());
    let info = meta.map(crate::analise::Metadados::resumo_origem);
    let tamanho = meta.map(|m| {
      let est = crate::analise::estimar_tamanhos(Some(m), &self.analise.opcoes_efetivas(url, &self.download));
      TamanhoInfo {
        origem_bytes: est.origem_bytes,
        origem_aproximado: est.origem_aproximado,
        duracao_seg: m.duration,
      }
    });
    let miniatura = match self.analise.miniatura.remove(url) {
      Some(p @ Preview::Ready(_)) => Some(p),
      _ => None,
    };
    let favicon = match self.analise.favicon.remove(url) {
      Some(p @ Preview::Ready(_)) => Some(p),
      _ => None,
    };
    (info, miniatura, favicon, tamanho)
  }

  /// Insere um item já validado/harmonizado na fila, reutilizando metadados e texturas
  /// já obtidos pela análise prévia para evitar novas chamadas ao `yt-dlp`.
  pub(crate) fn adicionar_item_com_previa(
    &mut self,
    o: DownloadOpcoes,
    info_inicial: Option<(String, String)>,
    miniatura_inicial: Option<Preview>,
    favicon_inicial: Option<Preview>,
    tamanho_inicial: Option<TamanhoInfo>,
  ) {
    self.aviso.clear();
    self.fila.proximo_id += 1;
    let id = self.fila.proximo_id;
    let url = o.url.clone();
    let info = Arc::new(OnceLock::new());
    let ja_tem_info = if let Some(dados) = info_inicial {
      let _ = info.set(dados);
      true
    } else {
      false
    };
    let precisa_miniatura = miniatura_inicial.is_none() || !ja_tem_info;
    let precisa_favicon = favicon_inicial.is_none();
    let tamanho = Arc::new(OnceLock::new());
    if let Some(t) = tamanho_inicial {
      let _ = tamanho.set(t);
    }
    self.fila.itens.push(Item {
      id,
      opcoes: o,
      status: Status::Pendente,
      preview: miniatura_inicial.unwrap_or(Preview::Loading),
      info,
      tamanho,
      erro: String::new(),
      fase: 0,
      detalhes: false,
      favicon: favicon_inicial.unwrap_or(Preview::Loading),
      preview_request_id: 0,
    });
    if precisa_miniatura || precisa_favicon {
      self.solicitar_preview_parcial(
        id,
        url,
        self.dep_caminho(Dependencia::YtDlp),
        self.cfg.comando_cookies(),
        precisa_miniatura,
        precisa_favicon,
      );
    }
  }

  /// Adiciona à fila todos os itens analisados com sucesso, aplicando as configurações
  /// padrão do formulário, o tipo de mídia detectado e eventuais ajustes individuais.
  pub fn adicionar_urls_analisadas(&mut self) {
    if let Err(e) = self.cfg.validar_cookies() {
      self.aviso = e;
      self.sucesso.clear();
      return;
    }
    let prontos: Vec<String> = self
      .analise
      .resultados
      .iter()
      .filter(|r| matches!(r.estado, crate::analise::EstadoAnalise::Pronto))
      .map(|r| r.url.clone())
      .collect();
    let erros = self
      .analise
      .resultados
      .iter()
      .filter(|r| matches!(r.estado, crate::analise::EstadoAnalise::Erro(_)))
      .count();
    let pendentes = self.analise.em_andamento;
    if prontos.is_empty() {
      self.aviso = "Nenhuma URL identificada com sucesso para adicionar.".into();
      return;
    }
    let mut adicionados = 0;
    let mut falhas_validacao = Vec::new();
    for url in &prontos {
      let o = self.analise.opcoes_efetivas(url, &self.download);
      if let Err(e) = o.validar(self.dep_localizada(Dependencia::Ffmpeg)) {
        falhas_validacao.push(format!("{}: {e}", dominio(url)));
        continue;
      }
      let previa = self.extrair_previa_analise(url);
      self.adicionar_item_com_previa(o, previa.0, previa.1, previa.2, previa.3);
      adicionados += 1;
    }
    if !falhas_validacao.is_empty() {
      self.aviso = falhas_validacao.join(" · ");
    } else {
      self.aviso.clear();
    }
    self.sucesso = if erros > 0 || pendentes > 0 {
      let mut detalhes = Vec::new();
      if erros > 0 {
        detalhes.push(format!("{erros} com erro"));
      }
      if pendentes > 0 {
        detalhes.push(format!("{pendentes} ainda em análise"));
      }
      format!(
        "{adicionados} item(ns) adicionado(s); {} não incluído(s).",
        detalhes.join(" e ")
      )
    } else {
      format!("{adicionados} item(ns) adicionado(s) à fila.")
    };
    if erros == 0 && pendentes == 0 && falhas_validacao.is_empty() {
      self.url_texto.clear();
      self.download.url.clear();
      self.analise.limpar();
      self.analise_debounce = None;
    } else {
      let mut restantes = Vec::new();
      for url in prontos {
        self.analise.remover_url(&url);
      }
      for r in &self.analise.resultados {
        restantes.push(r.url.clone());
      }
      self.url_texto = restantes.join("\n");
      self.download.url = restantes.first().cloned().unwrap_or_default();
    }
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
    self.url_texto = self.download.url.clone();
    self.analise_debounce = None;
    self.analise.limpar();
    self.pasta_download_text = self.download.pasta.to_string_lossy().into_owned();
    self.aviso.clear();
  }

  pub fn cancelar_edicao_fila(&mut self) {
    self.fila.editando = None;
    if let Some(original) = self.fila.rascunho_original.take() {
      self.download = original;
      self.url_texto = self.download.url.clone();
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
    self.solicitar_preview_parcial(id, url, ytdlp, cookies, true, true);
  }

  fn solicitar_preview_parcial(
    &mut self,
    id: u64,
    url: String,
    ytdlp: Option<PathBuf>,
    cookies: Vec<String>,
    buscar_miniatura: bool,
    buscar_favicon: bool,
  ) {
    let request_id = NEXT_ASSET_REQUEST_ID.fetch_add(1, Ordering::Relaxed);
    if let Some(item) = self.fila.itens.iter_mut().find(|item| item.id == id) {
      item.preview_request_id = request_id;
    }
    if buscar_miniatura {
      if let Some(ytdlp) = ytdlp {
        let tx = self.fila.preview_tx.clone();
        let media_url = url.clone();
        let (info, tamanho) = self
          .fila
          .itens
          .iter()
          .find(|item| item.id == id)
          .map(|item| (Arc::clone(&item.info), Arc::clone(&item.tamanho)))
          .unwrap_or_else(|| (Arc::new(OnceLock::new()), Arc::new(OnceLock::new())));
        thread::spawn(move || {
          let resultado = baixar_preview(ytdlp, &media_url, cookies, &info, &tamanho);
          let _ = tx.send((id, request_id, Recurso::Miniatura, resultado));
        });
      } else if let Some(item) = self.fila.itens.iter_mut().find(|item| item.id == id) {
        item.preview = Preview::Unavailable("yt-dlp não localizado.".into());
      }
    }

    if buscar_favicon {
      let tx = self.fila.preview_tx.clone();
      thread::spawn(move || {
        let resultado = baixar_favicon(&url);
        let _ = tx.send((id, request_id, Recurso::Favicon, resultado));
      });
    }
  }

  pub fn atualizar_previews(&mut self, ctx: &egui::Context) {
    while let Ok((id, request_id, recurso, bytes)) = self.fila.preview_rx.try_recv() {
      let Some(item) = self.fila.itens.iter_mut().find(|item| item.id == id) else {
        continue;
      };
      if item.preview_request_id != request_id {
        continue;
      }
      let preview = match bytes.and_then(|bytes| {
        carregar_textura(ctx, &bytes, format!("queue-{recurso:?}-{id}"))
          .ok_or_else(|| "Formato de miniatura não suportado".to_string())
      }) {
        Ok(textura) => Preview::Ready(textura),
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
  tamanho: &OnceLock<TamanhoInfo>,
) -> Result<Vec<u8>, String> {
  let saida = comando_preview(ytdlp, url, cookies)
    .output()
    .map_err(|e| format!("Não foi possível consultar os dados da prévia: {e}"))?;
  let meta = match crate::analise::interpretar_json(&saida.stdout) {
    Ok(meta) => meta,
    Err(_) if !saida.status.success() => return Err(erro_previa_ytdlp(&saida.stderr)),
    Err(e) => return Err(format!("yt-dlp retornou metadados inválidos para a prévia: {e}")),
  };
  let _ = info.set(meta.resumo_origem());
  let _ = tamanho.set(TamanhoInfo {
    origem_bytes: meta.tamanho_bytes.or(meta.tamanho_aproximado_bytes),
    origem_aproximado: meta.tamanho_bytes.is_none() && meta.tamanho_aproximado_bytes.is_some(),
    duracao_seg: meta.duration,
  });
  if !saida.status.success() {
    return Err(erro_previa_ytdlp(&saida.stderr));
  }
  baixar_imagem_de_urls(meta.miniaturas.iter().take(6).map(String::as_str), MAX_PREVIEW_BYTES)
    .ok_or_else(|| "yt-dlp não retornou uma miniatura utilizável para esta mídia.".to_string())
}

/// Decodifica e registra uma imagem como textura egui (compartilhada pela fila e pela análise).
pub(crate) fn carregar_textura(
  ctx: &egui::Context,
  bytes: &[u8],
  nome: String,
) -> Option<egui::TextureHandle> {
  let imagem = image::load_from_memory(bytes).ok()?.thumbnail(360, 360).to_rgba8();
  let tamanho = [imagem.width() as usize, imagem.height() as usize];
  let colorida = egui::ColorImage::from_rgba_unmultiplied(tamanho, imagem.as_raw());
  Some(ctx.load_texture(nome, colorida, egui::TextureOptions::LINEAR))
}

/// Baixa a primeira imagem válida de uma lista de URLs (reutilizada pela análise prévia).
pub(crate) fn baixar_imagem_de_urls<'a>(
  urls: impl Iterator<Item = &'a str>,
  limite: u64,
) -> Option<Vec<u8>> {
  let cliente = reqwest::blocking::Client::builder()
    .timeout(Duration::from_secs(10))
    .build()
    .ok()?;
  for endereco in urls {
    let bytes = cliente
      .get(endereco)
      .send()
      .and_then(reqwest::blocking::Response::error_for_status)
      .ok()
      .and_then(|r| resposta_limitada(r, limite).ok());
    if let Some(bytes) = bytes
      && image::guess_format(&bytes).is_ok()
    {
      return Some(bytes);
    }
  }
  None
}

#[cfg(test)]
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

#[cfg(test)]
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

#[cfg(test)]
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

pub(crate) fn comando_preview(ytdlp: PathBuf, url: &str, cookies: Vec<String>) -> Command {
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

pub(crate) fn resposta_limitada(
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
    let primeiro = bytes.get(valor).copied()?;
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

pub(crate) fn baixar_favicon(url: &str) -> Result<Vec<u8>, String> {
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
      .map_or(String::new(), |restante| format!("falta {restante}"));
    ui.vertical(|ui| {
      ui.spacing_mut().item_spacing.y = 3.0;
      ui.horizontal(|ui| {
        ui.label(
          egui::RichText::new(format!("{:.0}%", fracao * 100.0))
            .font(egui::FontId::new(11.0, crate::theme::fam_semibold()))
            .color(t.ink_strong),
        );
        if !restante.is_empty() {
          ui.label(egui::RichText::new(restante).weak().small());
        }
      });
      let largura = ui.available_width().max(40.0);
      let (rect, _) = ui.allocate_exact_size(egui::vec2(largura, 12.0), egui::Sense::hover());
      ui.painter()
        .rect_filled(rect, egui::CornerRadius::ZERO, t.sunken);
      ui.painter().rect_stroke(
        rect,
        egui::CornerRadius::ZERO,
        t.hairline(),
        egui::StrokeKind::Inside,
      );
      let frac = fracao.clamp(0.0, 1.0);
      if frac > 0.0 {
        let preenchimento =
          egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * frac, rect.height()));
        ui.painter()
          .rect_filled(preenchimento, egui::CornerRadius::ZERO, t.good);
      }
    });
  });
}

/// Item compacto: essencial sempre visível, técnico sob demanda.
fn fmt_tamanho(bytes: Option<u64>, aproximado: bool) -> String {
  match bytes {
    Some(b) if aproximado => format!("~{}", crate::imagens::formatar_tamanho(b)),
    Some(b) => crate::imagens::formatar_tamanho(b),
    None => "Desconhecido".into(),
  }
}

fn texto_tempo(and: &andamento::Andamento) -> Option<String> {
  let seg = and.restante_segundos?;
  let mut partes = vec![format!("falta {}", andamento::formatar_eta(seg))];
  if let Some(hora) = andamento::hora_local_daqui(seg) {
    partes.push(format!("termina às {hora}"));
  }
  Some(partes.join(" · "))
}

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
    tamanho,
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
  let tamanho_info = tamanho.get().cloned();
  let estimativa = crate::analise::estimar_tamanhos_dados(
    tamanho_info.as_ref().and_then(|t| t.origem_bytes),
    tamanho_info.as_ref().is_some_and(|t| t.origem_aproximado),
    tamanho_info.as_ref().and_then(|t| t.duracao_seg),
    o,
  );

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
      let formato = if o.modo_perfil() {
        format!("{} · .{}", o.perfil_editor_nome(), o.extensao_final())
      } else if ffmpeg {
        container(o.container).rotulo.to_string()
      } else {
        "Formato original".to_string()
      };
      let resolucao_saida = if o.modo_perfil() {
        o.perfil_formato_caption()
      } else {
        match o.resolucao {
          _ if !video => "Somente áudio".to_string(),
          EscolhaResolucao::Original => "Resolução original".to_string(),
          EscolhaResolucao::Predefinida => resolucao(o.indice_res).rotulo.to_string(),
          EscolhaResolucao::Personalizada => format!("{}×{}", o.largura, o.altura),
        }
      };
      let por_taxa = video
        && o.modo_qualidade_video == ModoQualidadeVideo::TaxaBits
        && codec_video(o.codec_video).aceita_taxa_bits;
      let qualidade = if o.modo_perfil() {
        o.perfil_audio_ref().caption.to_string()
      } else if !ffmpeg {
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
      ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.weak("Tamanho origem:");
        ui.label(egui::RichText::new(fmt_tamanho(estimativa.origem_bytes, estimativa.origem_aproximado)).small());
        ui.weak("\u{00b7}");
        ui.weak("Final (estimado):");
        ui.label(egui::RichText::new(fmt_tamanho(estimativa.final_bytes, estimativa.final_aproximado)).small());
        if !estimativa.observacao.is_empty() && estimativa.final_bytes.is_none() {
          ui.weak(format!("({})", estimativa.observacao));
        }
        if *status == Status::Baixando {
          if let Some(tempo) = texto_tempo(atual) {
            ui.weak("\u{00b7}");
            ui.label(egui::RichText::new(tempo).small().color(t.warn));
          } else if let Some(seg) = estimativa
            .final_bytes
            .zip(atual.velocidade_bps)
            .and_then(|(bytes, bps)| if bps > 0.0 { Some((bytes as f64 / bps) as u64) } else { None })
          {
            let mut partes = vec![format!("~falta {}", andamento::formatar_eta(seg))];
            if let Some(hora) = andamento::hora_local_daqui(seg) { partes.push(format!("termina \u{00e0}s {hora}")); }
            ui.weak("\u{00b7}");
            ui.label(egui::RichText::new(partes.join(" \u{00b7} ")).small().weak());
          } else if let Some(bps) = atual.velocidade_bps {
            if bps > 0.0 { ui.weak("\u{00b7}"); ui.label(egui::RichText::new(format!("{:.0} KiB/s", bps/1024.0)).small().weak()); }
          }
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
        if o.modo_perfil() {
          campo("Editor", o.perfil_editor_nome());
          campo("Formato do perfil", o.perfil_formato_caption());
          campo("Áudio do perfil", o.perfil_audio_ref().caption.to_string());
          campo("Extensão", format!(".{}", o.extensao_final()));
        } else if o.exige_ffmpeg() {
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

    // Resumo total da fila (tamanhos/ETA estimados).
    {
      let mut origem_total: u64 = 0;
      let mut origem_algum = false;
      let mut origem_aprox = false;
      let mut final_total: u64 = 0;
      let mut final_algum = false;
      let mut final_aprox = true;
      let mut pendentes_n = 0usize;
      let mut baixando_n = 0usize;
      let mut concluidos_n = 0usize;
      let mut restante_bytes_ativo: Option<u64> = None;
      for item in &app.fila.itens {
        let est = crate::analise::estimar_tamanhos_dados(
          item.tamanho.get().and_then(|x| x.origem_bytes),
          item.tamanho.get().is_some_and(|x| x.origem_aproximado),
          item.tamanho.get().and_then(|x| x.duracao_seg),
          &item.opcoes,
        );
        if let Some(b) = est.origem_bytes { origem_total = origem_total.saturating_add(b); origem_algum = true; origem_aprox |= est.origem_aproximado; }
        if let Some(b) = est.final_bytes { final_total = final_total.saturating_add(b); final_algum = true; final_aprox |= est.final_aproximado; } else { final_aprox = true; }
        match item.status {
          Status::Pendente => pendentes_n += 1,
          Status::Baixando => {
            baixando_n += 1;
            if let Some(b) = est.final_bytes {
              let frac = atual.fracao.unwrap_or(0.0).clamp(0.0, 1.0) as f64;
              restante_bytes_ativo = Some(((b as f64) * (1.0 - frac)).max(0.0) as u64);
            }
          }
          Status::Feito => concluidos_n += 1,
          Status::Falhou => {}
        }
      }
      ui.add_space(6.0);
      ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.weak(format!("Pendentes: {pendentes_n}"));
        ui.weak("·");
        ui.weak(format!("Baixando: {baixando_n}"));
        ui.weak("·");
        ui.weak(format!("Concluídos: {concluidos_n}"));
        ui.weak("·");
        ui.weak(format!("Origem total: {}", fmt_tamanho(origem_algum.then_some(origem_total), origem_aprox)));
        ui.weak("·");
        ui.weak(format!("Final total (estimado): {}", fmt_tamanho(final_algum.then_some(final_total), final_aprox)));
      });
      // ETA total aproximado: restante do ativo + final estimado dos pendentes, dividido pela velocidade atual.
      if baixando_n > 0 || pendentes_n > 0 {
        let mut restante_bytes_total: Option<u64> = restante_bytes_ativo;
        if pendentes_n > 0 {
          // soma apenas pendentes
          let mut pend_bytes: u64 = 0;
          let mut pend_algum = false;
          for item in app.fila.itens.iter().filter(|i| i.status == Status::Pendente) {
            let est = crate::analise::estimar_tamanhos_dados(
              item.tamanho.get().and_then(|x| x.origem_bytes),
              item.tamanho.get().is_some_and(|x| x.origem_aproximado),
              item.tamanho.get().and_then(|x| x.duracao_seg),
              &item.opcoes,
            );
            if let Some(b) = est.final_bytes.or(est.origem_bytes) { pend_bytes = pend_bytes.saturating_add(b); pend_algum = true; }
          }
          if pend_algum {
            restante_bytes_total = Some(restante_bytes_total.unwrap_or(0).saturating_add(pend_bytes));
          } else {
            restante_bytes_total = None;
          }
        }
        let eta_txt = if let Some(seg) = atual.restante_segundos {
          // para o item ativo temos ETA direta; total só se não houver pendentes
          if pendentes_n == 0 {
            let mut t = format!("~{}", andamento::formatar_eta(seg));
            if let Some(h) = andamento::hora_local_daqui(seg) { t.push_str(&format!(" (termina \u{00e0}s {h})")); }
            Some(t)
          } else if let (Some(rb), Some(bps)) = (restante_bytes_total, atual.velocidade_bps) {
            if bps > 0.0 { let seg = (rb as f64 / bps) as u64; let mut t = format!("~{}", andamento::formatar_eta(seg)); if let Some(h)=andamento::hora_local_daqui(seg){t.push_str(&format!(" (termina \u{00e0}s {h})"));} Some(t) } else { None }
          } else { None }
        } else if let (Some(rb), Some(bps)) = (restante_bytes_total, atual.velocidade_bps) {
          if bps > 0.0 { let seg = (rb as f64 / bps) as u64; let mut t = format!("~{}", andamento::formatar_eta(seg)); if let Some(h)=andamento::hora_local_daqui(seg){t.push_str(&format!(" (termina \u{00e0}s {h})"));} Some(t) } else { None }
        } else {
          None
        };
        if let Some(eta_txt) = eta_txt {
          ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(egui::RichText::new(format!("Tempo restante total (estimado): {eta_txt}")).small().color(t.warn));
          });
        }
      }
    }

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
    for (indice, item) in app.fila.itens.iter_mut().enumerate() {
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
