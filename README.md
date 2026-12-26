# Synapse (Rust)

Port multiplataforma do **Synapse** (original em Pascal/Lazarus, `C:\Users\Duan\Documents\dev\Synapse`) para **Rust puro**, seguindo as convenções da suite Craft (`storytold`): Rust puro, sem Tauri/Electron/webview, egui/eframe para a interface nativa, indents de 2 espaços e separação clara entre bibliotecas e aplicação.

## Objetivo

Mesma proposta do original: **a ponte entre a web e a timeline**. Baixar mídia via `yt-dlp`, converter/normalizar via `FFmpeg` e processar imagens via `ImageMagick`, produzindo arquivos prontos para editores não lineares (DaVinci Resolve, Premiere Pro, FilmCraft etc.) em um único fluxo — agora compilando e rodando em **Windows, Linux, macOS e FreeBSD**.

## Arquitetura

| Crate | Equivalente Pascal | Responsabilidade |
|---|---|---|
| `synapse-core` | `uconfig`, `udependencias`, `udownloadcatalog`, `udownloadmodel`, `uvideoproc`, `uimageformats`, `uversao` | Regras puras: INI, catálogos, decisões de formato/qualidade, construção de argumentos argv |
| `synapse-runtime` | `uprocessos`, `uupdatercore` | Execução de processos (drenagem de pipes, cancelamento por grupo de processos), HTTP nativo e SHA-256 |
| `synapse-cli` | — | Interface headless/automação: serta todas as operações sem GUI |
| `synapse-app` | `umainview` + frames `.lfm` | GUI nativa egui/eframe com as abas do Synapse |

### Diferenças em relação ao original (para compatibilidade real entre SOs)

- **Nenhum comando passa por shell.** Todos os argumentos são vetores `argv`, construídos em `synapse-core`.
- **Drenagem contínua de stdout/stderr** em threads dedicadas — elimina os deadlocks de pipe do `poWaitOnExit`.
- **Cancelamento por grupo de processos**: `process_group(0)` no Unix (Linux/macOS/FreeBSD) e `CREATE_NEW_PROCESS_GROUP` + `taskkill /T` no Windows, sem depender de Windows Job Objects para matar descendentes.
- **Atualizador nativo**: HTTP via `reqwest` (rustls) e SHA-256 via `sha2` — sem `curl.exe`, `certutil.exe`, PowerShell nem `sha256sum -a 256` (que era um bug latente no Unix).
- **Caminhos de configuração**: `dirs::config_dir()` (`%APPDATA%` no Windows, `$XDG_CONFIG_HOME` no Linux, `~/Library/Application Support` no macOS), preservando o formato `synapse.ini` e a seção `[dependencies]`.
- **Strings UTF-8**: elimina a mosaico de CP1252 dos arquivos `.lfm`.
- **Instalador multiplataforma**: seleção de `.exe`, `.dmg`/`.pkg` ou `.AppImage`/`.deb`/`.rpm` conforme o SO.

## Requisitos externos

Os mesmos três do original, localizados automaticamente no PATH ou em `[dependencies]`:

- `yt-dlp`
- `ffmpeg` / `ffprobe`
- `ImageMagick` (`magick`)

## Comandos

```bash
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p synapse-cli -- --help
cargo run -p synapse-app
```

## Estado atual (port em andamento)

**Implementado e testado:**

- `synapse-core`: `synapse.ini` com preservação de `[dependencies]`, resolvedor de dependências, catálogo completo de 11 containers / 8 codecs de vídeo / 8 de áudio / 9 resoluções, modelo de download (harmonizar, validar, `montar_ytdlp`, `montar_ffmpeg`), 14 perfis de editores com geração exata de formatos e opções de áudio, 142 formatos de imagem com recursos e construtor de argumentos, versão e comparação semver.
- `synapse-runtime`: execução de processos com drenagem contínua de pipes, cancelamento suave (`q`) ou forçado por grupo de processos, captura com timeout; atualizador nativo via `reqwest` + `sha2` com seleção de asset por SO e verificação de digest.
- `synapse-cli`: `diagnose`, `profiles`, `formats`, `download`, `convert-video`, `convert-image`, `check-update` — todas as operações funcionam sem GUI.
- `synapse-app`: GUI nativa egui com abas Download Service, Media Pipeline, Image Processor, Video Processor, Preferências e Sobre, execução assíncrona em threads e console de log.

**Ainda não portado do original Pascal (próximas etapas):**

- Filas persistentes com estados por item (imagem, vídeo local e pipeline) e reordenação por arraste;
- Pool de 4 threads para geração de miniaturas e serviços `ffprobe`/`identify`;
- Diálogo de atualização com download em background e lançamento do instalador por plataforma;
- Fechamento de navegador para liberar banco de cookies no Windows e detecção de GPU (NVENC/AMF/QSV/VAAPI/VideoToolbox);
- Logos dos editores e catálogo de traduções separado.

> O que está implementado foi verificado com `cargo test` (15 testes), `cargo clippy` (0 avisos), conversão real de imagem (ImageMagick → WebP) e vídeo (FFmpeg → MKV H.264/AAC), e abertura da GUI. Nada é apresentado como concluído além disso.
