---
paths:
  - "crates/sapling-desktop/**"
  - "crates/sapling-store/**"
  - "crates/sapling-speech/**"
  - "crates/sapling-ocr/**"
  - "crates/sapling-models/**"
  - "crates/sapling-captions/**"
  - "crates/sapling-media/**"
  - "src/lib/media/host-media.ts"
  - "src/lib/db/tauri.ts"
  - "src/lib/tts/native.ts"
  - "src/lib/asr/native.ts"
  - "src/lib/platform.ts"
---

# Native host

Running and packaging are in `docs/desktop.md`.

- A host adds capabilities, never behaviour. `sapling-desktop` is Tauri glue; the work is in Tauri-free crates.
- `inTauri()` is the only platform test. For anything finer, ask the host (`tts_status`, `asr_status`).
- Commands that wait are `async` with `spawn_blocking`. A status command never takes an engine's mutex.
- `db/tauri.ts` sends store calls one at a time: order matters.
- **On Linux Rust plays the speech** (rodio). Web Audio and `<audio>` are unusable for it on WebKitGTK. Android plays in the webview.
- The microphone stays in the webview; `permissions.rs` grants it on Linux and the manifest declares it on Android.
- `sherpa-onnx` is pinned exactly, because its version is the library's. **There is one ONNX Runtime**: `ort` links sherpa's.
- A model is downloaded, checked, unpacked beside its target and renamed into place, so a model path is absent or whole.
- `LC_NUMERIC` must be `C`: under a comma-decimal locale the ONNX Runtime misreads floats and OCR finds nothing.
- Android commands must also accept bytes as JSON; its IPC has no raw body.
- In a build script, read `CARGO_CFG_TARGET_OS`. `cfg!` there describes the machine that builds.
- `gen/android` is committed and carries hand edits.
- Only `sapling-desktop` and `sapling-media` need `nix develop .#desktop`.
