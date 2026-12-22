//! The whole local database: `events` is the log, `objects` and `meta` sit beside
//! it, and everything else is derived from it.

pub const DDL: &str = "
CREATE TABLE IF NOT EXISTS events (
  seq INTEGER, id TEXT PRIMARY KEY, type TEXT NOT NULL, at INTEGER NOT NULL,
  device TEXT NOT NULL, payload TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS events_seq ON events(seq);
CREATE INDEX IF NOT EXISTS events_type ON events(type);
CREATE INDEX IF NOT EXISTS events_item_updated_item_id
  ON events(json_extract(payload, '$.itemId')) WHERE type = 'itemUpdated';
CREATE INDEX IF NOT EXISTS events_item_added_id
  ON events(json_extract(payload, '$.id')) WHERE type = 'itemAdded';

CREATE TABLE IF NOT EXISTS items (
  id TEXT PRIMARY KEY, kind TEXT, term TEXT, meaning TEXT, romanization TEXT, notes TEXT,
  introducedAt INTEGER, updatedAt INTEGER NOT NULL DEFAULT 0);

-- One row per folded review: a `cardReviewed`'s event id, or a legacy review's
-- `review_key`.
CREATE TABLE IF NOT EXISTS cardReviews (
  id TEXT PRIMARY KEY, card TEXT NOT NULL, template TEXT NOT NULL, subject TEXT NOT NULL,
  at REAL NOT NULL, grade INTEGER NOT NULL, durationMs REAL NOT NULL, legacy INTEGER NOT NULL,
  facts TEXT);
CREATE INDEX IF NOT EXISTS cardReviews_card ON cardReviews(card, at, id);
CREATE INDEX IF NOT EXISTS cardReviews_subject ON cardReviews(subject);
CREATE INDEX IF NOT EXISTS cardReviews_at ON cardReviews(at);
-- Every word-card review's time, kept when its word is deleted: a total a
-- leaderboard was handed must not shrink.
CREATE TABLE IF NOT EXISTS reviewTime (
  id TEXT PRIMARY KEY, at REAL NOT NULL, durationMs REAL NOT NULL);
-- Kept so a review that arrives after its undo stays out.
CREATE TABLE IF NOT EXISTS cardUndos (reviewId TEXT PRIMARY KEY);
-- Per reviewed card, the fold of its reviews in `(at, id)` order.
CREATE TABLE IF NOT EXISTS cards (
  id TEXT PRIMARY KEY, template TEXT NOT NULL, subject TEXT NOT NULL, fsrsCard TEXT NOT NULL,
  reviews INTEGER NOT NULL, firstReviewAt REAL NOT NULL, lastReviewAt REAL NOT NULL,
  lastReviewId TEXT NOT NULL, level INTEGER);
CREATE INDEX IF NOT EXISTS cards_subject ON cards(subject);
-- The winning `cardStatusSet` per card, by `(at, device, eventId)`.
CREATE TABLE IF NOT EXISTS cardStatuses (
  card TEXT PRIMARY KEY, template TEXT NOT NULL, subject TEXT NOT NULL, status TEXT NOT NULL,
  at REAL NOT NULL, device TEXT NOT NULL, eventId TEXT NOT NULL);
-- The winning `reviewSettingsSet`, whole.
CREATE TABLE IF NOT EXISTS reviewSettings (
  id INTEGER PRIMARY KEY, settings TEXT NOT NULL, at REAL NOT NULL, device TEXT NOT NULL,
  eventId TEXT NOT NULL);

CREATE TABLE IF NOT EXISTS challenges (
  id TEXT PRIMARY KEY, content TEXT NOT NULL, generatedAt INTEGER NOT NULL, topic TEXT,
  reported INTEGER NOT NULL DEFAULT 0, timesServed INTEGER NOT NULL DEFAULT 0,
  lastServedAt INTEGER);

CREATE TABLE IF NOT EXISTS results (
  id TEXT PRIMARY KEY, challengeId TEXT NOT NULL, verdict TEXT NOT NULL,
  answerGiven TEXT NOT NULL, at INTEGER NOT NULL, shown TEXT);
CREATE INDEX IF NOT EXISTS results_at ON results(at);
CREATE INDEX IF NOT EXISTS results_challenge ON results(challengeId);
-- Apart from `results`, so an overturn that lands before its answer waits.
CREATE TABLE IF NOT EXISTS overturns (
  challengeId TEXT NOT NULL, answeredAt INTEGER NOT NULL, verdict TEXT NOT NULL,
  PRIMARY KEY (challengeId, answeredAt));

-- The difficulty model's ratings (`learned.rs`); a key not here is at its start.
CREATE TABLE IF NOT EXISTS difficultyParts (
  key TEXT PRIMARY KEY, value REAL NOT NULL, margin REAL NOT NULL, startMargin REAL NOT NULL,
  at REAL NOT NULL, answers INTEGER NOT NULL);
-- One row: the newest answer folded, and whether a full replay is owed.
CREATE TABLE IF NOT EXISTS difficultyFold (
  id INTEGER PRIMARY KEY, at REAL, resultId TEXT, dirty INTEGER NOT NULL DEFAULT 0);

CREATE TABLE IF NOT EXISTS tombstones (itemId TEXT PRIMARY KEY);

CREATE TABLE IF NOT EXISTS profile (
  id TEXT PRIMARY KEY, nativeLanguage TEXT, targetLanguage TEXT,
  nativeLanguageTag TEXT, targetLanguageTag TEXT, level TEXT, interests TEXT,
  about TEXT, model TEXT, createdAt INTEGER, updatedAt INTEGER NOT NULL DEFAULT 0, aim TEXT);

-- Not derived: nothing in the log can rebuild one.
CREATE TABLE IF NOT EXISTS objects (hash TEXT PRIMARY KEY, bytes TEXT NOT NULL);

-- A text's body is exactly one of `segments` (inline, legacy) and `content` (an
-- object's hash).
CREATE TABLE IF NOT EXISTS texts (
  id TEXT PRIMARY KEY, title TEXT NOT NULL, source TEXT NOT NULL, topic TEXT,
  segments TEXT, content TEXT, media TEXT,
  createdAt INTEGER NOT NULL);

-- The winning `textRevised` per text, by `(at, device, eventId)`. Apart from
-- `texts`, so one that lands before its text waits.
CREATE TABLE IF NOT EXISTS textRevisions (
  textId TEXT PRIMARY KEY, content TEXT NOT NULL, at REAL NOT NULL, device TEXT NOT NULL,
  eventId TEXT NOT NULL);

-- The winning `textMediaSet` per text: a JSON list that replaces `texts.media`.
CREATE TABLE IF NOT EXISTS textMedia (
  textId TEXT PRIMARY KEY, media TEXT NOT NULL, at REAL NOT NULL, device TEXT NOT NULL,
  eventId TEXT NOT NULL);

CREATE TABLE IF NOT EXISTS textTombstones (textId TEXT PRIMARY KEY);

CREATE TABLE IF NOT EXISTS wordMarks (
  term TEXT PRIMARY KEY, known INTEGER NOT NULL, updatedAt INTEGER NOT NULL DEFAULT 0);

CREATE TABLE IF NOT EXISTS lookups (
  id TEXT PRIMARY KEY, term TEXT NOT NULL, itemId TEXT, textId TEXT NOT NULL,
  at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS lookups_term ON lookups(term, at);

-- Kept when the text is deleted, as `reviewTime` is.
CREATE TABLE IF NOT EXISTS studied (
  id TEXT PRIMARY KEY, textId TEXT, source TEXT NOT NULL DEFAULT 'text',
  at INTEGER NOT NULL, ms REAL NOT NULL);
CREATE INDEX IF NOT EXISTS studied_at ON studied(at);

CREATE TABLE IF NOT EXISTS conversations (
  id TEXT PRIMARY KEY, scenario TEXT NOT NULL, topic TEXT, createdAt INTEGER NOT NULL);

CREATE TABLE IF NOT EXISTS conversationTurns (
  conversationId TEXT NOT NULL, idx INTEGER NOT NULL, learner TEXT, teacher TEXT NOT NULL,
  at INTEGER NOT NULL, PRIMARY KEY (conversationId, idx));

CREATE TABLE IF NOT EXISTS conversationTombstones (conversationId TEXT PRIMARY KEY);

CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT);
";

/// Every text a read may show, as `texts` with its body and recordings resolved:
/// the winning revision's and set's, else its own. One whose current object is
/// not held, or is no text body, is absent.
pub const READABLE_TEXTS: &str = "(
  SELECT t.id AS id, t.title AS title, t.source AS source, t.topic AS topic,
         coalesce(m.media, t.media) AS media, t.createdAt AS createdAt,
         CASE WHEN coalesce(r.content, t.content) IS NULL THEN t.segments
              ELSE json_extract(o.bytes, '$.segments') END AS segments
  FROM texts t
  LEFT JOIN textRevisions r ON r.textId = t.id
  LEFT JOIN textMedia m ON m.textId = t.id
  LEFT JOIN objects o ON o.hash = coalesce(r.content, t.content)
  WHERE (coalesce(r.content, t.content) IS NULL AND t.segments IS NOT NULL)
     OR json_type(o.bytes, '$.segments') = 'array')";

/// The objects some text's current body names and this device lacks.
pub const MISSING_OBJECTS: &str = "
  SELECT m.hash AS hash FROM (
    SELECT coalesce(r.content, t.content) AS hash
    FROM texts t
    LEFT JOIN textRevisions r ON r.textId = t.id
    WHERE coalesce(r.content, t.content) IS NOT NULL) m
  WHERE NOT EXISTS (SELECT 1 FROM objects o WHERE o.hash = m.hash)
  ORDER BY m.hash";

/// Identity of a legacy review: `(itemId, at, device)`, not the event id, so one
/// recorded twice collapses and an amendment can name the one it replaces.
/// `Display` prints a whole `at` with no fraction, as older builds stored it.
pub fn review_key(item_id: &str, at: f64, device: &str) -> String {
    format!("{item_id}|{at}|{device}")
}

/// The shape of the read tables and of the folds behind them. Bump it when
/// either changes, or when this build materialises an event kind the last one
/// only logged: every device then rebuilds from its log.
pub const DERIVED_SCHEMA_VERSION: u32 = 22;

/// Every read table the materializer owns; `events`, `meta` and `objects` survive
/// a rebuild. Tables of older builds may linger; nothing reads them.
pub const DERIVED_TABLES: [&str; 24] = [
    "items",
    "cardReviews",
    "reviewTime",
    "cardUndos",
    "cards",
    "cardStatuses",
    "reviewSettings",
    "challenges",
    "results",
    "overturns",
    "tombstones",
    "profile",
    "texts",
    "textRevisions",
    "textMedia",
    "textTombstones",
    "wordMarks",
    "lookups",
    "studied",
    "conversations",
    "conversationTurns",
    "conversationTombstones",
    "difficultyParts",
    "difficultyFold",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_key_prints_a_whole_millisecond_without_a_fraction() {
        // The cross-device identity of a review: a `.0` here would split every
        // review this build writes from the same review an older build wrote.
        assert_eq!(review_key("i", 1710061260000.0, "d"), "i|1710061260000|d");
        assert_eq!(review_key("i", 1700000000000.0, "d"), "i|1700000000000|d");
        assert_eq!(review_key("i", 0.0, "d"), "i|0|d");
    }
}
