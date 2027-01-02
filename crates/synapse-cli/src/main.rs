use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use synapse_core::config::Configuracoes;
use synapse_core::deps::{Dependencia, GerenciadorDependencias};
use synapse_core::download_model::{DownloadOpcoes, EscolhaNome, MetodoDownload, ModoConteudo};
use synapse_core::image_formats::{self, OpcoesConversao};
use synapse_core::version::{URL_API_ULTIMA_RELEASE, VERSAO_APP};
use synapse_core::video_proc::{self, OpcoesVideo};
use synapse_runtime::process::{ModoEncerramento, ProcessoGerenciado};
use synapse_runtime::updater;

#[derive(Parser)]
#[command(name = "synapse-cli", version = VERSAO_APP, about = "Synapse — automação multiplataforma de mídia")]
struct Cli {
  #[command(subcommand)]
  comando: Comando,
}

#[derive(Subcommand)]
enum Comando {
  /// Mostra o caminho e a versão das dependências externas
  Diagnose,
  /// Lista os 14 perfis de editores e seus formatos
  Profiles,
  /// Lista os 142 formatos de imagem suportados
  Formats,
  /// Baixa uma URL via yt-dlp e opcionalmente normaliza com FFmpeg
  Download {
    url: String,
    #[arg(short, long)]
    pasta: Option<PathBuf>,
    #[arg(long, default_value = "yt-dlp-ffmpeg")]
    metodo: String,
    /// Índice ou id do perfil de editor (para --metodo perfil-editor)
    #[arg(long)]
    perfil: Option<String>,
    /// Índice do formato dentro do perfil de editor
    #[arg(long, default_value_t = 0)]
    formato_perfil: usize,
    /// Índice da opção de áudio dentro do formato
    #[arg(long, default_value_t = 0)]
    audio_perfil: usize,
    #[arg(long)]
    audio: bool,
    #[arg(long, default_value = "mkv")]
    container: String,
    #[arg(long, default_value = "original")]
    codec_video: String,
    #[arg(long, default_value = "original")]
    codec_audio: String,
    #[arg(long)]
    nome: Option<String>,
  },
  /// Converte um arquivo local de vídeo/áudio com FFmpeg
  ConvertVideo {
    entrada: PathBuf,
    #[arg(short, long)]
    saida: Option<PathBuf>,
    #[arg(long, default_value = "mkv")]
    container: String,
    #[arg(long, default_value = "original")]
    codec_video: String,
    #[arg(long, default_value = "original")]
    codec_audio: String,
  },
  /// Converte imagens em lote com ImageMagick
  ConvertImage {
    #[arg(required = true)]
    entradas: Vec<PathBuf>,
    #[arg(short, long, default_value = "jpg")]
    formato: String,
    #[arg(long)]
    qualidade: Option<i32>,
    #[arg(long)]
    largura: Option<i32>,
    #[arg(long)]
    altura: Option<i32>,
    #[arg(long)]
    pasta: Option<PathBuf>,
  },
  /// Verifica se há uma versão mais recente no GitHub
  CheckUpdate,
}

fn main() -> Result<()> {
  env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
  let cli = Cli::parse();
  let base_dir = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
  let cfg = Configuracoes::carregar(&base_dir);
  let mut deps = GerenciadorDependencias::novo(&base_dir, &cfg.caminho_ini);

  match cli.comando {
    Comando::Diagnose => {
      print!("{}", deps.diagnostico());
    }
    Comando::Profiles => {
      for (i, p) in video_proc::perfis().iter().enumerate() {
        println!(
          "[{}] {} ({}) — {} formatos",
          i,
          p.nome,
          p.id,
          p.formatos.len()
        );
        for f in &p.formatos {
          println!("    - {} [{}]", f.caption, f.ext);
        }
      }
    }
    Comando::Formats => {
      for (i, f) in image_formats::CATALOGO.iter().enumerate() {
        println!("{:>3}  {:<12} {:<18} {}", i, f.chave, f.grupo, f.observacao);
      }
    }
    Comando::Download {
      url,
      pasta,
      metodo,
      perfil,
      formato_perfil,
      audio_perfil,
      audio,
      container,
      codec_video,
      codec_audio,
      nome,
    } => {
      let ytdlp = deps
        .caminho(Dependencia::YtDlp)
        .context("yt-dlp não localizado (execute `synapse-cli diagnose`)")?;
      let ffmpeg = deps.caminho(Dependencia::Ffmpeg);
      let (escolha_nome, nome_arquivo) = match nome {
        Some(n) => (EscolhaNome::Definir, n),
        None => (EscolhaNome::YtDlp, String::new()),
      };
      let mut o = DownloadOpcoes {
        url,
        pasta: pasta.unwrap_or_else(|| cfg.pasta_destino_efetiva()),
        metodo: match metodo.as_str() {
          "yt-dlp" => MetodoDownload::YtDlp,
          "yt-dlp-ffmpeg" => MetodoDownload::YtDlpFfmpeg,
          "perfil-editor" => MetodoDownload::PerfilEditor,
          other => bail!("método desconhecido: {other} (use yt-dlp, yt-dlp-ffmpeg ou perfil-editor)"),
        },
        perfil_editor: match perfil.as_deref() {
          None => 0,
          Some(id) => video_proc::perfis()
            .iter()
            .position(|p| p.id == id)
            .or_else(|| id.parse::<usize>().ok())
            .context("perfil de editor desconhecido (use --perfil <id|índice>)")?,
        },
        perfil_formato: formato_perfil,
        perfil_audio: audio_perfil,
        modo_conteudo: if audio {
          ModoConteudo::Audio
        } else {
          ModoConteudo::Video
        },
        container: synapse_core::catalog::container_por_rotulo(&container),
        codec_video: synapse_core::catalog::codec_video_por_rotulo(&codec_video),
        codec_audio: synapse_core::catalog::codec_audio_por_rotulo(&codec_audio),
        escolha_nome,
        nome: nome_arquivo,
        ..Default::default()
      };
      o.harmonizar();
      o.validar(ffmpeg.is_some()).map_err(anyhow::Error::msg)?;
      cfg.validar_cookies().map_err(anyhow::Error::msg)?;
      std::fs::create_dir_all(&o.pasta)?;
      std::fs::create_dir_all(o.pasta_temporaria())?;

      let intermediate = o.exige_ffmpeg();
      let args = o.montar_ytdlp(
        &cfg.comando_cookies(),
        ffmpeg.as_deref().and_then(Path::parent),
        intermediate,
      );
      println!("yt-dlp: {}", args.join(" "));
      executar(&ytdlp, &args)?;

      if intermediate {
        let ffmpeg = ffmpeg.context("FFmpeg necessário para a fase de conversão")?;
        let arquivo = ultimo_arquivo(
          &o.pasta_temporaria(),
          &["mkv", "webm", "opus", "ogg", "m4a"],
        )
        .context("nenhum arquivo intermediário encontrado após o download")?;
        let destino = o.caminho_final(
          arquivo
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("synapse"),
        );
        let fargs = o.montar_ffmpeg(&arquivo, &destino);
        println!("ffmpeg: {}", fargs.join(" "));
        executar(&ffmpeg, &fargs)?;
        println!("Concluído: {}", destino.display());
      }
    }
    Comando::ConvertVideo {
      entrada,
      saida,
      container,
      codec_video,
      codec_audio,
    } => {
      let ffmpeg = deps
        .caminho(Dependencia::Ffmpeg)
        .context("FFmpeg não localizado")?;
      let op = OpcoesVideo {
        container: synapse_core::catalog::container_por_rotulo(&container),
        codec_video: synapse_core::catalog::codec_video_por_rotulo(&codec_video),
        codec_audio: synapse_core::catalog::codec_audio_por_rotulo(&codec_audio),
        ..Default::default()
      };
      let saida = saida.unwrap_or_else(|| {
        let mut s = entrada.clone();
        s.set_extension(synapse_core::catalog::container(op.container).extensao);
        s
      });
      let args = op.montar_ffmpeg(&entrada, &saida, None);
      println!("ffmpeg: {}", args.join(" "));
      executar(&ffmpeg, &args)?;
      println!("Concluído: {}", saida.display());
    }
    Comando::ConvertImage {
      entradas,
      formato,
      qualidade,
      largura,
      altura,
      pasta,
    } => {
      let magick = deps
        .caminho(Dependencia::ImageMagick)
        .context("ImageMagick não localizado")?;
      let mut op = OpcoesConversao::default();
      if let Some(q) = qualidade {
        op.qualidade = q;
      }
      if largura.is_some() || altura.is_some() {
        op.redimensionar = true;
        op.largura = largura.unwrap_or(0);
        op.altura = altura.unwrap_or(0);
      }
      let chave = image_formats::normalizar_chave(&formato);
      let args_base = image_formats::argumentos_conversao(&chave, &op);
      let ext = image_formats::extensao_de(&chave);
      let destino_dir =
        pasta.unwrap_or_else(|| entradas[0].parent().unwrap_or(Path::new(".")).to_path_buf());
      std::fs::create_dir_all(&destino_dir)?;

      for entrada in &entradas {
        let mut saida = destino_dir.join(
          entrada
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("imagem"),
        );
        saida.set_extension(&ext);
        let mut args = vec![entrada.to_string_lossy().into_owned()];
        args.extend(args_base.iter().cloned());
        args.push("-monitor".into());
        args.push(saida.to_string_lossy().into_owned());
        println!("magick: {}", args.join(" "));
        executar(&magick, &args)?;
      }
    }
    Comando::CheckUpdate => {
      let info = updater::consultar_ultima_release(URL_API_ULTIMA_RELEASE)?;
      println!("Instalada: {VERSAO_APP} | Mais recente: {}", info.versao);
      println!(
        "Disponível: {}",
        if info.disponivel { "sim" } else { "não" }
      );
      println!("Página: {}", info.url_pagina);
    }
  }
  Ok(())
}

fn executar(programa: &Path, argumentos: &[String]) -> Result<()> {
  let mut proc = ProcessoGerenciado::iniciar(programa, argumentos, None)?;
  let inicio = Instant::now();
  loop {
    let trecho = proc.ler_disponivel();
    if !trecho.is_empty() {
      print!("{trecho}");
    }
    if !proc.ativo() {
      break;
    }
    if inicio.elapsed() > Duration::from_secs(12 * 3600) {
      proc.encerrar(ModoEncerramento::Forcar);
      bail!("tempo máximo de execução atingido");
    }
    std::thread::sleep(Duration::from_millis(20));
  }
  let codigo = proc.aguardar()?;
  let resto = proc.ler_disponivel();
  if !resto.is_empty() {
    print!("{resto}");
  }
  if codigo != 0 {
    bail!("{} terminou com código {codigo}", programa.display());
  }
  Ok(())
}

fn ultimo_arquivo(dir: &Path, exts: &[&str]) -> Option<PathBuf> {
  let mut melhor: Option<(std::time::SystemTime, PathBuf)> = None;
  for entrada in std::fs::read_dir(dir).ok()?.flatten() {
    let p = entrada.path();
    if !p.is_file() {
      continue;
    }
    let ext = p
      .extension()
      .and_then(|e| e.to_str())
      .unwrap_or("")
      .to_ascii_lowercase();
    if !exts.contains(&ext.as_str()) {
      continue;
    }
    let modified = entrada
      .metadata()
      .and_then(|m| m.modified())
      .unwrap_or(std::time::UNIX_EPOCH);
    if melhor.as_ref().is_none_or(|(t, _)| modified > *t) {
      melhor = Some((modified, p));
    }
  }
  melhor.map(|(_, p)| p)
}
