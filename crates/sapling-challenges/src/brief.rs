//! What a model call is told about the learner: read from the core whole, and
//! never put together by a page.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use sapling_domain::types::{LearnerProfile, Verdict};

use crate::kinds::Want;
use crate::{Challenge, ChallengeScreen};

/// Who a call is written for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Learner {
    pub profile: LearnerProfile,
    /// Words in the library, which the level is read off.
    pub word_count: usize,
}

/// A word a text must use.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct FocusWord {
    pub term: String,
    pub meaning: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
pub enum ReadingStyle {
    #[default]
    Standard,
    /// One or two paragraphs almost entirely of words the learner knows.
    MicroStory,
}

/// What a generated text is written from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TextBrief {
    pub learner: Learner,
    /// Every term it may use freely, the most familiar first.
    pub vocabulary: Vec<String>,
    /// Words it must use, the most needed first.
    pub focus: Vec<FocusWord>,
    /// How many of `vocabulary` the learner has reviewed or marked known.
    pub known_count: usize,
}

/// The answered challenge a learner asks about.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Dispute {
    pub profile: LearnerProfile,
    pub challenge: Challenge,
    /// As it was served.
    pub shown: ChallengeScreen,
    pub answer_given: String,
    pub verdict: Verdict,
    /// With the challenge's id, names the answer an overturn is about.
    pub answered_at: f64,
}

/// A word the learner has, as the model may cite it.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct KnownItem {
    pub id: String,
    pub term: String,
    /// Sent only when another known word is spelled the same way.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub romanization: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BatchArgs {
    pub profile: LearnerProfile,
    pub wants: Vec<Want>,
    /// The learner's whole vocabulary: what sentences are built from, and cited by term.
    pub known_items: Vec<KnownItem>,
}

/// One batch to write; `id` is what files or abandons it.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
pub struct RefillPlan {
    pub id: String,
    pub request: BatchArgs,
}
