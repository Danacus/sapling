---
name: gotchas
description: >
  Sapling's log of pitfalls that already cost real debugging time. Load before
  touching TTS/sherpa/Kokoro, Cloudflare headers or redirects, the service
  worker, SQLite/OPFS persistence, the nix flake or pnpm-workspace.yaml — and
  whenever a command or a "fix" fails in a way that doesn't make sense.
user-invocable: false
---

# Gotchas

Each one happened. Add new ones in the same form: symptom, cause, fix, in a line or two.

## Store and core

- **`DataCloneError` on a store call**: a Svelte `$state` proxy crossed `postMessage`. Go through `db/client.ts`, which runs `toPlain()`.
- **"Sapling is already open in another tab"**: the OPFS pool allows one tab. Close the other.
- **`Cannot find module './wasm/sapling_core'`, or old behaviour after a Rust change**: the wasm is a build artefact. Run `pnpm core:wasm`, or use the `pnpm` scripts, which do.
- **A missing row is `undefined`, not `null`**: Rust's `None` crosses wasm that way.
- **`Core` cannot be shared behind a `Mutex`**: it is `!Send` because the wasm host holds a JS function. Give it a thread and send it closures, as `sapling-store` does.
- **wasm-bindgen version mismatch**: the CLI in the flake and the crate must be the same version.
- **wasm link fails, `lld` not found**: build inside the devShell.

## Lessons and readings

- **A prompt change did nothing**: stored challenges keep playing as written. Judge a freshly generated batch.
- **A wrong pinyin**: it comes from pinyin-pro, not the model. Romanize the whole line; do not patch the prompt.

## Speech in the browser

- **Kokoro returns silence or NaN**: the int8 model is broken in wasm (sherpa-onnx#2236). Use fp32.
- **A worker or worklet behaves differently in dev and build**: `static/tts/sherpa-worker.js` and `static/asr/pcm-worklet.js` must stay plain JS outside Vite.
- **`嗯。` when nobody spoke**: SenseVoice never declines. `asr/pcm.ts` drops clips under 0.2 s or about −46 dBFS.
- **Noise while recording**: never connect the capture graph to the speakers. Use `numberOfOutputs: 0`.
- **Right words, wrong speed**: the browser may ignore the requested sample rate. Read `context.sampleRate` back and resample.

## Linux desktop

- **The page vanishes on the first `AudioContext`**: GStreamer plugins are missing. **Every `https` request fails**: `glib-networking` is missing. Use the `desktop` shell.
- **Speech is late, noise or silent**: WebKitGTK's audio output. Playback is rodio's; do not go back to Web Audio or `<audio>`.
- **`NotAllowedError` from the microphone**: WebKitGTK denies unless the app answers `permission-request`. See `permissions.rs`.
- **rodio's stream is `!Send`**: it needs an owning thread, and `alsa-lib` at build time.
- **A release binary shows a white page and asks for `localhost:5173`**: plain `cargo build --release` is a Tauri dev build. It needs the `tauri/custom-protocol` feature, passed in Nix as `buildFeatures`.
- **`generate_context!()` panics**: often a missing `bundle.icon`, resolved from `tauri.conf.json`.
- **The Tauri CLI cannot find the project**: it looks from the working directory. Use the package scripts.
- **Garbage or a crash from sherpa-onnx**: bindings and library versions differ. Keep the `=` pin; never use `sherpa-rs` or nixpkgs' library.
- **Kokoro exits on start**: older sherpa versions need `dict_dir`. Keep passing it.
- **A test comparing audio bytes flakes**: Kokoro is not bit-reproducible.
- **Native OCR finds no text on some machines**: GTK applies a comma-decimal locale and the ONNX Runtime misparses floats (onnx/onnx#8111). `LC_NUMERIC` must be `C`.

## Packaging

- **Nix: `stack overflow; max-call-depth exceeded`**: a `let` name shadows the `with` it reads. That is why the list is called `gst`.
- **Nix build wants the network**: `sherpa-onnx-sys` downloads its library. Set `SHERPA_ONNX_LIB_DIR`.
- **`fetchPnpmDeps` hash mismatch**: it changes with the lockfile. It needs `fetcherVersion = 4`.
- **A new file is missing in Nix**: `git add` it.
- **The AppImage runs only on Nix**: it was linked in the devShell. Build it in CI.
- **The AppImage window never paints (`EGL_BAD_PARAMETER`)**: it bundles old `libwayland-*`. Delete them and repack; Tauri will not run a wrapped `linuxdeploy`.
- **The AppImage has no TLS on NixOS**: the host's `GIO_EXTRA_MODULES` shadows its own. Unset it in the launch hook.

## Android

- **A command refuses its bytes**: Android's IPC sends JSON, not a raw body. Accept both.
- **Nothing in logcat**: a release build logs only with `isDebuggable = true`.
- **Dictation records nothing**: an `AudioContext` made after an `await` starts suspended. Create it in the tap handler.
- **The microphone is denied with no prompt**: the manifest needs both `RECORD_AUDIO` and `MODIFY_AUDIO_SETTINGS`.
- **The status bar covers the app**: the edge-to-edge opt-out does not work here. Pad by the insets in `MainActivity.kt`.
- **Icons, insets or permissions are gone**: `tauri android init` overwrote them. See `docs/desktop.md`.
- **Gradle fails on `node tauri`**: init ran outside a package script. Use `pnpm desktop:android:init`, and keep `"tauri": "tauri"` in `package.json`; Gradle calls it.
- **`tauri icon` finds no config**: run it with `pnpm exec` inside `crates/sapling-desktop`.
- **The app dies on its first spoken word**: sherpa's `.so` files are not in the APK. `CARGO_TARGET_DIR` must stay inside the crate, and a warm cache skips the copy, so CI deletes the `sherpa-onnx-sys-*` build directory first.
- **A build script sees the wrong OS**: `cfg!` is the builder's. Read `CARGO_CFG_TARGET_OS`.
- **A build script runs before its dependency's has finished**: the order is not guaranteed. Let the dependency copy its own files.
- **An update will not install**: another key signed it. Debug keys differ per machine.
- **CI finds no APK**: Gradle names an unsigned one differently. The build falls back to the debug key for that reason.
- **The service worker fails to register**: expected there, and harmless.

## Web build and deploy

- **A chunk stays broken for some visitors**: a missing `/_app/immutable/*` file was answered with a cached 200. It must be a 404.
- **The YouTube frame stops loading**: COOP/COEP blocks it. Leave them off.
- **A page reloads in a loop**: the guard for a failed chunk must be cleared by a real navigation, not by the load the reload caused.
- **`.then` on a dynamic import looks like a chunk failure**: Vite wraps the whole expression. Await the import first, then use it.
- **A worker file is not precached**: `$service-worker`'s `build` list omits `?worker` output, which can also duplicate assets.
- **CI install fails with `ERR_PNPM_IGNORED_BUILDS`**: decide the package under `allowBuilds` in `pnpm-workspace.yaml`.
- **A workflow step's `if:` ignores a secret**: `secrets` is not available there. Pass it through `env`.
