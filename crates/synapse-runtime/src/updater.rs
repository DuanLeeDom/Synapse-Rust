use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};
use synapse_core::version::{VERSAO_APP, comparar_versoes, normalizar_versao};

#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseAsset {
  pub name: String,
  pub browser_download_url: String,
  pub digest: Option<String>,
  pub size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
  pub tag_name: String,
  pub html_url: String,
  pub body: Option<String>,
  pub published_at: Option<String>,
  pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone)]
pub struct InfoAtualizacao {
  pub versao: String,
  pub url_pagina: String,
  pub notas: String,
  pub publicado_em: Option<String>,
  pub instalador: Option<ReleaseAsset>,
  pub disponivel: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum ErroAtualizacao {
  #[error("falha de rede: {0}")]
  Rede(#[from] reqwest::Error),
  #[error("falha de E/S: {0}")]
  Io(#[from] std::io::Error),
  #[error("verificação de integridade falhou: esperado {esperado}, obtido {obtido}")]
  Integridade { esperado: String, obtido: String },
  #[error("download cancelado")]
  Cancelado,
  #[error("nenhum instalador compatível encontrado na release")]
  SemInstalador,
}

fn cliente() -> Result<reqwest::blocking::Client, ErroAtualizacao> {
  Ok(
    reqwest::blocking::Client::builder()
      .timeout(Duration::from_secs(30))
      .user_agent(format!("Synapse/{VERSAO_APP}"))
      .build()?,
  )
}

pub fn consultar_ultima_release(api_url: &str) -> Result<InfoAtualizacao, ErroAtualizacao> {
  let client = cliente()?;
  let release: Release = client
    .get(api_url)
    .header("Accept", "application/vnd.github+json")
    .send()?
    .error_for_status()?
    .json()?;

  let versao = normalizar_versao(&release.tag_name);
  let instalador = escolher_instalador(&release.assets, &versao);
  Ok(InfoAtualizacao {
    disponivel: comparar_versoes(VERSAO_APP, &versao) == std::cmp::Ordering::Less,
    versao,
    url_pagina: release.html_url,
    notas: release.body.unwrap_or_default(),
    publicado_em: release.published_at,
    instalador,
  })
}

/// Preferência fiel a `uupdatercore.pas:EscolherInstalador`, generalizada por SO.
pub fn escolher_instalador(assets: &[ReleaseAsset], versao: &str) -> Option<ReleaseAsset> {
  let esperado = if cfg!(windows) {
    format!("Synapse-{versao}-windows-x64-setup.exe")
  } else if cfg!(target_os = "macos") {
    let arch = if std::env::consts::ARCH == "aarch64" {
      "arm64"
    } else {
      "x86_64"
    };
    format!("Synapse-{versao}-macos-{arch}.dmg")
  } else {
    format!("Synapse-{versao}-linux-x86_64.AppImage")
  };
  if let Some(a) = assets
    .iter()
    .find(|a| a.name.eq_ignore_ascii_case(&esperado))
  {
    return Some(a.clone());
  }
  let extensoes: &[&str] = if cfg!(windows) {
    &[".exe"]
  } else if cfg!(target_os = "macos") {
    &[".dmg", ".pkg", ".tar.gz"]
  } else {
    &[".appimage", ".deb", ".rpm", ".tar.gz"]
  };
  assets
    .iter()
    .find(|a| {
      let n = a.name.to_ascii_lowercase();
      extensoes.iter().any(|e| n.ends_with(e)) && !n.contains("portable")
    })
    .cloned()
}

pub fn sha256_arquivo(caminho: &Path) -> std::io::Result<String> {
  let mut arquivo = File::open(caminho)?;
  let mut hasher = Sha256::new();
  let mut buf = [0u8; 64 * 1024];
  loop {
    let n = arquivo.read(&mut buf)?;
    if n == 0 {
      break;
    }
    hasher.update(&buf[..n]);
  }
  Ok(hex::encode(hasher.finalize()))
}

/// Baixa o instalador com callback de progresso (0..100) e verifica SHA-256 do GitHub.
pub fn baixar_instalador<F>(
  asset: &ReleaseAsset,
  destino: &Path,
  mut progresso: F,
  cancelado: &dyn Fn() -> bool,
) -> Result<PathBuf, ErroAtualizacao>
where
  F: FnMut(u8),
{
  if let Some(pai) = destino.parent() {
    fs::create_dir_all(pai)?;
  }
  let client = cliente()?;
  let mut resposta = client
    .get(&asset.browser_download_url)
    .send()?
    .error_for_status()?;

  let total = resposta.content_length().unwrap_or(asset.size.unwrap_or(0));
  let mut arquivo = File::create(destino)?;
  let mut buf = [0u8; 64 * 1024];
  let mut recebido: u64 = 0;
  let mut ultimo_progresso = 0u8;

  loop {
    if cancelado() {
      drop(arquivo);
      let _ = fs::remove_file(destino);
      return Err(ErroAtualizacao::Cancelado);
    }
    let n = resposta.read(&mut buf)?;
    if n == 0 {
      break;
    }
    arquivo.write_all(&buf[..n])?;
    recebido += n as u64;
    if let Some(pct) = recebido.checked_mul(100).and_then(|v| v.checked_div(total)) {
      let pct = pct.min(100) as u8;
      if pct != ultimo_progresso {
        ultimo_progresso = pct;
        progresso(pct);
      }
    }
  }
  drop(arquivo);
  progresso(100);

  if let Some(digest) = &asset.digest {
    let esperado = digest
      .trim()
      .trim_start_matches("sha256:")
      .trim()
      .to_ascii_lowercase();
    let obtido = sha256_arquivo(destino)?;
    if esperado.len() == 64 && obtido != esperado {
      let _ = fs::remove_file(destino);
      return Err(ErroAtualizacao::Integridade { esperado, obtido });
    }
  }

  Ok(destino.to_path_buf())
}
