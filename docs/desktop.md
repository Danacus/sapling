# Desktop and Android runbook

One Tauri crate, `crates/sapling-desktop`, hosts the web app over the native core. Traps are in the `gotchas` skill.

## Running

```sh
nix develop .#desktop -c pnpm desktop:dev      # window with hot reload
nix develop .#desktop -c pnpm desktop:build    # target/release/sapling-desktop
nix develop .#desktop -c pnpm desktop:check    # clippy and tests
nix run .                                      # the packaged app
```

For YouTube, set `VITE_YOUTUBE_EMBED_URL` to the hosted page's full URL in `.env`. Without it the video's place says it is not configured.

If a window stays blank on another machine, try `WEBKIT_DISABLE_DMABUF_RENDERER=1`.

## Data

`~/.local/share/app.sapling.desktop/` on Linux, `/data/data/app.sapling.desktop/` on Android:

- `sapling.db` (WAL) and `device-id`, which survives a reset of the app's data
- `tts/` and `asr/`: downloaded models
- the webview's own storage, which holds the API key and settings

Deleting the directory is a factory reset. If the database cannot open, the app starts and shows why.

## What the Linux webview cannot do

These are WebKitGTK's limits. Do not try to work around them again.

- No OPFS and no speech recognition: both are native.
- No permission prompt: `permissions.rs` allows the microphone and refuses the camera.
- Audio output is late or noise: Rust plays speech.
- Without GStreamer's plugins the first `AudioContext` kills the page. Without `glib-networking` every `https` request fails. Both are missing only at run time.
- YouTube pauses a second or two late. That is the engine, not the frame bridge.

## Models

Specs (URL, size, SHA-256, required files) are in `crates/sapling-speech/src/specs.rs`; `sapling-models` installs them. Tests that need one skip when it is absent. To install and run them:

```sh
nix develop .#desktop -c cargo test -p sapling-speech --test voice -- --ignored --nocapture
nix develop .#desktop -c cargo test -p sapling-speech --test dictation -- --ignored --nocapture
```

Checking the other engines by hand:

```sh
cargo run -p sapling-captions --features native --example transcript -- <video_id> [lang] [--auto]
cargo run --release -p sapling-ocr --example page -- page.ppm zh-server
```

## Native libraries

- `sherpa-onnx` is pinned with `=`. Its build script downloads the library of that same version. Nix fetches it instead and sets `SHERPA_ONNX_LIB_DIR`; after a bump, update the archive hashes in `flake.nix`.
- It links statically on desktop and ships as `.so` files on Android.
- `ort` uses sherpa's ONNX Runtime. Its `api-*` feature must not exceed that runtime's version.
- The shell and the package share their library lists in `flake.nix` (`desktopLibs`, `gst`).

## Linux packages

**Nix** (`nix build .#sapling-desktop`). When `pnpm-lock.yaml` changes, set the `fetchPnpmDeps` hash to `""`, build, and copy the `got:` value. The sync and embed URLs are arguments:

```nix
sapling-desktop.override { syncUrl = "https://…"; youtubeEmbedUrl = "https://…/youtube.html"; }
```

**AppImage** (`pnpm desktop:appimage`). CI only, on Ubuntu 22.04 with its own toolchain: linked under Nix it would run only on Nix machines. After Tauri builds it, the job unpacks the image, deletes `libwayland-*`, adds `unset GIO_EXTRA_MODULES` to the GTK hook, repacks and checks it. On NixOS run it with `appimage-run`.

## Android

Built by the `android` job in `.github/workflows/deploy.yml`, for arm64 only. The web bundle comes from the Nix shell, the Rust half from rustup, the SDK and NDK from the runner. `pnpm desktop:android` expects `build/` to exist.

```sh
adb install -r app-universal-release.apk
adb logcat -s Tauri/Console:*
```

### Versions and releases

The version is `MAJOR.MINOR.N`: the first two from `crates/sapling-desktop/tauri.conf.json`, bumped by hand, and N the number of commits. N is also the `versionCode`, which may never go down, so **never force-push `main`**.

A push to `main` publishes prerelease `v<version>` with the APK and the AppImage. The newest ten are kept. On a phone, Obtainium follows them with **Include prereleases** on.

### Signing

One key signs every APK; with another key, every device must uninstall first. It lives outside the repo in `~/.config/sapling/android-signing/`. **Back it up.** CI reads it from secrets:

| Secret | Value |
|---|---|
| `ANDROID_KEYSTORE_BASE64` | `base64 -w0 sapling-upload.jks` |
| `ANDROID_KEYSTORE_PASSWORD` | the store password |
| `ANDROID_KEY_ALIAS` | `sapling` |
| `ANDROID_KEY_PASSWORD` | the same password |

Without them the build uses Gradle's debug key and nothing is published.

### Regenerating `gen/android`

It is committed, and CI never regenerates it. For a new Tauri version (the SDK, NDK and rustup are only checked for, so empty ones do):

```sh
mkdir -p /tmp/sdk /tmp/ndk /tmp/bin
printf 'Pkg.Revision = 27.2.12479018\n' > /tmp/ndk/source.properties
printf '#!/bin/sh\nexit 0\n' > /tmp/bin/rustup && chmod +x /tmp/bin/rustup
ANDROID_HOME=/tmp/sdk NDK_HOME=/tmp/ndk PATH="/tmp/bin:$PATH" pnpm desktop:android:init
```

Then restore the hand edits from the diff:

1. **Icons**: in `crates/sapling-desktop`, run `pnpm exec tauri icon ../../static/icons/icon-512.png`, delete the `icons/` it also writes, and keep the background colour in `values/ic_launcher_background.xml`.
2. **Insets**: `MainActivity.kt` pads the content view by the system bars, and `values/themes.xml` paints behind them.
3. **Manifest**: `RECORD_AUDIO`, `MODIFY_AUDIO_SETTINGS` and the optional microphone feature.
4. **Gradle**: signing and `isDebuggable` in `app/build.gradle.kts`.

Finally check that no local path leaked in: `grep -rn '/home/\|/nix/store' crates/sapling-desktop/gen` prints nothing.
