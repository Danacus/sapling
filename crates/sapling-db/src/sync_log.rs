//! What the sync client reads and writes: unpushed rows, `seq` stamps, pulled
//! pages and the pull cursor. Rows are raw, so an event this build cannot read
//! is relayed like any other.

use serde_json::Value;

use crate::core::Core;
use crate::materialize::{raw_from_row, LOG_ORDER};
use crate::meta;
use crate::sql::{Param, Result};
use sapling_domain::events::{parse_envelope, RawEvent};

/// A usable `seq` off a row, even one too malformed to be an event.
fn seq_of(raw: &Value) -> Option<f64> {
    let seq = raw.get("seq")?.as_f64()?;
    (seq.fract() == 0.0 && seq > 0.0).then_some(seq)
}

impl Core {
    /// Exactly the first `limit` unpushed rows: a gap would starve what is behind it.
    pub fn pending_events(&self, limit: i64) -> Result<Vec<RawEvent>> {
        self.log_events(
            &format!("WHERE seq IS NULL ORDER BY {LOG_ORDER} LIMIT ?"),
            &[Param::Integer(limit)],
        )
    }

    /// Log rows under `tail`, payloads uninterpreted.
    pub(crate) fn log_events(&self, tail: &str, params: &[Param]) -> Result<Vec<RawEvent>> {
        let query = format!("SELECT id, type, at, device, payload FROM events {tail}");
        self.query(&query, params)?
            .iter()
            .map(raw_from_row)
            .collect()
    }

    pub fn mark_pushed(&self, seqs: &[(String, f64)]) -> Result<usize> {
        self.sql().transaction(|| {
            for (id, seq) in seqs {
                self.sql().exec(
                    "UPDATE events SET seq = ? WHERE id = ?",
                    &[Param::number(*seq), Param::text(id)],
                )?;
            }
            Ok(seqs.len())
        })
    }

    /// A row that is no envelope, or has no `seq`, is skipped.
    pub fn apply_remote(&self, events: &[Value]) -> Result<usize> {
        self.sql().transaction(|| {
            let m = self.materializer();
            let mut applied = 0;
            for raw in events {
                let (Some(seq), Some(event)) = (seq_of(raw), parse_envelope(raw)) else {
                    continue;
                };
                m.ingest_raw(&event, Some(seq))?;
                applied += 1;
            }
            m.settle()?;
            Ok(applied)
        })
    }

    pub fn get_pull_cursor(&self) -> Result<f64> {
        let cursor = meta::read(self.sql(), meta::PULL_CURSOR)?;
        Ok(cursor.and_then(|seq| seq.parse().ok()).unwrap_or(0.0))
    }

    pub fn set_pull_cursor(&self, cursor: f64) -> Result<()> {
        meta::write(self.sql(), meta::PULL_CURSOR, &cursor.to_string())
    }

    /// A device with no room recorded may carry another room's position, and a
    /// whole resend is harmless where a skipped event is not. Clearing the
    /// stamps keeps the rows' `LOG_ORDER`, so nothing is rebuilt.
    pub fn follow_sync_room(&self, room: &str) -> Result<bool> {
        self.sql().transaction(|| {
            if meta::read(self.sql(), meta::SYNC_ROOM)?.as_deref() == Some(room) {
                return Ok(false);
            }
            self.sql()
                .exec("UPDATE events SET seq = NULL WHERE seq IS NOT NULL", &[])?;
            self.sql().exec(
                "DELETE FROM meta WHERE key = ?",
                &[Param::text(meta::PULL_CURSOR)],
            )?;
            meta::write(self.sql(), meta::SYNC_ROOM, room)?;
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn seq_of_wants_a_positive_integer() {
        assert_eq!(seq_of(&json!({ "seq": 3 })), Some(3.0));
        assert_eq!(seq_of(&json!({ "seq": 0 })), None);
        assert_eq!(seq_of(&json!({ "seq": 1.5 })), None);
        assert_eq!(seq_of(&json!({ "seq": "3" })), None);
        assert_eq!(seq_of(&json!({})), None);
        assert_eq!(seq_of(&json!([3])), None);
    }
}
