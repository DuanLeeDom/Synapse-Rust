use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::{SECAO_DEPENDENCIES, ini_parse_simples};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Dependencia {
  Ffmpeg,
  YtDlp,
  ImageMagick,
  Ffprobe,
}

impl Dependencia {
  pub const TODAS: [Self; 4] = [Self::Ffmpeg, Self::YtDlp, Self::ImageMagick, Self::Ffprobe];

  pub fn chave(self) -> &'static str {
    match self {
      Self::Ffmpeg => "ffmpeg",
      Self::YtDlp => "ytdlp",
      Self::ImageMagick => "imagemagick",
      Self::Ffprobe => "qt",
    }
  }

  pub fn rotulo(self) -> &'static str {
    match self {
      Self::Ffmpeg => "FFmpeg",
      Self::YtDlp => "yt-dlp",
      Self::ImageMagick => "ImageMagick",
      Self::Ffprobe => "FFprobe",
    }
  }

  pub fn argumento_versao(self) -> &'static str {
    match self {
      Self::YtDlp => "--version",
      _ => "-version",
    }
  }

  pub fn nomes(self) -> &'static [&'static str] {
    match self {
      Self::Ffmpeg => &["ffmpeg", "ffmpeg.exe"],
      Self::YtDlp => &["yt-dlp", "yt-dlp.exe"],
      Self::Ffprobe => &["ffprobe", "ffprobe.exe"],
      Self::ImageMagick => {
        if cfg!(windows) {
          &["magick", "magick.exe", "convert", "convert.exe"]
        } else {
          &["magick", "magick6", "convert"]
        }
      }
    }
  }
}

#[derive(Debug, Default)]
pub struct GerenciadorDependencias {
  base_dir: PathBuf,
  overrides: BTreeMap<String, String>,
  cache: HashMap<Dependencia, Option<PathBuf>>,
  versoes: HashMap<Dependencia, Option<String>>,
}

impl GerenciadorDependencias {
  pub fn novo(base_dir: &Path, caminho_ini: &Path) -> Self {
    let texto = fs::read_to_string(caminho_ini).unwrap_or_default();
    let overrides = ini_parse_simples(&texto, SECAO_DEPENDENCIES);
    Self {
      base_dir: base_dir.to_path_buf(),
      overrides,
      cache: HashMap::new(),
      versoes: HashMap::new(),
    }
  }

  pub fn limpar_cache(&mut self) {
    self.cache.clear();
    self.versoes.clear();
  }

  pub fn caminho(&mut self, dep: Dependencia) -> Option<PathBuf> {
    if let Some(entrada) = self.cache.get(&dep) {
      return entrada.clone();
    }
    let encontrado = self.resolver(dep);
    self.cache.insert(dep, encontrado.clone());
    encontrado
  }

  pub fn localizado(&mut self, dep: Dependencia) -> bool {
    self.caminho(dep).is_some()
  }

  pub fn quantidade_localizadas(&mut self) -> usize {
    Dependencia::TODAS
      .iter()
      .filter(|d| self.localizado(**d))
      .count()
  }

  pub fn versao(&mut self, dep: Dependencia) -> Option<String> {
    if let Some(v) = self.versoes.get(&dep) {
      return v.clone();
    }
    let versao = self.caminho(dep).and_then(|exe| {
      let mut comando = Command::new(exe);
      #[cfg(windows)]
      std::os::windows::process::CommandExt::creation_flags(&mut comando, 0x0800_0000);
      let saida = comando
        .arg(dep.argumento_versao())
        .output()
        .ok()?;
      let texto = String::from_utf8_lossy(&saida.stdout);
      Some(texto.lines().next()?.trim().to_string())
    });
    self.versoes.insert(dep, versao.clone());
    versao
  }

  pub fn diagnostico(&mut self) -> String {
    let mut out = String::from("Synapse — diagnóstico de dependências\n");
    for dep in Dependencia::TODAS {
      match self.caminho(dep) {
        Some(p) => {
          out.push_str(&format!("[OK]   {:<14} {}\n", dep.rotulo(), p.display()));
          if let Some(v) = self.versao(dep) {
            out.push_str(&format!("       versão: {}\n", v));
          }
        }
        None => out.push_str(&format!("[FALTA] {:<14} não localizado\n", dep.rotulo())),
      }
    }
    out
  }

  fn resolver(&self, dep: Dependencia) -> Option<PathBuf> {
    // 1. Override do [dependencies] no synapse.ini
    if let Some(override_str) = self.overrides.get(dep.chave()) {
      let p = PathBuf::from(override_str);
      if e_executavel(&p) {
        return Some(p);
      }
    }

    // 2. Pastas locais: tools/<chave>/bin, tools/<chave>, tools, <base_dir>
    let chave = dep.chave();
    let pastas = [
      self.base_dir.join("tools").join(chave).join("bin"),
      self.base_dir.join("tools").join(chave),
      self.base_dir.join("tools"),
      self.base_dir.clone(),
    ];
    for pasta in &pastas {
      for nome in dep.nomes() {
        let candidato = pasta.join(nome);
        if e_executavel(&candidato) {
          return Some(candidato);
        }
      }
    }

    // 3. PATH do sistema
    let path_var = std::env::var_os("PATH")?;
    let mut pastas: Vec<_> = std::env::split_paths(&path_var).collect();
    // Apps abertos pelo Finder não herdam o PATH do Homebrew.
    if cfg!(target_os = "macos") {
      pastas.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(std::path::PathBuf::from));
    }
    for pasta in pastas {
      for nome in dep.nomes() {
        let candidato = pasta.join(nome);
        if e_executavel(&candidato) {
          return Some(candidato);
        }
      }
    }
    None
  }
}

fn e_executavel(caminho: &Path) -> bool {
  if !caminho.is_file() {
    return false;
  }
  if cfg!(windows) {
    let nome = caminho
      .file_name()
      .and_then(|n| n.to_str())
      .unwrap_or("")
      .to_ascii_lowercase();
    nome.contains(".exe") || nome.contains(".cmd") || nome.contains(".bat")
  } else {
    true
  }
}

/// Divide uma linha de argumentos respeitando aspas (compatível com DividirArgumentos).
pub fn dividir_argumentos(s: &str) -> Vec<String> {
  let mut args = Vec::new();
  let mut atual = String::new();
  let mut aspas: Option<char> = None;
  let mut escapado = false;
  for c in s.chars() {
    if escapado {
      atual.push(c);
      escapado = false;
      continue;
    }
    match c {
      '\\' if cfg!(windows) && aspas == Some('"') => escapado = true,
      '"' | '\'' => match aspas {
        Some(a) if a == c => aspas = None,
        None => aspas = Some(c),
        _ => atual.push(c),
      },
      c if c.is_whitespace() && aspas.is_none() => {
        if !atual.is_empty() {
          args.push(std::mem::take(&mut atual));
        }
      }
      _ => atual.push(c),
    }
  }
  if !atual.is_empty() {
    args.push(atual);
  }
  args
}

pub fn juntar_argumentos(args: &[String]) -> OsString {
  args.iter().fold(OsString::new(), |mut acc, a| {
    if !acc.is_empty() {
      acc.push(" ");
    }
    if a.contains(' ') || a.contains('"') {
      acc.push("\"");
      acc.push(a.replace('"', "\\\""));
      acc.push("\"");
    } else {
      acc.push(a);
    }
    acc
  })
}
