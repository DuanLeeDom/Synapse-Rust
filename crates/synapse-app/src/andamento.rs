//! Etapa e percentual extraídos da saída do yt-dlp e do FFmpeg.
pub const BAIXANDO: u8 = 1;
pub const FINALIZANDO: u8 = 2;
pub const CONVERTENDO: u8 = 3;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Andamento {
  pub fase: u8,
  pub fracao: Option<f32>,
  pub restante: Option<String>,
  pub restante_segundos: Option<u64>,
  pub velocidade_bps: Option<f64>,
}

fn segundos(texto: &str) -> Option<f32> {
  let tempo = texto.split([' ', ',']).next()?;
  tempo.split(':').try_fold(0.0, |total, parte| {
    parte.parse::<f32>().ok().map(|valor| total * 60.0 + valor)
  })
}

fn segundos_u64(texto: &str) -> Option<u64> {
  let tempo = texto.split([' ', '.']).next()?;
  let mut partes = tempo.split(':');
  let p1 = partes.next()?.parse::<u64>().ok()?;
  let Some(p2) = partes.next() else {
    return Some(p1);
  };
  let p2 = p2.parse::<u64>().ok()?;
  if let Some(p3) = partes.next() {
    let p3 = p3.parse::<u64>().ok()?;
    Some(p1 * 3600 + p2 * 60 + p3)
  } else {
    Some(p1 * 60 + p2)
  }
}

fn parse_tamanho_bytes(token: &str) -> Option<f64> {
  let t = token.trim();
  let mut num = String::new();
  let mut unit = String::new();
  for c in t.chars() {
    if c.is_ascii_digit() || c == '.' || c == ',' {
      num.push(if c == ',' { '.' } else { c });
    } else {
      unit.push(c);
    }
  }
  if num.is_empty() {
    return None;
  }
  let n = num.parse::<f64>().ok()?;
  let u = unit.trim().to_ascii_lowercase();
  let mult = match u.as_str() {
    "b" => 1.0,
    "kib" | "kb" | "k" => 1024.0,
    "mib" | "mb" | "m" => 1024.0 * 1024.0,
    "gib" | "gb" | "g" => 1024.0 * 1024.0 * 1024.0,
    "tib" | "tb" | "t" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
    _ => return None,
  };
  Some(n * mult)
}

fn extrair_velocidade_bps(resto: &str) -> Option<f64> {
  let lower = resto.to_ascii_lowercase();
  let pos = lower.find(" at ")?;
  let depois = &resto[pos + 4..];
  let token = depois.split_whitespace().next()?; // "1.23MiB/s"
  let token = token.trim_end_matches(',');
  let sem_s = token
    .strip_suffix("/s")
    .or_else(|| token.strip_suffix("/sec"))?;
  parse_tamanho_bytes(sem_s)
}

pub fn formatar_eta(segundos: u64) -> String {
  let h = segundos / 3600;
  let m = (segundos % 3600) / 60;
  let s = segundos % 60;
  if h > 0 {
    format!("{h}h {m:02}min")
  } else if m > 0 {
    format!("{m}min {s:02}s")
  } else {
    format!("{s}s")
  }
}

/// Hora local (HH:MM) daqui a N segundos. Retorna None se não for possível.
pub fn hora_local_daqui(segundos: u64) -> Option<String> {
  #[cfg(windows)]
  {
    #[repr(C)]
    struct SystemTime {
      w_year: u16,
      w_month: u16,
      w_day_of_week: u16,
      w_day: u16,
      w_hour: u16,
      w_minute: u16,
      w_second: u16,
      w_milliseconds: u16,
    }
    unsafe extern "system" {
      fn GetLocalTime(lpSystemTime: *mut SystemTime);
    }
    unsafe {
      let mut st = SystemTime { w_year:0,w_month:0,w_day_of_week:0,w_day:0,w_hour:0,w_minute:0,w_second:0,w_milliseconds:0 };
      GetLocalTime(&mut st as *mut SystemTime);
      let total = st.w_hour as u64 * 3600 + st.w_minute as u64 * 60 + st.w_second as u64 + segundos;
      let h = (total / 3600) % 24;
      let m = (total % 3600) / 60;
      return Some(format!("{h:02}:{m:02}"));
    }
  }
  #[cfg(not(windows))]
  {
    use std::time::{SystemTime, UNIX_EPOCH};
    let agora = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    // sem fuso local portátil sem deps; devolve None (UI mostra só "resta ...")
    let _ = (agora, segundos);
    None
  }
}

pub fn ler(linha: &str, duracao: &mut Option<f32>) -> Option<Andamento> {
  let linha = linha.trim();
  if let Some(resto) = linha.strip_prefix("[download]") {
    let fracao = resto
      .split_once('%')
      .and_then(|(valor, _)| valor.trim().parse::<f32>().ok())
      .map(|valor| (valor / 100.0).clamp(0.0, 1.0));
    let restante_txt = resto
      .split_once("ETA ")
      .and_then(|(_, tempo)| tempo.split_whitespace().next())
      .map(str::to_string)
      .filter(|tempo| tempo != "Unknown" && tempo != "--:--");
    let restante_segundos = restante_txt.as_deref().and_then(segundos_u64);
    let velocidade_bps = extrair_velocidade_bps(resto);
    return Some(Andamento {
      fase: BAIXANDO,
      fracao,
      restante: restante_txt,
      restante_segundos,
      velocidade_bps,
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
    restante_segundos: None,
    velocidade_bps: None,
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
        restante_segundos: Some(5),
        velocidade_bps: Some(1024.0 * 1024.0),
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
        restante_segundos: None,
        velocidade_bps: None,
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
