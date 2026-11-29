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

Each entry is here because it already went wrong once. Append rather than
rewrite; a dated line about a real incident is worth more than a tidy rule.

## Persistence

- **Never hand a Svelte `$state` proxy across `postMessage`.** IndexedDB and
  Dexie are gone, but the reason for `toPlain()` survived them: every backend
  call crosses `postMessage` to the SQLite Worker, which uses structured clone
  and throws `DataCloneError` on a bare Proxy just the same. `db/client.ts`
  runs every argument through `toPlain()` at the transport, so no caller has
  to — and nothing on the window thread may bypass the client to reach the
  Worker. Repositories are the only store access.
- API key and prefs live in **localStorage** (`ll.*` keys, via `db/settings.ts`
  and `$lib/prefs`) — never in the store, and never in the JSON export.
- **The SQLite SAH-pool VFS is exclusive.** Only one tab can hold `/sapling.db`
  at a time; a second tab's boot fails with "Sapling is already open in another
  tab." — close the other tab and reload. There is no leader election.
- **The core is a build artefact.** `src/lib/db/wasm/` is gitignored and
  written by `pnpm core:wasm`; `Cannot find module './wasm/sapling_core'` from
  vitest or svelte-check means it has not run. Every `pnpm dev|build|check|test`
  script chains it first (explicitly, not via `pre*` hooks), so use those rather
  than calling `vite`/`vitest` directly after touching `crates/`. A stale
  artefact runs stale merge rules silently — the golden tests are what notice.
- **`undefined` does not cross the wasm boundary; `null` does.** `host.ts`
  sends arguments as a JSON array, so a trailing `undefined` becomes `null` and
  `sapling-protocol` reads `null` as "absent" — which is why no `Backend` argument
  may mean something by being `null`. Answers go the other way: a method that
  returns nothing, or a read of a missing row, returns no string at all and the
  host hands back `undefined`, matching the TypeScript signatures.

## TTS

- The int8 Kokoro variant is a **known upstream NaN/silence bug in the WASM
  build**. It is smaller and it is tempting. Don't "optimize" back to it; the
  fp32 artifacts (~439MB) are the working ones.
- **2026-09-05, the other half of that:** the int8 bug does *not* reproduce
  natively. `kokoro-int8-multi-lang-v1_1` under native sherpa-onnx synthesized
  six clips across Mandarin and English with zero NaN samples and normal peaks,
  where the WASM build returns all-`NaN`. So sherpa-onnx#2236 is a fact about
  that Emscripten build, not about the quantized weights — and it is still not a
  reason to ship int8 on the desktop, because one model on both hosts is worth
  more than 218 MB.
- `static/tts/sherpa-worker.js` is **plain JS outside Vite on purpose** — a
  bundled TS worker diverged between dev and build. Config reaches it via the
  init message from `sherpa.ts`; `models.ts` is the single source of truth for
  artifact URLs and sizes.
- Audio failures must degrade silently to fallback. Sound never blocks gameplay.

## ASR

- **SenseVoice does not decline to answer (2026-09-07).** Half a second of
  digital silence transcribes as `嗯。` — it fills the hole. So a muted or
  unplugged microphone would put a filler word in the composer of a learner who
  said nothing, and Web Speech's silent `no-speech` would not be honoured. The
  gate is `src/lib/asr/pcm.ts` (nothing shorter than 0.2 s, nothing quieter than
  about −46 dBFS peak) and it is deliberately *not* in the host: the host
  reports what the recognizer said, and the "no-speech is silent" contract is
  `$lib/asr`'s. It is a gate and not a VAD — a live microphone in a quiet room
  passes it, and that capture really can come back as a filler. That is the case
  the composer exists to absorb.
- **A capture graph must not be connected to `AudioContext.destination`.** Build
  the `AudioWorkletNode` with `numberOfOutputs: 0`, which is what makes it a pure
  sink. Connecting a recorder to the speakers — even through a zero-gain node —
  opens an output device, and on the Tauri desktop Web Audio *output* plays noise
  or silence (see the entry below), so the one way to make a noise while the
  learner is dictating is to build the graph the tutorials build.
- **`AudioWorklet.addModule` takes a URL**, so the processor is plain JS in
  `static/asr/`, outside Vite, for the same reason `static/tts/sherpa-worker.js`
  is: the worklet scope has no `window` and its globals (`registerProcessor`,
  `AudioWorkletProcessor`) exist nowhere else, and a bundled one is a chunk graph
  waiting to diverge between dev and build.
- **Ask for the sample rate; do not assume you got it.** `new AudioContext({
  sampleRate: 16000 })` is taken by both webviews and lets the browser's own
  resampler do the work, but the option may throw, and a context that came back
  at 48 kHz produces no error anywhere — just a transcript of the right words at
  the wrong speed. `pcm.ts` reads `context.sampleRate` back and resamples,
  averaging the decimation window rather than dropping samples (unfiltered 3:1
  decimation folds everything above 8 kHz into the speech band).

## Desktop (Tauri)

- **2026-09-05: in WebKitGTK without the GStreamer plugins, `new AudioContext()`
  kills the whole web process.** Not a silent failure, not a caught exception —
  the page vanishes and stderr shows `GStreamer element appsink not found`
  followed by `GStreamer-CRITICAL` assertions. WebKitGTK routes *Web Audio*
  through GStreamer, not just `<video>`, so this is every spoken word.
  `flake.nix`'s `desktop` shell carries `gst-plugins-{base,good,bad}` +
  `gst-libav` and exports `GST_PLUGIN_SYSTEM_PATH_1_0` for this reason.
  `glib-networking` (`GIO_MODULE_DIR`) is the same shape of trap one step
  earlier: runtime-only, no build error, every `https://` request fails.
- **2026-09-06, the sequel: with the plugins present, WebKitGTK's audio output
  is still not usable for speech.** Nothing crashes and nothing logs. `<audio>`
  over a blob plays the right sound about a second late, every time, because a
  fresh GStreamer pipeline is built per clip. Web Audio, which would build one
  pipeline and keep it, is worse: a bare oscillator alternates between clean and
  noise across runs and an `AudioBufferSourceNode` plays silence, while
  `decodeAudioData` on the same page is provably correct. Two commits went into
  that (e273058, reverted by f78eff6) before playback moved to the Rust host
  (`tts_play`/`tts_stop`, `crates/sapling-speech/src/tts/play.rs`). **Do not
  re-attempt Web Audio here**, and do not "simplify" the desktop back to
  `<audio>` — it is the fallback on purpose. The GStreamer plugins above are
  still required, for the reader's `<video>` and the YouTube frame.
- **rodio's output stream is `!Send`** (it holds a `cpal::Stream`), so it takes
  the same one-owning-thread-and-a-channel shape `Core` does — and cpal's ALSA
  backend needs `alsa-lib` in the devShell at *build* time. That one fails
  loudly, unlike the three runtime-only traps above; at runtime on NixOS the
  ALSA default device reaches PipeWire through its plugin and needs nothing.
- **WebKitGTK has no OPFS** (`navigator.storage.getDirectory` is `undefined`)
  and no `SpeechRecognition`. The first is why the desktop build must run the
  native core — the sqlite-wasm/OPFS Worker cannot boot there at all. Both were
  measured, along with working cross-origin `fetch` to OpenRouter and a working
  YouTube iframe, from the real `tauri://localhost` origin; the standing
  findings are under "What the webview cannot do" in `docs/desktop.md`, and
  the measurements are in commit ffacf14.
- **WebKitGTK denies `getUserMedia` unless the *app* answers
  `permission-request`, and wry does not (2026-09-07).** There is no permission
  prompt in this webview: it emits `permission-request` on the `WebKitWebView`
  and denies the request when nothing handles the signal. wry 0.55.1's
  `src/webkitgtk/mod.rs` sets WebGL, WebAudio and clipboard settings on that
  view and never connects it, and Tauri connects nothing — so every desktop
  dictation died instantly on a `NotAllowedError`, which `src/lib/asr/native.ts`
  faithfully reported as "Microphone access is blocked. Allow it in your browser
  settings to dictate." There is no such setting to find. The fix is
  `crates/sapling-desktop/src/permissions.rs`, connected from `setup` over
  `with_webview`, Linux only: allow a `UserMediaPermissionRequest` for audio and
  not video, deny anything wanting a camera, return `false` for everything else.
  `enable-media-stream` is **not** the cause — it is already `true` on WebKitGTK
  2.52.6, and setting it changes nothing on its own. Two things that make this
  hard to see: the message points at a browser UI that does not exist, and
  Android is fine, because wry's own `RustWebChromeClient.onPermissionRequest`
  answers there (see the Android entry below, which is the same bug from the
  other end).
- **`Core` is `!Send`, so `Mutex<Core>` is not a way to share it.** Its `Sql`,
  clock, ids and calendar are plain boxed trait objects and have to stay that
  way, because the wasm host's `JsSql` holds a `js_sys::Function`. Adding
  `+ Send` to the core's bounds would break the browser build. `sapling-store` gives
  the core its own thread and posts closures to it instead.
- **A bare `cargo build --release` of the desktop crate is still a Tauri *dev*
  build (2026-09-21).** Tauri's dev/release switch is not the profile: `tauri`'s
  `build.rs` sets `dev = !custom_protocol`, so without the `tauri/custom-protocol`
  feature — which `cargo tauri build` passes and nothing else does — the
  window loads `devUrl` and shows a white page with 503s from
  `localhost:5173`. The nix package passes it via `buildFeatures`; and it *is*
  `buildFeatures`, not `cargoBuildFeatures` — `buildRustPackage` overwrites the
  latter with the former, so the wrong name evaluates to `[ ]` without a
  warning (`nix eval .#sapling-desktop.cargoBuildFeatures` shows what cargo
  will get).
- **In a nix `let`, a binding shadows a `with`.** `gstreamer = with
  pkgs.gst_all_1; [ gstreamer ... ]` refers to *itself* and fails with
  `error: stack overflow; max-call-depth exceeded`, which reads like a nixpkgs
  bug and is not one. The binding is named `gst`.
- `cargo tauri` finds a project by the `tauri.conf.json` beside a `Cargo.toml`,
  searching the cwd and `src-tauri/`. There is no `src-tauri/` here, so the
  scripts `cd crates/sapling-desktop` first, and `beforeDevCommand` carries an
  explicit `cwd: "../.."` to run `pnpm dev` back at the repo root.
- **`bundle.icon` paths resolve relative to `tauri.conf.json`, and a missing one
  fails inside `generate_context!()`** — a proc-macro panic pointing at
  `.run(...)`, not at the config.
- **Use k2-fsa's own `sherpa-onnx` crate, not the third-party `sherpa-rs`.**
  `sherpa-rs` is deprecated and its README says so. The four entries below are
  what it cost while it was the dependency (2026-09-05 → 2026-09-07); all four
  are gone now, and every one of them is a reason not to go back.
  - **`sherpa-rs` 0.6.8 frees the rule-FST path before sherpa-onnx reads it.**
    `KokoroTts::new` does `raw.rule_fsts.map(|v| v.as_ptr()).unwrap_or(null())`,
    and `Option::map` *consumes* the `CString` — so the pointer dangles the
    moment the closure returns. The symptom is `Rule fst '<mojibake>' does not
    exist`, then `Errors in config`, then a null engine and a SIGSEGV on the
    next call. Present on the crate's `main` too. It only bites when
    `rule_fsts`/`rule_fars` are non-empty — which for Chinese they must be, or
    digits fall through to espeak and "3" is read as English "three" inside a
    Chinese sentence. It forced twenty lines of hand-rolled FFI and the crate's
    only `unsafe`. The official wrapper's `OfflineTts::create` keeps its
    `CString`s in a `Vec` across the call and does not have the bug.
  - **Its bindings must not be linked against nixpkgs' `sherpa-onnx`.** It
    vendored headers for one exact tag (v1.12.9) and fetched k2-fsa's prebuilt
    libraries for that tag; nixpkgs shipped 1.12.38, whose
    `SherpaOnnxOfflineTtsModelConfig` gained three members, so every field after
    it moves and the two sides silently disagree. `SHERPA_LIB_PATH` made that
    trivially easy to do and nothing warned. The same hazard is why
    `sherpa-onnx` is pinned `=` today: **the crate version is the sherpa-onnx
    tag**, and a `^` requirement would let a lockfile update move the library
    out from under the bindings.
  - **It ran bindgen**, so the devShell needed `rustPlatform.bindgenHook` and a
    libclang, and so would any CI job. `sherpa-onnx-sys`'s bindings are
    pregenerated; nothing in this repo runs bindgen any more.
  - **It linked dynamically and its `.so` files were not found at runtime.** It
    copied sherpa-onnx and onnxruntime into `target/<profile>/` and
    `target/<profile>/deps/` without an rpath, so the binary died with
    `libsherpa-onnx-c-api.so: cannot open shared object file` and `build.rs`
    needed `cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN`. Their own dependency on
    libstdc++ was a second, separate trap: `DT_RUNPATH` on the executable is not
    consulted for a shared library's dependencies, so the devShell also had to
    put `stdenv.cc.cc.lib` on `LD_LIBRARY_PATH` — the same runtime-only shape as
    `glib-networking` and GStreamer. `sherpa-onnx` links **statically** on
    desktop targets and both went away.
- **Kokoro v1.1 needs `dict_dir` on sherpa-onnx before v1.12.15.** The browser
  worker leaves it empty with a comment saying a dict dir "only logs a not-used
  warning" — true from v1.12.15. Before that the multi-lingual frontend refuses
  to start: `please pass --kokoro-lexicon and --kokoro-dict-dir`, then
  `exit(255)`. The archive's own `dict/` is what it wants, and the desktop host
  still passes it even on a newer library, because the directory is one of the
  files its "is the model installed" check names.
- **Native Kokoro is not bit-reproducible.** ONNX reduces in whatever order its
  threads finish, so the same phrase twice differs in the low bits of some
  samples and by a few samples of length (measured: 181454 vs 181442 bytes).
  Fine in practice — clips key on text, speaker and speed — but a test that
  asserts equal bytes will flake.
- **`sherpa-onnx-sys` downloads its library at build time, and the nix sandbox
  has no network (2026-09-21).** The crate's `build.rs` fetches
  `sherpa-onnx-v<version>-linux-x64-static-lib.tar.bz2` from the GitHub release
  of the same tag into `target/sherpa-onnx-prebuilt/`, which is fine in a shell
  and impossible inside `nix build`. It honours `SHERPA_ONNX_LIB_DIR` (a
  directory holding the `.a` files — the archive's `lib/`) and, alternatively,
  `SHERPA_ONNX_ARCHIVE_DIR` (a directory holding the archive under its exact
  name). `flake.nix` `fetchzip`s the archive and sets the first; the version is
  read out of `Cargo.lock` so a bump of the `=1.13.8` pin fails the hash instead
  of linking the old library under new bindings. The archive unpacks to a
  single `lib/` directory, so `fetchzip`'s default `stripRoot` gives
  `${sherpaLibs}/lib` directly.
- **An AppImage must not be built under nix (2026-09-21).** A binary linked in
  the `desktop` devShell has `/nix/store/...-glibc/lib/ld-linux-x86-64.so.2` as
  its interpreter and every library on its RUNPATH under `/nix/store`, and
  `linuxdeploy` does not rewrite the interpreter — so the image runs on a nix
  machine and nowhere else, which is exactly backwards. The `appimage` CI job
  builds the Rust half with rustup's cargo against Ubuntu 22.04's apt WebKitGTK,
  and gets node and pnpm for the Tauri CLI from `nix shell nixpkgs#nodejs_22
  nixpkgs#pnpm` (bin directories only) rather than `nix develop`, whose stdenv
  puts nix's `cc` first on PATH and links nix's glibc all over again. The job's
  check step `readelf`s the extracted image for `/nix/store` for this reason.
- **The AppImage must not carry `libwayland-*` (2026-09-21).** linuxdeploy's
  GTK plugin bundles Ubuntu 22.04's four `libwayland-*.so`, and on a host whose
  mesa is newer than they are (NixOS under `appimage-run`) WebKit aborts its
  web process with `Could not create default EGL display: EGL_BAD_PARAMETER`
  — a window that opens and never paints. `WEBKIT_DISABLE_DMABUF_RENDERER`,
  `WEBKIT_DISABLE_COMPOSITING_MODE`, `LIBGL_ALWAYS_SOFTWARE` and `EGL_PLATFORM`
  change nothing; deleting the four libraries from the extracted AppDir fixes
  it outright (`appimage-run -w <dir>`). Tauri passes linuxdeploy a fixed
  argument list, and **a wrapper script at its
  `~/.cache/tauri/linuxdeploy-x86_64.AppImage` path fails Tauri's spawn with a
  bare `No such file or directory`** even though the same script runs from
  bash — so the `appimage` job unpacks the finished image, deletes the four
  files and packs it again with the `linuxdeploy-plugin-appimage.AppImage`
  Tauri caches beside it (appimagetool over the same AppDir), and the check
  step fails if any made it back in.
- **The AppImage must clear `GIO_EXTRA_MODULES` (2026-11-29).** NixOS exports
  it (glib-networking, dconf, gvfs). GIO scans those directories before the
  image's `GIO_MODULE_DIR` and blocks duplicates by file name, so the host's
  `libgiognutls.so` shadows the bundled one, fails against the bundled gnutls
  (`version 'GNUTLS_3_7_4' not found`), and the webview has **no TLS backend**:
  every HTTPS fetch fails. The `undefined symbol: g_task_set_static_name` /
  `g_assertion_message_cmpint` lines are the same mismatch against the bundled
  glib 2.72. The `appimage` job's repack appends `unset GIO_EXTRA_MODULES` to
  `apprun-hooks/linuxdeploy-plugin-gtk.sh`, and the check step greps for it.
- **`fetchPnpmDeps` needs `fetcherVersion = 4` with pnpm 11 (2026-09-21)**, and
  its hash covers the whole pnpm store the lockfile describes, so it rots on
  every `pnpm-lock.yaml` change: set it to `""`, build, copy the `got:` value
  back. `pnpm.fetchDeps` is the deprecated spelling of the same fetcher; the
  top-level `fetchPnpmDeps`/`pnpmConfigHook` are the current ones. The hook
  installs with `--ignore-scripts`, so `workerd`'s postinstall (which wants the
  network) never runs and `allowBuilds` is not consulted.

## Android (the same crate, built only in CI)

- **Tauri's Android IPC has no raw body (2026-09-07).** `tauri::ipc::InvokeBody`'s
  docs: "On Android, `InvokeBody::Raw` is not supported. The enum will always
  contain `InvokeBody::Json`." The IPC script never uses the custom protocol
  there because the WebView cannot expose a request body, and a `Uint8Array`
  payload becomes a JSON array of numbers over `postMessage`. `asr_transcribe`
  matched `Raw` only, so every phone dictation was refused with "takes the
  audio as a raw body, not as JSON" — the first thing the console said once a
  release build could log at all. Commands that take bytes and exist on Android
  accept `Json` as `Vec<u8>` too.
- **A release APK logs nothing from the WebView (2026-09-07).** `Tauri/Console`
  lines exist only because wry's `RustWebChromeClient` forwards console
  messages through its `Logger`, and `Logger` drops every level, `error`
  included, unless `BuildConfig.DEBUG`. Every log read off a phone before the
  signing switch came from a debug build; after it, `adb logcat -s
  Tauri/Console:*` is empty whatever the page does. The committed
  `build.gradle.kts` sets `isDebuggable = true` on `release` for the spike, and
  `chrome://inspect` (devtools on) is the other way in. Neither survives
  distribution.
- **An `AudioContext` made after `await getUserMedia` is born suspended on a
  phone (2026-09-07).** Chromium's autoplay policy, Android's WebView
  included, lets a context start only inside a user gesture, and the gesture is
  spent by the time the permission prompt resolves. The first dictation on a
  phone captured zero samples and ended silently as "nothing was said", with an
  empty log. `src/lib/asr/native.ts` now creates and resumes the context
  synchronously in `dictateNatively`, before anything is awaited, and the
  dropped-utterance path logs sample count, peak and `context.state` so the
  three silent causes can be told apart. Desktop never showed it: WebKitGTK
  and desktop Chromium are lax about it.
- **`gen/android` is committed now (2026-09-07), and CI must not regenerate it.**
  It was generated per run until the app's icons and the edge-to-edge fix turned
  out to have no home but that tree — `tauri android init` writes Tauri's
  defaults back over both, and over the microphone permissions that joined them.
  The job checks the directory exists and fails if it does not. What `tauri android build` rewrites per run is covered by the
  generated project's own nested `.gitignore` files, so a build leaves the tree
  clean; the root `.gitignore` keeps only `gen/schemas/`.
- **`tauri icon` has no "Android only" flag**, and a pnpm *script* runs it from
  the repo root where there is no `tauri.conf.json`. So it is the one Tauri call
  here that wants `pnpm exec`, from `crates/sapling-desktop` — and it writes a
  desktop and iOS set into `crates/sapling-desktop/icons/` beside the mipmaps it
  was run for. Nothing reads that directory (`bundle.icon` names
  `static/icons/icon-512.png` and bundling is off); it is gitignored.
- **`android:windowOptOutEdgeToEdgeEnforcement` does not fix an overlapping
  status bar here, twice over.** Tauri's `MainActivity` template calls
  `enableEdgeToEdge()` explicitly, and the attribute only switches off the
  *framework's* enforcement — it cannot undo a window the app itself made
  edge-to-edge. And the generated project targets SDK 36, where the attribute is
  deprecated and ignored on an Android 16 device (it still works there for an
  app running on Android 15). The fix that holds on every version is insets as
  padding on the activity's content view, which is the `FrameLayout` wry calls
  `setContentView(webView)` on, so the WebView is sized to the safe area.
- **`tauri android init` writes the Gradle → CLI callback out of `argv[0]`, and
  gets it wrong unless a package manager is in the environment.** The generated
  `gen/android/buildSrc/.../BuildTask.kt` runs the Tauri CLI once per ABI
  (`android android-studio-script`), and `src/mobile/init.rs` picks that command
  by looking at how *you* invoked it: argv[0] with a `node` stem sends it
  looking for `PNPM_PACKAGE_NAME` or `npm_execpath`, and with neither set it
  falls back to `node tauri …` — which is not a thing, because there is no file
  called `tauri` in `crates/sapling-desktop`. `pnpm exec tauri android init`
  produces exactly that, and it fails much later, inside Gradle. Run the init
  through a **package.json script** (`pnpm desktop:android:init`) so
  `PNPM_PACKAGE_NAME` is set and the callback comes out `pnpm tauri android
  android-studio-script` — which is also why `"tauri": "tauri"` exists in
  `package.json` and must stay: Gradle calls it by that name, from
  `crates/sapling-desktop`, and pnpm walks up to the root manifest to find it.
- **`tauri android init` needs the SDK, the NDK *and* rustup just to write
  files — but it never uses them.** It checks `ANDROID_HOME`, reads
  `$NDK_HOME/source.properties` for a version, and shells out to `rustup target
  add` before it generates anything. There is no "generate the project offline"
  mode, and there does not need to be: two empty directories, a one-line
  `source.properties` and a `rustup` shim that exits 0 satisfy every check, and
  the tree that comes out is the real one. That is how `gen/android` was written
  on a machine with no Android tooling (`docs/desktop.md` has the snippet).
  Check the result for absolute paths — `BuildTask.kt` is where a path from the
  generating machine would land — but with the init run as a pnpm script the
  callback is just `pnpm`.
- **A build script's `#[cfg(target_os = …)]` is the *host's*.** `build.rs` runs
  on the machine doing the building, so the attribute answers for the laptop and
  not for the phone. `CARGO_CFG_TARGET_OS` is the question actually being asked;
  in this crate it decides whether to copy sherpa-onnx's `.so` files into the
  Android project's `jniLibs/`.
- **wry already grants the WebView's microphone request; the manifest is what is
  missing (2026-09-07).** wry 0.55.1's `RustWebChromeClient.onPermissionRequest`
  handles `android.webkit.resource.AUDIO_CAPTURE` by launching a runtime request
  for `RECORD_AUDIO` **and** `MODIFY_AUDIO_SETTINGS` and calling `request.grant`
  only if *every* one comes back granted, and wry installs that client itself
  (`main_pipe.rs`'s `setWebChromeClient`), so `TauriActivity` inherits it and no
  `MainActivity` override is needed. What it cannot do is declare them: Android
  denies a runtime request for an undeclared permission with **no prompt at
  all**, and because the callback demands all of them, forgetting the
  normal-protection `MODIFY_AUDIO_SETTINGS` fails the whole grant as surely as
  forgetting the dangerous `RECORD_AUDIO` would. Both are in the committed
  `AndroidManifest.xml` now — a file `tauri android init` overwrites, so it is
  one of the three edits `docs/desktop.md` says to redo after a regeneration.
- **A feature may name an optional dependency that only exists for some
  targets.** `speech = ["dep:rodio", …]` with `rodio` declared under
  `[target.'cfg(not(any(target_os = "android", target_os = "ios")))'.dependencies]`
  resolves to nothing on Android and to the player everywhere else — one
  feature, no second configuration to keep in step. `cargo tree -p
  sapling-desktop --target aarch64-linux-android` is how to check what a target
  actually gets.
- **`sherpa-onnx-sys` packages its Android `.so` files only when Cargo's target
  directory is beside `tauri.conf.json`.** Its lookup is `<cargo target
  dir>/../tauri.conf.json`; with the workspace default that is the repository
  root, so it prints "Tauri jniLibs directory not found; skipping". Keep
  `desktop:android`'s absolute, crate-local `CARGO_TARGET_DIR`: it recreates the
  standalone layout upstream's Tauri example uses and lets the sys crate copy
  directly into `gen/android`. Symptom if it is lost: the APK installs, boots
  and dies on the first spoken word.
- **A warm cargo cache skips `sherpa-onnx-sys`'s build script, and the build
  script is what copies the `.so` files into `jniLibs` (2026-09-21).** The
  `android` job passed on a `Cargo.lock` change (cache miss, cold build) and
  failed on the next two pushes with "libsherpa-onnx-c-api.so is not in the
  APK": the restored `target/` said the script was fresh, so it never ran, and
  the fresh checkout's `gen/android/.../jniLibs` had only the app's own
  library. The job now `rm -rf`s
  `target/aarch64-linux-android/release/build/sherpa-onnx-sys-*` before the
  build so the script reruns from the cached archive.
- **Cargo does *not* finish a normal dependency's build script before yours,
  and `links` does not provide that ordering.** The first 1.13.8 Android CI run
  proved it: this crate's build script tried to copy the sherpa archive while
  `sherpa-onnx-sys` was still extracting it. A warm cache hid the race. The copy
  must not be done in this crate's build script; let the dependency finish its
  own extraction and copy.
- **`sherpa-onnx-sys` 1.13.7 could not use the Android archive it downloaded
  (fixed in 1.13.8).** Its build script unpacked the tarball into
  `target/sherpa-onnx-prebuilt/` and then looked for `<archive stem>/jniLibs/<abi>`,
  but k2-fsa's Android archive has `./jniLibs/` at its *root* and no stem
  directory, so it failed with "Downloaded archive did not contain a lib
  directory" on every Android build. Verified by `tar tjf` on the 1.13.7
  archive. Upstream fixed it in k2-fsa/sherpa-onnx@a24dad69b4 ("Fix releasing
  (#3911)"), and the published 1.13.8 `build.rs` contains the
  `android_lib_dir_alt` check for `cache_root/jniLibs/`. The CI workaround is
  gone; its built-in Tauri copy now consumes that cache-root layout directly.
- **The prebuilt sherpa Android libraries need no `libc++_shared.so`.** `readelf
  -d` lists `libandroid`, `liblog`, `libm`, `libdl`, `libc` and (for the c-api
  one) `libonnxruntime` — the C++ runtime is static inside them. Their `LOAD`
  segments are 16 KB-aligned, so they are fine on Android 15's 16 KB-page
  devices too. Both facts are worth re-checking on a version bump, and the CI
  step prints the `readelf` output so they are visible rather than assumed.
- **Gradle builds the whole package, `[[bin]]` included** — cargo-mobile2 runs
  `cargo build -p <crate> --target <triple>` with no `--lib`. On Android the app
  is the cdylib (`TauriActivity` loads `libsapling_desktop.so` and calls
  `start_app`), so `main.rs` is deliberately empty there rather than an
  executable nothing can launch.
- **A debug APK's signature is per-machine, so a CI debug build can never
  update itself on a phone.** Gradle mints `~/.android/debug.keystore` on the
  runner that has none, and a fresh runner means a fresh certificate, which
  Android reads as a different app: `adb install -r` fails with
  `INSTALL_FAILED_UPDATE_INCOMPATIBLE` and the only way forward is an uninstall,
  which takes the app's database with it. The job builds a *release* APK signed
  from four `ANDROID_*` secrets instead (docs/desktop.md).
- **AGP renames an unsigned release APK**, and an exact artifact path is what
  notices. With a signing config it is `app-universal-release.apk`, without one
  `app-universal-release-unsigned.apk` — so "just leave it unsigned when there
  is no key" quietly breaks `upload-artifact`'s `if-no-files-found: error`.
  `app/build.gradle.kts` falls back to the *debug* signing config for that
  reason: the file keeps its name and the APK still installs.
- **The `secrets` context is not available in a step's `if:`.** Only github,
  needs, strategy, matrix, job, runner, env, vars, steps and inputs are, so
  `if: secrets.FOO != ''` is not a condition that can be written — it is either a
  job-level `env:` to test through the `env` context, or, as here, a `[ -z "$FOO" ]`
  guard inside the step's own shell with the secret in that step's `env:`.

## Deploying / edge caching

- **2026-08-24 incident:** `/_app/immutable/*` must serve a real 404
  (`static/404.html`) on a miss, *not* fall through to the SPA shell. A single
  stale-client request for a dead hashed chunk gets edge-cached under the
  immutable header and poisons that URL for everyone for up to a year.
  `static/_redirects` encodes this — don't simplify it to a blanket fallback.
- **2026-08-29, a correction:** this file used to say cross-origin isolation
  breaks the TTS model-mirror fetches. It does not. Measured under
  `COOP: same-origin` + `COEP: require-corp`, the app boots with
  `crossOriginIsolated = true` and both sherpa artifacts still load 200. COEP
  imposes CORP on **no-cors** subresources only, and `sherpa-worker.js` uses a
  bare `fetch(url)` (mode `cors`) against a mirror sending
  `access-control-allow-origin: *`. `static/_headers` still sets no COOP/COEP —
  because nothing needs isolation, not because it is unavailable. Firefox only;
  re-check in Chrome before enabling. The wrong version of this note nearly cost
  a needless plan to self-host 439MB of Kokoro voices.
- **A reload guard that clears itself at load time is not a guard (2026-09-07).**
  `+layout.svelte` reloads once on `vite:preloadError` to heal a tab left open
  across a deploy. It also cleared its sessionStorage flag as the script ran,
  which is *before* the failing import is attempted — so a chunk that fails on
  every load reloaded forever, which is what an Android build did on the settings
  page. `afterNavigate` alone does not fix it either, and that is the subtle
  half: the import that failed there is fired by an effect *after* the page has
  mounted, so the landing navigation completes first and clears the flag a
  heartbeat before the failure. The flag is cleared by `afterNavigate` **minus
  `type === 'enter'`** — the learner going somewhere else is evidence the app
  works; landing where the reload put us is not. Log the failing URL before
  reloading, too: the reload cancels
  the error, so on a host with no devtools it is the only report there will be.
  And do not call `preventDefault()` on that event — Vite rethrows an
  unprevented one, which is what lets the awaiting caller see its rejection
  instead of a module that resolved to `undefined`.
- **A `.then` chained onto a dynamic `import()` is inside Vite's preload helper
  (2026-09-07).** Rolldown-Vite rewrites `import('./x').then(m => m.f())` to
  `__vitePreload(() => import('./x').then(m => m.f()), deps)`, so a rejection
  from `f()` is reported as `vite:preloadError` — a chunk that failed to load —
  and the layout's heal-by-reload fires for it. That was one reload per first
  visit to Settings on Android, where `tts_status` is not a command: the log
  named the payload `Command tts_status not found`, not a URL. `await` the
  import on its own statement and call the export on the next; the helper then
  wraps the import alone. Grep a built chunk for `vite:preloadError` payloads
  that are not fetch errors when the guard fires on a host with every file.
- **SvelteKit registers `/service-worker.js` on the Android Tauri host too, and
  it fails there.** The page is served from `http://tauri.localhost` and the
  fetch errors ("unknown error occurred when fetching the script"), leaving one
  unhandled rejection per load in logcat. Harmless — the shell ships its own
  assets — and not worth a host-shaped exception in `kit.serviceWorker`.
- **SvelteKit's `$service-worker` `build` list omits Vite worker output.** It is
  assembled purely from Vite's *client manifest*, and a `?worker` import is a
  separate Rollup build that never appears there. Anything loaded via `?worker`
  is served but never precached, so it works everywhere except offline, and only
  for users who already installed the PWA — `install` still succeeds, so nothing
  looks wrong. `kit.serviceWorker.files` cannot reach it either; it filters
  `static/` only.
- **A `?worker` graph emits its own copy of every shared asset.** SvelteKit gives
  it a separate asset directory *and* naming pattern (`workers/assets/[name]-[hash]`
  vs `assets/[name].[hash]`), so an asset both graphs need is downloaded and
  compiled twice. This only bites when the *same* asset is needed on both sides
  of a `?worker` boundary — the sqlite-wasm binary today is loaded only inside
  `sqlite.worker.ts`, not on the window thread, so there is nothing to dedupe
  and `vite.config.ts` carries no plugin for it. If a future asset needs both
  sides again, realign the patterns from a plugin ordered **after** `sveltekit()`
  — setting `worker.rollupOptions` at the top level is silently overridden by
  SvelteKit's own `config` hook.
- `pnpm-workspace.yaml` records pnpm's dependency build-script decisions
  (`allowBuilds`). An **undecided** script hard-fails Cloudflare Pages' CI
  install. Keep decisions explicit there.

## Toolchain

- **Nix flakes only see files that are `git add`ed.** A brand-new file the flake
  needs must be staged before direnv (or `nix develop`) picks it up. This looks
  exactly like "the flake is broken".
- **`wasm-bindgen-cli` and the `wasm-bindgen` crate must be the same version,
  to the patch.** The CLI reads a schema the macro embedded in the `.wasm` and
  refuses any other version with a long, unhelpful error. The crate is pinned
  `=` in `crates/sapling-wasm/Cargo.toml` to what the flake's nixpkgs ships
  (`wasm-bindgen --version`); bumping the flake lock means re-pinning the crate,
  and `nix eval` against a *different* nixpkgs than the lock will tell you the
  wrong version.
- **The wasm target links with `lld`, and nixpkgs' rustc does not bundle it.**
  `error: linker 'lld' not found` from `cargo build --target
  wasm32-unknown-unknown` means the devShell is missing `pkgs.lld`, not that
  the target's std is missing — rustc's sysroot already ships
  `wasm32-unknown-unknown`, so no overlay or rustup is needed.
- `server/` is a separate package with its own `node_modules`. Its tests fail
  confusingly until `cd server && pnpm install` has run once.

## Content

- **Readings come from pinyin-pro, never from the model.** A lesson's
  `…Romanization` is only the fallback for languages with no romanizer — a view that waits for the model to
  supply a reading shows none. Romanize a word *inside its line* where it has
  one (`romanize/zh.ts` slices the whole string, because context resolves
  polyphones: 银行 háng vs 自行车 xíng); a word with no line is romanized alone.
- Old challenges keep playing as they were generated. Prompt and schema changes
  reach the pool **only via newly generated batches** — the most common cause of
  a "the fix didn't work" report.

## Adding to this file

When a command, test or fix fails in a way that surprised you, add the entry
here in one or two lines: what looked wrong, and what was actually true.
