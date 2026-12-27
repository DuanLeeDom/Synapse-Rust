use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const NAVEGADORES_NOMES: [&str; 6] = [
  "Não usar cookies",
  "Google Chrome",
  "Microsoft Edge",
  "Mozilla Firefox",
  "Brave",
  "Opera",
];
pub const NAVEGADORES_TOKENS: [&str; 6] = ["", "chrome", "edge", "firefox", "brave", "opera"];
pub const FORMATOS_VIDEO_NOMES: [&str; 9] = [
  "Original (melhor disponível)",
  "4K Ultra HD (2160p)",
  "2K Quad HD (1440p)",
  "Full HD (1080p)",
  "HD (720p)",
  "SD (480p)",
  "360p",
  "240p",
  "144p",
];

pub const MODO_NOME_YTDLP: u8 = 0;
pub const MODO_NOME_PADRAO: u8 = 1;
pub const MODO_NOME_PERSONALIZADO: u8 = 2;

pub const PROCESSO_CPU: u8 = 0;
pub const PROCESSO_GPU: u8 = 1;

pub const COOKIES_NENHUM: u8 = 0;
pub const COOKIES_NAVEGADOR: u8 = 1;
pub const COOKIES_ARQUIVO: u8 = 2;

pub const SECAO_SETTINGS: &str = "settings";
pub const SECAO_DEPENDENCIES: &str = "dependencies";

#[derive(Debug, Clone)]
pub struct IniDocument {
  /// Linhas fora da seção [settings], preservadas na ordem original.
  pub outras_secoes: Vec<String>,
  /// Chaves de [settings] em minúsculas.
  pub settings: BTreeMap<String, String>,
}

impl IniDocument {
  pub fn parse(texto: &str) -> Self {
    let mut outras_secoes = Vec::new();
    let mut settings = BTreeMap::new();
    let mut em_settings = false;

    for linha in texto.lines() {
      let aparado = linha.trim();
      if aparado.is_empty() || aparado.starts_with(';') || aparado.starts_with('#') {
        if !em_settings {
          outras_secoes.push(linha.to_string());
        }
        continue;
      }
      if aparado.starts_with('[') && aparado.ends_with(']') {
        let secao_atual = aparado[1..aparado.len() - 1].trim().to_ascii_lowercase();
        em_settings = secao_atual == SECAO_SETTINGS;
        if !em_settings {
          outras_secoes.push(linha.to_string());
        }
        continue;
      }
      if em_settings {
        if let Some((chave, valor)) = aparado.split_once('=') {
          settings.insert(chave.trim().to_ascii_lowercase(), valor.trim().to_string());
        }
      } else {
        outras_secoes.push(linha.to_string());
      }
    }

    Self {
      outras_secoes,
      settings,
    }
  }

  pub fn ler(&self, chave: &str) -> Option<&str> {
    self
      .settings
      .get(&chave.to_ascii_lowercase())
      .map(String::as_str)
  }

  pub fn gravar(&mut self, chave: &str, valor: impl Into<String>) {
    self
      .settings
      .insert(chave.to_ascii_lowercase(), valor.into());
  }

  pub fn serializar(&self) -> String {
    let mut out = String::new();
    for linha in &self.outras_secoes {
      out.push_str(linha);
      out.push('\n');
    }
    if !self.outras_secoes.is_empty()
      && !self
        .outras_secoes
        .last()
        .is_some_and(|l| l.trim().is_empty())
    {
      out.push('\n');
    }
    out.push_str(&format!("[{}]\n", SECAO_SETTINGS));
    for (chave, valor) in &self.settings {
      out.push_str(&format!("{}={}\n", chave, valor));
    }
    out
  }
}

/// Resolve o caminho do synapse.ini conforme `udependencias.pas:322-356`.
pub fn caminho_ini(base_dir: &Path) -> PathBuf {
  let junto = base_dir.join("synapse.ini");
  if junto.is_file() && e_gravavel(&junto) {
    return junto;
  }
  let dir_config = dirs::config_dir()
    .unwrap_or_else(|| PathBuf::from("."))
    .join("Synapse");
  let _ = fs::create_dir_all(&dir_config);
  let alternativo = dir_config.join("synapse.ini");
  if alternativo.is_file() || !alternativo.exists() {
    return alternativo;
  }
  junto
}

fn e_gravavel(caminho: &Path) -> bool {
  match fs::OpenOptions::new().append(true).open(caminho) {
    Ok(_) => true,
    Err(_) => fs::metadata(caminho).is_ok_and(|m| !m.permissions().readonly()),
  }
}

pub fn pasta_downloads() -> PathBuf {
  dirs::download_dir().unwrap_or_else(|| PathBuf::from("."))
}

/// Lê pares chave=valor de uma seção específica, mantendo as chaves em minúsculas.
pub fn ini_parse_simples(texto: &str, secao: &str) -> BTreeMap<String, String> {
  let doc = IniDocument::parse(texto);
  if secao == SECAO_SETTINGS {
    return doc.settings;
  }
  let mut mapa = BTreeMap::new();
  let mut atual = String::new();
  for linha in texto.lines() {
    let aparado = linha.trim();
    if aparado.is_empty() || aparado.starts_with(';') || aparado.starts_with('#') {
      continue;
    }
    if aparado.starts_with('[') && aparado.ends_with(']') {
      atual = aparado[1..aparado.len() - 1].trim().to_ascii_lowercase();
      continue;
    }
    if atual == secao.to_ascii_lowercase()
      && let Some((k, v)) = aparado.split_once('=')
    {
      mapa.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
    }
  }
  mapa
}

#[derive(Debug, Clone)]
pub struct Configuracoes {
  pub pasta_destino: String,
  pub modo_nome: u8,
  pub nome_arquivo: String,
  pub formato_video: usize,
  pub editor_video: usize,
  pub processamento: u8,
  pub oversample: bool,
  pub modo_cookies: u8,
  pub navegador_cookies: usize,
  pub arquivo_cookies: String,
  pub verificar_atualizacoes: bool,
  pub versao_ignorada: String,
  pub ultima_verificacao: i64,
  pub ini: IniDocument,
  pub caminho_ini: PathBuf,
}

impl Configuracoes {
  pub fn carregar(base_dir: &Path) -> Self {
    let caminho_ini = caminho_ini(base_dir);
    let texto = fs::read_to_string(&caminho_ini).unwrap_or_default();
    let ini = IniDocument::parse(&texto);
    let mut c = Self::padroes(caminho_ini.clone());
    c.ini = ini.clone();

    let s = &ini;
    if let Some(v) = s.ler("pasta_destino") {
      c.pasta_destino = v.to_string();
    }
    if let Some(v) = s.ler("modo_nome").and_then(|x| x.parse::<u8>().ok()) {
      c.modo_nome = v.min(2);
    }
    if let Some(v) = s.ler("nome_arquivo") {
      c.nome_arquivo = v.to_string();
    }
    if let Some(v) = s.ler("formato_video").and_then(|x| x.parse::<usize>().ok()) {
      c.formato_video = v.min(FORMATOS_VIDEO_NOMES.len() - 1);
    }
    if let Some(v) = s.ler("editor_video").and_then(|x| x.parse::<usize>().ok()) {
      c.editor_video = v;
    }
    if let Some(v) = s.ler("processamento").and_then(|x| x.parse::<u8>().ok()) {
      c.processamento = v.min(1);
    }
    if let Some(v) = s.ler("oversample") {
      c.oversample = v == "1" || v.eq_ignore_ascii_case("true");
    }
    // Migração da chave legada `usar_cookies`
    if let Some(v) = s.ler("modo_cookies").and_then(|x| x.parse::<u8>().ok()) {
      c.modo_cookies = v.min(2);
    } else if let Some(v) = s.ler("usar_cookies") {
      c.modo_cookies = if v == "1" {
        COOKIES_NAVEGADOR
      } else {
        COOKIES_NENHUM
      };
    }
    if let Some(v) = s
      .ler("navegador_cookies")
      .and_then(|x| x.parse::<usize>().ok())
    {
      c.navegador_cookies = v.min(NAVEGADORES_NOMES.len() - 1);
    }
    if let Some(v) = s.ler("arquivo_cookies") {
      c.arquivo_cookies = v.to_string();
    }
    if let Some(v) = s.ler("verificar_atualizacoes") {
      c.verificar_atualizacoes = !(v == "0" || v.eq_ignore_ascii_case("false"));
    }
    if let Some(v) = s.ler("versao_ignorada") {
      c.versao_ignorada = v.to_string();
    }
    if let Some(v) = s
      .ler("ultima_verificacao")
      .and_then(|x| x.parse::<i64>().ok())
    {
      c.ultima_verificacao = v;
    }

    c
  }

  pub fn padroes(caminho_ini: PathBuf) -> Self {
    let downloads = pasta_downloads();
    Self {
      pasta_destino: if downloads.is_dir() {
        downloads.to_string_lossy().into_owned()
      } else {
        String::new()
      },
      modo_nome: MODO_NOME_YTDLP,
      nome_arquivo: String::new(),
      formato_video: 0,
      editor_video: 0,
      processamento: PROCESSO_CPU,
      oversample: false,
      modo_cookies: COOKIES_NENHUM,
      navegador_cookies: 0,
      arquivo_cookies: String::new(),
      verificar_atualizacoes: true,
      versao_ignorada: String::new(),
      ultima_verificacao: 0,
      ini: IniDocument {
        outras_secoes: Vec::new(),
        settings: BTreeMap::new(),
      },
      caminho_ini,
    }
  }

  pub fn restaurar_padroes(&mut self) {
    let caminho = self.caminho_ini.clone();
    let outras = self.ini.outras_secoes.clone();
    *self = Self::padroes(caminho);
    self.ini.outras_secoes = outras;
  }

  pub fn salvar(&mut self) -> std::io::Result<()> {
    self.ini.gravar("pasta_destino", &self.pasta_destino);
    self.ini.gravar("modo_nome", self.modo_nome.to_string());
    self.ini.gravar("nome_arquivo", &self.nome_arquivo);
    self
      .ini
      .gravar("formato_video", self.formato_video.to_string());
    self
      .ini
      .gravar("editor_video", self.editor_video.to_string());
    self
      .ini
      .gravar("processamento", self.processamento.to_string());
    self
      .ini
      .gravar("oversample", u8::from(self.oversample).to_string());
    self
      .ini
      .gravar("modo_cookies", self.modo_cookies.to_string());
    self
      .ini
      .gravar("navegador_cookies", self.navegador_cookies.to_string());
    self.ini.gravar("arquivo_cookies", &self.arquivo_cookies);
    self.ini.gravar(
      "verificar_atualizacoes",
      u8::from(self.verificar_atualizacoes).to_string(),
    );
    self.ini.gravar("versao_ignorada", &self.versao_ignorada);
    self
      .ini
      .gravar("ultima_verificacao", self.ultima_verificacao.to_string());

    if let Some(pai) = self.caminho_ini.parent() {
      fs::create_dir_all(pai)?;
    }
    fs::write(&self.caminho_ini, self.ini.serializar())
  }

  pub fn token_navegador(&self) -> Option<&'static str> {
    NAVEGADORES_TOKENS
      .get(self.navegador_cookies)
      .copied()
      .filter(|t| !t.is_empty())
  }

  pub fn usando_cookies(&self) -> bool {
    (self.modo_cookies == COOKIES_NAVEGADOR && self.token_navegador().is_some())
      || (self.modo_cookies == COOKIES_ARQUIVO && Path::new(&self.arquivo_cookies).is_file())
  }

  pub fn validar_cookies(&self) -> Result<(), String> {
    match self.modo_cookies {
      COOKIES_NENHUM => Ok(()),
      COOKIES_NAVEGADOR if self.token_navegador().is_some() => Ok(()),
      COOKIES_NAVEGADOR => Err("Selecione um navegador válido para usar os cookies.".into()),
      COOKIES_ARQUIVO if self.arquivo_cookies.trim().is_empty() => {
        Err("Selecione o arquivo cookies.txt.".into())
      }
      COOKIES_ARQUIVO if Path::new(&self.arquivo_cookies).is_file() => {
        fs::File::open(&self.arquivo_cookies)
          .map(|_| ())
          .map_err(|e| format!("Não foi possível ler o arquivo de cookies: {e}"))
      }
      COOKIES_ARQUIVO => Err(format!(
        "O arquivo de cookies não existe ou não é um arquivo: {}",
        self.arquivo_cookies
      )),
      _ => Err("A origem de cookies selecionada é inválida.".into()),
    }
  }

  pub fn comando_cookies(&self) -> Vec<String> {
    match self.modo_cookies {
      COOKIES_NAVEGADOR => match self.token_navegador() {
        Some(token) => vec!["--cookies-from-browser".into(), token.into()],
        None => Vec::new(),
      },
      COOKIES_ARQUIVO if Path::new(&self.arquivo_cookies).is_file() => {
        vec!["--cookies".into(), self.arquivo_cookies.clone()]
      }
      _ => Vec::new(),
    }
  }

  pub fn pasta_destino_efetiva(&self) -> PathBuf {
    let p = PathBuf::from(&self.pasta_destino);
    if !self.pasta_destino.is_empty() {
      return p;
    }
    let downloads = pasta_downloads();
    if downloads.is_dir() {
      return downloads;
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn preserva_secao_dependencies() {
    let texto = "[dependencies]\nffmpeg=C:\\ffmpeg\\bin\\ffmpeg.exe\n\n[settings]\npasta_destino=D:\\videos\nmodo_nome=2\n";
    let mut ini = IniDocument::parse(texto);
    assert_eq!(ini.ler("modo_nome"), Some("2"));
    ini.gravar("modo_nome", "0");
    let out = ini.serializar();
    assert!(out.contains("[dependencies]"));
    assert!(out.contains("ffmpeg=C:\\ffmpeg\\bin\\ffmpeg.exe"));
    assert!(out.contains("modo_nome=0"));
  }

  #[test]
  fn comando_cookies_navegador_e_arquivo() {
    let mut c = Configuracoes::padroes(PathBuf::from("synapse.ini"));
    assert!(c.comando_cookies().is_empty());
    c.modo_cookies = COOKIES_NAVEGADOR;
    c.navegador_cookies = 3;
    assert_eq!(
      c.comando_cookies(),
      vec!["--cookies-from-browser", "firefox"]
    );
    c.modo_cookies = COOKIES_ARQUIVO;
    let arquivo =
      std::env::temp_dir().join(format!("synapse-cookies-test-{}.txt", std::process::id()));
    fs::write(&arquivo, "# Netscape HTTP Cookie File\n").unwrap();
    c.arquivo_cookies = arquivo.to_string_lossy().into_owned();
    assert_eq!(
      c.comando_cookies(),
      vec!["--cookies", c.arquivo_cookies.as_str()]
    );
    assert!(c.validar_cookies().is_ok());
    fs::remove_file(arquivo).unwrap();
    assert!(!c.usando_cookies());
    assert!(c.comando_cookies().is_empty());
    assert!(c.validar_cookies().is_err());
  }

  #[test]
  fn valida_fonte_de_cookies_selecionada() {
    let mut c = Configuracoes::padroes(PathBuf::from("synapse.ini"));
    assert!(c.validar_cookies().is_ok());
    c.modo_cookies = COOKIES_NAVEGADOR;
    assert!(c.validar_cookies().is_err());
    c.navegador_cookies = 1;
    assert!(c.validar_cookies().is_ok());
    c.modo_cookies = COOKIES_ARQUIVO;
    assert!(c.validar_cookies().is_err());
  }
}
