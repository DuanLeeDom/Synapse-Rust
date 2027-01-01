use std::collections::{BTreeMap, HashMap};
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

  pub fn uso(self) -> &'static str {
    match self {
      Self::Ffmpeg => "Converte e normaliza vídeo e áudio para formatos prontos para edição.",
      Self::YtDlp => "Baixa vídeos e áudios de URLs e gerencia cookies dos sites.",
      Self::ImageMagick => "Converte e processa imagens em lote (142 formatos no catálogo).",
      Self::Ffprobe => "Inspeciona duração, resolução e faixas de arquivos de mídia.",
    }
  }

  pub fn dica(self) -> &'static str {
    match self {
      Self::YtDlp => {
        "Use o botão «Instalar yt-dlp» no aviso do topo, ou baixe o binário oficial e coloque no PATH."
      }
      Self::Ffmpeg => {
        "Instale o FFmpeg pelo gerenciador do sistema ou defina `ffmpeg` na seção [dependencies] do synapse.ini."
      }
      Self::ImageMagick => {
        "Instale o ImageMagick 7 (`magick`) pelo gerenciador do sistema ou defina `imagemagick` em [dependencies]."
      }
      Self::Ffprobe => {
        "O FFprobe acompanha o FFmpeg; instale os dois juntos ou defina `qt` em [dependencies]."
      }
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

  /// Só devolve executáveis que responderam à consulta de versão.
  pub fn caminho(&mut self, dep: Dependencia) -> Option<PathBuf> {
    if let Some(entrada) = self.cache.get(&dep) {
      return entrada.clone();
    }
    let encontrado = self
      .candidatos(dep)
      .into_iter()
      .filter(|c| e_executavel(c))
      .find_map(|c| testar(dep, &c).map(|v| (c, v)));
    let (caminho, versao) = encontrado.unzip();
    self.versoes.insert(dep, versao);
    self.cache.insert(dep, caminho.clone());
    caminho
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
    self.caminho(dep)?;
    self.versoes.get(&dep).cloned().flatten()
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

  /// Candidatos em ordem de prioridade, sem depender só da pasta atual.
  fn candidatos(&self, dep: Dependencia) -> Vec<PathBuf> {
    let mut lista = Vec::new();
    if let Some(manual) = self.overrides.get(dep.chave()) {
      lista.push(PathBuf::from(manual));
    }
    let mut pastas = Vec::new();
    pastas.extend(pasta_ferramentas());
    let exe_dir = std::env::current_exe()
      .ok()
      .and_then(|e| e.parent().map(Path::to_path_buf));
    for base in exe_dir.into_iter().chain([self.base_dir.clone()]) {
      pastas.push(base.join("tools").join(dep.chave()).join("bin"));
      pastas.push(base.join("tools").join(dep.chave()));
      pastas.push(base.join("tools"));
      pastas.push(base);
    }
    if let Some(path) = std::env::var_os("PATH") {
      pastas.extend(std::env::split_paths(&path));
    }
    // Locais comuns que atalhos e o Finder não incluem no PATH.
    let var = |nome: &str| std::env::var_os(nome).map(PathBuf::from);
    if cfg!(windows) {
      pastas.extend(var("LOCALAPPDATA").map(|p| p.join("Microsoft/WinGet/Links")));
      pastas.extend(var("ProgramData").map(|p| p.join("chocolatey/bin")));
      pastas.extend(var("USERPROFILE").map(|p| p.join("scoop/shims")));
    } else {
      pastas.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
      pastas.extend(var("HOME").map(|p| p.join(".local/bin")));
    }
    for pasta in pastas {
      lista.extend(dep.nomes().iter().map(|nome| pasta.join(nome)));
    }
    lista
  }
}

/// Pasta por usuário (sem exigir administrador) para ferramentas instaladas pelo Synapse.
pub fn pasta_ferramentas() -> Option<PathBuf> {
  let var = |nome: &str| std::env::var_os(nome).map(PathBuf::from);
  let base = if cfg!(windows) {
    var("LOCALAPPDATA")
  } else if cfg!(target_os = "macos") {
    var("HOME").map(|h| h.join("Library/Application Support"))
  } else {
    var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))
  };
  base.map(|b| b.join("Synapse").join("tools"))
}

fn testar(dep: Dependencia, exe: &Path) -> Option<String> {
  let mut comando = Command::new(exe);
  #[cfg(windows)]
  std::os::windows::process::CommandExt::creation_flags(&mut comando, 0x0800_0000);
  let saida = comando.arg(dep.argumento_versao()).output().ok()?;
  if !saida.status.success() {
    return None;
  }
  let linha = String::from_utf8_lossy(&saida.stdout)
    .lines()
    .next()?
    .trim()
    .to_string();
  // O convert.exe do Windows não é o ImageMagick.
  (dep != Dependencia::ImageMagick || linha.contains("ImageMagick")).then_some(linha)
}

fn e_executavel(caminho: &Path) -> bool {
  if !caminho.is_file() {
    return false;
  }
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(caminho).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
  }
  #[cfg(not(unix))]
  {
    caminho
      .extension()
      .and_then(|e| e.to_str())
      .is_some_and(|e| {
        ["exe", "cmd", "bat"]
          .iter()
          .any(|x| e.eq_ignore_ascii_case(x))
      })
  }
}

#[cfg(all(test, unix))]
mod testes_execucao {
  use super::*;
  use std::os::unix::fs::PermissionsExt;

  #[test]
  fn recusa_executavel_quebrado() {
    let exe = std::env::temp_dir().join(format!("synapse-quebrado-{}", std::process::id()));
    fs::write(&exe, "#!/bin/sh\nexit 1\n").unwrap();
    fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(e_executavel(&exe));
    assert!(testar(Dependencia::YtDlp, &exe).is_none());
    fs::remove_file(exe).unwrap();
  }
}
