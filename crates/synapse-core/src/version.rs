pub const VERSAO_APP: &str = "1.0.0";
pub const REPO_USUARIO: &str = "DuanLeeDom";
pub const REPO_NOME: &str = "Synapse-Rust";
pub const URL_API_ULTIMA_RELEASE: &str =
  "https://api.github.com/repos/DuanLeeDom/Synapse-Rust/releases/latest";
pub const URL_REPO: &str = "https://github.com/DuanLeeDom/Synapse-Rust";
pub const URL_RELEASES: &str = "https://github.com/DuanLeeDom/Synapse-Rust/releases";
pub const URL_EXE_LATEST: &str =
  "https://github.com/DuanLeeDom/Synapse-Rust/releases/latest/download/synapse.exe";
pub const URL_DOCS: &str = "https://github.com/DuanLeeDom/Synapse-Rust#readme";

pub fn normalizar_versao(s: &str) -> String {
  let s = s.trim().trim_start_matches(['v', 'V']);
  let s = s.split(['-', '+']).next().unwrap_or(s);
  s.chars()
    .take_while(|c| c.is_ascii_digit() || *c == '.')
    .collect()
}

pub fn comparar_versoes(a: &str, b: &str) -> std::cmp::Ordering {
  let pa: Vec<u64> = normalizar_versao(a)
    .split('.')
    .map(|p| p.parse().unwrap_or(0))
    .collect();
  let pb: Vec<u64> = normalizar_versao(b)
    .split('.')
    .map(|p| p.parse().unwrap_or(0))
    .collect();
  let n = pa.len().max(pb.len());
  for i in 0..n {
    let x = pa.get(i).copied().unwrap_or(0);
    let y = pb.get(i).copied().unwrap_or(0);
    match x.cmp(&y) {
      std::cmp::Ordering::Equal => continue,
      ord => return ord,
    }
  }
  std::cmp::Ordering::Equal
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn normaliza_tags_do_github() {
    assert_eq!(normalizar_versao("v1.2.3"), "1.2.3");
    assert_eq!(normalizar_versao("V1.0.0-rc1+build"), "1.0.0");
  }

  #[test]
  fn compara_versoes_semver() {
    assert_eq!(
      comparar_versoes("1.0.0", "v1.0.1"),
      std::cmp::Ordering::Less
    );
    assert_eq!(comparar_versoes("1.2.0", "1.2"), std::cmp::Ordering::Equal);
    assert_eq!(
      comparar_versoes("2.0.0", "1.9.9"),
      std::cmp::Ordering::Greater
    );
  }
}
