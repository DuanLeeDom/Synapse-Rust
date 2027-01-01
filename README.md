<p align="center">
  <img src="assets/app-icon/hicolor/256x256/apps/com.duanlee.synapse.png" width="128" height="128" alt="Synapse icon: an engraved praying mantis on a green tile">
</p>

<h1 align="center">Synapse</h1>

<p align="center">
  <b>Media automation; the bridge between the web and your timeline, rebuilt in pure Rust.</b><br>
  Download, convert and prepare video, audio and images for your editor,<br>
  in a native desktop app written entirely in Rust. Open source and yours.
</p>

<p align="center">
  <img alt="100% Rust" src="https://img.shields.io/badge/100%25-Rust-b7410e?style=flat-square&logo=rust">
  <img alt="macOS · Windows · Linux · FreeBSD" src="https://img.shields.io/badge/macOS%20%C2%B7%20Windows%20%C2%B7%20Linux%20%C2%B7%20FreeBSD-native-0eb56d?style=flat-square">
  <img alt="License: MIT OR Apache-2.0" src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-3a3a3a?style=flat-square">
  <img alt="Status: early alpha" src="https://img.shields.io/badge/status-early%20alpha-d69e2e?style=flat-square">
</p>

<p align="center">
  <img src="docs/images/synapse-download.png" alt="Synapse Download Service tab in the dark theme" width="100%">
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#everything-in-the-box">Everything in the box</a> ·
  <a href="#built-for-scripts">Scripts</a> ·
  <a href="#under-the-hood">Under the hood</a> ·
  <a href="#get-started">Get started</a> ·
  <a href="#status">Status</a> ·
  <a href="#license-and-credits">License</a>
</p>

<br>

<table>
  <tr>
    <td width="25%" valign="top">
      <h3>🎬 Made for editors</h3>
      Profiles for DaVinci Resolve, Premiere Pro, FilmCraft, Kdenlive and more, so files arrive ready for the timeline.
    </td>
    <td width="25%" valign="top">
      <h3>⚡ Native</h3>
      An egui/eframe interface compiled to machine code. No Electron, no Tauri, no web view.
    </td>
    <td width="25%" valign="top">
      <h3>🧩 One workflow</h3>
      yt-dlp downloads, FFmpeg converts and ImageMagick processes images, all from the same app.
    </td>
    <td width="25%" valign="top">
      <h3>⌨️ Scriptable</h3>
      A headless CLI built on the same core crates as the desktop app.
    </td>
  </tr>
</table>

<br>

## Features

Screenshots of the app built from source and running on Linux.

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/synapse-download.png" alt="Synapse: From a link to a file" width="100%">
      <h3>From a link to a file</h3>
      Paste a URL, choose video or audio, container, codecs and resolution, and let FFmpeg deliver the final format. Browser cookies or a <code>cookies.txt</code> file are supported.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/synapse-pipeline.png" alt="Synapse: Ready for your editor" width="100%">
      <h3>Ready for your editor</h3>
      14 editing profiles with their video formats, audio options and FFmpeg parameters, ready to inspect and copy.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/synapse-imagens.png" alt="Synapse: Images in batch" width="100%">
      <h3>Images in batch</h3>
      Drag files into the window and convert them with ImageMagick, with quality, compression, resizing and metadata options.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/synapse-video.png" alt="Synapse: Local video and audio" width="100%">
      <h3>Local video and audio</h3>
      Drop a file, choose the container and codecs, and convert. Tasks can be cancelled and tool output appears in the console.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/synapse-preferencias.png" alt="Synapse: Your defaults" width="100%">
      <h3>Your defaults</h3>
      Set the destination folder, file naming, video quality, appearance, cookies and network options.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/synapse-sobre.png" alt="Synapse: Built-in diagnostics" width="100%">
      <h3>Built-in diagnostics</h3>
      See at a glance whether FFmpeg, FFprobe, yt-dlp and ImageMagick were found, with paths and versions.
    </td>
  </tr>
</table>

<br>

## Everything in the box

<table>
  <tr>
    <td width="33%" valign="top">
      <h4>🎞️ Video and audio</h4>
      11 containers · 8 video codec options · 8 audio codec options · 9 resolutions. Includes H.264, H.265, VP9, AV1, MJPEG, ProRes, FFV1, AAC, MP3, Opus, Vorbis, FLAC, WAV and ALAC.
    </td>
    <td width="33%" valign="top">
      <h4>🎛️ 14 profiles</h4>
      DaVinci Resolve (Free and Studio) · Premiere Pro · FilmCraft · Kdenlive · Shotcut · OpenShot · Lightworks (Free and paid) · Flowblade · Cinelerra · Custom · Archive · Web
    </td>
    <td width="33%" valign="top">
      <h4>🖼️ 142 image formats</h4>
      A searchable catalog with per-format options. Actual read and write support depends on your ImageMagick build.
    </td>
  </tr>
  <tr>
    <td width="33%" valign="top">
      <h4>🖥️ Desktop app</h4>
      Download, Pipeline, Images, Video, Preferences and About tabs, dark and light themes, accent colors and a console.
    </td>
    <td width="33%" valign="top">
      <h4>🩺 Diagnostics</h4>
      Finds yt-dlp, FFmpeg and ImageMagick on your system and reports their paths and versions.
    </td>
    <td width="33%" valign="top">
      <h4>🔄 Update check</h4>
      Native HTTPS release lookup, with per-OS asset selection and SHA-256 digest verification in the runtime.
    </td>
  </tr>
</table>

<br>

## Light and dark

<p align="center">
  <img src="docs/images/synapse-tema-claro.png" alt="Synapse Download Service tab in the light theme" width="100%">
</p>

## Built for scripts

```sh
# Check the external tools
cargo run -p synapse-cli -- diagnose

# Download and convert
cargo run -p synapse-cli -- download "<url>" --container mp4 --codec-video h264 --codec-audio aac

# Convert a local file
cargo run -p synapse-cli -- convert-video input.mov --container mp4 --codec-video h264

# Convert images in batch
cargo run -p synapse-cli -- convert-image a.png b.png --formato webp --qualidade 85

# List profiles and formats
cargo run -p synapse-cli -- profiles
cargo run -p synapse-cli -- formats
```

Command names, options and the interface are currently in Portuguese.

## Under the hood

| Crate | Responsibility |
|---|---|
| `synapse-core` | Pure rules: settings, catalogs, format and quality decisions, argument building |
| `synapse-runtime` | Process execution, cancellation, HTTP and SHA-256 |
| `synapse-cli` | Headless interface |
| `synapse-app` | Native egui/eframe desktop interface |

- **No shell:** every external command receives its arguments as an `argv` vector.
- **No pipe deadlocks:** stdout and stderr are drained continuously on dedicated threads.
- **Real cancellation:** process groups on Unix, `taskkill /T` on Windows.
- **Portable settings:** `synapse.ini` in the platform's configuration directory.
- **Heritage:** a Rust port of the original Synapse, written in Pascal/Lazarus.
- **Craft conventions:** pure Rust, egui, 2-space indentation and libraries kept apart from the app.
- **Architecture:** see [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) for design principles and planned editor profiles.

## Get started

You need a Rust toolchain with edition 2024 support, plus these tools on your `PATH`:

- [yt-dlp](https://github.com/yt-dlp/yt-dlp)
- [FFmpeg](https://ffmpeg.org/) (`ffmpeg` and `ffprobe`)
- [ImageMagick](https://imagemagick.org/) (`magick`)

```sh
git clone https://github.com/DuanLeeDom/Synapse-Rust
cd Synapse-Rust
cargo run --release -p synapse-app   # the desktop app
cargo test --workspace               # the test suite
```

## Status

> [!IMPORTANT]
> Synapse (Rust) is a **port in progress** and does not yet match the original Pascal app.

Prebuilt releases are produced by the Release workflow for Windows, Linux and macOS. Until a release is published, build it from source as shown above.

Still to be ported:

- Persistent queue storage across app restarts
- Local-media thumbnail generation and `ffprobe`/`identify` services
- Update dialog with background download and installer launch
- Closing the browser to release its cookie database on Windows, and GPU encoder detection
- Editor logos and a separate translation catalog

## License and credits

Synapse was created by Duan Lee and is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. Copyright (c) 2026 Duan Lee and the Synapse contributors. See [NOTICE](NOTICE).

[Contributing](CONTRIBUTING.md) · [Security Policy](SECURITY.md) · [Accessibility](ACCESSIBILITY.md)

The Figtree and JetBrains Mono fonts keep their own licenses, found in [`assets/fonts/`](assets/fonts/). Icon provenance is documented in [`assets/app-icon/`](assets/app-icon/README.md).

Please download only content you have the right to use, and follow each site's terms.

<sub>Product names belong to their respective owners and are used only to describe compatible workflows. Synapse is an independent project and is not affiliated with or endorsed by ArtCraft, Adobe or Blackmagic Design.</sub>

---

<p align="center">
  <img src="assets/app-icon/hicolor/64x64/apps/com.duanlee.synapse.png" width="32" height="32" alt=""><br>
  <sub>Made by <a href="https://github.com/DuanLeeDom">Duan Lee</a>.</sub>
</p>