use std::path::{Path, PathBuf};

use crate::catalog::{self, CodecAudio, CodecVideo, Container, ControleAudio, ControleVideo};
use crate::video_proc;

pub const NOME_TEMP: &str = ".synapse_download";
pub const PADRAO_NOME_YTDLP: &str = "%(title)s [%(id)s].%(ext)s";
pub const FPS_VALIDOS: [i32; 9] = [23, 24, 25, 30, 48, 50, 60, 120, 240];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetodoDownload {
  YtDlp,
  YtDlpFfmpeg,
  /// Baixa via yt-dlp e converte com FFmpeg usando um perfil de editor NLE.
  PerfilEditor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoConteudo {
  Video,
  Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscolhaResolucao {
  Original,
  Predefinida,
  Personalizada,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscolhaFps {
  Original,
  Personalizado,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoQualidadeVideo {
  Qualidade,
  TaxaBits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscolhaNome {
  YtDlp,
  Padrao,
  Definir,
}

#[derive(Debug, Clone)]
pub struct DownloadOpcoes {
  pub url: String,
  pub pasta: PathBuf,
  pub nome: String,
  pub escolha_nome: EscolhaNome,
  pub metodo: MetodoDownload,
  pub modo_conteudo: ModoConteudo,
  pub container: Container,
  pub codec_video: CodecVideo,
  pub codec_audio: CodecAudio,
  pub resolucao: EscolhaResolucao,
  pub indice_res: i32,
  pub largura: i32,
  pub altura: i32,
  pub fps: EscolhaFps,
  pub fps_valor: i32,
  pub qualidade_video: i32,
  pub qualidade_video_definida: bool,
  pub perfil_prores: i32,
  pub preset_video: String,
  pub qualidade_audio: i32,
  pub qualidade_audio_definida: bool,
  pub modo_qualidade_video: ModoQualidadeVideo,
  pub taxa_bits_video: i32,
  pub embed_miniatura: bool,
  pub embed_metadados: bool,
  pub embed_capitulos: bool,
  /// Índice do perfil de editor (video_proc::perfis) usado no modo PerfilEditor.
  pub perfil_editor: usize,
  /// Índice do formato dentro do perfil selecionado.
  pub perfil_formato: usize,
  /// Índice da opção de áudio dentro do formato do perfil.
  pub perfil_audio: usize,
}

impl Default for DownloadOpcoes {
  fn default() -> Self {
    let mut o = Self {
      url: String::new(),
      pasta: PathBuf::new(),
      nome: String::new(),
      escolha_nome: EscolhaNome::YtDlp,
      metodo: MetodoDownload::YtDlpFfmpeg,
      modo_conteudo: ModoConteudo::Video,
      container: Container::Mkv,
      codec_video: CodecVideo::Original,
      codec_audio: CodecAudio::Original,
      resolucao: EscolhaResolucao::Original,
      indice_res: 5,
      largura: 1920,
      altura: 1080,
      fps: EscolhaFps::Original,
      fps_valor: 30,
      qualidade_video: 0,
      qualidade_video_definida: false,
      perfil_prores: 2,
      preset_video: String::new(),
      qualidade_audio: 0,
      qualidade_audio_definida: false,
      modo_qualidade_video: ModoQualidadeVideo::Qualidade,
      taxa_bits_video: 0,
      embed_miniatura: true,
      embed_metadados: true,
      embed_capitulos: true,
      perfil_editor: 0,
      perfil_formato: 0,
      perfil_audio: 0,
    };
    o.limitar_qualidade();
    o
  }
}

impl DownloadOpcoes {
  pub fn modo_perfil(&self) -> bool {
    self.metodo == MetodoDownload::PerfilEditor
  }

  pub fn perfil_editor_ref(&self) -> video_proc::PerfilEdicao {
    let perfis = video_proc::perfis();
    let idx = self.perfil_editor.min(perfis.len().saturating_sub(1));
    perfis.into_iter().nth(idx).unwrap()
  }

  pub fn perfil_formato_ref(&self) -> video_proc::FormatoPerfil {
    let p = self.perfil_editor_ref();
    let idx = self.perfil_formato.min(p.formatos.len().saturating_sub(1));
    p.formatos.into_iter().nth(idx).unwrap()
  }

  pub fn perfil_audio_ref(&self) -> video_proc::OpcaoAudio {
    let f = self.perfil_formato_ref();
    if f.audios.is_empty() {
      return video_proc::OpcaoAudio {
        caption: "Padrão",
        params: "-c:a copy",
        ext: "",
      };
    }
    let idx = self.perfil_audio.min(f.audios.len().saturating_sub(1));
    f.audios.into_iter().nth(idx).unwrap()
  }

  pub fn pode_escolher_codec_video(&self) -> bool {
    !self.modo_perfil() && self.modo_conteudo == ModoConteudo::Video
  }

  pub fn pode_escolher_codec_audio(&self) -> bool {
    true
  }

  pub fn pode_escolher_fps(&self) -> bool {
    !self.modo_perfil()
      && self.metodo == MetodoDownload::YtDlpFfmpeg
      && self.pode_escolher_codec_video()
      && self.codec_video.recodifica()
  }

  pub fn pode_escolher_resolucao_personalizada(&self) -> bool {
    !self.modo_perfil()
      && self.pode_escolher_codec_video()
      && (self.metodo == MetodoDownload::YtDlp
        || (self.metodo == MetodoDownload::YtDlpFfmpeg && self.codec_video.recodifica()))
  }

  pub fn pode_limitar_altura(&self) -> bool {
    !self.modo_perfil()
      && self.modo_conteudo == ModoConteudo::Video
      && (self.metodo == MetodoDownload::YtDlp || self.codec_video == CodecVideo::Original)
  }

  pub fn pode_escolher_container(&self) -> bool {
    !self.modo_perfil()
      && !(self.metodo == MetodoDownload::YtDlp
        && self.modo_conteudo == ModoConteudo::Audio
        && self.codec_audio == CodecAudio::Original)
  }

  pub fn exige_ffmpeg(&self) -> bool {
    matches!(self.metodo, MetodoDownload::YtDlpFfmpeg | MetodoDownload::PerfilEditor)
  }

  pub fn containers_disponiveis(&self) -> Vec<Container> {
    if self.metodo == MetodoDownload::YtDlp && self.modo_conteudo == ModoConteudo::Audio {
      let formatos_nativos: &[Container] = match self.codec_audio {
        CodecAudio::Original => &[
          Container::Mp4,
          Container::Mkv,
          Container::WebM,
          Container::Mov,
          Container::Avi,
        ],
        CodecAudio::Aac | CodecAudio::Alac => &[Container::M4a],
        CodecAudio::Mp3 => &[Container::Mp3],
        CodecAudio::Opus => &[Container::WebM],
        CodecAudio::Vorbis => &[Container::WebM, Container::Ogg],
        CodecAudio::Flac => &[Container::Flac],
        CodecAudio::Wav => &[Container::Wav],
      };
      return formatos_nativos
        .iter()
        .copied()
        .filter(|&container| catalog::aceita_audio(container, self.codec_audio))
        .collect();
    }
    (0..=10)
      .filter_map(Container::from_index)
      .filter(|&container| {
        if self.modo_conteudo == ModoConteudo::Audio {
          catalog::aceita_audio(container, self.codec_audio)
        } else {
          !catalog::container(container).somente_audio
            && catalog::aceita_video(container, self.codec_video)
            && catalog::aceita_audio(container, self.codec_audio)
        }
      })
      .collect()
  }

  pub fn codecs_video_disponiveis(&self) -> Vec<CodecVideo> {
    (0..=7)
      .filter_map(CodecVideo::from_index)
      .filter(|&codec| {
        self.modo_conteudo == ModoConteudo::Video
          && catalog::aceita_video(self.container, codec)
          && catalog::aceita_audio(self.container, self.codec_audio)
      })
      .collect()
  }

  pub fn codecs_audio_disponiveis(&self) -> Vec<CodecAudio> {
    (0..=7)
      .filter_map(CodecAudio::from_index)
      .filter(|&codec| {
        catalog::aceita_audio(self.container, codec)
          && (self.modo_conteudo == ModoConteudo::Audio
            || catalog::aceita_video(self.container, self.codec_video))
      })
      .collect()
  }

  pub fn fps_disponiveis(&self) -> &'static [i32] {
    &FPS_VALIDOS
  }

  /// Harmoniza combinações inválidas, fiel a `Harmonizar`.
  pub fn harmonizar(&mut self) {
    let perfis = video_proc::perfis();
    self.perfil_editor = self.perfil_editor.min(perfis.len().saturating_sub(1));
    let p = &perfis[self.perfil_editor];
    self.perfil_formato = self.perfil_formato.min(p.formatos.len().saturating_sub(1));
    let f = &p.formatos[self.perfil_formato];
    self.perfil_audio = self.perfil_audio.min(f.audios.len().saturating_sub(1));
    if self.modo_perfil() {
      self.modo_conteudo = if f.somente_audio {
        ModoConteudo::Audio
      } else {
        ModoConteudo::Video
      };
    }
    if self.metodo == MetodoDownload::YtDlp && self.fps != EscolhaFps::Original {
      self.fps = EscolhaFps::Original;
    }
    if self.modo_conteudo == ModoConteudo::Audio {
      self.codec_video = CodecVideo::Original;
      self.resolucao = EscolhaResolucao::Original;
      self.fps = EscolhaFps::Original;
    }
    if self.modo_conteudo == ModoConteudo::Video && catalog::container(self.container).somente_audio
    {
      self.container = Container::Mkv;
    }
    if !catalog::aceita_video(self.container, self.codec_video) {
      self.codec_video = CodecVideo::Original;
    }
    if !catalog::aceita_audio(self.container, self.codec_audio) {
      self.codec_audio = catalog::container(self.container)
        .aceita_audio
        .first()
        .copied()
        .unwrap_or(CodecAudio::Original);
    }
    let containers = self.containers_disponiveis();
    if !containers.contains(&self.container)
      && let Some(&container) = containers.first()
    {
      self.container = container;
    }
    if self.resolucao == EscolhaResolucao::Personalizada {
      if !self.pode_escolher_codec_video() {
        self.resolucao = EscolhaResolucao::Original;
      } else {
        // Redimensionar exige recodificação: se o codec ainda é "Original", usa H.264.
        if self.metodo == MetodoDownload::YtDlpFfmpeg && self.codec_video == CodecVideo::Original {
          self.codec_video = CodecVideo::H264;
        }
        if self.largura < 16 {
          self.largura = 1920;
        }
        if self.altura < 16 {
          self.altura = 1080;
        }
        self.largura = (self.largura.clamp(16, 7680) / 2) * 2;
        self.altura = (self.altura.clamp(16, 4320) / 2) * 2;
      }
    }
    if !matches!(self.resolucao, EscolhaResolucao::Original)
      && !self.pode_escolher_resolucao_personalizada()
      && !self.pode_limitar_altura()
    {
      self.resolucao = EscolhaResolucao::Original;
    }
    if self.indice_res < 0 || self.indice_res >= catalog::RESOLUCOES.len() as i32 {
      self.indice_res = 5;
    }
    self.limitar_qualidade();
  }

  pub fn limitar_qualidade(&mut self) {
    if !self.qualidade_video_definida {
      self.qualidade_video = catalog::codec_video(self.codec_video).q_padrao;
    }
    if let Some((min, max, _)) = catalog::faixa_video(self.codec_video) {
      self.qualidade_video = self.qualidade_video.clamp(min, max);
    } else {
      self.qualidade_video = 0;
    }
    if !catalog::codec_video(self.codec_video).aceita_taxa_bits {
      self.modo_qualidade_video = ModoQualidadeVideo::Qualidade;
      self.taxa_bits_video = 0;
    } else if self.taxa_bits_video == 0 {
      self.taxa_bits_video = catalog::codec_video(self.codec_video).tb_padrao;
    } else {
      let (min, max, _) = catalog::faixa_taxa_bits_video(self.codec_video).unwrap_or((0, 0, 0));
      self.taxa_bits_video = self.taxa_bits_video.clamp(min, max);
    }
    if !self.qualidade_audio_definida {
      self.qualidade_audio = catalog::codec_audio(self.codec_audio).q_padrao;
    }
    if let Some((min, max, _)) = catalog::faixa_audio(self.codec_audio) {
      self.qualidade_audio = self.qualidade_audio.clamp(min, max);
    } else {
      self.qualidade_audio = 0;
    }
    if self.codec_video != CodecVideo::ProRes {
      self.perfil_prores = 2;
    }
  }

  pub fn validar(&self, ffmpeg_disponivel: bool) -> Result<(), String> {
    if !self.url.trim().contains("://") {
      return Err("Informe uma URL válida (com http:// ou https://).".into());
    }
    if self.pasta.as_os_str().is_empty() {
      return Err("Escolha uma pasta de destino.".into());
    }
    if self.escolha_nome == EscolhaNome::Definir
      && (self.nome.trim().is_empty()
        || self
          .nome
          .chars()
          .any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')))
    {
      return Err("Nome de arquivo inválido.".into());
    }
    if self.resolucao == EscolhaResolucao::Personalizada
      && (self.largura < 16 || self.altura < 16 || self.largura % 2 != 0 || self.altura % 2 != 0)
    {
      return Err("Dimensões personalizadas devem ser pares e pelo menos 16 px.".into());
    }
    if self.exige_ffmpeg() && !ffmpeg_disponivel {
      return Err("FFmpeg não localizado; necessário para yt-dlp + FFmpeg e perfis de editor.".into());
    }
    Ok(())
  }

  pub fn extensao_final(&self) -> String {
    if self.modo_perfil() {
      let f = self.perfil_formato_ref();
      if f.somente_audio {
        let a = self.perfil_audio_ref();
        let ext = if a.ext.is_empty() { f.ext.trim_start_matches('.') } else { a.ext };
        return ext.to_string();
      }
      return f.ext.trim_start_matches('.').to_string();
    }
    catalog::container(self.container).extensao.to_string()
  }

  pub fn extensao_intermediaria(&self) -> &'static str {
    if self.modo_conteudo == ModoConteudo::Audio {
      match self.codec_audio {
        CodecAudio::Opus => "opus",
        CodecAudio::Vorbis => "ogg",
        _ => "m4a",
      }
    } else {
      "mkv"
    }
  }

  pub fn perfil_editor_nome(&self) -> String {
    self.perfil_editor_ref().nome.to_string()
  }

  pub fn perfil_formato_caption(&self) -> String {
    self.perfil_formato_ref().caption.to_string()
  }

  pub fn pasta_temporaria(&self) -> PathBuf {
    self.pasta.join(NOME_TEMP)
  }

  pub fn nome_base(&self) -> String {
    if self.escolha_nome == EscolhaNome::Definir {
      sem_acento(&self.nome)
    } else if self.escolha_nome == EscolhaNome::Padrao {
      sem_acento(&chrono_timestamp())
    } else {
      PADRAO_NOME_YTDLP.to_string()
    }
  }

  pub fn caminho_final(&self, base: &str) -> PathBuf {
    let mut p = self.pasta.join(if self.escolha_nome == EscolhaNome::YtDlp {
      base.to_string()
    } else {
      sem_acento(base)
    });
    p.set_extension(self.extensao_final());
    p
  }

  pub fn seletor_formato(&self) -> String {
    if self.metodo == MetodoDownload::YtDlp {
      let mut video = String::from("bestvideo");
      let mut audio = String::from("bestaudio");
      let mut fallback = String::from("best");
      match self.resolucao {
        EscolhaResolucao::Predefinida => {
          let altura = catalog::resolucao(self.indice_res).altura;
          let filtro = format!("[height<={altura}]");
          video.push_str(&filtro);
          fallback.push_str(&filtro);
        }
        EscolhaResolucao::Personalizada => {
          let filtro = format!("[width<={}][height<={}]", self.largura, self.altura);
          video.push_str(&filtro);
          fallback.push_str(&filtro);
        }
        EscolhaResolucao::Original => {}
      }
      if let Some(codec) = filtro_codec_video_ytdlp(self.codec_video) {
        video.push_str(&format!("[vcodec~='^{codec}']"));
        fallback.push_str(&format!("[vcodec~='^{codec}']"));
      }
      if let Some(codec) = filtro_codec_audio_ytdlp(self.codec_audio) {
        audio.push_str(&format!("[acodec~='^{codec}']"));
        fallback.push_str(&format!("[acodec~='^{codec}']"));
      }
      if self.modo_conteudo == ModoConteudo::Audio {
        if self.codec_audio == CodecAudio::Original {
          return "bestaudio".into();
        }
        let extensao = catalog::container(self.container).extensao;
        let codec = filtro_codec_audio_ytdlp(self.codec_audio).unwrap_or("");
        let seletor = format!("bestaudio[ext={extensao}][acodec~='^{codec}']");
        return seletor;
      }
      return format!("{video}+{audio}/{fallback}");
    }
    if self.modo_conteudo == ModoConteudo::Audio {
      return "ba/b".into();
    }
    match self.resolucao {
      EscolhaResolucao::Predefinida => {
        let h = catalog::resolucao(self.indice_res).altura;
        format!("bestvideo[height<={h}]+bestaudio/best[height<={h}]/best")
      }
      _ => "bestvideo+bestaudio/best".into(),
    }
  }

  /// Monta argv do yt-dlp. `ffmpeg_dir` é o diretório que contém o executável do FFmpeg.
  pub fn montar_ytdlp(
    &self,
    cookies: &[String],
    ffmpeg_dir: Option<&Path>,
    intermedio: bool,
  ) -> Vec<String> {
    let mut args: Vec<String> = vec![
      "--newline".into(),
      "--progress".into(),
      "--no-playlist".into(),
      "--no-mtime".into(),
      "--no-overwrites".into(),
      "--print".into(),
      "after_move:filepath".into(),
    ];
    args.extend(cookies.iter().cloned());
    if let Some(dir) = ffmpeg_dir {
      args.push("--ffmpeg-location".into());
      args.push(dir.to_string_lossy().into_owned());
    }
    args.push("-f".into());
    args.push(self.seletor_formato());

    if intermedio {
      args.push("--merge-output-format".into());
      args.push("mkv".into());
      args.push("-o".into());
      let nome = if self.escolha_nome == EscolhaNome::YtDlp {
        PADRAO_NOME_YTDLP.to_string()
      } else {
        format!("{}.%(ext)s", self.nome_base())
      };
      args.push(
        self
          .pasta_temporaria()
          .join(nome)
          .to_string_lossy()
          .into_owned(),
      );
    } else {
      args.push("-P".into());
      args.push(self.pasta.to_string_lossy().into_owned());
      args.push("-o".into());
      let nome = if self.escolha_nome == EscolhaNome::YtDlp {
        PADRAO_NOME_YTDLP.to_string()
      } else {
        format!("{}.%(ext)s", self.nome_base())
      };
      args.push(nome);
      if self.modo_conteudo == ModoConteudo::Video && self.container != Container::Mkv {
        args.push("--merge-output-format".into());
        args.push(self.extensao_final().into());
        args.push("--remux-video".into());
        args.push(self.extensao_final().into());
      }
    }

    args.push("--embed-metadata".into());
    if self.embed_miniatura
      && !(self.modo_conteudo == ModoConteudo::Video && self.container == Container::Avi)
    {
      args.push("--embed-thumbnail".into());
    }
    if self.embed_capitulos && self.modo_conteudo == ModoConteudo::Video {
      args.push("--embed-chapters".into());
    }
    args.push("--".into());
    args.push(self.url.clone());
    args
  }

  /// Monta argv do FFmpeg para a fase 2 (ou conversão direta).
  pub fn montar_ffmpeg(&self, entrada: &Path, saida: &Path) -> Vec<String> {
    let mut args: Vec<String> = vec![
      "-y".into(),
      "-hide_banner".into(),
      "-loglevel".into(),
      "error".into(),
      "-i".into(),
      entrada.to_string_lossy().into_owned(),
    ];

    if self.modo_perfil() {
      let f = self.perfil_formato_ref();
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
      let audio = self.perfil_audio_ref();
      args.extend(audio.params.split_whitespace().map(str::to_string));
      args.push(saida.to_string_lossy().into_owned());
      return args;
    }

    if self.modo_conteudo == ModoConteudo::Audio {
      args.push("-vn".into());
    } else {
      args.push("-map".into());
      args.push("0:v:0".into());
      args.push("-map".into());
      args.push("0:a:0?".into());
      args.push("-sn".into());
      args.push("-dn".into());

      let mut filtros = Vec::new();
      match self.resolucao {
        EscolhaResolucao::Predefinida => {
          filtros.push(format!(
            "scale={}",
            catalog::resolucao(self.indice_res).escala_ff
          ));
        }
        EscolhaResolucao::Personalizada => {
          filtros.push(format!("scale={}:{}", self.largura, self.altura));
        }
        EscolhaResolucao::Original => {}
      }
      if self.fps == EscolhaFps::Personalizado {
        filtros.push(format!("fps={}", self.fps_valor));
      }
      if !filtros.is_empty() {
        args.push("-vf".into());
        args.push(filtros.join(","));
      }
    }

    // Vídeo
    let cv = catalog::codec_video(self.codec_video);
    args.push("-c:v".into());
    args.push(cv.encoder.into());
    if cv.encoder != "copy" {
      if self.modo_qualidade_video == ModoQualidadeVideo::TaxaBits && cv.aceita_taxa_bits {
        args.push("-b:v".into());
        args.push(format!("{}k", self.taxa_bits_video));
      } else {
        match cv.controle {
          ControleVideo::Crf => {
            args.push("-crf".into());
            args.push(self.qualidade_video.to_string());
            if cv.exige_bzero {
              args.push("-b:v".into());
              args.push("0".into());
            }
          }
          ControleVideo::QScale => {
            args.push("-q:v".into());
            args.push(self.qualidade_video.to_string());
          }
          ControleVideo::Perfil => {
            args.push("-profile:v".into());
            args.push(self.perfil_prores.to_string());
          }
          ControleVideo::Compressao => {
            args.push("-level".into());
            args.push(self.qualidade_video.to_string());
          }
          ControleVideo::SemControle => {}
        }
      }
      if !self.preset_video.is_empty() {
        args.push("-preset".into());
        args.push(self.preset_video.clone());
      }
      let pix_fmt = match self.codec_video {
        CodecVideo::ProRes => "yuv422p10le",
        CodecVideo::Ffv1 | CodecVideo::Mjpeg => "yuv420p",
        _ => "yuv420p",
      };
      args.push("-pix_fmt".into());
      args.push(pix_fmt.into());
    }

    // Áudio
    let ca = catalog::codec_audio(self.codec_audio);
    args.push("-c:a".into());
    args.push(ca.encoder.into());
    if ca.encoder != "copy" {
      match ca.controle {
        ControleAudio::Bitrate => {
          args.push("-b:a".into());
          args.push(format!("{}k", self.qualidade_audio));
        }
        ControleAudio::Compressao => {
          args.push("-compression_level".into());
          args.push(self.qualidade_audio.to_string());
        }
        ControleAudio::Qualidade => {
          args.push("-q:a".into());
          args.push(self.qualidade_audio.to_string());
        }
        ControleAudio::SemControle => {}
      }
    }
    if matches!(self.codec_audio, CodecAudio::Aac | CodecAudio::Alac) {
      args.push("-movflags".into());
      args.push("+faststart".into());
    }
    args.push(saida.to_string_lossy().into_owned());
    args
  }
}

fn filtro_codec_video_ytdlp(codec: CodecVideo) -> Option<&'static str> {
  match codec {
    CodecVideo::Original => None,
    CodecVideo::H264 => Some("avc1"),
    CodecVideo::H265 => Some("(hev1|hvc1)"),
    CodecVideo::Vp9 => Some("vp9"),
    CodecVideo::Av1 => Some("(av01|av1)"),
    CodecVideo::Mjpeg => Some("(mjpeg|jpeg)"),
    CodecVideo::ProRes => Some("(prores|apch|apcn|ap4h|ap4x)"),
    CodecVideo::Ffv1 => Some("ffv1"),
  }
}

fn filtro_codec_audio_ytdlp(codec: CodecAudio) -> Option<&'static str> {
  match codec {
    CodecAudio::Original => None,
    CodecAudio::Aac => Some("(mp4a|aac)"),
    CodecAudio::Mp3 => Some("mp3"),
    CodecAudio::Opus => Some("opus"),
    CodecAudio::Vorbis => Some("vorbis"),
    CodecAudio::Flac => Some("flac"),
    CodecAudio::Wav => Some("pcm_"),
    CodecAudio::Alac => Some("alac"),
  }
}

/// Remove acentos e caracteres proibidos em nomes de arquivo, fiel a `SemAcento`.
pub fn sem_acento(s: &str) -> String {
  const DE: [char; 14] = [
    'á', 'à', 'ã', 'â', 'ä', 'é', 'è', 'ê', 'ë', 'í', 'ì', 'î', 'ï', 'ó',
  ];
  const PARA: [char; 14] = [
    'a', 'a', 'a', 'a', 'a', 'e', 'e', 'e', 'e', 'i', 'i', 'i', 'i', 'o',
  ];
  let mut out = String::new();
  let mut ultimo_underscore = false;
  for c in s.chars() {
    let c = DE
      .iter()
      .position(|d| *d == c)
      .map(|i| PARA[i])
      .unwrap_or(c);
    let c = match c {
      'ò' | 'õ' | 'ô' | 'ö' => 'o',
      'ú' | 'ù' | 'û' | 'ü' => 'u',
      'ç' => 'c',
      'ñ' => 'n',
      'Á' | 'À' | 'Ã' | 'Â' | 'Ä' => 'A',
      'É' | 'È' | 'Ê' | 'Ë' => 'E',
      'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
      'Ó' | 'Ò' | 'Õ' | 'Ô' | 'Ö' => 'O',
      'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
      'Ç' => 'C',
      'Ñ' => 'N',
      _ => c,
    };
    if c.is_ascii_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_' | '(' | ')') {
      if c == '_' && ultimo_underscore {
        continue;
      }
      ultimo_underscore = c == '_';
      out.push(c);
    }
  }
  out.trim().to_string()
}

fn chrono_timestamp() -> String {
  use std::time::{SystemTime, UNIX_EPOCH};
  let secs = SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map(|d| d.as_secs())
    .unwrap_or(0);
  format!("synapse_{secs}")
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn monta_ytdlp_base() {
    let mut o = DownloadOpcoes {
      url: "https://youtube.com/watch?v=abc".into(),
      pasta: PathBuf::from("/tmp/saida"),
      ..Default::default()
    };
    o.harmonizar();
    let args = o.montar_ytdlp(
      &["--cookies-from-browser".into(), "firefox".into()],
      None,
      true,
    );
    assert!(args.contains(&"--newline".to_string()));
    assert!(args.contains(&"--cookies-from-browser".to_string()));
    assert!(args.contains(&"bestvideo+bestaudio/best".to_string()));
    assert_eq!(args.last().unwrap(), "https://youtube.com/watch?v=abc");
  }

  #[test]
  fn ytdlp_only_filters_source_video_and_audio_formats() {
    let mut o = DownloadOpcoes {
      metodo: MetodoDownload::YtDlp,
      container: Container::Mp4,
      codec_video: CodecVideo::H264,
      codec_audio: CodecAudio::Aac,
      resolucao: EscolhaResolucao::Predefinida,
      indice_res: 4,
      ..Default::default()
    };
    o.harmonizar();
    assert_eq!(
      o.seletor_formato(),
      "bestvideo[height<=720][vcodec~='^avc1']+bestaudio[acodec~='^(mp4a|aac)']/best[height<=720][vcodec~='^avc1'][acodec~='^(mp4a|aac)']"
    );
  }

  #[test]
  fn yt_dlp_audio_selects_a_native_codec_container_pair() {
    let mut o = DownloadOpcoes {
      metodo: MetodoDownload::YtDlp,
      modo_conteudo: ModoConteudo::Audio,
      container: Container::Mkv,
      codec_audio: CodecAudio::Aac,
      ..Default::default()
    };
    o.harmonizar();
    assert_eq!(o.container, Container::M4a);
    assert_eq!(
      o.seletor_formato(),
      "bestaudio[ext=m4a][acodec~='^(mp4a|aac)']"
    );
  }

  #[test]
  fn audio_codec_choices_follow_the_selected_video_container() {
    let o = DownloadOpcoes {
      container: Container::Mov,
      codec_video: CodecVideo::H264,
      codec_audio: CodecAudio::Aac,
      ..Default::default()
    };
    let disponiveis = o.codecs_audio_disponiveis();
    assert!(disponiveis.contains(&CodecAudio::Aac));
    assert!(!disponiveis.contains(&CodecAudio::Opus));
  }

  #[test]
  fn harmonizacao_respeita_compatibilidade() {
    let mut o = DownloadOpcoes {
      container: Container::WebM,
      codec_video: CodecVideo::H264,
      ..Default::default()
    };
    o.harmonizar();
    assert_eq!(o.codec_video, CodecVideo::Original);
  }

  #[test]
  fn resolucao_personalizada_permanece_e_ajusta_codec_e_dimensoes() {
    let mut o = DownloadOpcoes {
      resolucao: EscolhaResolucao::Personalizada,
      largura: 1081,
      altura: 1081,
      ..Default::default()
    };
    o.harmonizar();
    assert_eq!(o.resolucao, EscolhaResolucao::Personalizada);
    assert_eq!(o.codec_video, CodecVideo::H264);
    assert_eq!((o.largura, o.altura), (1080, 1080));
  }

  #[test]
  fn sem_acento_limpa_nome() {
    assert_eq!(sem_acento("Vídeo de Ação — RE4"), "Video de Acao  RE4");
  }

  #[test]
  fn perfil_editor_usa_parametros_exatos_do_perfil() {
    let mut o = DownloadOpcoes {
      metodo: MetodoDownload::PerfilEditor,
      perfil_editor: 0, // DaVinci Resolve (Free)
      perfil_formato: 0, // DNxHR HQ em MOV
      perfil_audio: 0,   // PCM 16-bit
      ..Default::default()
    };
    o.harmonizar();
    assert!(o.exige_ffmpeg());
    assert!(o.modo_perfil());
    assert_eq!(o.extensao_final(), "mov");
    assert_eq!(o.perfil_editor_nome(), "DaVinci Resolve (Free)");
    let args = o.montar_ffmpeg(Path::new("entrada.mkv"), Path::new("saida.mov"));
    assert!(args.windows(3).any(|w| w == ["-c:v", "dnxhd", "-profile:v"]));
    assert!(args.windows(2).any(|w| w == ["-c:a", "pcm_s16le"]));
    assert_eq!(args.last().unwrap(), "saida.mov");
  }

  #[test]
  fn perfil_editor_separa_edicao_gratuita_de_licenca_paga() {
    let free = video_proc::perfis()
      .into_iter()
      .find(|p| p.id == "davinci_free")
      .unwrap();
    let studio = video_proc::perfis()
      .into_iter()
      .find(|p| p.id == "davinci_studio")
      .unwrap();
    assert!(!free.formatos.iter().any(|f| f.ext == ".mp4"));
    assert!(!free
      .formatos
      .iter()
      .any(|f| f.audios.iter().any(|a| a.ext == "mp3")));
    assert!(studio.formatos.iter().any(|f| f.ext == ".mp4"));
    assert!(studio
      .formatos
      .iter()
      .any(|f| f.audios.iter().any(|a| a.ext == "mp3")));
  }

  #[test]
  fn perfil_editor_audio_only_usa_extensao_da_opcao_de_audio() {
    let perfis = video_proc::perfis();
    let f_idx = perfis[1].formatos.len() - 1; // Somente áudio
    let audio_wav = perfis[1].formatos[f_idx]
      .audios
      .iter()
      .position(|a| a.ext == "wav")
      .unwrap();
    let mut o = DownloadOpcoes {
      metodo: MetodoDownload::PerfilEditor,
      perfil_editor: 1, // DaVinci Resolve (Studio)
      perfil_formato: f_idx,
      perfil_audio: audio_wav,
      ..Default::default()
    };
    o.harmonizar();
    assert_eq!(o.modo_conteudo, ModoConteudo::Audio);
    assert_eq!(o.extensao_final(), "wav");
    let args = o.montar_ffmpeg(Path::new("entrada.mkv"), Path::new("saida.wav"));
    assert!(args.contains(&"-vn".to_string()));
    assert!(args.windows(2).any(|w| w == ["-c:a", "pcm_s16le"]));
  }
}
