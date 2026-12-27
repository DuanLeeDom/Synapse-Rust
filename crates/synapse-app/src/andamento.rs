//! Etapa e percentual extraídos da saída do yt-dlp e do FFmpeg.
pub const BAIXANDO: u8 = 1;
pub const FINALIZANDO: u8 = 2;
pub const CONVERTENDO: u8 = 3;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Andamento {
  pub fase: u8,
  pub fracao: Option<f32>,
  pub restante: Option<String>,
}

fn segundos(texto: &str) -> Option<f32> {
  let tempo = texto.split([' ', ',']).next()?;
  tempo.split(':').try_fold(0.0, |total, parte| {
    parte.parse::<f32>().ok().map(|valor| total * 60.0 + valor)
  })
}

pub fn ler(linha: &str, duracao: &mut Option<f32>) -> Option<Andamento> {
  let linha = linha.trim();
  if let Some(resto) = linha.strip_prefix("[download]") {
    let fracao = resto
      .split_once('%')
      .and_then(|(valor, _)| valor.trim().parse::<f32>().ok())
      .map(|valor| (valor / 100.0).clamp(0.0, 1.0));
    let restante = resto
      .split_once("ETA ")
      .and_then(|(_, tempo)| tempo.split_whitespace().next())
      .filter(|tempo| tempo.contains(':'))
      .map(str::to_string);
    return Some(Andamento {
      fase: BAIXANDO,
      fracao,
      restante,
    });
  }

  let marcadores_finalizacao = [
    "[Merger]",
    "[Metadata]",
    "[EmbedThumbnail]",
    "[ExtractAudio]",
    "[VideoRemuxer]",
    "[Fixup",
  ];
  if marcadores_finalizacao
    .iter()
    .any(|marcador| linha.starts_with(marcador))
  {
    return Some(Andamento {
      fase: FINALIZANDO,
      ..Default::default()
    });
  }

  if let Some(resto) = linha.strip_prefix("Duration: ") {
    *duracao = segundos(resto);
    return None;
  }

  let (_, tempo) = linha.split_once("time=")?;
  let fracao = segundos(tempo)
    .zip(*duracao)
    .filter(|(_, duracao)| *duracao > 0.0)
    .map(|(tempo, duracao)| (tempo / duracao).clamp(0.0, 1.0));
  Some(Andamento {
    fase: CONVERTENDO,
    fracao,
    restante: None,
  })
}

#[cfg(test)]
mod tests {
  use super::{Andamento, BAIXANDO, CONVERTENDO, FINALIZANDO, ler};

  #[test]
  fn interpreta_andamento_de_download_com_eta() {
    let mut duracao = None;
    assert_eq!(
      ler(
        "[download]  45.0% of 10MiB at 1MiB/s ETA 00:05",
        &mut duracao
      ),
      Some(Andamento {
        fase: BAIXANDO,
        fracao: Some(0.45),
        restante: Some("00:05".into()),
      })
    );
  }

  #[test]
  fn interpreta_andamento_de_conversao() {
    let mut duracao = None;
    assert!(ler("Duration: 00:01:40.00, start: 0.0", &mut duracao).is_none());
    assert_eq!(
      ler("frame=10 time=00:00:50.00 bitrate=1k", &mut duracao),
      Some(Andamento {
        fase: CONVERTENDO,
        fracao: Some(0.5),
        restante: None,
      })
    );
  }

  #[test]
  fn reconhece_finalizacao_sem_inventar_percentual() {
    let mut duracao = None;
    assert_eq!(
      ler("[Merger] Merging formats into output.mkv", &mut duracao),
      Some(Andamento {
        fase: FINALIZANDO,
        ..Default::default()
      })
    );
  }
}
