//! Sapling's use cases around a model call: each reads what it needs from the
//! core, asks the model, stores the result and answers what a screen draws.
//! The host lends the HTTP POST ([`Transport`]) and the core ([`Store`]).

#![forbid(unsafe_code)]

use serde_json::json;

pub use sapling_challenges::brief::Learner;
pub use sapling_challenges::generation as wire;
pub use sapling_domain::types::LearnerProfile;
use sapling_domain::types::Level;
pub use sapling_domain::{Store, StoreError, StoreResult};

pub mod chat;
pub mod client;
pub mod conversation;
pub mod escalation;
pub mod gloss;
pub mod json;
pub mod kinds;
pub mod lesson;
pub mod reading;
#[cfg(test)]
mod testing;
pub mod text;
pub mod tools;
pub mod top_up;
pub mod word_batch;

pub use client::{
    ChatRequest, Completion, Endpoint, ErrorKind, HttpRequest, HttpResponse, Llm, LlmError,
    Message, ProgressStep, ProgressStepId, Result, TokenUsage, Tool, ToolCall, Transport,
};

/// Why a use case failed: the model's side, or the core's.
#[derive(Debug)]
pub enum Failure {
    Model(LlmError),
    Store(StoreError),
}

impl Failure {
    pub fn message(&self) -> &str {
        match self {
            Failure::Model(error) => &error.message,
            Failure::Store(error) => &error.0,
        }
    }
}

impl From<LlmError> for Failure {
    fn from(error: LlmError) -> Self {
        Failure::Model(error)
    }
}

impl From<StoreError> for Failure {
    fn from(error: StoreError) -> Self {
        Failure::Store(error)
    }
}

/// A malformed call, which is neither's fault and is told as plain text.
impl From<String> for Failure {
    fn from(message: String) -> Self {
        Failure::Store(StoreError(message))
    }
}

pub type Outcome<T> = std::result::Result<T, Failure>;

/// A row a use case cannot do without.
pub(crate) fn needed<T>(row: Option<T>, missing: &str) -> StoreResult<T> {
    row.ok_or_else(|| StoreError(missing.to_owned()))
}

pub(crate) const NO_PROFILE: &str = "Choose a language to learn first.";

/// Who this call is written for.
pub(crate) async fn learner<S: Store>(store: &S) -> StoreResult<Learner> {
    needed(store.ask("learner", json!([])).await?, NO_PROFILE)
}

/// The most of the learner's self-description any prompt carries.
pub const MAX_ABOUT_CHARS: usize = 500;

/// Below this many words in the library, a learner is a beginner.
pub const ELEMENTARY_WORDS: usize = 150;
/// Below this many, elementary.
pub const INTERMEDIATE_WORDS: usize = 600;
/// Below this many, intermediate; from here on, advanced.
pub const ADVANCED_WORDS: usize = 2000;

/// The level a prompt is pitched at, read off the library rather than asked
/// for. A challenge's length never follows it: that is the difficulty model's.
pub fn level_for(word_count: usize) -> Level {
    match word_count {
        n if n < ELEMENTARY_WORDS => Level::Beginner,
        n if n < INTERMEDIATE_WORDS => Level::Elementary,
        n if n < ADVANCED_WORDS => Level::Intermediate,
        _ => Level::Advanced,
    }
}

/// At most `max` characters.
pub(crate) fn truncated(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

pub(crate) fn non_blank(text: Option<&str>) -> Option<&str> {
    text.map(str::trim).filter(|text| !text.is_empty())
}

/// [`non_blank`], owned.
pub(crate) fn trimmed(text: Option<&str>) -> Option<String> {
    non_blank(text).map(str::to_owned)
}

/// Whether the mock writes its Mandarin fixtures rather than its Spanish ones.
pub(crate) fn is_mandarin(language: &str) -> bool {
    let language = language.trim().to_lowercase();
    language == "zh"
        || language.starts_with("zh-")
        || language.contains("chinese")
        || language.contains("mandarin")
        || language.contains("中文")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_level_is_read_off_the_library_at_each_threshold() {
        assert_eq!(level_for(0), Level::Beginner);
        assert_eq!(level_for(ELEMENTARY_WORDS - 1), Level::Beginner);
        assert_eq!(level_for(ELEMENTARY_WORDS), Level::Elementary);
        assert_eq!(level_for(INTERMEDIATE_WORDS - 1), Level::Elementary);
        assert_eq!(level_for(INTERMEDIATE_WORDS), Level::Intermediate);
        assert_eq!(level_for(ADVANCED_WORDS - 1), Level::Intermediate);
        assert_eq!(level_for(ADVANCED_WORDS), Level::Advanced);
        assert_eq!(level_for(usize::MAX), Level::Advanced);
    }

    #[test]
    fn a_full_profile_reads_as_a_learner_profile_without_its_level_or_interests() {
        let profile: LearnerProfile = serde_json::from_str(
            r#"{"nativeLanguage":"English","targetLanguage":"Spanish","level":"advanced","interests":["food"],"model":"m","createdAt":1}"#,
        )
        .unwrap();
        let back = serde_json::to_value(&profile).unwrap();
        assert_eq!(
            back,
            serde_json::json!({ "nativeLanguage": "English", "targetLanguage": "Spanish" })
        );
    }
}
