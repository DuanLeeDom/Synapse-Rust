# Synapse: Product and Architecture Guide

## 1. Identity
Synapse is an open-source, cross-platform desktop toolkit for everyday media work: downloading, converting and standardizing video, audio and images. It is not a non-linear editor. It prepares material so that editors, and people who never edit, can get on with their work.

## 2. Problems addressed
- Source files arrive in containers and codecs that editing software may reject.
- Command-line tools are powerful but hard to use correctly.
- Repetitive batch conversion wastes time and invites mistakes.

**Audience:** video editors, content creators and general users.

## 3. Principles
1. **Truthful UI.** Show only information that was actually detected. Failures state their cause.
2. **Simple first, detailed on demand.** Good defaults; advanced settings stay out of the way.
3. **Never destroy input.** Originals are preserved.
4. **One source of truth.** Option rules live in the core, not in widgets.
5. **Portable by default.** Platform-specific code is isolated and minimal.

## 4. Architecture
| Module | Responsibility |
|---|---|
| `synapse-core` | Option models, format catalog, argument building, configuration. No UI. |
| `synapse-runtime` | External process execution and related runtime services. |
| `synapse-app` | egui desktop interface, queue, theme and widgets. |
| `synapse-cli` | Command-line front end over the same core. |

Dependency direction: front ends depend on core and runtime; the core never depends on a front end.

**External tools** (yt-dlp, FFmpeg, ImageMagick) do the media work. Arguments are passed as lists, never through a shell. Metadata inspection and download must share the same cookie settings.

## 5. Interface and consistency
- Flow reads top to bottom: source, settings, queue, run.
- Shared tokens and widgets define color, spacing and status.
- Status is conveyed by text, not color alone.
- Long lists open tall enough to be scanned; destructive actions are explicit.

## 6. Extensibility (planned)
Editing software support should be modelled as **data-driven target profiles** rather than as buttons:

- **Target:** application, edition and version range.
- **Capabilities:** accepted containers, codecs, limits and platform caveats, each with a documented source.
- **Operations:** conversions valid for that target.

A registry exposes profiles to the UI and CLI, so adding an application means adding a profile and its tests, not editing unrelated screens. A batch job is then: folder → inspection → profile → preview of actions → execution.

## 7. Portability
Targets are Windows, Linux and macOS. Code must use OS path APIs, avoid shell assumptions, hide child console windows on Windows and locate dependencies per platform. Each release should be verified on every platform it claims to support.

## 8. Quality
Argument builders and parsers are unit-tested. UI changes are checked visually. User-facing errors keep the underlying tool message available.

## 9. Roadmap
1. Reliable previews and an informative download queue.
2. Localization (English default, Brazilian Portuguese, Spanish).
3. Target profiles and pipeline reorganization.
4. Folder-based batch processing with saved presets.
