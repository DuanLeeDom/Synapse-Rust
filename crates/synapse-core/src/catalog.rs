//! Catálogo de compatibilidade medido (`udownloadcatalog.pas`).
//! Fonte única de verdade para Download Service e Video Processor.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ControleVideo {
  SemControle = 0,
  Crf = 1,
  QScale = 2,
  Perfil = 3,
  Compressao = 4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ControleAudio {
  SemControle = 0,
  Bitrate = 1,
  Qualidade = 2,
  Compressao = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CodecVideo {
  Original = 0,
  H264 = 1,
  H265 = 2,
  Vp9 = 3,
  Av1 = 4,
  Mjpeg = 5,
  ProRes = 6,
  Ffv1 = 7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CodecAudio {
  Original = 0,
  Aac = 1,
  Mp3 = 2,
  Opus = 3,
  Vorbis = 4,
  Flac = 5,
  Wav = 6,
  Alac = 7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Container {
  Mp4 = 0,
  Mkv = 1,
  WebM = 2,
  Mov = 3,
  Avi = 4,
  Mp3 = 5,
  M4a = 6,
  Wav = 7,
  Flac = 8,
  Opus = 9,
  Ogg = 10,
}

#[derive(Debug, Clone, Copy)]
pub struct InfoContainer {
  pub rotulo: &'static str,
  pub extensao: &'static str,
  pub somente_audio: bool,
  pub aceita_video: &'static [CodecVideo],
  pub aceita_audio: &'static [CodecAudio],
}

#[derive(Debug, Clone, Copy)]
pub struct InfoCodecVideo {
  pub rotulo: &'static str,
  pub encoder: &'static str,
  pub controle: ControleVideo,
  pub q_min: i32,
  pub q_max: i32,
  pub q_padrao: i32,
  pub q_menor_melhor: bool,
  pub exige_bzero: bool,
  pub aceita_taxa_bits: bool,
  pub tb_min: i32,
  pub tb_max: i32,
  pub tb_padrao: i32,
  pub presets: &'static str,
  pub obs: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct InfoCodecAudio {
  pub rotulo: &'static str,
  pub encoder: &'static str,
  pub controle: ControleAudio,
  pub q_min: i32,
  pub q_max: i32,
  pub q_padrao: i32,
  pub q_menor_melhor: bool,
  pub obs: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct Resolucao {
  pub altura: i32,
  pub rotulo: &'static str,
  pub formato: &'static str,
  pub escala_ff: &'static str,
}

use CodecAudio as CA;
use CodecVideo as CV;

pub const CONTAINERS: [InfoContainer; 11] = [
  InfoContainer {
    rotulo: "MP4",
    extensao: "mp4",
    somente_audio: false,
    aceita_video: &[
      CV::Original,
      CV::H264,
      CV::H265,
      CV::Vp9,
      CV::Av1,
      CV::Mjpeg,
      CV::Ffv1,
    ],
    aceita_audio: &[
      CA::Original,
      CA::Aac,
      CA::Mp3,
      CA::Opus,
      CA::Vorbis,
      CA::Flac,
    ],
  },
  InfoContainer {
    rotulo: "MKV",
    extensao: "mkv",
    somente_audio: false,
    aceita_video: &[
      CV::Original,
      CV::H264,
      CV::H265,
      CV::Vp9,
      CV::Av1,
      CV::Mjpeg,
      CV::ProRes,
      CV::Ffv1,
    ],
    aceita_audio: &[
      CA::Original,
      CA::Aac,
      CA::Mp3,
      CA::Opus,
      CA::Vorbis,
      CA::Flac,
      CA::Wav,
      CA::Alac,
    ],
  },
  InfoContainer {
    rotulo: "WebM",
    extensao: "webm",
    somente_audio: false,
    aceita_video: &[CV::Original, CV::Vp9, CV::Av1],
    aceita_audio: &[CA::Original, CA::Opus, CA::Vorbis],
  },
  InfoContainer {
    rotulo: "MOV",
    extensao: "mov",
    somente_audio: false,
    aceita_video: &[
      CV::Original,
      CV::H264,
      CV::H265,
      CV::Mjpeg,
      CV::ProRes,
      CV::Ffv1,
    ],
    aceita_audio: &[CA::Original, CA::Aac, CA::Mp3, CA::Vorbis],
  },
  InfoContainer {
    rotulo: "AVI",
    extensao: "avi",
    somente_audio: false,
    aceita_video: &[
      CV::Original,
      CV::H264,
      CV::Vp9,
      CV::Av1,
      CV::Mjpeg,
      CV::Ffv1,
    ],
    aceita_audio: &[CA::Original, CA::Aac, CA::Mp3, CA::Vorbis, CA::Flac],
  },
  InfoContainer {
    rotulo: "MP3",
    extensao: "mp3",
    somente_audio: true,
    aceita_video: &[],
    aceita_audio: &[CA::Mp3],
  },
  InfoContainer {
    rotulo: "M4A",
    extensao: "m4a",
    somente_audio: true,
    aceita_video: &[],
    aceita_audio: &[CA::Aac, CA::Alac],
  },
  InfoContainer {
    rotulo: "WAV",
    extensao: "wav",
    somente_audio: true,
    aceita_video: &[],
    aceita_audio: &[CA::Wav],
  },
  InfoContainer {
    rotulo: "FLAC",
    extensao: "flac",
    somente_audio: true,
    aceita_video: &[],
    aceita_audio: &[CA::Flac],
  },
  InfoContainer {
    rotulo: "Opus",
    extensao: "opus",
    somente_audio: true,
    aceita_video: &[],
    aceita_audio: &[CA::Opus],
  },
  InfoContainer {
    rotulo: "OGG",
    extensao: "ogg",
    somente_audio: true,
    aceita_video: &[],
    aceita_audio: &[CA::Vorbis, CA::Opus],
  },
];

pub const VIDEO_CODECS: [InfoCodecVideo; 8] = [
  InfoCodecVideo {
    rotulo: "Original (sem recodificar)",
    encoder: "copy",
    controle: ControleVideo::SemControle,
    q_min: 0,
    q_max: 0,
    q_padrao: 0,
    q_menor_melhor: false,
    exige_bzero: false,
    aceita_taxa_bits: false,
    tb_min: 0,
    tb_max: 0,
    tb_padrao: 0,
    presets: "",
    obs: "Baixa o stream como o site publicou. Nao e possivel escolher resolucao, fps ou qualidade: o que existe e o que vem.",
  },
  InfoCodecVideo {
    rotulo: "H.264 / AVC",
    encoder: "libx264",
    controle: ControleVideo::Crf,
    q_min: 0,
    q_max: 51,
    q_padrao: 23,
    q_menor_melhor: true,
    exige_bzero: false,
    aceita_taxa_bits: true,
    tb_min: 100,
    tb_max: 20000,
    tb_padrao: 8000,
    presets: "ultrafast;superfast;veryfast;faster;fast;medium;slow;slower;veryslow",
    obs: "CRF 0 e sem perda, 51 e o pior aceitavel. O FFmpeg aceita valores acima de 51 e corrige sozinho, entao o limite da interface existe para nao gravar um numero que nao sera o que o usuario digitou.",
  },
  InfoCodecVideo {
    rotulo: "H.265 / HEVC",
    encoder: "libx265",
    controle: ControleVideo::Crf,
    q_min: 0,
    q_max: 51,
    q_padrao: 26,
    q_menor_melhor: true,
    exige_bzero: false,
    aceita_taxa_bits: true,
    tb_min: 100,
    tb_max: 20000,
    tb_padrao: 5000,
    presets: "ultrafast;superfast;veryfast;faster;fast;medium;slow;slower",
    obs: "Metade do tamanho do H.264 na mesma aparencia. Encodificar e bem mais lento que H.264.",
  },
  InfoCodecVideo {
    rotulo: "VP9",
    encoder: "libvpx-vp9",
    controle: ControleVideo::Crf,
    q_min: 0,
    q_max: 63,
    q_padrao: 31,
    q_menor_melhor: true,
    exige_bzero: true,
    aceita_taxa_bits: false,
    tb_min: 0,
    tb_max: 0,
    tb_padrao: 0,
    presets: "",
    obs: "Faixa de CRF vai ate 63, e nao 51. Sem -b:v 0 o VP9 ignora o CRF e passa a limpar por taxa de bits.",
  },
  InfoCodecVideo {
    rotulo: "AV1",
    encoder: "libsvtav1",
    controle: ControleVideo::Crf,
    q_min: 0,
    q_max: 63,
    q_padrao: 35,
    q_menor_melhor: true,
    exige_bzero: false,
    aceita_taxa_bits: true,
    tb_min: 100,
    tb_max: 20000,
    tb_padrao: 4000,
    presets: "6;8;10;12",
    obs: "O mais compacto dos quatro, e de longe o mais lento de encodificar. Vale para arquivos que ficam parados.",
  },
  InfoCodecVideo {
    rotulo: "MJPEG",
    encoder: "mjpeg",
    controle: ControleVideo::QScale,
    q_min: 2,
    q_max: 31,
    q_padrao: 5,
    q_menor_melhor: true,
    exige_bzero: false,
    aceita_taxa_bits: false,
    tb_min: 0,
    tb_max: 0,
    tb_padrao: 0,
    presets: "",
    obs: "Escala invertida: aqui o numero pequeno e a melhor qualidade. Um JPEG por quadro, entao o arquivo fica muito grande.",
  },
  InfoCodecVideo {
    rotulo: "ProRes",
    encoder: "prores_ks",
    controle: ControleVideo::Perfil,
    q_min: 0,
    q_max: 4,
    q_padrao: 2,
    q_menor_melhor: false,
    exige_bzero: false,
    aceita_taxa_bits: false,
    tb_min: 0,
    tb_max: 0,
    tb_padrao: 0,
    presets: "",
    obs: "Codec de edicao. Nao aceita CRF: o controle e o perfil, que escolhe entre Proxy, LT, 422, HQ e 4444. So entra em MOV e MKV.",
  },
  InfoCodecVideo {
    rotulo: "FFV1",
    encoder: "ffv1",
    controle: ControleVideo::Compressao,
    q_min: 0,
    q_max: 8,
    q_padrao: 3,
    q_menor_melhor: false,
    exige_bzero: false,
    aceita_taxa_bits: false,
    tb_min: 0,
    tb_max: 0,
    tb_padrao: 0,
    presets: "",
    obs: "Sem perda, para guarda. O nivel 3 ja usa compressao suficiente para uso normal e so faz sentido no que for copia literal.",
  },
];

pub const AUDIO_CODECS: [InfoCodecAudio; 8] = [
  InfoCodecAudio {
    rotulo: "Original (sem recodificar)",
    encoder: "copy",
    controle: ControleAudio::SemControle,
    q_min: 0,
    q_max: 0,
    q_padrao: 0,
    q_menor_melhor: false,
    obs: "Baixa o audio como o site publicou. O container final e escolhido pelo proprio site.",
  },
  InfoCodecAudio {
    rotulo: "AAC",
    encoder: "aac",
    controle: ControleAudio::Bitrate,
    q_min: 64,
    q_max: 320,
    q_padrao: 192,
    q_menor_melhor: false,
    obs: "O que o yt-dlp chama de m4a. Cabe em MP4, M4A e MKV.",
  },
  InfoCodecAudio {
    rotulo: "MP3",
    encoder: "libmp3lame",
    controle: ControleAudio::Bitrate,
    q_min: 64,
    q_max: 320,
    q_padrao: 192,
    q_menor_melhor: false,
    obs: "O unico que todo mundo abre, e o unico aqui que aceita VBR.",
  },
  InfoCodecAudio {
    rotulo: "Opus",
    encoder: "libopus",
    controle: ControleAudio::Bitrate,
    q_min: 32,
    q_max: 256,
    q_padrao: 128,
    q_menor_melhor: false,
    obs: "Melhor qualidade por bit do MP3. Nao entra em MOV.",
  },
  InfoCodecAudio {
    rotulo: "Vorbis",
    encoder: "libvorbis",
    controle: ControleAudio::Bitrate,
    q_min: 32,
    q_max: 256,
    q_padrao: 128,
    q_menor_melhor: false,
    obs: "O audio padrao dos arquivos OGG.",
  },
  InfoCodecAudio {
    rotulo: "FLAC",
    encoder: "flac",
    controle: ControleAudio::Compressao,
    q_min: 0,
    q_max: 12,
    q_padrao: 5,
    q_menor_melhor: false,
    obs: "Sem perda. O numero e o nivel de compressao, e nao uma taxa de bits: nao existe \"320k\" para FLAC.",
  },
  InfoCodecAudio {
    rotulo: "WAV",
    encoder: "pcm_s16le",
    controle: ControleAudio::SemControle,
    q_min: 0,
    q_max: 0,
    q_padrao: 0,
    q_menor_melhor: false,
    obs: "Sem compressao nenhuma. Serve para edicao, nao para guardar.",
  },
  InfoCodecAudio {
    rotulo: "ALAC",
    encoder: "alac",
    controle: ControleAudio::SemControle,
    q_min: 0,
    q_max: 0,
    q_padrao: 0,
    q_menor_melhor: false,
    obs: "Sem perda, como o FLAC, e cabe num M4A.",
  },
];

pub const RESOLUCOES: [Resolucao; 9] = [
  Resolucao {
    altura: 144,
    rotulo: "144p",
    formato: "bestvideo[height<=144]+bestaudio/best[height<=144]",
    escala_ff: "-2:144",
  },
  Resolucao {
    altura: 240,
    rotulo: "240p",
    formato: "bestvideo[height<=240]+bestaudio/best[height<=240]",
    escala_ff: "-2:240",
  },
  Resolucao {
    altura: 360,
    rotulo: "360p",
    formato: "bestvideo[height<=360]+bestaudio/best[height<=360]",
    escala_ff: "-2:360",
  },
  Resolucao {
    altura: 480,
    rotulo: "480p",
    formato: "bestvideo[height<=480]+bestaudio/best[height<=480]",
    escala_ff: "-2:480",
  },
  Resolucao {
    altura: 720,
    rotulo: "720p  (HD)",
    formato: "bestvideo[height<=720]+bestaudio/best[height<=720]",
    escala_ff: "-2:720",
  },
  Resolucao {
    altura: 1080,
    rotulo: "1080p (Full HD)",
    formato: "bestvideo[height<=1080]+bestaudio/best[height<=1080]",
    escala_ff: "-2:1080",
  },
  Resolucao {
    altura: 1440,
    rotulo: "1440p (2K)",
    formato: "bestvideo[height<=1440]+bestaudio/best[height<=1440]",
    escala_ff: "-2:1440",
  },
  Resolucao {
    altura: 2160,
    rotulo: "2160p (4K)",
    formato: "bestvideo[height<=2160]+bestaudio/best[height<=2160]",
    escala_ff: "-2:2160",
  },
  Resolucao {
    altura: 4320,
    rotulo: "4320p (8K)",
    formato: "bestvideo[height<=4320]+bestaudio/best[height<=4320]",
    escala_ff: "-2:4320",
  },
];

pub fn container(c: Container) -> InfoContainer {
  CONTAINERS[c as usize]
}

pub fn container_por_rotulo(rotulo: &str) -> Container {
  CONTAINERS
    .iter()
    .position(|c| c.rotulo.eq_ignore_ascii_case(rotulo))
    .and_then(Container::from_index)
    .unwrap_or(Container::Mp4)
}

pub fn codec_video(c: CodecVideo) -> InfoCodecVideo {
  VIDEO_CODECS[c as usize]
}

pub fn codec_audio(c: CodecAudio) -> InfoCodecAudio {
  AUDIO_CODECS[c as usize]
}

pub fn codec_video_por_rotulo(rotulo: &str) -> CodecVideo {
  VIDEO_CODECS
    .iter()
    .position(|c| c.rotulo.eq_ignore_ascii_case(rotulo))
    .and_then(CodecVideo::from_index)
    .unwrap_or(CodecVideo::Original)
}

pub fn codec_audio_por_rotulo(rotulo: &str) -> CodecAudio {
  AUDIO_CODECS
    .iter()
    .position(|c| c.rotulo.eq_ignore_ascii_case(rotulo))
    .and_then(CodecAudio::from_index)
    .unwrap_or(CodecAudio::Original)
}

pub fn resolucao(indice: i32) -> Resolucao {
  let i = indice.clamp(0, (RESOLUCOES.len() - 1) as i32) as usize;
  RESOLUCOES[i]
}

pub fn indice_altura(altura: i32) -> i32 {
  RESOLUCOES
    .iter()
    .position(|r| r.altura == altura)
    .map(|i| i as i32)
    .unwrap_or(-1)
}

pub fn aceita_video(c: Container, codec: CodecVideo) -> bool {
  container(c).aceita_video.contains(&codec)
}

pub fn aceita_audio(c: Container, codec: CodecAudio) -> bool {
  container(c).aceita_audio.contains(&codec)
}

pub fn containers_para_video(codec: CodecVideo) -> Vec<Container> {
  CONTAINERS
    .iter()
    .enumerate()
    .filter(|(_, c)| !c.somente_audio && c.aceita_video.contains(&codec))
    .filter_map(|(i, _)| Container::from_index(i))
    .collect()
}

pub fn containers_para_audio(codec: CodecAudio) -> Vec<Container> {
  CONTAINERS
    .iter()
    .enumerate()
    .filter(|(_, c)| c.aceita_audio.contains(&codec))
    .filter_map(|(i, _)| Container::from_index(i))
    .collect()
}

pub fn faixa_video(codec: CodecVideo) -> Option<(i32, i32, i32)> {
  let info = codec_video(codec);
  match info.controle {
    ControleVideo::Crf | ControleVideo::QScale | ControleVideo::Compressao => {
      Some((info.q_min, info.q_max, info.q_padrao))
    }
    _ => None,
  }
}

pub fn faixa_audio(codec: CodecAudio) -> Option<(i32, i32, i32)> {
  let info = codec_audio(codec);
  match info.controle {
    ControleAudio::Bitrate | ControleAudio::Qualidade | ControleAudio::Compressao => {
      Some((info.q_min, info.q_max, info.q_padrao))
    }
    _ => None,
  }
}

pub fn faixa_taxa_bits_video(codec: CodecVideo) -> Option<(i32, i32, i32)> {
  let info = codec_video(codec);
  info
    .aceita_taxa_bits
    .then_some((info.tb_min, info.tb_max, info.tb_padrao))
}

pub fn presets_video(codec: CodecVideo) -> Vec<&'static str> {
  codec_video(codec)
    .presets
    .split(';')
    .map(str::trim)
    .filter(|s| !s.is_empty())
    .collect()
}

impl CodecVideo {
  pub fn from_index(i: usize) -> Option<Self> {
    match i {
      0 => Some(Self::Original),
      1 => Some(Self::H264),
      2 => Some(Self::H265),
      3 => Some(Self::Vp9),
      4 => Some(Self::Av1),
      5 => Some(Self::Mjpeg),
      6 => Some(Self::ProRes),
      7 => Some(Self::Ffv1),
      _ => None,
    }
  }
  pub fn recodifica(self) -> bool {
    self != Self::Original
  }
}

impl CodecAudio {
  pub fn from_index(i: usize) -> Option<Self> {
    match i {
      0 => Some(Self::Original),
      1 => Some(Self::Aac),
      2 => Some(Self::Mp3),
      3 => Some(Self::Opus),
      4 => Some(Self::Vorbis),
      5 => Some(Self::Flac),
      6 => Some(Self::Wav),
      7 => Some(Self::Alac),
      _ => None,
    }
  }
  pub fn recodifica(self) -> bool {
    self != Self::Original
  }
}

impl Container {
  pub fn from_index(i: usize) -> Option<Self> {
    match i {
      0 => Some(Self::Mp4),
      1 => Some(Self::Mkv),
      2 => Some(Self::WebM),
      3 => Some(Self::Mov),
      4 => Some(Self::Avi),
      5 => Some(Self::Mp3),
      6 => Some(Self::M4a),
      7 => Some(Self::Wav),
      8 => Some(Self::Flac),
      9 => Some(Self::Opus),
      10 => Some(Self::Ogg),
      _ => None,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn compatibilidade_de_containers() {
    assert!(aceita_video(Container::Mkv, CodecVideo::ProRes));
    assert!(!aceita_video(Container::Mp4, CodecVideo::ProRes));
    assert!(aceita_audio(Container::M4a, CodecAudio::Alac));
    assert!(!aceita_audio(Container::Mov, CodecAudio::Opus));
  }

  #[test]
  fn rotulo_e_resolucao() {
    assert_eq!(container_por_rotulo("mkv"), Container::Mkv);
    assert_eq!(resolucao(99).altura, 4320);
    assert_eq!(indice_altura(1080), 5);
    assert_eq!(RESOLUCOES[4].rotulo, "720p  (HD)");
  }

  #[test]
  fn faixas_de_qualidade() {
    assert_eq!(faixa_video(CodecVideo::H264), Some((0, 51, 23)));
    assert_eq!(faixa_video(CodecVideo::ProRes), None);
    assert_eq!(faixa_taxa_bits_video(CodecVideo::Vp9), None);
    assert_eq!(faixa_audio(CodecAudio::Flac), Some((0, 12, 5)));
  }
}
