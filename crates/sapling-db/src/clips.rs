//! The learner's imported recordings as things to hear a word in.
//!
//! Cues rank by being the served sentence, then how many asked words they hold,
//! then closeness to the sentence and a comfortable length.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use serde::Serialize;
use ts_rs::TS;

use sapling_challenges::local::CueCandidate;
use sapling_challenges::model::words_in;
use sapling_challenges::text::{find_word, is_word_char, uses_inter_word_spaces};

use crate::core::Core;
use crate::schema::READABLE_TEXTS;
use crate::sql::{Param, Result, Row};

/// One subtitle cue of an imported YouTube text; `start`/`end` in milliseconds.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Clip {
    pub text_id: String,
    pub title: String,
    pub video_id: String,
    pub start: f64,
    pub end: f64,
    pub text: String,
}

/// Cues SQL's substring filter hands `clips_for` to rank, so a common word in a
/// long library stays cheap.
const CLIP_CANDIDATES: i64 = 300;

/// Cues the local builder is handed per word.
const CUES_PER_WORD: usize = 30;

/// A [`READABLE_TEXTS`] row's YouTube video id.
const YOUTUBE_ID: &str = "(SELECT json_extract(m.value, '$.videoId') FROM json_each(t.media) m
   WHERE json_extract(m.value, '$.kind') = 'youtube' LIMIT 1)";

/// At most this many cues come back; the page picks one of them.
pub const TIER_CAP: usize = 5;

/// How far below the best score a cue may sit and still be answered.
const TIER_MARGIN: f64 = 0.15;

/// Closeness against fitness: over one, so sharing the sentence's words beats
/// being merely well sized.
const OVERLAP_WEIGHT: f64 = 2.0;

/// A comfortable cue in words, as `words_in` counts them.
const WORD_BAND: (f64, f64) = (3.0, 14.0);

/// A comfortable cue in seconds.
const SECOND_BAND: (f64, f64) = (1.0, 8.0);

impl Core {
    /// `sentence` is the challenge's target-language text as served.
    pub fn clips_for(&self, terms: &[String], sentence: Option<&str>) -> Result<Vec<Clip>> {
        let terms = normalised_terms(terms);
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let candidates = self
            .cues_containing(&terms, true, Some(CLIP_CANDIDATES))?
            .iter()
            .map(|row| {
                Ok(Clip {
                    text_id: row.text("textId")?.to_owned(),
                    title: row.text("title")?.to_owned(),
                    video_id: row.text("videoId")?.to_owned(),
                    start: row.f64("start")?,
                    end: row.f64("end")?,
                    text: row.text("text")?.to_owned(),
                })
            })
            .collect::<Result<Vec<_>>>()?;
        if candidates.is_empty() {
            return Ok(Vec::new());
        }
        Ok(best_tier(
            candidates,
            &terms,
            sentence,
            &self.library_terms()?,
        ))
    }

    /// For each of these words, the timed cues of any imported text holding its
    /// term as a word, newest text first, at most [`CUES_PER_WORD`] each.
    pub fn cues_for(&self, item_ids: &[String]) -> Result<Vec<CueCandidate>> {
        let mut words: Vec<(String, String)> = Vec::new();
        for row in self.query("SELECT id, term FROM items WHERE term IS NOT NULL", &[])? {
            let id = row.text("id")?.to_owned();
            let term = row.text("term")?.trim().to_lowercase();
            if !term.is_empty() && item_ids.contains(&id) {
                words.push((id, term));
            }
        }
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let known = self.library_terms()?;
        let terms: Vec<String> = words.iter().map(|(_, term)| term.clone()).collect();
        let rows = self.cues_containing(&terms, false, None)?;
        let mut out = Vec::new();
        for (id, term) in &words {
            let longer = covering(&known, term);
            let mut left = CUES_PER_WORD;
            for row in &rows {
                if left == 0 {
                    break;
                }
                let text = row.text("text")?;
                if find_word(text, term, &longer).is_none() {
                    continue;
                }
                left -= 1;
                out.push(CueCandidate {
                    item_id: id.clone(),
                    text_id: row.text("textId")?.to_owned(),
                    video_id: row.opt_text("videoId")?.map(str::to_owned),
                    start: row.f64("start")?,
                    end: row.f64("end")?,
                    text: text.to_owned(),
                });
            }
        }
        Ok(out)
    }

    /// Timed cues holding one of `terms` (lowercase) as a substring, newest text
    /// first and in cue order.
    fn cues_containing(
        &self,
        terms: &[String],
        youtube_only: bool,
        limit: Option<i64>,
    ) -> Result<Vec<Row>> {
        let matches = vec!["instr(lower(json_extract(s.value, '$.text')), ?) > 0"; terms.len()];
        let youtube = if youtube_only {
            format!("{YOUTUBE_ID} IS NOT NULL AND ")
        } else {
            String::new()
        };
        let query = format!(
            "SELECT t.id AS textId, t.title AS title, {YOUTUBE_ID} AS videoId,
                    json_extract(s.value, '$.start') AS start,
                    json_extract(s.value, '$.end') AS end,
                    json_extract(s.value, '$.text') AS text
             FROM {READABLE_TEXTS} t, json_each(t.segments) s
             WHERE {youtube}json_extract(s.value, '$.start') IS NOT NULL
               AND json_extract(s.value, '$.end') IS NOT NULL
               AND ({})
             ORDER BY t.createdAt DESC, t.id, s.key{}",
            matches.join(" OR "),
            limit.map_or(String::new(), |n| format!(" LIMIT {n}"))
        );
        let params: Vec<Param> = terms.iter().map(Param::text).collect();
        self.query(&query, &params)
    }

    fn library_terms(&self) -> Result<Vec<String>> {
        self.query("SELECT term FROM items WHERE term IS NOT NULL", &[])?
            .iter()
            .map(|row| Ok(row.text("term")?.trim().to_lowercase()))
            .collect()
    }
}

/// The best of `candidates` for `terms`, best first. `known`, the learner's
/// vocabulary, decides what a whole word is in a script without spaces.
fn best_tier(
    candidates: Vec<Clip>,
    terms: &[String],
    sentence: Option<&str>,
    known: &[String],
) -> Vec<Clip> {
    let terms = normalised_terms(terms);
    let known = normalised_terms(known);
    let longer: Vec<Vec<&str>> = terms.iter().map(|term| covering(&known, term)).collect();
    let sentence = sentence.filter(|s| !normalised(s).is_empty());
    let target = sentence.map(normalised);

    let mut scored: Vec<(Scored, Clip)> = candidates
        .into_iter()
        .enumerate()
        .filter_map(|(index, clip)| {
            let text = clip.text.to_lowercase();
            let matched = terms
                .iter()
                .zip(&longer)
                .filter(|(term, longer)| find_word(&text, term, longer).is_some())
                .count();
            if matched == 0 {
                return None;
            }
            let exact = target.as_deref() == Some(normalised(&clip.text).as_str());
            let overlap = sentence.map_or(0.0, |s| overlap(&clip.text, s));
            let score = OVERLAP_WEIGHT * overlap + fitness(&clip);
            Some((
                Scored {
                    exact,
                    matched,
                    score,
                    index,
                },
                clip,
            ))
        })
        .collect();
    scored.sort_by(|(a, _), (b, _)| a.rank(b));

    let Some(best) = scored.first().map(|(s, _)| (s.exact, s.matched, s.score)) else {
        return Vec::new();
    };
    scored
        .into_iter()
        .take_while(|(s, _)| {
            s.exact == best.0 && s.matched == best.1 && s.score >= best.2 - TIER_MARGIN
        })
        .take(TIER_CAP)
        .map(|(_, clip)| clip)
        .collect()
}

struct Scored {
    exact: bool,
    matched: usize,
    score: f64,
    index: usize,
}

impl Scored {
    /// Best first.
    fn rank(&self, other: &Self) -> Ordering {
        other
            .exact
            .cmp(&self.exact)
            .then(other.matched.cmp(&self.matched))
            .then(other.score.total_cmp(&self.score))
            .then(self.index.cmp(&other.index))
    }
}

/// Trimmed, lowercased, empty ones and repeats dropped.
fn normalised_terms(terms: &[String]) -> Vec<String> {
    let set: BTreeSet<String> = terms
        .iter()
        .map(|term| term.trim().to_lowercase())
        .filter(|term| !term.is_empty())
        .collect();
    set.into_iter().collect()
}

/// Lowercase letters and digits only: what "the same sentence" compares.
fn normalised(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|c| is_word_char(*c))
        .collect()
}

/// The known terms that could cover an occurrence of `term`: one held inside a
/// longer known word is that word.
fn covering<'k>(known: &'k [String], term: &str) -> Vec<&'k str> {
    known
        .iter()
        .map(String::as_str)
        .filter(|k| k.len() > term.len() && k.contains(term))
        .collect()
}

/// Jaccard similarity, in [0, 1]: over words when both are written with spaces,
/// over character bigrams otherwise.
fn overlap(cue: &str, sentence: &str) -> f64 {
    let (a, b) = if uses_inter_word_spaces(cue) && uses_inter_word_spaces(sentence) {
        (words(cue), words(sentence))
    } else {
        (bigrams(cue), bigrams(sentence))
    };
    let union = a.union(&b).count();
    if union == 0 {
        return 0.0;
    }
    a.intersection(&b).count() as f64 / union as f64
}

fn words(text: &str) -> BTreeSet<String> {
    text.to_lowercase()
        .split(|c: char| !is_word_char(c))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Adjacent pairs of letters; a one-letter text is its letter.
fn bigrams(text: &str) -> BTreeSet<String> {
    let chars: Vec<char> = normalised(text).chars().collect();
    if chars.len() == 1 {
        return chars.iter().map(|c| c.to_string()).collect();
    }
    chars.windows(2).map(|w| w.iter().collect()).collect()
}

/// How well a cue's length sits in the bands, in (0, 1]: one inside both,
/// falling off in proportion outside either.
fn fitness(clip: &Clip) -> f64 {
    let seconds = ((clip.end - clip.start) / 1000.0).max(0.0);
    band(words_in(&clip.text), WORD_BAND) * band(seconds, SECOND_BAND)
}

fn band(x: f64, (low, high): (f64, f64)) -> f64 {
    if x < low {
        x / low
    } else if x > high {
        high / x
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(text: &str, start: f64, end: f64) -> Clip {
        Clip {
            text_id: "t".into(),
            title: "T".into(),
            video_id: "v".into(),
            start,
            end,
            text: text.into(),
        }
    }

    fn texts(found: &[Clip]) -> Vec<&str> {
        found.iter().map(|c| c.text.as_str()).collect()
    }

    #[test]
    fn closeness_to_the_sentence_outranks_size() {
        let found = best_tier(
            vec![
                cue("my dog likes the park in spring", 0.0, 3000.0),
                cue("the dog sleeps on the old sofa", 0.0, 3000.0),
            ],
            &["dog".into()],
            Some("The dog sleeps on the sofa."),
            &[],
        );
        assert_eq!(texts(&found), vec!["the dog sleeps on the old sofa"]);
    }

    #[test]
    fn unspaced_overlap_reads_bigrams() {
        let found = best_tier(
            vec![
                cue("今天天气很好我们出去走走", 0.0, 3000.0),
                cue("我们明天去公园散步好不好", 0.0, 3000.0),
            ],
            &["我们".into()],
            Some("我们明天去公园吧"),
            &[],
        );
        assert_eq!(texts(&found), vec!["我们明天去公园散步好不好"]);
    }

    #[test]
    fn a_term_counts_once_however_often_it_is_asked() {
        let found = best_tier(
            vec![cue("the car and the car park", 0.0, 2000.0)],
            &["Car".into(), " car ".into()],
            None,
            &[],
        );
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn bands_fall_off_in_proportion() {
        assert_eq!(band(1.0, WORD_BAND), 1.0 / 3.0);
        assert_eq!(band(7.0, WORD_BAND), 1.0);
        assert_eq!(band(28.0, WORD_BAND), 0.5);
    }
}
