//! Native speech on k2-fsa's sherpa-onnx: Kokoro synthesis and playback
//! (`tts`), SenseVoice dictation and transcription (`asr`). Host capabilities
//! only: what to say and which engine to use stay in `src/lib/tts/` and
//! `src/lib/asr/`.
//!
//! `playback` is the caller's choice, since this crate cannot see Tauri's
//! `desktop` cfg.

#![forbid(unsafe_code)]

#[cfg(feature = "asr")]
pub mod asr;
pub mod specs;
#[cfg(feature = "tts")]
pub mod tts;
