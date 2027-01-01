// Sem janela de console no Windows nas versões de distribuição.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod analise;
mod andamento;
mod atualizacao;
mod imagens;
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
  pub cache_imagens: imagens::CacheImagens,
  pub arquivo_video: PathBuf,
  pub formato_imagem: String,
  pub perfil_editor: usize,
  pub formato_perfil: usize,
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

    let mut app = Self {
      aba: Aba::Download,
      secao_prefs: SecaoPrefs::Geral,
      modo_pipeline: ModoVisao::Grade,
      modo_imagens: imagens::ModoImagens::Grade2,
      busca_pipeline: String::new(),
      busca_imagem_formato: String::new(),
      busca_imagem_fila: String::new(),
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
      cache_imagens: imagens::CacheImagens::default(),
      arquivo_video: PathBuf::new(),
      formato_imagem: "png".into(),
      perfil_editor: 0,
      formato_perfil: 0,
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
    let Some(magick) = self.dep_caminho(Dependencia::ImageMagick) else {
      self.aviso = "ImageMagick não localizado. Verifique a aba Sobre / Diagnóstico.".into();
      self.sucesso.clear();
      return;
    };
    let chave = image_formats::normalizar_chave(&self.formato_imagem);
    let args_base = image_formats::argumentos_conversao(&chave, &self.imagem);
    let ext = image_formats::extensao_de(&chave);
    let entradas = self.caminhos_imagem.clone();
    let total = entradas.len();
    self.aviso.clear();
    self.sucesso.clear();
    self.console_aberto = true;
    self.estado.iniciar(
      format!("Processando {total} imagem(ns)…"),
      move |cancel, log, tx| {
        let mut ok = true;
        for entrada in &entradas {
          if cancel.load(Ordering::Relaxed) {
            break;
          }
          let mut saida = entrada.with_extension(&ext);
          if saida == *entrada {
            saida.set_extension(format!("synapse.{ext}"));
          }
          let mut args = vec![entrada.to_string_lossy().into_owned()];
          args.extend(args_base.iter().cloned());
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
      _ => {}
    }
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
    self.cache_imagens.sincronizar(&self.caminhos_imagem);
    self.cache_imagens.drenar(ctx);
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
