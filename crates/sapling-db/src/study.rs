//! What the learner did, folded at read time from the base tables: the day and
//! hour boundaries are the host's calendar, which SQL cannot draw.

use std::collections::BTreeMap;

use crate::cards::{card_folds, WORD_TEMPLATES};
use crate::core::Core;
use crate::sql::Result;
use sapling_domain::events::{Payload, Studied};
use sapling_domain::types::{
    DailyActivity, DeckDay, StudyMode, StudySession, StudySource, Verdict,
};
use sapling_srs::MATURE_STABILITY_DAYS;

/// Conversation turns at most this far apart are one run of speaking.
const OUTPUT_GAP_MS: f64 = 5.0 * 60_000.0;

/// Credited past a run's last turn, which took time to compose too.
const OUTPUT_TAIL_MS: f64 = 60_000.0;

const HOUR_MS: f64 = 3_600_000.0;

/// One mode in one local hour.
#[derive(Default)]
struct Bucket {
    at: Option<f64>,
    ms: f64,
    count: f64,
}

/// Keyed by mode and the local hour's start.
type Buckets = BTreeMap<(StudyMode, i64), Bucket>;

impl Bucket {
    fn touch(&mut self, at: f64) {
        self.at = Some(self.at.map_or(at, |first| first.min(at)));
    }
}

/// Minutes to one decimal, as a leaderboard shows them.
fn minutes_of(ms: f64) -> f64 {
    (ms / 6_000.0).round() / 10.0
}

/// The deck as of one moment, or how a moment moved it.
#[derive(Clone, Copy, Default)]
struct DeckCounts {
    due: f64,
    cards: f64,
    mature: f64,
}

impl Core {
    /// Days with anything on them, oldest first.
    pub fn daily_activity(&self) -> Result<Vec<DailyActivity>> {
        let mut days: BTreeMap<String, DailyActivity> = BTreeMap::new();
        let mut count = |at: f64, add: &dyn Fn(&mut DailyActivity)| {
            let day = self.day().local_day(at);
            add(days.entry(day.clone()).or_insert_with(|| DailyActivity {
                day,
                ..DailyActivity::default()
            }));
        };

        for row in self.query("SELECT at, verdict FROM results", &[])? {
            let verdict = row.named("verdict", Verdict::from_name)?;
            count(row.f64("at")?, &|day| {
                day.answers += 1.0;
                *match verdict {
                    Verdict::Correct => &mut day.correct,
                    Verdict::Almost => &mut day.almost,
                    Verdict::Wrong => &mut day.wrong,
                } += 1.0;
            });
        }
        // A word's reviews count only while the word is held: one the log never
        // added is there by arrival order, which a read must not expose.
        let reviews = format!(
            "SELECT r.at AS at FROM cardReviews r
             WHERE r.template NOT IN {WORD_TEMPLATES}
                OR EXISTS (SELECT 1 FROM items i WHERE i.id = r.subject)"
        );
        for row in self.query(&reviews, &[])? {
            count(row.f64("at")?, &|day| day.reviewed += 1.0);
        }
        for row in self.query("SELECT at FROM lookups", &[])? {
            count(row.f64("at")?, &|day| day.lookups += 1.0);
        }
        for row in self.query(
            "SELECT introducedAt AS at FROM items WHERE introducedAt IS NOT NULL",
            &[],
        )? {
            count(row.f64("at")?, &|day| day.added += 1.0);
        }
        Ok(days.into_values().collect())
    }

    /// The deck at the end of each local day from the first card review to
    /// today, oldest first; a day no count moved on is absent.
    ///
    /// A card is due from its `due` until its next review, and mature while the
    /// stability its latest review left is.
    pub fn deck_history(&self) -> Result<Vec<DeckDay>> {
        let now = self.now();
        let folds = card_folds(self.sql())?;
        let Some(first) = folds
            .iter()
            .filter_map(|fold| Some(fold.steps.first()?.at))
            .min_by(f64::total_cmp)
        else {
            return Ok(vec![]);
        };
        let mut moves: Vec<(f64, DeckCounts)> = Vec::new();
        for fold in &folds {
            let mut was_mature = 0.0;
            for (k, step) in fold.steps.iter().enumerate() {
                if step.at <= now {
                    let mature = f64::from(u8::from(step.stability() >= MATURE_STABILITY_DAYS));
                    let moved = DeckCounts {
                        cards: if k == 0 { 1.0 } else { 0.0 },
                        mature: mature - was_mature,
                        due: 0.0,
                    };
                    if moved.cards != 0.0 || moved.mature != 0.0 {
                        moves.push((step.at, moved));
                    }
                    was_mature = mature;
                }
                let next = fold.steps.get(k + 1).map(|next| next.at);
                let due = step.state.due;
                if due >= next.unwrap_or(now) || due > now {
                    continue;
                }
                let owed = |due| DeckCounts {
                    due,
                    ..DeckCounts::default()
                };
                moves.push((due, owed(1.0)));
                if let Some(next) = next.filter(|&next| next <= now) {
                    moves.push((next, owed(-1.0)));
                }
            }
        }
        moves.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut days: BTreeMap<String, DeckCounts> = BTreeMap::new();
        let mut held = DeckCounts::default();
        for (at, moved) in moves {
            held.due += moved.due;
            held.cards += moved.cards;
            held.mature += moved.mature;
            days.insert(self.day().local_day(at), held);
        }
        days.entry(self.day().local_day(first)).or_default();
        days.insert(self.day().local_day(now), held);
        Ok(days
            .into_iter()
            .map(|(day, held)| DeckDay {
                day,
                due: held.due,
                cards: held.cards,
                mature: held.mature,
            })
            .collect())
    }

    /// The envelope carries `at`, when the span began, not when it was filed.
    pub fn record_study(&self, text_id: &str, at: f64, ms: f64) -> Result<()> {
        self.file_study(Some(text_id.to_owned()), StudySource::Text, at, ms)
    }

    pub fn record_textbook_study(&self, at: f64, ms: f64) -> Result<()> {
        self.file_study(None, StudySource::Textbook, at, ms)
    }

    fn file_study(
        &self,
        text_id: Option<String>,
        source: StudySource,
        at: f64,
        ms: f64,
    ) -> Result<()> {
        let span = Studied {
            text_id,
            source,
            ms,
        };
        self.commit_events(vec![(at, Payload::Studied(span))], || Ok(()))
            .map(|_| ())
    }

    /// Study per mode and whole local hour from `since`, oldest first. A span is
    /// cut at every hour it crosses; the counted modes have an hour even when
    /// its minutes round to nothing.
    pub fn study_sessions(&self, since: f64) -> Result<Vec<StudySession>> {
        let mut buckets = Buckets::new();
        for row in self.query("SELECT at, ms, source FROM studied", &[])? {
            let at = row.f64("at")?;
            let mode = if row.text("source")? == StudySource::Textbook.as_str() {
                StudyMode::Textbook
            } else {
                StudyMode::Input
            };
            self.spread(&mut buckets, mode, at, at + row.f64("ms")?);
        }

        let mut runs: Vec<(f64, f64)> = Vec::new();
        for row in self.query("SELECT at FROM conversationTurns ORDER BY at", &[])? {
            let at = row.f64("at")?;
            match runs.last_mut() {
                Some((_, last)) if at - *last <= OUTPUT_GAP_MS => *last = at,
                _ => runs.push((at, at)),
            }
        }
        for (first, last) in runs {
            self.spread(
                &mut buckets,
                StudyMode::Output,
                first,
                last + OUTPUT_TAIL_MS,
            );
        }

        for (mode, rows) in [
            (StudyMode::Practice, "SELECT at, 0 AS ms FROM results"),
            (
                StudyMode::Words,
                "SELECT introducedAt AS at, 0 AS ms FROM items WHERE introducedAt IS NOT NULL",
            ),
            (
                StudyMode::Writing,
                "SELECT at, 0 AS ms FROM cardReviews WHERE template IN ('build', 'write')",
            ),
            (
                StudyMode::Review,
                "SELECT at, durationMs AS ms FROM reviewTime",
            ),
        ] {
            for row in self.query(rows, &[])? {
                let at = row.f64("at")?;
                let hour = self.day().local_hour(at) as i64;
                let bucket = buckets.entry((mode, hour)).or_default();
                bucket.touch(at);
                bucket.ms += row.f64("ms")?;
                bucket.count += 1.0;
            }
        }

        let mut sessions: Vec<StudySession> = buckets
            .into_iter()
            .filter(|((_, hour), _)| *hour as f64 >= since)
            .filter_map(|((mode, hour), bucket)| {
                let minutes = minutes_of(bucket.ms);
                if bucket.count == 0.0 && minutes <= 0.0 {
                    return None;
                }
                let count = |of: StudyMode| if mode == of { bucket.count } else { 0.0 };
                Some(StudySession {
                    id: format!("{}-{hour}", mode.as_str()),
                    at: bucket.at?,
                    mode,
                    minutes,
                    answers: count(StudyMode::Practice),
                    words: count(StudyMode::Words),
                    characters: count(StudyMode::Writing),
                    reviews: count(StudyMode::Review),
                })
            })
            .collect();
        sessions.sort_by(|a, b| a.at.total_cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
        Ok(sessions)
    }

    /// Credits `[start, end]` to `mode`, cut at every local hour it crosses.
    fn spread(&self, buckets: &mut Buckets, mode: StudyMode, start: f64, end: f64) {
        let mut at = start;
        while at < end {
            let hour = self.day().local_hour(at);
            // A zone change can move the next hour, but never back past this one.
            let next = self.day().local_hour(hour + HOUR_MS);
            let next = if next > at { next } else { hour + HOUR_MS };
            let until = end.min(next);
            let bucket = buckets.entry((mode, hour as i64)).or_default();
            bucket.touch(at);
            bucket.ms += until - at;
            at = until;
        }
    }
}
