//! Sapling's Tauri host: commands over the crates it lends from, the handler
//! lists and `setup`. No merge rule, no SQL, no language.
//!
//! A command that waits for anything is `async` over `spawn_blocking`, because
//! a synchronous one runs on the GTK loop that draws the webview. The pool
//! decides which of two overlapping calls reaches the core first, so the window
//! keeps its own order (`src/lib/db/tauri.ts`).
//!
//! On Android the clip is played by the webview, so `tts_play` and `tts_stop`
//! are `desktop` only: Tauri's cfg alias for neither Android nor iOS.

#![forbid(unsafe_code)]

/// WebKitGTK asks the application whether the page may have the microphone, and
/// denies it when nobody answers.
#[cfg(target_os = "linux")]
pub mod permissions;

/// The loopback listener OpenRouter's sign-in comes back to.
pub mod oauth;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, State};

use sapling_captions::{native as captions, CaptionTrack, CaptionsListing};
#[cfg(all(feature = "media", desktop))]
use sapling_media::MediaHandle;
#[cfg(feature = "ocr")]
use sapling_ocr::OcrHandle;
#[cfg(feature = "speech")]
use sapling_speech::asr::{self, AsrHandle};
#[cfg(all(feature = "speech", desktop))]
use sapling_speech::tts::play::PlayerHandle;
#[cfg(feature = "speech")]
use sapling_speech::tts::{self, TtsHandle};
use sapling_store::Database;

/// One `Backend` call; `None` is JavaScript's `undefined`. When the database
/// did not open, every call answers with the reason.
#[tauri::command]
async fn dispatch(
    db: State<'_, Arc<Database>>,
    method: String,
    args: String,
) -> Result<Option<String>, String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.core()?.run(move |core| {
            sapling_protocol::dispatch_json(core, &method, &args).map_err(|error| error.0)
        })?
    })
    .await
    .map_err(|cause| format!("the database call could not run: {cause}"))?
}

/// Appends local facts in one transaction, for a test rig.
#[tauri::command]
async fn commit_all(db: State<'_, Arc<Database>>, facts: String) -> Result<(), String> {
    let db = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        db.core()?.run(move |core| {
            sapling_protocol::commit_facts_json(core, &facts).map_err(|error| error.0)
        })?
    })
    .await
    .map_err(|cause| format!("the database call could not run: {cause}"))?
}

/// Synchronous: it reads a constant.
#[tauri::command]
fn derived_schema_version() -> u32 {
    sapling_db::schema::DERIVED_SCHEMA_VERSION
}

// -- Speech ------------------------------------------------------------------

/// One file's download progress, with `TtsProgress`'s fields.
#[cfg(feature = "speech")]
#[derive(Clone, serde::Serialize)]
struct DownloadProgress {
    file: String,
    loaded: u64,
    total: u64,
}

/// One progress channel per model, named here and in its `native.ts`.
#[cfg(feature = "speech")]
const TTS_PROGRESS_EVENT: &str = "tts://model-progress";
#[cfg(feature = "speech")]
const ASR_PROGRESS_EVENT: &str = "asr://model-progress";

/// Emits one install's progress on `channel`. Shared by the two download
/// commands, which differ in nothing else.
#[cfg(feature = "speech")]
fn report(app: &AppHandle, channel: &'static str, file: &str, loaded: u64, total: u64) {
    // A failed emit means the window is gone; the download may as well finish,
    // and the next boot then finds the model already here.
    let _ = app.emit(
        channel,
        DownloadProgress {
            file: file.to_owned(),
            loaded,
            total,
        },
    );
}

/// Whether the voice model is here, and what it costs. Tauri requires a
/// `Result` of an `async` command that borrows `State`.
#[cfg(feature = "speech")]
#[tauri::command]
async fn tts_status(
    tts: State<'_, Arc<TtsHandle>>,
    model: String,
) -> Result<tts::TtsStatus, String> {
    let handle = tts.inner().clone();
    tauri::async_runtime::spawn_blocking(move || handle.status_for(&model))
        .await
        .map_err(|cause| format!("the voice status could not be read: {cause}"))?
}

/// Downloads and unpacks the voice model; an installed one returns at once.
#[cfg(feature = "speech")]
#[tauri::command]
async fn tts_download(
    app: AppHandle,
    tts: State<'_, Arc<TtsHandle>>,
    model: String,
) -> Result<(), String> {
    let handle = tts.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        handle.install_for(&model, &|file: &str, loaded: u64, total: u64| {
            report(&app, TTS_PROGRESS_EVENT, file, loaded, total);
        })
    })
    .await
    .map_err(|cause| format!("the voice-model download could not start: {cause}"))?
}

/// One phrase as a WAV file, in a binary `Response`: a `Vec<u8>` would cross as
/// a JSON array of numbers.
#[cfg(feature = "speech")]
#[tauri::command]
async fn tts_synthesize(
    tts: State<'_, Arc<TtsHandle>>,
    model: String,
    text: String,
    sid: i32,
    speed: f32,
) -> Result<tauri::ipc::Response, String> {
    let handle = tts.inner().clone();
    let wav = tauri::async_runtime::spawn_blocking(move || {
        handle.synthesize_for(&model, &text, sid, speed)
    })
    .await
    .map_err(|cause| format!("the voice could not run: {cause}"))??;
    Ok(tauri::ipc::Response::new(wav))
}

// -- Dictation --------------------------------------------------------------

/// Whether the dictation model is here, what it costs and which languages it
/// covers.
#[cfg(feature = "speech")]
#[tauri::command]
async fn asr_status(asr: State<'_, Arc<AsrHandle>>) -> Result<asr::AsrStatus, String> {
    let handle = asr.inner().clone();
    tauri::async_runtime::spawn_blocking(move || handle.status())
        .await
        .map_err(|cause| format!("the dictation status could not be read: {cause}"))
}

/// Downloads and unpacks the dictation model; an installed one returns at once.
#[cfg(feature = "speech")]
#[tauri::command]
async fn asr_download(app: AppHandle, asr: State<'_, Arc<AsrHandle>>) -> Result<(), String> {
    let handle = asr.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        handle.install(&|file: &str, loaded: u64, total: u64| {
            report(&app, ASR_PROGRESS_EVENT, file, loaded, total);
        })
    })
    .await
    .map_err(|cause| format!("the dictation-model download could not start: {cause}"))?
}

/// One utterance in, one sentence out. The samples are a raw IPC body, except
/// on Android, whose IPC turns a `Uint8Array` into a JSON array of numbers.
#[cfg(feature = "speech")]
#[tauri::command]
async fn asr_transcribe(
    asr: State<'_, Arc<AsrHandle>>,
    request: tauri::ipc::Request<'_>,
) -> Result<String, String> {
    let pcm: Vec<u8> = match request.body() {
        tauri::ipc::InvokeBody::Raw(pcm) => pcm.clone(),
        tauri::ipc::InvokeBody::Json(json) => serde_json::from_value(json.clone())
            .map_err(|cause| format!("asr_transcribe takes the audio as bytes: {cause}"))?,
    };
    let handle = asr.inner().clone();
    tauri::async_runtime::spawn_blocking(move || handle.transcribe(&pcm))
        .await
        .map_err(|cause| format!("the recognizer could not run: {cause}"))?
}

/// Plays one clip, a raw IPC body, resolving when it ends, is stopped or is cut
/// off by another.
#[cfg(all(feature = "speech", desktop))]
#[tauri::command]
async fn tts_play(
    player: State<'_, Arc<PlayerHandle>>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(clip) = request.body() else {
        return Err("tts_play takes the clip as a raw body, not as JSON".to_owned());
    };
    let clip = clip.clone();
    let handle = player.inner().clone();
    tauri::async_runtime::spawn_blocking(move || handle.play(&clip))
        .await
        .map_err(|cause| format!("the clip could not be played: {cause}"))?
}

/// Cuts off whatever is playing. Synchronous: it posts one message and waits
/// for nothing.
#[cfg(all(feature = "speech", desktop))]
#[tauri::command]
fn tts_stop(player: State<'_, Arc<PlayerHandle>>) {
    player.stop();
}

/// Every span of speech in a stretch of a recording, as timed sentences. The
/// PCM crosses as `asr_transcribe`'s does.
#[cfg(feature = "speech")]
#[tauri::command]
async fn asr_segments(
    asr: State<'_, Arc<AsrHandle>>,
    request: tauri::ipc::Request<'_>,
) -> Result<Vec<asr::segments::SpeechSegment>, String> {
    let pcm: Vec<u8> = match request.body() {
        tauri::ipc::InvokeBody::Raw(pcm) => pcm.clone(),
        tauri::ipc::InvokeBody::Json(json) => serde_json::from_value(json.clone())
            .map_err(|cause| format!("asr_segments takes the audio as bytes: {cause}"))?,
    };
    let handle = asr.inner().clone();
    tauri::async_runtime::spawn_blocking(move || handle.segments(&pcm))
        .await
        .map_err(|cause| format!("the recognizer could not run: {cause}"))?
}

// -- A local recording -------------------------------------------------------
//
// A picked file has no path, so its bytes are staged in chunks and released
// after.

/// Whether GStreamer loads here. `async` because its first init scans plugins.
#[cfg(all(feature = "media", desktop))]
#[tauri::command]
async fn media_status() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(sapling_media::available)
        .await
        .map_err(|cause| format!("the media status could not be read: {cause}"))
}

/// One chunk of a picked file, raw, at the offset its header says.
#[cfg(all(feature = "media", desktop))]
#[tauri::command]
async fn media_stage(
    media: State<'_, Arc<MediaHandle>>,
    request: tauri::ipc::Request<'_>,
) -> Result<(), String> {
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
            .ok_or_else(|| format!("media_stage needs a {name} header"))
    };
    let id = header("sapling-media")?;
    let offset: u64 = header("sapling-offset")?
        .parse()
        .map_err(|_| "bad offset")?;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("media_stage takes the chunk as a raw body".to_owned());
    };
    let bytes = bytes.clone();
    let handle = media.inner().clone();
    tauri::async_runtime::spawn_blocking(move || handle.stage(&id, offset, &bytes))
        .await
        .map_err(|cause| format!("the file could not be staged: {cause}"))?
}

#[cfg(all(feature = "media", desktop))]
#[tauri::command]
async fn media_probe(
    media: State<'_, Arc<MediaHandle>>,
    id: String,
) -> Result<sapling_media::MediaInfo, String> {
    let handle = media.inner().clone();
    tauri::async_runtime::spawn_blocking(move || handle.probe(&id))
        .await
        .map_err(|cause| format!("the recording could not be read: {cause}"))?
}

/// 16 kHz mono 16-bit PCM of one stretch, as bytes.
#[cfg(all(feature = "media", desktop))]
#[tauri::command]
async fn media_audio(
    media: State<'_, Arc<MediaHandle>>,
    id: String,
    from_ms: f64,
    to_ms: f64,
) -> Result<tauri::ipc::Response, String> {
    let handle = media.inner().clone();
    let pcm = tauri::async_runtime::spawn_blocking(move || handle.audio(&id, from_ms, to_ms))
        .await
        .map_err(|cause| format!("the recording could not be read: {cause}"))??;
    Ok(tauri::ipc::Response::new(pcm))
}

/// A grey RGBA crop of the frame at one moment, behind its size.
#[cfg(all(feature = "media", desktop))]
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn media_frame(
    media: State<'_, Arc<MediaHandle>>,
    id: String,
    at_ms: f64,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> Result<tauri::ipc::Response, String> {
    let handle = media.inner().clone();
    let rect = sapling_media::Rect {
        x,
        y,
        width,
        height,
    };
    let raster = tauri::async_runtime::spawn_blocking(move || handle.frame(&id, at_ms, rect))
        .await
        .map_err(|cause| format!("the recording could not be read: {cause}"))??;
    Ok(tauri::ipc::Response::new(raster))
}

#[cfg(all(feature = "media", desktop))]
#[tauri::command]
async fn media_release(media: State<'_, Arc<MediaHandle>>, id: String) -> Result<(), String> {
    let handle = media.inner().clone();
    tauri::async_runtime::spawn_blocking(move || handle.release(&id))
        .await
        .map_err(|cause| format!("the staged file could not be removed: {cause}"))
}

// -- A video's captions ------------------------------------------------------

/// Every caption track a video has, manual ones first.
#[tauri::command]
async fn captions_list(video_id: String) -> Result<CaptionsListing, String> {
    tauri::async_runtime::spawn_blocking(move || captions::list(&video_id))
        .await
        .map_err(|cause| format!("the captions could not be asked for: {cause}"))?
}

/// One track, as raw `json3` text — small enough that JSON is the right carrier.
#[tauri::command]
async fn captions_fetch(video_id: String, track: CaptionTrack) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || captions::fetch(&video_id, &track))
        .await
        .map_err(|cause| format!("the captions could not be asked for: {cause}"))?
}

// -- OCR ----------------------------------------------------------------------

#[cfg(feature = "ocr")]
const OCR_PROGRESS_EVENT: &str = "ocr://progress";

#[cfg(feature = "ocr")]
#[derive(Clone, serde::Serialize)]
struct OcrProgress {
    stage: String,
    done: u64,
    total: u64,
}

/// One page's lines. The RGBA raster is the body, as `asr_transcribe`'s audio,
/// with its size and the model set in headers. Downloads the set's models on
/// first use.
#[cfg(feature = "ocr")]
#[tauri::command]
async fn ocr_page(
    app: AppHandle,
    ocr: State<'_, Arc<OcrHandle>>,
    request: tauri::ipc::Request<'_>,
) -> Result<sapling_ocr::OcrResult, String> {
    let header = |name: &str| {
        request
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned)
            .ok_or_else(|| format!("ocr_page needs a {name} header"))
    };
    let width: usize = header("sapling-width")?.parse().map_err(|_| "bad width")?;
    let height: usize = header("sapling-height")?
        .parse()
        .map_err(|_| "bad height")?;
    let set = header("sapling-ocr-set")?;
    let rgba: Vec<u8> = match request.body() {
        tauri::ipc::InvokeBody::Raw(rgba) => rgba.clone(),
        tauri::ipc::InvokeBody::Json(json) => serde_json::from_value(json.clone())
            .map_err(|cause| format!("ocr_page takes the raster as bytes: {cause}"))?,
    };
    if rgba.len() != width * height * 4 {
        return Err(format!(
            "a {width}×{height} raster is not {} bytes",
            rgba.len()
        ));
    }
    let handle = ocr.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let raster = sapling_ocr::Raster {
            data: &rgba,
            width,
            height,
        };
        handle.read_page(&raster, &set, &|stage: &str, done: u64, total: u64| {
            let _ = app.emit(
                OCR_PROGRESS_EVENT,
                OcrProgress {
                    stage: stage.to_owned(),
                    done,
                    total,
                },
            );
        })
    })
    .await
    .map_err(|cause| format!("the text reader could not run: {cause}"))?
}

// -- OpenRouter sign-in ------------------------------------------------------

const OAUTH_CALLBACK_EVENT: &str = "oauth://callback";
/// OpenRouter's codes expire after ten minutes, so waiting longer is pointless.
const OAUTH_WAIT: Duration = Duration::from_secs(10 * 60);
/// Bumped by every listen, so a newer one retires the one before it.
static OAUTH_GENERATION: AtomicU64 = AtomicU64::new(0);

/// Listens on a free loopback port for one `GET /callback?code=…&state=…` and
/// emits `{code, state}` on [`OAUTH_CALLBACK_EVENT`].
#[tauri::command]
fn oauth_listen(app: AppHandle) -> Result<u16, String> {
    let listener =
        oauth::bind().map_err(|cause| format!("could not listen for the sign-in: {cause}"))?;
    let port = listener.port();
    let generation = OAUTH_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        let deadline = Instant::now() + OAUTH_WAIT;
        let superseded = || OAUTH_GENERATION.load(Ordering::SeqCst) != generation;
        if let Some(callback) = listener.wait(deadline, superseded) {
            let _ = app.emit(OAUTH_CALLBACK_EVENT, callback);
        }
    });
    Ok(port)
}

/// The command list, written out per arm because `generate_handler!` takes a
/// literal list.
#[cfg(all(feature = "speech", desktop))]
macro_rules! commands {
    ($($extra:ident),*) => {
        tauri::generate_handler![
            dispatch,
            commit_all,
            derived_schema_version,
            tts_status,
            tts_download,
            tts_synthesize,
            tts_play,
            tts_stop,
            asr_status,
            asr_download,
            asr_transcribe,
            asr_segments,
            captions_list,
            captions_fetch,
            oauth_listen
            $(, $extra)*
        ]
    };
}

#[cfg(all(feature = "speech", not(desktop)))]
macro_rules! commands {
    ($($extra:ident),*) => {
        tauri::generate_handler![
            dispatch,
            commit_all,
            derived_schema_version,
            tts_status,
            tts_download,
            tts_synthesize,
            asr_status,
            asr_download,
            asr_transcribe,
            asr_segments,
            captions_list,
            captions_fetch,
            oauth_listen
            $(, $extra)*
        ]
    };
}

#[cfg(not(feature = "speech"))]
macro_rules! commands {
    ($($extra:ident),*) => {
        tauri::generate_handler![
            dispatch,
            commit_all,
            derived_schema_version,
            captions_list,
            captions_fetch,
            oauth_listen
            $(, $extra)*
        ]
    };
}

/// Opens the database and runs the window. On Android the attribute makes this
/// the entry point `TauriActivity` calls.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // GTK applies the user's locale, and ONNX ≤ 1.22 parses function-body
    // floats with std::stof: under a decimal comma the mobile OCR detector
    // reads nothing (onnx/onnx#8111).
    #[cfg(target_os = "linux")]
    std::env::set_var("LC_NUMERIC", "C");
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            // A file that will not open must still show a window: the reason is
            // answered to the first call.
            let database = Database::open(&dir);
            if let Some(error) = database.error() {
                eprintln!("{error}");
            }
            app.manage(Arc::new(database));
            // Nothing is downloaded, loaded or opened until it is first used.
            #[cfg(feature = "speech")]
            {
                app.manage(Arc::new(TtsHandle::new(&dir)));
                app.manage(Arc::new(AsrHandle::new(&dir)));
            }
            #[cfg(all(feature = "speech", desktop))]
            app.manage(Arc::new(PlayerHandle::new()));
            #[cfg(feature = "ocr")]
            app.manage(Arc::new(OcrHandle::new(&dir)));
            #[cfg(all(feature = "media", desktop))]
            app.manage(Arc::new(MediaHandle::new(&app.path().app_cache_dir()?)));
            // Before the page can ask: see `permissions.rs`.
            #[cfg(target_os = "linux")]
            if let Some(window) = app.get_webview_window("main") {
                permissions::connect(&window)?;
            }
            Ok(())
        });
    #[cfg(all(feature = "ocr", feature = "media", desktop))]
    let builder = builder.invoke_handler(commands!(
        ocr_page,
        media_status,
        media_stage,
        media_probe,
        media_audio,
        media_frame,
        media_release
    ));
    #[cfg(all(feature = "ocr", not(all(feature = "media", desktop))))]
    let builder = builder.invoke_handler(commands!(ocr_page));
    #[cfg(all(not(feature = "ocr"), feature = "media", desktop))]
    let builder = builder.invoke_handler(commands!(
        media_status,
        media_stage,
        media_probe,
        media_audio,
        media_frame,
        media_release
    ));
    #[cfg(all(not(feature = "ocr"), not(all(feature = "media", desktop))))]
    let builder = builder.invoke_handler(commands!());
    builder
        .run(tauri::generate_context!())
        .expect("the Tauri app runs");
}
