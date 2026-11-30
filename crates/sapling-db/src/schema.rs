//! The whole local database, as one DDL string.
//!
//! Two layers: `events` is the facts log, everything under it an aggregate the
//! materializer maintains — except `objects`, which sits beside the log rather
//! than under it: content addressed by hash, stored as it arrived and derived
//! from nothing, so a rebuild keeps it.

pub const DDL: &str = "
CREATE TABLE IF NOT EXISTS events (
  seq INTEGER, id TEXT PRIMARY KEY, type TEXT NOT NULL, at INTEGER NOT NULL,
  device TEXT NOT NULL, payload TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS events_seq ON events(seq);
CREATE INDEX IF NOT EXISTS events_type ON events(type);
-- `patches_of` and `refold_patches` look an item's patches and its `itemAdded`
-- up by an id folded into the JSON payload; these partial expression indexes
-- must textually match those queries' `WHERE` clauses or SQLite won't use
-- them, and `IF NOT EXISTS` is what brings an already-open database along.
CREATE INDEX IF NOT EXISTS events_item_updated_item_id
  ON events(json_extract(payload, '$.itemId')) WHERE type = 'itemUpdated';
CREATE INDEX IF NOT EXISTS events_item_added_id
  ON events(json_extract(payload, '$.id')) WHERE type = 'itemAdded';

-- Content only: a word holds no memory, its cards do.
CREATE TABLE IF NOT EXISTS items (
  id TEXT PRIMARY KEY, kind TEXT, term TEXT, meaning TEXT, romanization TEXT, notes TEXT,
  introducedAt INTEGER, updatedAt INTEGER NOT NULL DEFAULT 0);

-- Cards (`cards.rs`, `docs/cards.md`). One row per folded review: a
-- `cardReviewed`'s event id, or a legacy `itemReviewed`'s `review_key`.
CREATE TABLE IF NOT EXISTS cardReviews (
  id TEXT PRIMARY KEY, card TEXT NOT NULL, template TEXT NOT NULL, subject TEXT NOT NULL,
  at REAL NOT NULL, grade INTEGER NOT NULL, durationMs REAL NOT NULL, legacy INTEGER NOT NULL,
  facts TEXT);
CREATE INDEX IF NOT EXISTS cardReviews_card ON cardReviews(card, at, id);
CREATE INDEX IF NOT EXISTS cardReviews_subject ON cardReviews(subject);
CREATE INDEX IF NOT EXISTS cardReviews_at ON cardReviews(at);
-- The time of every word-card review not undone, kept when its word is
-- deleted (or was never added): study time a leaderboard was handed must not
-- shrink, as `studied` spans are kept. Legacy `itemReviewed`s are left out:
-- they were practice answers, which `results` already counts.
CREATE TABLE IF NOT EXISTS reviewTime (
  id TEXT PRIMARY KEY, at REAL NOT NULL, durationMs REAL NOT NULL);
-- Every undone review, so one that arrives after its undo stays out.
CREATE TABLE IF NOT EXISTS cardUndos (reviewId TEXT PRIMARY KEY);
-- Per card with any review, the fold of its reviews in `(at, id)` order.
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
-- Answers an escalation overturned (`resultOverturned`), by the answer's
-- challenge and `at`: the verdict the difficulty model replays it at. Apart
-- from `results`, so an overturn that lands before its answer waits here.
CREATE TABLE IF NOT EXISTS overturns (
  challengeId TEXT NOT NULL, answeredAt INTEGER NOT NULL, verdict TEXT NOT NULL,
  PRIMARY KEY (challengeId, answeredAt));

-- The difficulty model's ratings (`learned.rs`): `challenge:<kind>/<help
-- level>`, `scale`, `base` and `slope:<kind>`, each with its margin, the
-- margin it started at, its last answer and how many it has had. A key not
-- here is at its start.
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

-- Content objects (`sapling-domain`'s `objects.rs`): immutable bytes under the
-- hash they were verified against. Not an aggregate — nothing in the log can
-- rebuild one — so it is not in `DERIVED_TABLES` and a rebuild keeps it.
CREATE TABLE IF NOT EXISTS objects (hash TEXT PRIMARY KEY, bytes TEXT NOT NULL);

-- A text's body is exactly one of `segments` (inline, as every `textAdded`
-- written before objects carries it) or `content` (an object's hash). The body
-- a read shows is the newest revision's, else this one, and a text whose
-- current object is not in `objects` is shown by no read (`READABLE_TEXTS`).
-- `media` is the `textAdded`'s recording as a JSON list of one, or NULL.
CREATE TABLE IF NOT EXISTS texts (
  id TEXT PRIMARY KEY, title TEXT NOT NULL, source TEXT NOT NULL, topic TEXT,
  segments TEXT, content TEXT, media TEXT,
  createdAt INTEGER NOT NULL);

-- The winning `textRevised` per text, by `(at, device, eventId)`. Apart from
-- `texts`, so a revision that lands before its text waits here.
CREATE TABLE IF NOT EXISTS textRevisions (
  textId TEXT PRIMARY KEY, content TEXT NOT NULL, at REAL NOT NULL, device TEXT NOT NULL,
  eventId TEXT NOT NULL);

-- The winning `textMediaSet` per text, by `(at, device, eventId)`: the
-- recordings as a JSON list, which replaces `texts.media` on every read.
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

-- One row per `studied` event: a span of active study, `[at, at + ms]`, on a
-- text (`source` 'text', `textId` set) or in the textbook page viewer
-- ('textbook', no `textId`). Kept when the text is deleted — the time was
-- spent either way, and a total already handed to a leaderboard must not
-- shrink.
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

/// Every text a read may show, its body resolved: a subquery with the
/// `texts` columns, `segments` as JSON text and `media` the winning
/// `textMediaSet`'s list, else the `textAdded`'s. A text's current body is its
/// winning revision's object, else its own — inline segments or an object —
/// and a text whose current object this device does not hold (or holds as
/// something other than a body) is not here at all, so the library, the
/// reader, `clipsFor` and `cuesFor` agree on what exists. Storing the object
/// is what makes it appear; nothing is rebuilt.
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

/// The object hashes some text's current body names and `objects` lacks — what a sync cycle fetches after pulling. Re-derived every
/// time, never queued.
pub const MISSING_OBJECTS: &str = "
  SELECT m.hash AS hash FROM (
    SELECT coalesce(r.content, t.content) AS hash
    FROM texts t
    LEFT JOIN textRevisions r ON r.textId = t.id
    WHERE coalesce(r.content, t.content) IS NOT NULL) m
  WHERE NOT EXISTS (SELECT 1 FROM objects o WHERE o.hash = m.hash)
  ORDER BY m.hash";

/// Device-local selection. It deliberately does not travel in the event log:
/// choosing Japanese on a phone must not switch a laptop away from Spanish.
pub const ACTIVE_PROFILE_KEY: &str = "activeProfile";

/// Identity of one legacy review (`itemReviewed`, `reviewAmended`):
/// `(itemId, at, device)` — not the event id, so the same review recorded
/// twice collapses to one row and an amendment can name the one it replaces.
///
/// The string is what every device has to agree on, and `at` is a whole
/// millisecond: `f64`'s `Display` prints it without a fraction
/// (`1700000000000`, never `1700000000000.0`), which is also what the old
/// JavaScript core wrote into the rows a device already holds.
pub fn review_key(item_id: &str, at: f64, device: &str) -> String {
    format!("{item_id}|{at}|{device}")
}

/// The shape of the read tables, as a number to bump. The host reads it off the
/// core (`WasmCore.derivedSchemaVersion`), so there is no second copy.
///
/// Bumped for 4 when the SRS moved from the ts-fsrs port to the `fsrs` crate:
/// the numbers a review folds to changed, and a device that kept its stored
/// cards would carry old ones beside new ones, item by item, forever. Rebuilding
/// from the log is what makes every device agree again.
///
/// Bumped for 5 when `texts` traded its `sentences` and `glossary` columns for
/// one `segments` column: the rebuild replays every `textAdded`, old shape
/// included, into the new table.
///
/// Bumped for 6 when `results` gained `shown`, the help level an answer was
/// given at: the rebuild carries it over from every `resultLogged` that has one.
///
/// Bumped for 7 when the difficulty model's numbers became derived data:
/// `items.skill`, `challenges.correction`, `difficultyParts` and
/// `difficultyFold`, replayed from every answer in the log.
///
/// Bumped for 8 when `profile` gained `aim`, the success rate challenges are
/// pitched at.
///
/// Bumped for 9 when the first real-log calibration changed the model's
/// starting values and combined several words by their average skill.
///
/// Bumped for 10 when a written row began recording the length it was asked
/// for, which `length_of` reads before the measured shape: a device that
/// folded such rows under an older build measured them instead.
///
/// Bumped for 11 when `overturns` arrived: an older build logged and skipped
/// every `resultOverturned` it was sent, and the rebuild is what applies them.
///
/// Bumped for 12 when `profile` gained `nativeLanguageTag` and
/// `targetLanguageTag`, the picker's BCP-47 tags.
///
/// Bumped for 13 when `studied` arrived: an older build logged and skipped
/// every `studied` span it was sent, and the rebuild is what applies them.
///
/// Bumped for 14 when the difficulty model became ratings with margins:
/// `difficultyParts` holds them, and `items.skill` and
/// `challenges.correction` are gone.
///
/// Bumped for 15 when a text's body could be an object: `texts` gained
/// `content` (its `segments` nullable now) and `textRevisions` arrived, and an
/// older build logged and skipped every `textAdded { content }` and
/// `textRevised` it was sent.
///
/// Bumped for 16 when textbooks arrived (`textbooks`, `textbookTombstones`):
/// an older build logged and skipped every `textbookAdded` it was sent.
///
/// Bumped for 17 when `studied` gained `source` (its `textId` nullable now):
/// an older build logged and skipped every textbook span it was sent.
///
/// Bumped for 18 when a text could hold two recordings: `texts.media` is a
/// list, `textMedia` arrived, and an older build logged and skipped every
/// `textMediaSet` it was sent.
///
/// Bumped for 19 when character writing arrived (`characterPractices`,
/// `characters`): an older build logged and skipped every
/// `characterPracticed` it was sent.
///
/// Bumped for 20 when memory moved into cards: `cards`, `cardReviews`,
/// `reviewTime`, `cardUndos`, `cardStatuses` and `reviewSettings` arrived, every legacy
/// review and character practice folds into them, and `items`, `reviews`,
/// `characters` and `characterPractices` lost or dropped their memory.
///
/// Bumped for 21 when `studySessions` began counting reviews (Taal cards):
/// `reviewTime` no longer keeps legacy `itemReviewed`s, which were practice
/// answers already counted as such.
///
/// Bumped for 22 when a deck's settings gained `reviewsPerDay` and
/// `reviewOrder`: `reviewSettings` holds the winning payload as this build
/// re-serialises it, so an older build stored a newer device's settings with
/// both stripped, and only the rebuild reads them back from the log.
pub const DERIVED_SCHEMA_VERSION: u32 = 22;

/// Every read table the materializer owns; `events`, `meta` and `objects`
/// survive a rebuild.
///
/// `daily` (answers per local day) used to be one of these and is gone: the
/// activity read folds the base tables at read time instead, since a day is
/// made of reviews, lookups and added words as much as of answers. So were
/// `textbooks` and `textbookTombstones`, and `reviews`, `characters` and
/// `characterPractices`. A database from before still carries those tables;
/// nothing reads or drops them.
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
