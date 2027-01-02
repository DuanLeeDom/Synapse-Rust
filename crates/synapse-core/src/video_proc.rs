//! Perfis de editores e conversão local (`uperfiseditores.pas` + `uvideoproc.pas`).

use std::path::Path;

use crate::catalog::{CodecAudio, CodecVideo, Container};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum CapaPerfil {
  DnxHr = 0,
  ProRes = 1,
  Mjpeg = 2,
  H264 = 3,
  H265 = 4,
  Av1 = 5,
  Vp9 = 6,
  Mpeg2 = 7,
  CineForm = 8,
}

#[derive(Debug, Clone)]
pub struct OpcaoAudio {
  pub caption: &'static str,
  pub params: &'static str,
  pub ext: &'static str,
}

#[derive(Debug, Clone)]
pub struct FormatoPerfil {
  pub caption: &'static str,
  pub video_params: &'static str,
  pub ext: &'static str,
  pub merge_format: &'static str,
  pub somente_audio: bool,
  pub audios: Vec<OpcaoAudio>,
}

#[derive(Debug, Clone)]
pub struct PerfilEdicao {
  pub id: &'static str,
  pub nome: &'static str,
  pub alias: &'static str,
  pub imagem: i32,
  pub is_studio: bool,
  pub editavel: bool,
  pub obs: &'static str,
  pub caps: &'static [CapaPerfil],
  pub destino_cont: Container,
  pub destino_codec: CodecVideo,
  pub audio_caps: &'static [CodecAudio],
  pub formatos: Vec<FormatoPerfil>,
}

/// `AUDIO_SUBOPCOES[0..15]`: (Exts, Codec, Caption, Params)
const AUDIO_SUBOPCOES: [(&str, CodecAudio, &str, &str); 16] = [
  (
    "mov;mkv",
    CodecAudio::Wav,
    "PCM 16-bit (taxa original)",
    "-c:a pcm_s16le",
  ),
  (
    "mov;mkv",
    CodecAudio::Wav,
    "PCM 24-bit (taxa original)",
    "-c:a pcm_s24le",
  ),
  (
    "mov;mkv",
    CodecAudio::Wav,
    "PCM 32-bit (taxa original)",
    "-c:a pcm_s32le",
  ),
  (
    "mov;mkv",
    CodecAudio::Flac,
    "PCM 24-bit (FLAC->PCM .mov)",
    "-c:a pcm_s24le",
  ),
  (
    "mov;mkv",
    CodecAudio::Aac,
    "AAC 320k / 48kHz",
    "-c:a aac -b:a 320k -ar 48000",
  ),
  (
    "mov;mkv",
    CodecAudio::Mp3,
    "MP3 320k / 48kHz",
    "-c:a libmp3lame -b:a 320k -ar 48000",
  ),
  (
    "mov;mkv",
    CodecAudio::Opus,
    "Opus 192k / 48kHz",
    "-c:a libopus -b:a 192k -vbr on -ar 48000",
  ),
  (
    "mp4",
    CodecAudio::Wav,
    "PCM 16-bit (taxa original)",
    "-c:a pcm_s16le",
  ),
  (
    "mp4",
    CodecAudio::Wav,
    "PCM 24-bit (taxa original)",
    "-c:a pcm_s24le",
  ),
  (
    "mp4",
    CodecAudio::Aac,
    "AAC 320k / 48kHz",
    "-c:a aac -b:a 320k -ar 48000",
  ),
  (
    "mp4",
    CodecAudio::Mp3,
    "MP3 320k / 48kHz",
    "-c:a libmp3lame -b:a 320k -ar 48000",
  ),
  (
    "mp4",
    CodecAudio::Flac,
    "FLAC (taxa original)",
    "-c:a flac -strict experimental",
  ),
  (
    "mpg",
    CodecAudio::Original,
    "MP2 320k / 48kHz",
    "-c:a mp2 -b:a 320k -ar 48000",
  ),
  (
    "mpg",
    CodecAudio::Wav,
    "PCM 16-bit (taxa original)",
    "-c:a pcm_s16le",
  ),
  (
    "mpg",
    CodecAudio::Aac,
    "AAC 256k / 48kHz",
    "-c:a aac -b:a 256k -ar 48000",
  ),
  (
    "webm",
    CodecAudio::Opus,
    "Opus 192k / 48kHz",
    "-c:a libopus -b:a 192k -vbr on -ar 48000",
  ),
];

/// `AUDIO_ENTREGA`, indexado pelo ordinal de `TCodecAudio`.
const AUDIO_ENTREGA: [(&str, &str, &str); 8] = [
  ("WAV (PCM 16-bit)", "-c:a pcm_s16le", "wav"),
  ("AAC 320k / 48kHz", "-c:a aac -b:a 320k -ar 48000", "m4a"),
  (
    "MP3 320k / 48kHz",
    "-c:a libmp3lame -b:a 320k -ar 48000",
    "mp3",
  ),
  (
    "Opus 192k / 48kHz",
    "-c:a libopus -b:a 192k -vbr on -ar 48000",
    "opus",
  ),
  ("Vorbis (OGG) q6", "-c:a libvorbis -q:a 6", "ogg"),
  (
    "FLAC (taxa original)",
    "-c:a flac -strict experimental",
    "flac",
  ),
  ("WAV (PCM 16-bit)", "-c:a pcm_s16le", "wav"),
  ("ALAC (M4A)", "-c:a alac", "m4a"),
];

fn ext_na_lista(lista: &str, ext: &str) -> bool {
  let ext = ext.trim_start_matches('.').to_ascii_lowercase();
  lista
    .split(';')
    .map(str::trim)
    .any(|item| item.eq_ignore_ascii_case(&ext))
}

fn aceita_audio_caps(codec: CodecAudio, caps: &[CodecAudio]) -> bool {
  codec == CodecAudio::Original || caps.is_empty() || caps.contains(&codec)
}

fn variantes_audio_do_ext(ext: &str, caps: &[CodecAudio]) -> Vec<OpcaoAudio> {
  let out: Vec<OpcaoAudio> = AUDIO_SUBOPCOES
    .iter()
    .filter(|(exts, codec, _, _)| ext_na_lista(exts, ext) && aceita_audio_caps(*codec, caps))
    .map(|(_, _, caption, params)| OpcaoAudio {
      caption,
      params,
      ext: "",
    })
    .collect();
  if out.is_empty() && !caps.is_empty() {
    return variantes_audio_do_ext(ext, &[]);
  }
  out
}

fn variantes_audio_entrega(caps: &[CodecAudio]) -> Vec<OpcaoAudio> {
  (1..=7)
    .filter_map(CodecAudio::from_index)
    .filter(|c| caps.is_empty() || caps.contains(c))
    .map(|c| {
      let (caption, params, ext) = AUDIO_ENTREGA[c as usize];
      OpcaoAudio {
        caption,
        params,
        ext,
      }
    })
    .collect()
}

fn opcao_formato(
  caption: &'static str,
  video_params: &'static str,
  ext: &'static str,
  merge_format: &'static str,
  audio_caps: &[CodecAudio],
) -> FormatoPerfil {
  FormatoPerfil {
    caption,
    video_params,
    ext,
    merge_format,
    somente_audio: false,
    audios: variantes_audio_do_ext(ext.trim_start_matches('.'), audio_caps),
  }
}

fn gerar_formatos(perf: &PerfilEdicao) -> Vec<FormatoPerfil> {
  use CapaPerfil as CP;
  let caps = perf.caps;
  let ac = perf.audio_caps;
  let mut f = Vec::new();

  if caps.contains(&CP::DnxHr) {
    f.push(opcao_formato(
      "DNxHR HQ  — Master 8-bit .MOV",
      "-c:v dnxhd -profile:v dnxhr_hq -pix_fmt yuv422p",
      ".mov",
      "mkv",
      ac,
    ));
    f.push(opcao_formato(
      "DNxHR HQX — Master 10-bit .MOV",
      "-c:v dnxhd -profile:v dnxhr_hqx -pix_fmt yuv422p10le",
      ".mov",
      "mkv",
      ac,
    ));
    f.push(opcao_formato(
      "DNxHR LB  — Proxy Leve .MOV",
      "-c:v dnxhd -profile:v dnxhr_lb -pix_fmt yuv422p",
      ".mov",
      "mkv",
      ac,
    ));
  }
  if caps.contains(&CP::ProRes) && perf.is_studio {
    f.push(opcao_formato(
      "ProRes 4444 — 12-bit Alpha .MOV",
      "-c:v prores_ks -profile:v 4 -vendor apl0 -pix_fmt yuva444p10le",
      ".mov",
      "mkv",
      ac,
    ));
  }
  if caps.contains(&CP::ProRes) {
    f.push(opcao_formato(
      "ProRes 422 HQ — 10-bit .MOV",
      "-c:v prores_ks -profile:v 3 -vendor apl0 -pix_fmt yuv422p10le",
      ".mov",
      "mkv",
      ac,
    ));
    f.push(opcao_formato(
      "ProRes 422 LT — Econômico .MOV",
      "-c:v prores_ks -profile:v 1 -vendor apl0 -pix_fmt yuv422p",
      ".mov",
      "mkv",
      ac,
    ));
  }
  if caps.contains(&CP::Mjpeg) {
    f.push(opcao_formato(
      "MJPEG — Proxy Rápido .MOV",
      "-c:v mjpeg -q:v 2 -pix_fmt yuvj422p",
      ".mov",
      "mkv",
      ac,
    ));
  }
  if caps.contains(&CP::H264) {
    f.push(opcao_formato(
      "H.264 — Alta Compatibilidade .MP4",
      "-c:v libx264 -crf 18 -preset slow -pix_fmt yuv420p",
      ".mp4",
      "mp4",
      ac,
    ));
  }
  if caps.contains(&CP::H265) {
    f.push(opcao_formato(
      "H.265 / HEVC — Alta Compressão .MP4",
      "-c:v libx265 -crf 18 -preset slow -pix_fmt yuv420p",
      ".mp4",
      "mp4",
      ac,
    ));
  }
  if caps.contains(&CP::Av1) {
    let caption = if perf.is_studio {
      "AV1 — Máxima Compressão .MP4"
    } else {
      "AV1 — Compacto .MP4"
    };
    f.push(opcao_formato(
      caption,
      "-c:v libaom-av1 -crf 25 -b:v 0 -cpu-used 5 -pix_fmt yuv420p -strict experimental",
      ".mp4",
      "mp4",
      ac,
    ));
  }
  if caps.contains(&CP::Vp9) {
    f.push(opcao_formato(
      "VP9 — Open Source .WEBM",
      "-c:v libvpx-vp9 -crf 18 -b:v 0 -quality good -speed 2 -row-mt 1 -pix_fmt yuv420p",
      ".webm",
      "webm",
      ac,
    ));
  }
  if caps.contains(&CP::Mpeg2) {
    f.push(opcao_formato(
      "MPEG-2 — Broadcast .MPG",
      "-c:v mpeg2video -q:v 2 -pix_fmt yuv420p",
      ".mpg",
      "mpg",
      ac,
    ));
  }
  if caps.contains(&CP::CineForm) {
    f.push(opcao_formato(
      "CineForm — GoPro .MOV",
      "-c:v cfhd -quality film3+ -pix_fmt yuv422p10",
      ".mov",
      "mkv",
      ac,
    ));
  }
  f.push(FormatoPerfil {
    caption: "Somente Áudio",
    video_params: "-vn",
    ext: ".wav",
    merge_format: "mkv",
    somente_audio: true,
    audios: variantes_audio_entrega(ac),
  });
  f
}

use CapaPerfil as CP;

/// Edições gratuitas de editores comerciais no Linux não incluem codecs/contêineres
/// sujeitos a royalties (H.264/MP4 e MP3); permanecem apenas formatos abertos em MOV.
const P_DNX: &[CP] = &[CP::DnxHr, CP::ProRes, CP::Mjpeg];
const P_STUDIO: &[CP] = &[
  CP::DnxHr,
  CP::ProRes,
  CP::Mjpeg,
  CP::H264,
  CP::H265,
  CP::Av1,
  CP::Vp9,
  CP::Mpeg2,
  CP::CineForm,
];
const P_PREMIERE: &[CP] = &[
  CP::DnxHr,
  CP::ProRes,
  CP::Mjpeg,
  CP::CineForm,
  CP::H264,
  CP::H265,
  CP::Av1,
  CP::Mpeg2,
];
const P_KDEN: &[CP] = &[CP::H264, CP::Av1, CP::Vp9, CP::Mjpeg];
const P_SHOT: &[CP] = &[CP::H264, CP::H265, CP::Av1, CP::Vp9, CP::Mjpeg];
const P_LWF: &[CP] = &[CP::DnxHr, CP::Mjpeg];
const P_LW: &[CP] = &[
  CP::DnxHr,
  CP::ProRes,
  CP::H264,
  CP::H265,
  CP::Mjpeg,
  CP::Av1,
];
const P_CIN: &[CP] = &[CP::Mjpeg, CP::Av1, CP::Vp9];

/// Sem MP3: a codificação MP3 exige licença/royalties nas edições gratuitas no Linux.
const AC_FREE: &[CodecAudio] = &[CodecAudio::Wav, CodecAudio::Aac];
const AC_PCM: &[CodecAudio] = &[CodecAudio::Wav, CodecAudio::Aac, CodecAudio::Mp3];
const AC_STUDIO: &[CodecAudio] = &[
  CodecAudio::Wav,
  CodecAudio::Aac,
  CodecAudio::Mp3,
  CodecAudio::Flac,
];
const AC_PERS: &[CodecAudio] = &[
  CodecAudio::Wav,
  CodecAudio::Aac,
  CodecAudio::Mp3,
  CodecAudio::Flac,
  CodecAudio::Opus,
];

/// 14 perfis na ordem exata de `TGerenciadorPerfis.Construir`.
/// Índices 0..11 são os 12 editores (`TotalEditores`).
pub fn perfis() -> Vec<PerfilEdicao> {
  const OBS_PRORES: &str = "ProRes em MOV, o codec de edicao que o Resolve abre sem conversao.";
  const OBS_PREMIERE: &str =
    "ProRes, DNxHR, CineForm e MJPEG em MOV; H.264/H.265/AV1 em MP4; MPEG-2 em MPG.";
  const OBS_LEVE: &str = "H.264 em MP4, o par mais leve para linha do tempo.";
  const OBS_LW: &str = "ProRes em MOV, intermediario que o Lightworks importa bem.";
  const OBS_CIN: &str = "H.264 em MKV: container aberto e tolerante a codecs.";

  type PerfilDef = (
    &'static str,
    &'static str,
    &'static str,
    i32,
    bool,
    bool,
    &'static str,
    &'static [CapaPerfil],
    Container,
    CodecVideo,
    &'static [CodecAudio],
  );
  let defs: [PerfilDef; 14] = [
    (
      "davinci_free",
      "DaVinci Resolve (Free)",
      "DaVinci Resolve",
      0,
      false,
      true,
      OBS_PRORES,
      P_DNX,
      Container::Mov,
      CodecVideo::ProRes,
      AC_FREE,
    ),
    (
      "davinci_studio",
      "DaVinci Resolve (Studio)",
      "DaVinci Resolve",
      0,
      true,
      true,
      OBS_PRORES,
      P_STUDIO,
      Container::Mov,
      CodecVideo::ProRes,
      AC_STUDIO,
    ),
    (
      "premiere_pro",
      "Premiere Pro",
      "Premiere Pro",
      7,
      false,
      true,
      OBS_PREMIERE,
      P_PREMIERE,
      Container::Mov,
      CodecVideo::ProRes,
      AC_PCM,
    ),
    (
      "filmcraft",
      "FilmCraft",
      "FilmCraft",
      8,
      false,
      true,
      OBS_PREMIERE,
      P_PREMIERE,
      Container::Mov,
      CodecVideo::ProRes,
      AC_PCM,
    ),
    (
      "kdenlive",
      "Kdenlive",
      "Kdenlive",
      1,
      false,
      true,
      OBS_LEVE,
      P_KDEN,
      Container::Mp4,
      CodecVideo::H264,
      &[],
    ),
    (
      "shotcut",
      "Shotcut",
      "Shotcut",
      2,
      false,
      true,
      OBS_LEVE,
      P_SHOT,
      Container::Mp4,
      CodecVideo::H264,
      &[],
    ),
    (
      "openshot",
      "OpenShot",
      "OpenShot",
      3,
      false,
      true,
      OBS_LEVE,
      P_KDEN,
      Container::Mp4,
      CodecVideo::H264,
      &[],
    ),
    (
      "lightworks_free",
      "Lightworks (Free)",
      "Lightworks Free",
      4,
      false,
      true,
      OBS_LW,
      P_LWF,
      Container::Mov,
      CodecVideo::ProRes,
      AC_FREE,
    ),
    (
      "lightworks",
      "Lightworks",
      "Lightworks",
      4,
      true,
      true,
      OBS_LW,
      P_LW,
      Container::Mov,
      CodecVideo::ProRes,
      AC_PCM,
    ),
    (
      "flowblade",
      "Flowblade",
      "Flowblade",
      5,
      false,
      true,
      OBS_LEVE,
      P_KDEN,
      Container::Mp4,
      CodecVideo::H264,
      &[],
    ),
    (
      "cinelerra",
      "Cinelerra",
      "Cinelerra",
      6,
      false,
      true,
      OBS_CIN,
      P_CIN,
      Container::Mkv,
      CodecVideo::H264,
      &[],
    ),
    (
      "personalizado",
      "Personalizado",
      "",
      -1,
      false,
      true,
      "Usa exatamente o que estiver selecionado abaixo.",
      P_STUDIO,
      Container::Mkv,
      CodecVideo::Original,
      AC_PERS,
    ),
    (
      "arquivo",
      "Arquivo / guarda",
      "Arquivo",
      -1,
      false,
      false,
      "H.264 em MKV, bom equilibrio entre tamanho e compatibilidade.",
      &[],
      Container::Mkv,
      CodecVideo::H264,
      &[],
    ),
    (
      "web",
      "Web / compartilhar",
      "Web",
      -1,
      false,
      false,
      "H.264 em MP4, pronto para navegador e redes sociais.",
      &[],
      Container::Mp4,
      CodecVideo::H264,
      &[],
    ),
  ];

  defs
    .into_iter()
    .map(
      |(
        id,
        nome,
        alias,
        imagem,
        is_studio,
        editavel,
        obs,
        caps,
        destino_cont,
        destino_codec,
        audio_caps,
      )| {
        let mut p = PerfilEdicao {
          id,
          nome,
          alias,
          imagem,
          is_studio,
          editavel,
          obs,
          caps,
          destino_cont,
          destino_codec,
          audio_caps,
          formatos: Vec::new(),
        };
        p.formatos = gerar_formatos(&p);
        p
      },
    )
    .collect()
}

pub fn total_editores() -> usize {
  12
}

/// Opções do Video Processor local (`uvideoproc.pas`).
#[derive(Debug, Clone)]
pub struct OpcoesVideo {
  pub container: Container,
  pub codec_video: CodecVideo,
  pub codec_audio: CodecAudio,
  pub qualidade_video: i32,
  pub taxa_bits_video: i32,
  pub usar_taxa_bits: bool,
  pub preset_video: String,
  pub pixel_format: String,
  pub qualidade_audio: i32,
  pub largura: i32,
  pub altura: i32,
  pub fps: i32,
  pub somente_audio: bool,
  pub track_audio_unica: bool,
}

impl Default for OpcoesVideo {
  fn default() -> Self {
    Self {
      container: Container::Mkv,
      codec_video: CodecVideo::Original,
      codec_audio: CodecAudio::Original,
      qualidade_video: 23,
      taxa_bits_video: 8000,
      usar_taxa_bits: false,
      preset_video: String::new(),
      pixel_format: String::new(),
      qualidade_audio: 192,
      largura: 0,
      altura: 0,
      fps: 0,
      somente_audio: false,
      track_audio_unica: false,
    }
  }
}

impl OpcoesVideo {
  pub fn montar_ffmpeg(&self, entrada: &Path, saida: &Path, duracao: Option<f64>) -> Vec<String> {
    let mut args = vec![
      "-y".into(),
      "-hide_banner".into(),
      "-loglevel".into(),
      "error".into(),
      "-progress".into(),
      "pipe:1".into(),
      "-i".into(),
      entrada.to_string_lossy().into_owned(),
    ];
    if self.somente_audio {
      args.push("-vn".into());
    } else {
      args.push("-map".into());
      args.push("0:v:0".into());
    }
    if self.track_audio_unica {
      args.push("-filter_complex".into());
      args.push("[0:a]amix=inputs=1:duration=longest[aout]".into());
      args.push("-map".into());
      args.push("[aout]".into());
    } else {
      args.push("-map".into());
      args.push("0:a?".into());
    }
    args.push("-sn".into());
    args.push("-dn".into());

    if !self.somente_audio {
      let cv = crate::catalog::codec_video(self.codec_video);
      args.push("-c:v".into());
      args.push(cv.encoder.into());
      if cv.encoder != "copy" {
        if self.usar_taxa_bits && cv.aceita_taxa_bits {
          args.push("-b:v".into());
          args.push(format!("{}k", self.taxa_bits_video));
        } else {
          match cv.controle {
            crate::catalog::ControleVideo::Crf => {
              args.push("-crf".into());
              args.push(self.qualidade_video.to_string());
              if cv.exige_bzero {
                args.push("-b:v".into());
                args.push("0".into());
              }
            }
            crate::catalog::ControleVideo::QScale => {
              args.push("-q:v".into());
              args.push(self.qualidade_video.to_string());
            }
            crate::catalog::ControleVideo::Perfil => {
              args.push("-profile:v".into());
              args.push(self.qualidade_video.to_string());
            }
            crate::catalog::ControleVideo::Compressao => {
              args.push("-level".into());
              args.push(self.qualidade_video.to_string());
            }
            crate::catalog::ControleVideo::SemControle => {}
          }
        }
        if !self.preset_video.is_empty() {
          args.push("-preset".into());
          args.push(self.preset_video.clone());
        }
      }
      let mut filtros = Vec::new();
      if self.largura > 0 && self.altura > 0 {
        filtros.push(format!("scale={}:{}", self.largura, self.altura));
      }
      if self.fps > 0 {
        filtros.push(format!("fps={}", self.fps));
      }
      if !filtros.is_empty() {
        args.push("-vf".into());
        args.push(filtros.join(","));
      }
      if !self.pixel_format.is_empty() {
        args.push("-pix_fmt".into());
        args.push(self.pixel_format.clone());
      }
    }

    let ca = crate::catalog::codec_audio(self.codec_audio);
    args.push("-c:a".into());
    args.push(ca.encoder.into());
    if ca.encoder != "copy" {
      match ca.controle {
        crate::catalog::ControleAudio::Bitrate => {
          args.push("-b:a".into());
          args.push(format!("{}k", self.qualidade_audio));
        }
        crate::catalog::ControleAudio::Compressao => {
          args.push("-compression_level".into());
          args.push(self.qualidade_audio.to_string());
        }
        crate::catalog::ControleAudio::Qualidade => {
          args.push("-q:a".into());
          args.push(self.qualidade_audio.to_string());
        }
        crate::catalog::ControleAudio::SemControle => {}
      }
    }
    if matches!(self.codec_audio, CodecAudio::Aac | CodecAudio::Alac) {
      args.push("-movflags".into());
      args.push("+faststart".into());
    }
    let _ = duracao;
    args.push(saida.to_string_lossy().into_owned());
    args
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn total_de_perfis_e_editores() {
    let p = perfis();
    assert_eq!(p.len(), 14);
    assert_eq!(p.iter().filter(|x| x.editavel).count(), 12);
    assert_eq!(total_editores(), 12);
  }

  #[test]
  fn perfil_davinci_free_gera_formatos_esperados() {
    let p = perfis();
    let df = &p[0];
    assert_eq!(df.formatos.len(), 7);
    assert_eq!(df.formatos[0].caption, "DNxHR HQ  — Master 8-bit .MOV");
    assert_eq!(df.formatos.last().unwrap().caption, "Somente Áudio");
    assert_eq!(df.formatos[0].audios.len(), 4);
  }

  #[test]
  fn edicoes_gratuitas_comerciais_nao_oferecem_mp4_ni_mp3() {
    let p = perfis();
    for id in ["davinci_free", "lightworks_free"] {
      let free = p.iter().find(|x| x.id == id).unwrap();
      assert!(!free.formatos.iter().any(|f| f.ext == ".mp4"));
      assert!(!free.formatos.iter().any(|f| {
        f.audios
          .iter()
          .any(|a| a.params.contains("libmp3lame") || a.ext == "mp3")
      }));
    }
    for id in ["davinci_studio", "lightworks"] {
      let pago = p.iter().find(|x| x.id == id).unwrap();
      assert!(pago.formatos.iter().any(|f| f.ext == ".mp4"));
      assert!(pago.formatos.iter().any(|f| {
        f.audios
          .iter()
          .any(|a| a.params.contains("libmp3lame") || a.ext == "mp3")
      }));
    }
  }
}
