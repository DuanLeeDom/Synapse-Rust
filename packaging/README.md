# Releasing Synapse

**Test build (publishes nothing):** GitHub → Actions → Release → Run workflow. Download the artifacts at the bottom of the run.

**Release:** `git tag v1.0.0 && git push origin v1.0.0`. A draft release is created; test it, then publish.

| Platform | Files |
|---|---|
| Windows x64 | installer `.exe`, portable `.zip` |
| macOS (Apple Silicon, Intel) | `.dmg` |
| Linux x86_64 | `.AppImage`, `.deb`, `.tar.gz` |

Builds are not code-signed, so Windows SmartScreen and macOS Gatekeeper warn on first launch. yt-dlp, FFmpeg and ImageMagick are not bundled.
