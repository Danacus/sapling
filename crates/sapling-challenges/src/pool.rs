//! A pooled row, whether it is worth playing at all, and whether it has rested.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::word::Word;
use crate::Challenge;

/// How long a served challenge rests before it is planned again: long enough
/// that the sentence is re-read rather than recognized.
pub const RESERVE_GAP: f64 = 3.0 * 24.0 * 60.0 * 60.0 * 1000.0;

/// How many answers a row is served for: after that its words want a new one.
pub const MAX_SERVES: f64 = 3.0;

/// A stored challenge with the pool's bookkeeping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolRow {
    #[serde(flatten)]
    pub challenge: Challenge,
    /// Epoch ms the batch it came from was persisted.
    pub generated_at: f64,
    /// How many times it has been answered.
    pub times_served: f64,
    /// Epoch ms of the last answer; `null` while never served.
    pub last_served_at: Option<f64>,
    /// Flagged by the learner: excluded forever.
    pub reported: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<String>,
}

pub fn known_ids(words: &[Word]) -> HashSet<&str> {
    words.iter().map(|word| word.id.as_str()).collect()
}

/// Not reported, and every word it exercises still exists.
pub fn is_playable(row: &PoolRow, known: &HashSet<&str>) -> bool {
    let ids = row.challenge.item_ids();
    !row.reported && !ids.is_empty() && ids.iter().all(|id| known.contains(id.as_str()))
}

/// Never served, or served at least [`RESERVE_GAP`] ago.
pub fn is_rested(row: &PoolRow, now: f64) -> bool {
    row.last_served_at
        .is_none_or(|served| now - served >= RESERVE_GAP)
}

/// Answered [`MAX_SERVES`] times: kept, never served again.
pub fn is_spent(row: &PoolRow) -> bool {
    row.times_served >= MAX_SERVES
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_row_reads_its_bookkeeping_beside_its_challenge() {
        let row: PoolRow = serde_json::from_value(json!({
            "id": "c", "type": "cloze", "direction": "toTarget", "sentence": "a ___", "acceptedAnswers": ["b"],
            "itemIds": ["i"], "generatedAt": 5, "timesServed": 0, "lastServedAt": null, "reported": false, "topic": "t"
        }))
        .unwrap();
        assert_eq!(row.challenge.id(), "c");
        assert_eq!(row.topic.as_deref(), Some("t"));
        assert!(is_rested(&row, 0.0));
    }
}
