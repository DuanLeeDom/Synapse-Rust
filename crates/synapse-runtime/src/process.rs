use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

type Buffer = Arc<Mutex<Vec<u8>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoEncerramento {
  Suave,
  Forcar,
}

#[derive(Debug)]
pub struct ProcessoGerenciado {
  child: Child,
  buffer: Buffer,
  stdin: Option<ChildStdin>,
  leitor: Option<thread::JoinHandle<()>>,
  cancelado: bool,
}

impl ProcessoGerenciado {
  /// Inicia um processo com stdout+stderr mesclados e drenagem contínua (sem deadlock de pipe).
  pub fn iniciar(
    programa: &Path,
    argumentos: &[String],
    dir_atual: Option<&Path>,
  ) -> std::io::Result<Self> {
    let mut cmd = Command::new(programa);
    cmd
      .args(argumentos)
      .stdin(Stdio::piped())
      .stdout(Stdio::piped())
      .stderr(Stdio::piped());
    if let Some(dir) = dir_atual {
      cmd.current_dir(dir);
    }
    configurar_grupo(&mut cmd);

    let mut child = cmd.spawn()?;
    let stdout = child.stdout.take().expect("stdout pipejado");
    let stderr = child.stderr.take().expect("stderr pipejado");
    let stdin = child.stdin.take();
    let buffer: Buffer = Arc::new(Mutex::new(Vec::new()));

    let b1 = Arc::clone(&buffer);
    let b2 = Arc::clone(&buffer);
    let t1 = thread::spawn(move || drenar(stdout, b1));
    let t2 = thread::spawn(move || drenar(stderr, b2));

    let leitor = thread::spawn(move || {
      let _ = t1.join();
      let _ = t2.join();
    });

    Ok(Self {
      child,
      buffer,
      stdin,
      leitor: Some(leitor),
      cancelado: false,
    })
  }

  pub fn pid(&self) -> u32 {
    self.child.id()
  }

  pub fn ativo(&mut self) -> bool {
    match self.child.try_wait() {
      Ok(Some(_)) => false,
      Ok(None) => true,
      Err(_) => false,
    }
  }

  pub fn cancelado(&self) -> bool {
    self.cancelado
  }

  /// Retira o texto acumulado desde a última leitura.
  pub fn ler_disponivel(&self) -> String {
    let mut buf = self.buffer.lock().expect("buffer de saída");
    let bytes = std::mem::take(&mut *buf);
    String::from_utf8_lossy(&bytes).into_owned()
  }

  /// Envia 'q' ao stdin (finalização limpa do FFmpeg) e, se necessário, mata o grupo.
  pub fn encerrar(&mut self, modo: ModoEncerramento) {
    self.cancelado = true;
    if modo == ModoEncerramento::Suave && self.ativo() {
      if let Some(stdin) = self.stdin.as_mut() {
        let _ = stdin.write_all(b"q");
        let _ = stdin.flush();
      }
      let ate = Instant::now() + Duration::from_millis(2000);
      while self.ativo() && Instant::now() < ate {
        thread::sleep(Duration::from_millis(50));
      }
    }
    if self.ativo() {
      encerrar_arvore(self.pid());
      let _ = self.child.wait();
    }
  }

  /// Aguarda o término e devolve o código de saída, drenando a saída restante.
  pub fn aguardar(&mut self) -> std::io::Result<i32> {
    let status = self.child.wait()?;
    if let Some(leitor) = self.leitor.take() {
      let _ = leitor.join();
    }
    Ok(status.code().unwrap_or(-1))
  }
}

impl Drop for ProcessoGerenciado {
  fn drop(&mut self) {
    if self.ativo() {
      encerrar_arvore(self.pid());
      let _ = self.child.wait();
    }
    if let Some(leitor) = self.leitor.take() {
      let _ = leitor.join();
    }
  }
}

fn drenar<R: Read>(reader: R, buffer: Buffer) {
  let mut leitor = reader;
  let mut bloco = [0u8; 4096];
  let mut linha = Vec::new();
  loop {
    match leitor.read(&mut bloco) {
      Ok(0) | Err(_) => {
        if !linha.is_empty() {
          buffer
            .lock()
            .expect("buffer de saída")
            .extend_from_slice(&linha);
        }
        break;
      }
      Ok(tamanho) => {
        let mut inicio = 0;
        for (indice, byte) in bloco[..tamanho].iter().enumerate() {
          if matches!(byte, b'\r' | b'\n') {
            linha.extend_from_slice(&bloco[inicio..=indice]);
            let mut buf = buffer.lock().expect("buffer de saída");
            buf.extend_from_slice(&linha);
            linha.clear();
            inicio = indice + 1;
          }
        }
        if inicio < tamanho {
          linha.extend_from_slice(&bloco[inicio..tamanho]);
        }
      }
    }
  }
}

/// Executa um comando curto capturando toda a saída (sem risco de deadlock).
pub fn capturar_saida(
  programa: &Path,
  argumentos: &[String],
  timeout: Duration,
) -> std::io::Result<String> {
  let mut proc = ProcessoGerenciado::iniciar(programa, argumentos, None)?;
  let ate = Instant::now() + timeout;
  while proc.ativo() && Instant::now() < ate {
    thread::sleep(Duration::from_millis(10));
  }
  if proc.ativo() {
    proc.encerrar(ModoEncerramento::Forcar);
    return Err(std::io::Error::new(
      std::io::ErrorKind::TimedOut,
      format!("tempo esgotado executando {}", programa.display()),
    ));
  }
  let codigo = proc.aguardar()?;
  let saida = proc.ler_disponivel();
  if codigo != 0 {
    return Err(std::io::Error::other(format!(
      "{} saiu com código {}: {}",
      programa.display(),
      codigo,
      saida.trim()
    )));
  }
  Ok(saida)
}

#[cfg(unix)]
fn configurar_grupo(cmd: &mut Command) {
  use std::os::unix::process::CommandExt;
  // pgid = pid do filho; permite encerrar o processo e todos os descendentes.
  cmd.process_group(0);
}

#[cfg(unix)]
fn encerrar_arvore(pid: u32) {
  use nix::sys::signal::{Signal, killpg};
  use nix::unistd::Pid;
  let _ = killpg(Pid::from_raw(pid as i32), Signal::SIGTERM);
  thread::sleep(Duration::from_millis(120));
  let _ = killpg(Pid::from_raw(pid as i32), Signal::SIGKILL);
}

#[cfg(windows)]
fn configurar_grupo(cmd: &mut Command) {
  use std::os::windows::process::CommandExt;
  const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
  // CREATE_NO_WINDOW evita janelas de console piscando.
  cmd.creation_flags(CREATE_NEW_PROCESS_GROUP | 0x0800_0000);
}

#[cfg(windows)]
fn encerrar_arvore(pid: u32) {
  // taskkill /T encerra a árvore de processos no Windows sem depender de Job Objects.
  let mut taskkill = Command::new("taskkill");
  #[cfg(windows)]
  std::os::windows::process::CommandExt::creation_flags(&mut taskkill, 0x0800_0000);
  let _ = taskkill
    .args(["/PID", &pid.to_string(), "/T", "/F"])
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .status();
}

#[cfg(test)]
mod tests {
  use super::{Buffer, drenar};
  use std::io::Cursor;
  use std::sync::{Arc, Mutex};

  #[test]
  fn drena_saida_separada_por_carriage_return_e_newline() {
    let buffer: Buffer = Arc::new(Mutex::new(Vec::new()));
    drenar(
      Cursor::new(b"[download] 50%\rframe=1\nultimo trecho"),
      Arc::clone(&buffer),
    );
    assert_eq!(
      buffer.lock().unwrap().as_slice(),
      b"[download] 50%\rframe=1\nultimo trecho"
    );
  }
}
