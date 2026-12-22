//! The difficulty model's ratings (`docs/challenge-difficulty.md`), derived: a
//! function of the answers replayed in `(at, id)` order, whatever order they
//! arrived in.
//!
//! The newest answer is learned on the spot; anything that could change one
//! already folded marks the fold dirty, and [`settle`] replays it whole before
//! the commit. Both paths must do the same arithmetic in the same order.

use sapling_challenges::ratings::{Ratings, StoredRating};
use sapling_challenges::replay::{
    observations, ReplayInput, ReplayItem, ReplayResult, ReplayReview,
};
use sapling_challenges::Challenge;
use sapling_domain::types::{ChallengeResult, Verdict};

use crate::cards::WORD_TEMPLATES;
use crate::sql::{placeholders, Param, Result, Row, Sql};
use sapling_domain::cards::Template;

#[derive(Default)]
struct State {
    /// The newest answer folded, by `(at, id)`.
    watermark: Option<(f64, String)>,
    /// A replay is owed.
    dirty: bool,
}

fn state(sql: &dyn Sql) -> Result<State> {
    let Some(row) = sql.row(
        "SELECT at, resultId, dirty FROM difficultyFold WHERE id = 1",
        &[],
    )?
    else {
        return Ok(State::default());
    };
    let id = row.opt_text("resultId")?.map(str::to_owned);
    Ok(State {
        watermark: row.opt_f64("at")?.zip(id),
        dirty: row.f64("dirty")? != 0.0,
    })
}

fn write_state(sql: &dyn Sql, state: &State) -> Result<()> {
    let (at, id) = state
        .watermark
        .as_ref()
        .map(|(at, id)| (*at, id.as_str()))
        .unzip();
    sql.exec(
        "INSERT OR REPLACE INTO difficultyFold (id, at, resultId, dirty) VALUES (1, ?, ?, ?)",
        &[
            Param::opt_number(at),
            Param::opt_text(id),
            Param::flag(state.dirty),
        ],
    )
}

/// Owes a full replay at the next [`settle`].
pub fn mark_dirty(sql: &dyn Sql) -> Result<()> {
    let mut current = state(sql)?;
    if current.dirty {
        return Ok(());
    }
    current.dirty = true;
    write_state(sql, &current)
}

/// A review at `at` changes the memory of every answer after it.
pub fn on_review(sql: &dyn Sql, at: f64) -> Result<()> {
    match state(sql)?.watermark {
        Some((newest, _)) if at < newest => mark_dirty(sql),
        _ => Ok(()),
    }
}

fn mark_dirty_if(sql: &dyn Sql, answered: &str, params: &[Param]) -> Result<()> {
    if sql.exists(answered, params)? {
        mark_dirty(sql)?;
    }
    Ok(())
}

/// A challenge that lands after its answers makes them count.
pub fn on_challenge_added(sql: &dyn Sql, challenge_id: &str) -> Result<()> {
    mark_dirty_if(
        sql,
        "SELECT 1 FROM results WHERE challengeId = ? LIMIT 1",
        &[Param::text(challenge_id)],
    )
}

/// A word that lands after its answers, or leaves from under them.
pub fn on_item_changed(sql: &dyn Sql, item_id: &str) -> Result<()> {
    // Ids are quoted in the stored JSON, so a quoted match cannot hit a prefix.
    let quoted = format!("%\"{}\"%", item_id.replace('%', "\\%").replace('_', "\\_"));
    mark_dirty_if(
        sql,
        "SELECT 1 FROM results r JOIN challenges c ON c.id = r.challengeId
         WHERE c.content LIKE ? ESCAPE '\\' LIMIT 1",
        &[Param::text(quoted)],
    )
}

/// One that lands before its answer is read by [`on_result`] instead.
pub fn on_overturn(sql: &dyn Sql, challenge_id: &str, answered_at: f64) -> Result<()> {
    mark_dirty_if(
        sql,
        "SELECT 1 FROM results WHERE challengeId = ? AND at = ? LIMIT 1",
        &[Param::text(challenge_id), Param::number(answered_at)],
    )
}

/// What an overturn made this answer, if one did.
fn overturned(sql: &dyn Sql, result: &ChallengeResult) -> Result<Option<Verdict>> {
    let row = sql.row(
        "SELECT verdict FROM overturns WHERE challengeId = ? AND answeredAt = ?",
        &[Param::text(&result.challenge_id), Param::number(result.at)],
    )?;
    Ok(match row {
        Some(row) => Verdict::from_name(row.text("verdict")?),
        None => None,
    })
}

fn rating_of(row: &Row) -> Result<StoredRating> {
    Ok(StoredRating {
        key: row.text("key")?.to_owned(),
        value: row.f64("value")?,
        margin: row.f64("margin")?,
        start_margin: row.f64("startMargin")?,
        at: row.f64("at")?,
        answers: row.f64("answers")? as u32,
    })
}

const RATINGS: &str = "SELECT key, value, margin, startMargin, at, answers FROM difficultyParts";

/// The words `filter` keeps, given its id column, and its word-card reviews, as replay reads them.
fn memories(
    sql: &dyn Sql,
    filter: impl Fn(&str) -> String,
    params: &[Param],
) -> Result<(Vec<ReplayItem>, Vec<ReplayReview>)> {
    let items = sql
        .query(
            &format!("SELECT id, introducedAt FROM items WHERE {}", filter("id")),
            params,
        )?
        .iter()
        .map(|row| {
            Ok(ReplayItem {
                id: row.text("id")?.to_owned(),
                introduced_at: row.f64("introducedAt")?,
            })
        })
        .collect::<Result<_>>()?;
    let rows = sql.query(
        &format!(
            "SELECT id, template, subject, at, grade FROM cardReviews
             WHERE template IN {WORD_TEMPLATES} AND {}",
            filter("subject")
        ),
        params,
    )?;
    let mut reviews = Vec::with_capacity(rows.len());
    for row in &rows {
        let Some(template) = Template::from_name(row.text("template")?) else {
            continue;
        };
        reviews.push(ReplayReview {
            item_id: row.text("subject")?.to_owned(),
            template,
            at: row.f64("at")?,
            grade: row.f64("grade")?,
            id: row.text("id")?.to_owned(),
        });
    }
    Ok((items, reviews))
}

/// A newly materialized answer: learned now when it is the newest, otherwise
/// left to the replay it makes owed.
pub fn on_result(sql: &dyn Sql, id: &str, result: &ChallengeResult) -> Result<()> {
    let mut current = state(sql)?;
    let newest = current.watermark.as_ref().is_none_or(|(at, newest)| {
        result
            .at
            .total_cmp(at)
            .then_with(|| id.cmp(newest.as_str()))
            .is_gt()
    });
    if !newest {
        return mark_dirty(sql);
    }
    current.watermark = Some((result.at, id.to_owned()));
    write_state(sql, &current)?;
    if current.dirty {
        return Ok(());
    }

    let Some(row) = sql.row(
        "SELECT content FROM challenges WHERE id = ?",
        &[Param::text(&result.challenge_id)],
    )?
    else {
        return Ok(());
    };
    let Ok(challenge) = Challenge::from_value(row.json("content")?) else {
        return Ok(());
    };
    let ids: Vec<Param> = challenge.item_ids().iter().map(Param::text).collect();
    if ids.is_empty() {
        return Ok(());
    }
    let among = |column: &str| format!("{column} IN ({})", placeholders(ids.len()));
    let (items, reviews) = memories(sql, among, &ids)?;
    let input = ReplayInput {
        items,
        reviews,
        challenges: [(result.challenge_id.clone(), challenge)].into(),
        results: vec![ReplayResult {
            id: id.to_owned(),
            challenge_id: result.challenge_id.clone(),
            verdict: overturned(sql, result)?.unwrap_or(result.verdict),
            at: result.at,
            shown: result.shown.clone(),
        }],
    };
    let Some(observation) = observations(&input).into_iter().next() else {
        return Ok(());
    };

    // Only the ratings this answer is made of move.
    let keys: Vec<Param> = Ratings::default()
        .terms(&observation)
        .iter()
        .map(|term| Param::text(term.key.stored()))
        .collect();
    let held = format!("{RATINGS} WHERE key IN ({})", placeholders(keys.len()));
    let held: Vec<StoredRating> = sql
        .query(&held, &keys)?
        .iter()
        .map(rating_of)
        .collect::<Result<_>>()?;
    let mut ratings = Ratings::from_stored(&held);
    ratings.learn(&observation);
    write_ratings(sql, &ratings)
}

/// Writes every rating held over what is stored.
fn write_ratings(sql: &dyn Sql, ratings: &Ratings) -> Result<()> {
    for r in ratings.stored() {
        sql.exec(
            "INSERT OR REPLACE INTO difficultyParts (key, value, margin, startMargin, at, answers)
             VALUES (?, ?, ?, ?, ?, ?)",
            &[
                Param::text(r.key),
                Param::number(r.value),
                Param::number(r.margin),
                Param::number(r.start_margin),
                Param::number(r.at),
                Param::number(f64::from(r.answers)),
            ],
        )?;
    }
    Ok(())
}

/// Replays every answer over whatever was learned before.
fn refold(sql: &dyn Sql) -> Result<()> {
    sql.exec("DELETE FROM difficultyParts", &[])?;

    let (items, reviews) = memories(sql, |_| "1".to_owned(), &[])?;
    let challenges = sql
        .query(
            "SELECT id, content FROM challenges
             WHERE id IN (SELECT DISTINCT challengeId FROM results)",
            &[],
        )?
        .iter()
        .filter_map(|row| {
            let id = row.text("id").ok()?.to_owned();
            let value = row.json("content").ok()?;
            Some((id, Challenge::from_value(value).ok()?))
        })
        .collect();
    let rows = sql.query(
        "SELECT r.id AS id, r.challengeId AS challengeId,
                COALESCE(o.verdict, r.verdict) AS verdict, r.at AS at, r.shown AS shown
         FROM results r
         LEFT JOIN overturns o ON o.challengeId = r.challengeId AND o.answeredAt = r.at",
        &[],
    )?;
    let mut results = Vec::with_capacity(rows.len());
    for row in &rows {
        let Some(verdict) = Verdict::from_name(row.text("verdict")?) else {
            continue;
        };
        results.push(ReplayResult {
            id: row.text("id")?.to_owned(),
            challenge_id: row.text("challengeId")?.to_owned(),
            verdict,
            at: row.f64("at")?,
            shown: row.opt_text("shown")?.map(str::to_owned),
        });
    }
    let watermark = results
        .iter()
        .max_by(|a, b| a.at.total_cmp(&b.at).then_with(|| a.id.cmp(&b.id)))
        .map(|r| (r.at, r.id.clone()));

    let mut ratings = Ratings::default();
    for o in observations(&ReplayInput {
        items,
        reviews,
        challenges,
        results,
    }) {
        ratings.learn(&o);
    }
    write_ratings(sql, &ratings)?;
    write_state(
        sql,
        &State {
            watermark,
            dirty: false,
        },
    )
}

/// Pays a replay the transaction made owed; a no-op otherwise.
pub fn settle(sql: &dyn Sql) -> Result<()> {
    if state(sql)?.dirty {
        refold(sql)
    } else {
        Ok(())
    }
}

/// Every rating as learned; a key not listed is at its start.
pub fn read_ratings(sql: &dyn Sql) -> Result<Vec<StoredRating>> {
    sql.query(&format!("{RATINGS} ORDER BY key"), &[])?
        .iter()
        .map(rating_of)
        .collect()
}
