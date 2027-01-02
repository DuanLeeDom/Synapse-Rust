// Sem janela de console no Windows nas versões de distribuição.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod analise;
mod andamento;
mod atualizacao;
mod imagens;
mod pipeline;
mod queue;
mod theme;
mod views;
mod widgets;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use eframe::egui;
use synapse_core::catalog;
use synapse_core::config::{COOKIES_ARQUIVO, COOKIES_NAVEGADOR, Configuracoes};
use synapse_core::deps::{Dependencia, GerenciadorDependencias};
use synapse_core::download_model::{DownloadOpcoes, EscolhaResolucao};
use synapse_core::image_formats::{self, OpcoesConversao};
use synapse_core::video_proc::OpcoesVideo;
use synapse_runtime::process::{ModoEncerramento, ProcessoGerenciado};
use theme::{Acento, ModoTema, Tokens};

pub type Log = Arc<Mutex<Vec<String>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aba {
  Download,
  Pipeline,
  Imagens,
  Video,
  Preferencias,
  Sobre,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecaoPrefs {
  Geral,
  Aparencia,
  Cookies,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoVisao {
  Grade,
  Lista,
}

#[derive(Debug, Clone)]
pub struct DepSnapshot {
  pub dep: Dependencia,
  pub caminho: Option<PathBuf>,
  pub versao: Option<String>,
}

#[derive(Debug, Clone)]
pub enum Evento {
  Log(String),
  Andamento(andamento::Andamento),
  Concluido(bool, String),
  DepsAtualizadas(Vec<DepSnapshot>),
}

pub struct Estado {
  pub log: Log,
  pub progresso: f32,
  pub andamento: andamento::Andamento,
  pub ocupado: bool,
  pub status_texto: String,
  pub ultimo_erro: bool,
  pub cancelar: Arc<AtomicBool>,
  rx: std::sync::mpsc::Receiver<Evento>,
  tx: std::sync::mpsc::Sender<Evento>,
}

impl Estado {
  fn novo() -> Self {
    let (tx, rx) = std::sync::mpsc::channel();
    Self {
      log: Arc::new(Mutex::new(Vec::new())),
      progresso: 0.0,
      andamento: Default::default(),
      ocupado: false,
      status_texto: "Pronto".into(),
      ultimo_erro: false,
      cancelar: Arc::new(AtomicBool::new(false)),
      rx,
      tx,
    }
  }

  pub fn registrar(&self, texto: impl Into<String>) {
    let mut l = self.log.lock().expect("log");
    l.push(texto.into());
    let excesso = l.len().saturating_sub(400);
    if excesso > 0 {
      l.drain(0..excesso);
    }
  }

  pub fn drenar_eventos(&mut self) -> Option<Vec<DepSnapshot>> {
    let mut novas_deps = None;
    while let Ok(ev) = self.rx.try_recv() {
      match ev {
        Evento::Log(s) => {
          if !s.is_empty() {
            self.registrar(s);
          }
        }
        Evento::Concluido(ok, msg) => {
          self.ocupado = false;
          self.ultimo_erro = !ok;
          self.status_texto = msg.clone();
          self.progresso = if ok { 1.0 } else { self.progresso };
          self.registrar(if ok {
            format!("[OK] {msg}")
          } else {
            format!("[ERRO] {msg}")
          });
        }
        Evento::Andamento(novo) => {
          if novo.fase != self.andamento.fase {
            self.progresso = 0.0;
          }
          if let Some(fracao) = novo.fracao {
            self.progresso = fracao;
          }
          self.andamento = novo;
        }
        Evento::DepsAtualizadas(lista) => {
          novas_deps = Some(lista);
        }
      }
    }
    novas_deps
  }

  fn iniciar<F>(&mut self, titulo: impl Into<String>, tarefa: F)
  where
    F: FnOnce(Arc<AtomicBool>, Log, std::sync::mpsc::Sender<Evento>) + Send + 'static,
  {
    self.ocupado = true;
    self.ultimo_erro = false;
    self.progresso = 0.0;
    self.andamento = Default::default();
    self.status_texto = titulo.into();
    self.cancelar = Arc::new(AtomicBool::new(false));
    self.log.lock().expect("log").clear();
    let cancel = Arc::clone(&self.cancelar);
    let log = Arc::clone(&self.log);
    let tx = self.tx.clone();
    thread::spawn(move || tarefa(cancel, log, tx));
  }
}

fn registrar_saida(
  trecho: &str,
  duracao: &mut Option<f32>,
  log: &Log,
  tx: &std::sync::mpsc::Sender<Evento>,
) {
  let linhas: Vec<&str> = trecho
    .split(['\r', '\n'])
    .filter(|linha| !linha.trim().is_empty())
    .collect();
  for linha in &linhas {
    if let Some(novo) = andamento::ler(linha, duracao) {
      let _ = tx.send(Evento::Andamento(novo));
    }
  }
  if !linhas.is_empty() {
    let mut log = log.lock().expect("log");
    log.extend(linhas.into_iter().map(str::to_string));
    let excesso = log.len().saturating_sub(400);
    if excesso > 0 {
      log.drain(0..excesso);
    }
  }
}

pub struct App {
  pub aba: Aba,
  pub secao_prefs: SecaoPrefs,
  pub modo_pipeline: ModoVisao,
  pub modo_imagens: imagens::ModoImagens,
  pub busca_pipeline: String,
  pub busca_imagem_formato: String,
  pub busca_imagem_fila: String,
  pub pipeline_itens: Vec<pipeline::ItemPipeline>,
  pub pipeline_pasta: PathBuf,
  pub pipeline_pasta_text: String,
  pub pipeline_formato_imagem: String,
  pub pipeline_busca_formato: String,
  pub pipeline_limpar_metadados: bool,
  pub pipeline_apenas_selecionados: bool,
  pub cache_videos_pipeline: pipeline::CacheVideos,
  pub tema: ModoTema,
  pub acento: Acento,
  pub console_aberto: bool,
  pub base_dir: PathBuf,
  pub cfg: Configuracoes,
  pub deps_snapshot: Vec<DepSnapshot>,
  pub deps_detalhes: [bool; 4],
  pub verificando_deps: bool,
  pub icone_tex: Option<egui::TextureHandle>,
  pub download: DownloadOpcoes,
  pub url_texto: String,
  pub analise: analise::Analise,
  pub analise_debounce: Option<std::time::Instant>,
  pub pasta_download_text: String,
  pub video: OpcoesVideo,
  pub imagem: OpcoesConversao,
  pub caminhos_imagem: Vec<PathBuf>,
  pub formatos_imagem_item: std::collections::HashMap<PathBuf, String>,
  pub ajustes_imagem_item: std::collections::HashMap<PathBuf, imagens::AjusteImagem>,
  pub imagem_editando: Option<PathBuf>,
  pub pasta_imagem: PathBuf,
  pub pasta_imagem_text: String,
  pub cache_imagens: imagens::CacheImagens,
  pub arquivo_video: PathBuf,
  pub formato_imagem: String,
  pub estado: Estado,
  pub fila: queue::Fila,
  pub atualizacao: atualizacao::Atualizacao,
  pub aviso: String,
  pub sucesso: String,
}

impl App {
  fn new(cc: &eframe::CreationContext<'_>) -> Self {
    theme::install_fonts(&cc.egui_ctx);

    let base_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let cfg = Configuracoes::carregar(&base_dir);
    let tema = cfg
      .ini
      .ler("tema")
      .map(ModoTema::from_chave)
      .unwrap_or(ModoTema::Escuro);
    let acento = cfg
      .ini
      .ler("acento")
      .map(Acento::from_chave)
      .unwrap_or(Acento::Esmeralda);

    let tokens = Tokens::criar(tema, acento);
    theme::apply_theme(&cc.egui_ctx, &tokens);

    let icone_tex = eframe::icon_data::from_png_bytes(include_bytes!(
      "../../../assets/app-icon/hicolor/128x128/apps/com.duanlee.synapse.png"
    ))
    .ok()
    .map(|img| {
      let color_img = egui::ColorImage::from_rgba_unmultiplied(
        [img.width as usize, img.height as usize],
        &img.rgba,
      );
      cc.egui_ctx.load_texture(
        "synapse-brand-icon",
        color_img,
        egui::TextureOptions::LINEAR,
      )
    });

    let mut download = DownloadOpcoes {
      pasta: cfg.pasta_destino_efetiva(),
      ..Default::default()
    };
    // Hook de teste/visualização: inicia com resolução personalizada selecionada.
    if std::env::var_os("SYNAPSE_DEV_RESOLUCAO").is_some() {
      download.resolucao = EscolhaResolucao::Personalizada;
      download.harmonizar();
    }

    let deps_snapshot = Dependencia::TODAS
      .iter()
      .map(|&dep| DepSnapshot {
        dep,
        caminho: None,
        versao: None,
      })
      .collect();

    let pasta_imagem = cfg.pasta_destino_efetiva();
    let pasta_imagem_text = pasta_imagem.to_string_lossy().into_owned();
    let pipeline_pasta = pasta_imagem.clone();
    let pipeline_pasta_text = pipeline_pasta.to_string_lossy().into_owned();

    let mut app = Self {
      aba: Aba::Download,
      secao_prefs: SecaoPrefs::Geral,
      modo_pipeline: ModoVisao::Grade,
      modo_imagens: imagens::ModoImagens::Lista,
      busca_pipeline: String::new(),
      busca_imagem_formato: String::new(),
      busca_imagem_fila: String::new(),
      pipeline_itens: Vec::new(),
      pipeline_pasta,
      pipeline_pasta_text,
      pipeline_formato_imagem: "png".into(),
      pipeline_busca_formato: String::new(),
      pipeline_limpar_metadados: true,
      pipeline_apenas_selecionados: false,
      cache_videos_pipeline: pipeline::CacheVideos::default(),
      tema,
      acento,
      console_aberto: false,
      base_dir,
      url_texto: String::new(),
      analise: analise::Analise::default(),
      analise_debounce: None,
      pasta_download_text: download.pasta.to_string_lossy().into_owned(),
      cfg,
      deps_snapshot,
      deps_detalhes: [false; 4],
      verificando_deps: false,
      icone_tex,
      download,
      video: OpcoesVideo::default(),
      imagem: OpcoesConversao::default(),
      caminhos_imagem: Vec::new(),
      formatos_imagem_item: std::collections::HashMap::new(),
      ajustes_imagem_item: std::collections::HashMap::new(),
      imagem_editando: None,
      pasta_imagem,
      pasta_imagem_text,
      cache_imagens: imagens::CacheImagens::default(),
      arquivo_video: PathBuf::new(),
      formato_imagem: "png".into(),
      estado: Estado::novo(),
      fila: queue::Fila::default(),
      atualizacao: Default::default(),
      aviso: String::new(),
      sucesso: String::new(),
    };
    app.atualizar_dependencias_async();
    app
  }

  pub fn dep_caminho(&self, dep: Dependencia) -> Option<PathBuf> {
    self
      .deps_snapshot
      .iter()
      .find(|d| d.dep == dep)
      .and_then(|d| d.caminho.clone())
  }

  pub fn dep_localizada(&self, dep: Dependencia) -> bool {
    self.dep_caminho(dep).is_some()
  }

  pub fn qtd_deps_ok(&self) -> usize {
    self
      .deps_snapshot
      .iter()
      .filter(|d| d.caminho.is_some())
      .count()
  }

  pub fn salvar_aparencia(&mut self) {
    self.cfg.ini.gravar("tema", self.tema.chave());
    self.cfg.ini.gravar("acento", self.acento.chave());
    let _ = self.cfg.salvar();
  }

  pub fn atualizar_dependencias_async(&mut self) {
    if self.verificando_deps {
      return;
    }
    self.verificando_deps = true;
    let base_dir = self.base_dir.clone();
    let caminho_ini = self.cfg.caminho_ini.clone();
    let tx = self.estado.tx.clone();
    thread::spawn(move || {
      let mut mgr = GerenciadorDependencias::novo(&base_dir, &caminho_ini);
      let mut lista = Vec::with_capacity(Dependencia::TODAS.len());
      for dep in Dependencia::TODAS {
        let caminho = mgr.caminho(dep);
        let versao = if caminho.is_some() {
          mgr.versao(dep)
        } else {
          None
        };
        lista.push(DepSnapshot {
          dep,
          caminho,
          versao,
        });
      }
      let _ = tx.send(Evento::DepsAtualizadas(lista));
    });
  }

  fn executar_comando(
    programa: PathBuf,
    argumentos: Vec<String>,
    cancel: Arc<AtomicBool>,
    log: Log,
    tx: std::sync::mpsc::Sender<Evento>,
  ) -> bool {
    let mut proc = match ProcessoGerenciado::iniciar(&programa, &argumentos, None) {
      Ok(p) => p,
      Err(e) => {
        let _ = tx.send(Evento::Log(format!(
          "[ERRO] não foi possível iniciar {}: {e}",
          programa.display()
        )));
        return false;
      }
    };
    let _ = tx.send(Evento::Log(format!(
      "$ {} {}",
      programa.display(),
      argumentos.join(" ")
    )));
    let mut duracao = None;
    loop {
      let trecho = proc.ler_disponivel();
      if !trecho.is_empty() {
        registrar_saida(&trecho, &mut duracao, &log, &tx);
      }
      if cancel.load(Ordering::Relaxed) {
        proc.encerrar(ModoEncerramento::Suave);
        let _ = tx.send(Evento::Log("[AVISO] cancelado pelo usuário".into()));
        return false;
      }
      if !proc.ativo() {
        break;
      }
      thread::sleep(std::time::Duration::from_millis(25));
    }
    let resultado = proc.aguardar();
    let trecho = proc.ler_disponivel();
    if !trecho.is_empty() {
      registrar_saida(&trecho, &mut duracao, &log, &tx);
    }
    match resultado {
      Ok(0) => true,
      Ok(code) => {
        let _ = tx.send(Evento::Log(format!("[ERRO] código de saída {code}")));
        false
      }
      Err(e) => {
        let _ = tx.send(Evento::Log(format!("[ERRO] {e}")));
        false
      }
    }
  }

  pub fn iniciar_download(&mut self, mut o: DownloadOpcoes) -> bool {
    if self.estado.ocupado {
      return false;
    }
    if let Err(e) = self.cfg.validar_cookies() {
      self.aviso = e;
      self.sucesso.clear();
      return false;
    }
    if let Err(e) = o.validar(self.dep_localizada(Dependencia::Ffmpeg)) {
      self.aviso = e;
      self.sucesso.clear();
      return false;
    }
    o.harmonizar();
    let Some(ytdlp) = self.dep_caminho(Dependencia::YtDlp) else {
      self.aviso = "yt-dlp não localizado. Verifique a aba Sobre / Diagnóstico.".into();
      self.sucesso.clear();
      return false;
    };
    let cookies = self.cfg.comando_cookies();
    let modo_cookies = self.cfg.modo_cookies;
    let nome_base = o.nome_base();
    let intermedio = o.exige_ffmpeg();
    let ffmpeg = self.dep_caminho(Dependencia::Ffmpeg);
    let ffmpeg_dir = ffmpeg.as_deref().and_then(|caminho| caminho.parent());
    let args = o.montar_ytdlp(&cookies, ffmpeg_dir, intermedio);
    let args: Vec<String> = std::iter::once("--no-quiet".into()).chain(args).collect();
    let _ = std::fs::create_dir_all(&o.pasta);
    let _ = std::fs::create_dir_all(o.pasta_temporaria());

    self.aviso.clear();
    self.sucesso.clear();
    self.console_aberto = true;
    self
      .estado
      .iniciar("Baixando mídia…", move |cancel, log, tx| {
        let ok1 = Self::executar_comando(
          ytdlp,
          args,
          Arc::clone(&cancel),
          Arc::clone(&log),
          tx.clone(),
        );
        if !ok1 {
          let detalhe = log.lock().expect("log").join("\n").to_lowercase();
          let mensagem = if modo_cookies == COOKIES_NAVEGADOR
            && (detalhe.contains("could not copy")
              || detalhe.contains("cookie database")
              || detalhe.contains("database is locked"))
          {
            "yt-dlp não conseguiu ler o perfil de cookies. Feche o navegador e tente novamente; o Synapse não o fecha automaticamente.".into()
          } else if modo_cookies == COOKIES_NAVEGADOR
            && (detalhe.contains("sign in") || detalhe.contains("not a bot"))
          {
            "O site rejeitou a sessão. Faça login e resolva eventuais verificações no navegador antes de tentar novamente.".into()
          } else if modo_cookies == COOKIES_ARQUIVO && detalhe.contains("cookie") {
            "yt-dlp rejeitou os cookies. Exporte novamente o cookies.txt no formato Netscape e confirme que a sessão ainda está válida.".into()
          } else {
            "Download falhou. Consulte o console para ver os detalhes.".into()
          };
          let _ = tx.send(Evento::Concluido(false, mensagem));
          return;
        }
        if intermedio {
          let Some(ffmpeg) = ffmpeg else {
            let _ = tx.send(Evento::Concluido(false, "FFmpeg não localizado".into()));
            return;
          };
          let dir = o.pasta_temporaria();
          let encontrado = std::fs::read_dir(&dir).ok().and_then(|it| {
            it.flatten()
              .map(|e| e.path())
              .filter(|p| {
                p.extension()
                  .and_then(|x| x.to_str())
                  .is_some_and(|x| matches!(x, "mkv" | "webm" | "opus" | "ogg" | "m4a"))
              })
              .max_by_key(|p| {
                std::fs::metadata(p)
                  .and_then(|m| m.modified())
                  .unwrap_or(std::time::UNIX_EPOCH)
              })
          });
          let Some(entrada) = encontrado else {
            let _ = tx.send(Evento::Concluido(
              false,
              "Arquivo intermediário não encontrado".into(),
            ));
            return;
          };
          let saida = o.caminho_final(
            entrada
              .file_stem()
              .and_then(|s| s.to_str())
              .unwrap_or(&nome_base),
          );
          let mut fargs = o.montar_ffmpeg(&entrada, &saida);
          if let Some(indice) = fargs.iter().position(|argumento| argumento == "-loglevel")
            && let Some(nivel) = fargs.get_mut(indice + 1)
          {
            *nivel = "info".into();
          }
          let _ = tx.send(Evento::Andamento(andamento::Andamento {
            fase: andamento::CONVERTENDO,
            ..Default::default()
          }));
          let ok2 = Self::executar_comando(ffmpeg, fargs, cancel, log, tx.clone());
          let _ = std::fs::remove_file(&entrada);
          let _ = tx.send(Evento::Concluido(
            ok2,
            if ok2 {
              format!("Arquivo pronto: {}", saida.display())
            } else {
              "Conversão FFmpeg falhou".into()
            },
          ));
        } else {
          let _ = tx.send(Evento::Concluido(true, "Download concluído".into()));
        }
      });
    true
  }

  pub fn iniciar_imagens(&mut self) {
    if self.estado.ocupado || self.caminhos_imagem.is_empty() {
      return;
    }
    if self.pasta_imagem.as_os_str().is_empty() {
      self.aviso = "Escolha uma pasta de destino para as imagens convertidas.".into();
      self.sucesso.clear();
      return;
    }
    let Some(magick) = self.dep_caminho(Dependencia::ImageMagick) else {
      self.aviso = "ImageMagick não localizado. Verifique a aba Sobre / Diagnóstico.".into();
      self.sucesso.clear();
      return;
    };
    let formato_padrao = image_formats::normalizar_chave(&self.formato_imagem);
    let opcoes = self.imagem.clone();
    let pasta_destino = self.pasta_imagem.clone();
    let _ = std::fs::create_dir_all(&pasta_destino);
    let entradas: Vec<(PathBuf, String, imagens::AjusteImagem)> = self
      .caminhos_imagem
      .iter()
      .map(|p| {
        let chave = self
          .formatos_imagem_item
          .get(p)
          .map(|s| image_formats::normalizar_chave(s))
          .unwrap_or_else(|| formato_padrao.clone());
        let ajuste = self
          .ajustes_imagem_item
          .get(p)
          .cloned()
          .unwrap_or_default();
        (p.clone(), chave, ajuste)
      })
      .collect();
    let total = entradas.len();
    self.aviso.clear();
    self.sucesso.clear();
    self.console_aberto = true;
    self.estado.iniciar(
      format!("Processando {total} imagem(ns)…"),
      move |cancel, log, tx| {
        let mut ok = true;
        for (entrada, chave, ajuste) in &entradas {
          if cancel.load(Ordering::Relaxed) {
            break;
          }
          let ext = image_formats::extensao_de(chave);
          let mut args_base = image_formats::argumentos_conversao(chave, &opcoes);
          imagens::aplicar_ajuste_args(&mut args_base, ajuste);
          let saida = imagens::caminho_saida(entrada, &pasta_destino, &ext);
          let mut args = vec![entrada.to_string_lossy().into_owned()];
          args.extend(args_base);
          args.push("-monitor".into());
          args.push(saida.to_string_lossy().into_owned());
          ok &= Self::executar_comando(
            magick.clone(),
            args,
            Arc::clone(&cancel),
            Arc::clone(&log),
            tx.clone(),
          );
        }
        let _ = tx.send(Evento::Concluido(
          ok,
          format!("{total} imagem(ns) processada(s)"),
        ));
      },
    );
  }

  pub fn iniciar_video(&mut self) {
    if self.estado.ocupado || self.arquivo_video.as_os_str().is_empty() {
      return;
    }
    let Some(ffmpeg) = self.dep_caminho(Dependencia::Ffmpeg) else {
      self.aviso = "FFmpeg não localizado. Verifique a aba Sobre / Diagnóstico.".into();
      self.sucesso.clear();
      return;
    };
    let entrada = self.arquivo_video.clone();
    let mut saida = entrada.clone();
    saida.set_extension(catalog::container(self.video.container).extensao);
    if saida == entrada {
      saida.set_extension(format!(
        "synapse.{}",
        catalog::container(self.video.container).extensao
      ));
    }
    let args = self.video.montar_ffmpeg(&entrada, &saida, None);
    self.aviso.clear();
    self.sucesso.clear();
    self.console_aberto = true;
    self
      .estado
      .iniciar("Convertendo vídeo…", move |cancel, log, tx| {
        let ok = Self::executar_comando(ffmpeg, args, cancel, log, tx.clone());
        let _ = tx.send(Evento::Concluido(
          ok,
          if ok {
            format!("Arquivo pronto: {}", saida.display())
          } else {
            "Conversão de vídeo falhou".into()
          },
        ));
      });
  }

  fn processar_arquivos_arrastados(&mut self, ctx: &egui::Context) {
    let dropped: Vec<PathBuf> = ctx.input(|i| {
      i.raw
        .dropped_files
        .iter()
        .filter_map(|f| f.path.clone())
        .collect()
    });
    if dropped.is_empty() {
      return;
    }
    match self.aba {
      Aba::Imagens => {
        for p in dropped {
          if p.is_file() && !self.caminhos_imagem.contains(&p) {
            self.caminhos_imagem.push(p);
          }
        }
      }
      Aba::Video => {
        if let Some(p) = dropped.into_iter().find(|p| p.is_file()) {
          self.arquivo_video = p;
        }
      }
      Aba::Pipeline => {
        for p in dropped {
          if p.is_file()
            && let Some(item) = crate::pipeline::ItemPipeline::novo(p.clone())
            && !self.pipeline_itens.iter().any(|i| i.caminho == item.caminho)
          {
            self.pipeline_itens.push(item);
          }
        }
      }
      _ => {}
    }
  }

  pub fn iniciar_pipeline(&mut self) {
    if self.estado.ocupado {
      return;
    }
    if self.pipeline_pasta.as_os_str().is_empty() {
      self.aviso = "Escolha uma pasta de destino para o Media Pipeline.".into();
      self.sucesso.clear();
      return;
    }

    let itens: Vec<pipeline::ItemPipeline> = self
      .pipeline_itens
      .iter()
      .filter(|i| !self.pipeline_apenas_selecionados || i.selecionado)
      .cloned()
      .collect();
    if itens.is_empty() {
      self.aviso = "Adicione arquivos ao Media Pipeline ou marque itens para processamento.".into();
      self.sucesso.clear();
      return;
    }

    let tem_video = itens.iter().any(|i| i.tipo == pipeline::TipoMidiaPipeline::Video);
    let tem_imagem = itens.iter().any(|i| i.tipo == pipeline::TipoMidiaPipeline::Imagem);
    if tem_video && !self.dep_localizada(Dependencia::Ffmpeg) {
      self.aviso = "FFmpeg não localizado. Necessário para converter vídeos no Media Pipeline.".into();
      self.sucesso.clear();
      return;
    }
    if tem_imagem && !self.dep_localizada(Dependencia::ImageMagick) {
      self.aviso = "ImageMagick não localizado. Necessário para converter imagens no Media Pipeline.".into();
      self.sucesso.clear();
      return;
    }

    let destino = self.pipeline_pasta.clone();
    let _ = std::fs::create_dir_all(&destino);
    let ffmpeg = self.dep_caminho(Dependencia::Ffmpeg);
    let magick = self.dep_caminho(Dependencia::ImageMagick);

    let perfil = self.download.perfil_editor_ref();
    let formato_padrao = self
      .download
      .perfil_formato
      .min(perfil.formatos.len().saturating_sub(1));
    let audio_padrao = self
      .download
      .perfil_audio
      .min(perfil.formatos.get(formato_padrao).map(|f| f.audios.len().saturating_sub(1)).unwrap_or(0));
    let perfil_formatos = perfil.formatos.clone();

    let formato_img_padrao = image_formats::normalizar_chave(&self.pipeline_formato_imagem);
    let limpar_metadados_img = self.pipeline_limpar_metadados;
    let total = itens.len();

    self.aviso.clear();
    self.sucesso.clear();
    self.console_aberto = true;
    self.estado.iniciar(format!("Processando {total} arquivo(s) no Media Pipeline..."), move |cancel, log, tx| {
      let mut ok_geral = true;
      let mut processados = 0usize;
      let pulados = 0usize;

      for item in &itens {
        if cancel.load(Ordering::Relaxed) {
          break;
        }
        match item.tipo {
          pipeline::TipoMidiaPipeline::Video => {
            let Some(ffmpeg) = ffmpeg.clone() else {
              ok_geral = false;
              continue;
            };
            let f_idx = item.formato_video.unwrap_or(formato_padrao).min(perfil_formatos.len().saturating_sub(1));
            let f = &perfil_formatos[f_idx];
            let a_idx = item.audio_video.unwrap_or(audio_padrao).min(f.audios.len().saturating_sub(1));
            let a = &f.audios[a_idx];
            let ext = if f.somente_audio {
              if a.ext.is_empty() { f.ext.trim_start_matches('.').to_string() } else { a.ext.to_string() }
            } else {
              f.ext.trim_start_matches('.').to_string()
            };
            let saida = pipeline::caminho_saida_unico(&item.caminho, &destino, &ext);
            let mut args: Vec<String> = vec![
              "-y".into(),
              "-hide_banner".into(),
              "-loglevel".into(),
              "info".into(),
              "-progress".into(),
              "pipe:1".into(),
              "-i".into(),
              item.caminho.to_string_lossy().into_owned(),
            ];
            if f.somente_audio {
              args.push("-vn".into());
            } else {
              args.push("-map".into());
              args.push("0:v:0".into());
              args.push("-map".into());
              args.push("0:a:0?".into());
              args.push("-sn".into());
              args.push("-dn".into());
            }
            args.extend(f.video_params.split_whitespace().map(str::to_string));
            args.extend(a.params.split_whitespace().map(str::to_string));
            // Preservar nome original já está no "saida"; não sobrescrever é garantido por caminho_saida_unico.
            args.push(saida.to_string_lossy().into_owned());

            let _ = tx.send(Evento::Andamento(andamento::Andamento {
              fase: andamento::CONVERTENDO,
              ..Default::default()
            }));
            let ok = Self::executar_comando(ffmpeg, args, Arc::clone(&cancel), Arc::clone(&log), tx.clone());
            if ok { processados += 1; } else { ok_geral = false; }
          }
          pipeline::TipoMidiaPipeline::Imagem => {
            let Some(magick) = magick.clone() else {
              ok_geral = false;
              continue;
            };
            let chave = item
              .formato_imagem
              .as_deref()
              .map(image_formats::normalizar_chave)
              .unwrap_or_else(|| formato_img_padrao.clone());
            let ext = image_formats::extensao_de(&chave);
            let saida = pipeline::caminho_saida_unico(&item.caminho, &destino, &ext);
            let mut args: Vec<String> = vec![item.caminho.to_string_lossy().into_owned()];
            let mut base_args = image_formats::argumentos_conversao(&chave, &OpcoesConversao {
              qualidade: -1,
              compressao: -1,
              redimensionar: false,
              largura: 0,
              altura: 0,
              manter_proporcao: true,
              aplicar_alpha: true,
              cor_fundo: "#FFFFFF".into(),
              reduzir_cores: 0,
              remover_metadados: limpar_metadados_img,
              progressivo: false,
              sem_perda: false,
            });
            // garantir strip/metadata conforme toggle (argumentos_conversao já lida, mas reforçamos)
            if limpar_metadados_img && !base_args.iter().any(|a| a == "-strip") {
              base_args.push("-strip".into());
            }
            if !limpar_metadados_img {
              base_args.retain(|a| a != "-strip");
            }
            args.extend(base_args);
            args.push("-monitor".into());
            args.push(saida.to_string_lossy().into_owned());
            let ok = Self::executar_comando(magick, args, Arc::clone(&cancel), Arc::clone(&log), tx.clone());
            if ok { processados += 1; } else { ok_geral = false; }
          }
        }
      }

      if cancel.load(Ordering::Relaxed) {
        // Evento de cancelamento já é emitido pelo executor quando apropriado; só resumimos.
        let _ = tx.send(Evento::Concluido(false, format!("Pipeline cancelado. {processados} de {total} processado(s).")));
      } else {
        let _ = tx.send(Evento::Concluido(
          ok_geral,
          if ok_geral {
            format!("Media Pipeline concluído: {processados} arquivo(s) pronto(s).")
          } else {
            format!("Media Pipeline finalizado com erros: {processados} ok, {} com falha.", total.saturating_sub(processados + pulados))
          },
        ));
      }
    });
  }
}

impl eframe::App for App {
  fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
    if let Some(lista) = self.estado.drenar_eventos() {
      self.deps_snapshot = lista;
      self.verificando_deps = false;
      if let Some(ytdlp) = self.dep_caminho(Dependencia::YtDlp) {
        self
          .analise
          .retentar_sem_ytdlp(&ytdlp, &self.cfg.comando_cookies());
      }
    }
    self.atualizar_previews(ctx);
    self.analise.drenar(ctx);
    // Mantém overrides apenas para itens que ainda existem na fila.
    let ativos: std::collections::HashSet<PathBuf> = self.caminhos_imagem.iter().cloned().collect();
    self.formatos_imagem_item.retain(|k, _| ativos.contains(k));
    self.ajustes_imagem_item.retain(|k, _| ativos.contains(k));
    if self
      .imagem_editando
      .as_ref()
      .is_some_and(|p| !ativos.contains(p))
    {
      self.imagem_editando = None;
    }
        // Mantém overrides apenas para itens que ainda existem na fila de imagens.
    let ativos: std::collections::HashSet<PathBuf> = self.caminhos_imagem.iter().cloned().collect();
    self.formatos_imagem_item.retain(|k, _| ativos.contains(k));
    self.ajustes_imagem_item.retain(|k, _| ativos.contains(k));
    if self
      .imagem_editando
      .as_ref()
      .is_some_and(|p| !ativos.contains(p))
    {
      self.imagem_editando = None;
    }
    // Sincroniza miniaturas para a aba Imagens e também para mídias presentes no Media Pipeline.
    let mut caminhos_cache: Vec<PathBuf> = self.caminhos_imagem.clone();
    let mut caminhos_video: Vec<PathBuf> = Vec::new();
    for it in &self.pipeline_itens {
      match it.tipo {
        crate::pipeline::TipoMidiaPipeline::Imagem => {
          if !caminhos_cache.iter().any(|p| p == &it.caminho) {
            caminhos_cache.push(it.caminho.clone());
          }
        }
        crate::pipeline::TipoMidiaPipeline::Video => {
          if !caminhos_video.iter().any(|p| p == &it.caminho) {
            caminhos_video.push(it.caminho.clone());
          }
        }
      }
    }
    self.cache_videos_pipeline.definir_ffmpeg(self.dep_caminho(synapse_core::deps::Dependencia::Ffmpeg));
    self.cache_imagens.sincronizar(&caminhos_cache);
    self.cache_imagens.drenar(ctx);
    self.cache_videos_pipeline.sincronizar(&caminhos_video);
    self.cache_videos_pipeline.drenar(ctx);
    if let Some(inicio) = self.analise_debounce {
      if inicio.elapsed() >= std::time::Duration::from_millis(450) {
        self.analise_debounce = None;
        let urls = analise::dividir_urls(&self.url_texto);
        self.analise.atualizar_urls(
          &urls,
          self.dep_caminho(Dependencia::YtDlp).as_deref(),
          &self.cfg.comando_cookies(),
        );
      } else {
        ctx.request_repaint_after(std::time::Duration::from_millis(120));
      }
    } else if !self.analise.resultados.is_empty() && self.fila.editando.is_none() {
      let urls = analise::dividir_urls(&self.url_texto);
      self.analise.sincronizar_cookies(
        &urls,
        self.dep_caminho(Dependencia::YtDlp).as_deref(),
        &self.cfg.comando_cookies(),
      );
    }
    self.avancar_fila();
    let falta_ytdlp = !self.verificando_deps && !self.dep_localizada(Dependencia::YtDlp);
    if self.atualizacao.painel(
      ctx,
      falta_ytdlp,
      self.estado.ocupado,
      self.cfg.verificar_atualizacoes,
    ) {
      self.atualizar_dependencias_async();
    }
    if self.estado.ocupado
      || self.verificando_deps
      || self.tem_previews_pendentes()
      || self.analise.pendentes()
      || self.cache_imagens.tem_pendentes()
    {
      // Atualiza em cadência suave (~12Hz) enquanto trabalha; zero uso em repouso.
      ctx.request_repaint_after(std::time::Duration::from_millis(80));
    }

    self.processar_arquivos_arrastados(ctx);

    let tokens = Tokens::criar(self.tema, self.acento);
    theme::apply_theme(ctx, &tokens);

    views::render_top_bar(self, ctx, &tokens);
    views::render_bottom_console(self, ctx, &tokens);
    views::render_central(self, ctx, &tokens);
  }
}

fn main() -> eframe::Result<()> {
  env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
  let icone =
    eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/app-icon/synapse.png"))
      .expect("ícone oficial embutido inválido");
  let opcoes = eframe::NativeOptions {
    viewport: egui::ViewportBuilder::default()
      .with_inner_size([1160.0, 780.0])
      .with_min_inner_size([880.0, 620.0])
      .with_icon(icone)
      .with_app_id("com.duanlee.synapse"),
    ..Default::default()
  };
  eframe::run_native("Synapse", opcoes, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}








