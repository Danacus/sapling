//! From a log of answers to what the model learns from: each answer's
//! challenge, the help level it was shown at, and each word's memory just
//! before it — FSRS's retrievability on the card the kind exercises (`read`
//! when that card had no review yet), folded from the card's reviews that came
//! strictly earlier.
//!
//! One implementation for both callers: the materializer hands in its read
//! tables, and the calibration command hands in an export, folded here the way
//! the merge rules fold it. Answers replay in `(at, id)` order rather than
//! arrival order, so every device derives the same numbers from the same log
//! whichever order sync delivered it in.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use sapling_domain::cards::{CardId, Template};
use sapling_domain::events::{parse_envelope, typed_event, Payload, SyncEvent};
use sapling_domain::types::Verdict;
use sapling_srs::{current_retrievability, new_card_state, review_card, word_strength, Grade};

use crate::help::HelpLevel;
use crate::kinds::kind_of;
use crate::legacy::legacy_help_level;
use crate::model::{length_of, tuning, Evidence, Observation};
use crate::Challenge;

#[derive(Debug, Clone, PartialEq)]
pub struct ReplayItem {
    pub id: String,
    pub introduced_at: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReplayReview {
    pub item_id: String,
    pub template: Template,
    pub at: f64,
    pub grade: f64,
    /// The review's id: the tie-break after `at`, as the card fold orders.
    pub id: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReplayResult {
    /// The `resultLogged` event's id: the tie-break after `at`.
    pub id: String,
    pub challenge_id: String,
    pub verdict: Verdict,
    pub at: f64,
    pub shown: Option<String>,
}

/// Everything replay reads, as the merge rules left it.
#[derive(Debug, Clone, Default)]
pub struct ReplayInput {
    pub items: Vec<ReplayItem>,
    pub reviews: Vec<ReplayReview>,
    pub challenges: HashMap<String, Challenge>,
    pub results: Vec<ReplayResult>,
}

pub fn outcome_of(verdict: Verdict) -> f64 {
    match verdict {
        Verdict::Correct => 1.0,
        Verdict::Almost => 0.5,
        Verdict::Wrong => 0.0,
    }
}

/// One word's card, folded forward as the answers move through time.
struct Card<'a> {
    card: sapling_srs::FsrsCardState,
    reviews: Vec<&'a ReplayReview>,
    next: usize,
}

impl Card<'_> {
    fn new() -> Self {
        Card {
            card: new_card_state(0.0),
            reviews: Vec::new(),
            next: 0,
        }
    }

    /// Folds every review strictly before `at`; answers memory, strength and
    /// stability then, or `None` before the first.
    fn at(&mut self, at: f64) -> Option<(f64, f64, f64)> {
        while let Some(review) = self.reviews.get(self.next) {
            if review.at >= at {
                break;
            }
            if let Ok(grade) = Grade::from_f64(review.grade) {
                if let Ok(card) = review_card(&self.card, grade, review.at) {
                    self.card = card;
                }
            }
            self.next += 1;
        }
        if self.next == 0 {
            return None;
        }
        Some((
            current_retrievability(&self.card, at),
            word_strength(&self.card, at),
            f64::from(self.card.stability),
        ))
    }
}

/// The answers the model learns from, in replay order. An answer is passed
/// over when its challenge is unknown or a match round, when a word it names
/// no longer exists, or when it records a help level this build cannot read.
pub fn observations(input: &ReplayInput) -> Vec<Observation> {
    let known: HashSet<&str> = input.items.iter().map(|i| i.id.as_str()).collect();
    let mut cards: HashMap<(&str, Template), Card> = HashMap::new();
    for review in &input.reviews {
        if known.contains(review.item_id.as_str()) {
            cards
                .entry((review.item_id.as_str(), review.template))
                .or_insert_with(Card::new)
                .reviews
                .push(review);
        }
    }
    for card in cards.values_mut() {
        card.reviews
            .sort_by(|a, b| a.at.total_cmp(&b.at).then_with(|| a.id.cmp(&b.id)));
    }

    let mut results: Vec<&ReplayResult> = input.results.iter().collect();
    results.sort_by(|a, b| a.at.total_cmp(&b.at).then_with(|| a.id.cmp(&b.id)));

    let mut out = Vec::new();
    for result in results {
        let Some(challenge) = input.challenges.get(&result.challenge_id) else {
            continue;
        };
        let Some(kind) = kind_of(challenge) else {
            continue;
        };
        let ids = challenge.item_ids();
        if ids.is_empty() || !ids.iter().all(|id| known.contains(id.as_str())) {
            continue;
        }
        let template = kind.template();
        let mut words = Vec::with_capacity(ids.len());
        let mut weakest = f64::INFINITY;
        for id in ids {
            let mut at = |t: Template| {
                cards
                    .get_mut(&(id.as_str(), t))
                    .and_then(|card| card.at(result.at))
            };
            // Both folds move forward to this answer, whichever is read.
            let read = at(Template::Read);
            let own = if template == Template::Read {
                read
            } else {
                at(template).or(read)
            };
            let (memory, strength, stability) = own.unwrap_or((tuning().new_word_memory, 0.0, 0.0));
            weakest = weakest.min(strength);
            words.push(Evidence {
                item_id: id.clone(),
                memory,
                stability,
            });
        }
        let help = match &result.shown {
            Some(shown) => match HelpLevel::parse(shown) {
                Some(help) => help,
                None => continue,
            },
            None => legacy_help_level(challenge, weakest),
        };
        out.push(Observation {
            at: result.at,
            challenge_id: result.challenge_id.clone(),
            kind,
            help,
            length: length_of(challenge),
            words,
            outcome: outcome_of(result.verdict),
        });
    }
    out
}

/* ---- From an export --------------------------------------------------- */

/// The typed events of an export file (`ExportEnvelope`), in its order. A row
/// this build cannot read is passed over, as the materializer passes it over.
pub fn parse_export(json: &str) -> Result<Vec<SyncEvent>, String> {
    let parsed: Value = serde_json::from_str(json).map_err(|e| format!("not JSON: {e}"))?;
    let events = parsed
        .get("events")
        .and_then(Value::as_array)
        .ok_or("not an export: no `events` list")?;
    Ok(events
        .iter()
        .filter_map(parse_envelope)
        .filter_map(|raw| typed_event(&raw))
        .collect())
}

/// The profile with the most answers: whose history a calibration reads
/// unless told otherwise.
pub fn busiest_profile(events: &[SyncEvent]) -> Option<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for event in events {
        if matches!(event.payload, Payload::ResultLogged(_)) {
            *counts.entry(&event.profile_id).or_default() += 1;
        }
    }
    counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0)))
        .map(|(id, _)| id.to_owned())
}

/// One profile's log folded the way the merge rules fold it: the first add of
/// an item or challenge wins, a delete wins over everything, a word card's
/// review is one per event less those undone, a legacy review one per `(item,
/// at, device)` read as `read` with an amendment replacing the one it names,
/// and an overturn sets the verdict its answer replays at (`correct` over
/// `almost` should two name one answer), wherever in the log either sits.
pub fn input_from_events(events: &[SyncEvent], profile: &str) -> ReplayInput {
    let mut items: Vec<ReplayItem> = Vec::new();
    let mut seen_items: HashSet<String> = HashSet::new();
    let mut deleted: HashSet<String> = HashSet::new();
    let mut reviews: HashMap<String, ReplayReview> = HashMap::new();
    let mut undone: HashSet<String> = HashSet::new();
    let mut challenges: HashMap<String, Challenge> = HashMap::new();
    let mut results: Vec<ReplayResult> = Vec::new();
    let mut seen_results: HashSet<String> = HashSet::new();
    let mut overturns: HashMap<(String, u64), Verdict> = HashMap::new();
    // The merge rules' `review_key`.
    let key = |item: &str, at: f64, device: &str| format!("{item}|{at}|{device}");
    let legacy = |item: &str, at: f64, grade: f64, id: String| ReplayReview {
        item_id: item.to_owned(),
        template: Template::Read,
        at,
        grade,
        id,
    };

    for event in events.iter().filter(|e| e.profile_id == profile) {
        match &event.payload {
            Payload::ItemAdded(p) => {
                if seen_items.insert(p.id.clone()) {
                    items.push(ReplayItem {
                        id: p.id.clone(),
                        introduced_at: p.introduced_at,
                    });
                }
            }
            Payload::ItemDeleted(p) => {
                deleted.insert(p.item_id.clone());
            }
            Payload::ItemReviewed(p) => {
                let id = key(&p.item_id, p.at, &p.device);
                reviews
                    .entry(id.clone())
                    .or_insert(legacy(&p.item_id, p.at, p.grade, id));
            }
            Payload::ReviewAmended(p) => {
                if let Some(replaces) = p.replaces {
                    reviews.remove(&key(&p.item_id, replaces, &p.device));
                }
                let id = key(&p.item_id, p.at, &p.device);
                reviews.insert(id.clone(), legacy(&p.item_id, p.at, p.grade, id));
            }
            Payload::CardReviewed(p) => {
                let Some(CardId { template, subject }) = p.card_id() else {
                    continue;
                };
                if template != Template::Write {
                    reviews.entry(event.id.clone()).or_insert(ReplayReview {
                        item_id: subject,
                        template,
                        at: event.at,
                        grade: p.grade,
                        id: event.id.clone(),
                    });
                }
            }
            Payload::CardReviewUndone(p) => {
                undone.insert(p.review_id.clone());
            }
            Payload::ChallengeAdded(p) => {
                let Some(value) = p.challenge.clone() else {
                    continue;
                };
                if let Ok(challenge) = Challenge::from_value(value) {
                    challenges
                        .entry(challenge.id().to_owned())
                        .or_insert(challenge);
                }
            }
            Payload::ResultOverturned(p) => {
                let verdict = overturns
                    .entry((p.challenge_id.clone(), p.answered_at.to_bits()))
                    .or_insert(p.verdict);
                if p.verdict == Verdict::Correct {
                    *verdict = Verdict::Correct;
                }
            }
            Payload::ResultLogged(p) if seen_results.insert(event.id.clone()) => {
                results.push(ReplayResult {
                    id: event.id.clone(),
                    challenge_id: p.challenge_id.clone(),
                    verdict: p.verdict,
                    at: p.at,
                    shown: p.shown.clone(),
                });
            }
            _ => {}
        }
    }
    items.retain(|item| !deleted.contains(&item.id));
    for result in &mut results {
        if let Some(verdict) = overturns.get(&(result.challenge_id.clone(), result.at.to_bits())) {
            result.verdict = *verdict;
        }
    }
    ReplayInput {
        items,
        reviews: reviews
            .into_values()
            .filter(|review| !deleted.contains(&review.item_id) && !undone.contains(&review.id))
            .collect(),
        challenges,
        results,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::help::Step;
    use crate::kinds::WireType;
    use serde_json::json;

    const DAY: f64 = 86_400_000.0;

    fn cloze(id: &str, item: &str) -> Challenge {
        Challenge::from_value(json!({ "id": id, "type": "cloze", "direction": "toTarget",
            "sentence": "Yo ___ un libro.", "acceptedAnswers": ["leo"],
            "wordBank": ["leo", "a", "b", "c", "d", "e"], "itemIds": [item] }))
        .unwrap()
    }

    fn result(id: &str, challenge: &str, at: f64, shown: Option<&str>) -> ReplayResult {
        ReplayResult {
            id: id.into(),
            challenge_id: challenge.into(),
            verdict: Verdict::Correct,
            at,
            shown: shown.map(str::to_owned),
        }
    }

    fn input() -> ReplayInput {
        ReplayInput {
            items: vec![ReplayItem {
                id: "w".into(),
                introduced_at: 0.0,
            }],
            reviews: vec![
                ReplayReview {
                    item_id: "w".into(),
                    template: Template::Read,
                    at: DAY,
                    grade: 3.0,
                    id: "a".into(),
                },
                ReplayReview {
                    item_id: "w".into(),
                    template: Template::Read,
                    at: 5.0 * DAY,
                    grade: 3.0,
                    id: "b".into(),
                },
            ],
            challenges: [("c".to_owned(), cloze("c", "w"))].into(),
            results: vec![
                result("r2", "c", 5.0 * DAY, Some("pick-6")),
                result("r1", "c", DAY, None),
                result("r3", "gone", 6.0 * DAY, Some("typed")),
                result("r4", "c", 7.0 * DAY, Some("a-step-from-the-future")),
            ],
        }
    }

    #[test]
    fn answers_replay_in_time_order_with_the_memory_before_each() {
        let seen = observations(&input());
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].at, DAY);
        // Never reviewed before its first answer: the new-word memory.
        assert_eq!(seen[0].words[0].memory, tuning().new_word_memory);
        // Unrecorded, and the word brand new: the frozen ladder's first rung.
        assert_eq!(seen[0].help, HelpLevel::step(Step::Pick4));
        // Four days after one Good review, recall has decayed below certainty.
        let memory = seen[1].words[0].memory;
        assert!(memory > 0.3 && memory < 1.0, "{memory}");
        assert_eq!(seen[1].help, HelpLevel::step(Step::Pick6));
        assert_eq!(seen[1].kind, WireType::Cloze);
        assert_eq!(seen[1].length, 4.0);
    }

    /// A kind reads the card it exercises once that card has a review, and
    /// `read` before.
    #[test]
    fn a_recall_kind_reads_its_recall_card_once_reviewed() {
        let typed = Challenge::from_value(json!({ "id": "t", "type": "typed-translation",
            "direction": "toNative", "prompt": "Yo leo.", "acceptedAnswers": ["I read"], "itemIds": ["w"] }))
        .unwrap();
        let mut given = input();
        given.challenges.insert("t".into(), typed);
        given.results = vec![result("r1", "t", 2.0 * DAY, Some("plain"))];
        let before = observations(&given)[0].words[0].stability;
        given.reviews.push(ReplayReview {
            item_id: "w".into(),
            template: Template::Recall,
            at: 1.5 * DAY,
            grade: 1.0,
            id: "c".into(),
        });
        let after = observations(&given)[0].words[0].stability;
        assert!(before > after, "{before} {after}");
    }

    #[test]
    fn replay_order_does_not_depend_on_the_input_order() {
        let mut shuffled = input();
        shuffled.results.reverse();
        shuffled.reviews.reverse();
        assert_eq!(observations(&shuffled), observations(&input()));
    }

    #[test]
    fn a_deleted_word_takes_its_answers_with_it() {
        let mut gone = input();
        gone.items.clear();
        assert!(observations(&gone).is_empty());
    }

    /// An overturned answer replays at the verdict it was overturned to,
    /// whether the overturn comes before or after it in the log.
    #[test]
    fn an_overturn_replays_its_answer_at_the_new_verdict_in_either_order() {
        let envelope = |id: &str, kind: &str, payload: Value| json!({ "id": id, "type": kind, "at": 1, "device": "d", "payload": payload });
        let added = [
            envelope(
                "e1",
                "itemAdded",
                json!({ "id": "w", "kind": "vocab", "term": "leer", "meaning": "read", "introducedAt": 0 }),
            ),
            envelope(
                "e2",
                "challengeAdded",
                json!({ "challenge": serde_json::to_value(cloze("c", "w")).unwrap(), "generatedAt": 0 }),
            ),
        ];
        let answer = envelope(
            "e3",
            "resultLogged",
            json!({ "challengeId": "c", "verdict": "wrong", "answerGiven": "x", "at": DAY, "shown": "typed" }),
        );
        let other = envelope(
            "e4",
            "resultLogged",
            json!({ "challengeId": "c", "verdict": "wrong", "answerGiven": "x", "at": 2.0 * DAY, "shown": "typed" }),
        );
        let overturn = |id: &str, verdict: &str| {
            envelope(
                id,
                "resultOverturned",
                json!({ "challengeId": "c", "answeredAt": DAY, "verdict": verdict }),
            )
        };
        let outcomes = |log: Vec<Value>| -> Vec<f64> {
            let export = json!({ "version": 3, "exportedAt": 0, "events": log }).to_string();
            let events = parse_export(&export).unwrap();
            observations(&input_from_events(&events, "singleton"))
                .iter()
                .map(|o| o.outcome)
                .collect()
        };
        let mut after = added.to_vec();
        after.extend([answer.clone(), other.clone(), overturn("e5", "correct")]);
        assert_eq!(outcomes(after), [1.0, 0.0]);
        let mut before = added.to_vec();
        before.extend([
            overturn("e5", "almost"),
            overturn("e6", "correct"),
            answer,
            other,
        ]);
        assert_eq!(outcomes(before), [1.0, 0.0]);
    }

    #[test]
    fn an_export_folds_like_the_merge_rules() {
        let envelope = |id: &str, kind: &str, payload: Value| json!({ "id": id, "type": kind, "at": 1, "device": "d", "payload": payload });
        let export = json!({ "version": 3, "exportedAt": 0, "events": [
            envelope("e1", "itemAdded", json!({ "id": "w", "kind": "vocab", "term": "leer", "meaning": "read", "introducedAt": 0 })),
            envelope("e2", "challengeAdded", json!({ "challenge": serde_json::to_value(cloze("c", "w")).unwrap(), "generatedAt": 0 })),
            envelope("e3", "itemReviewed", json!({ "device": "d", "at": DAY, "itemId": "w", "grade": 1 })),
            envelope("e4", "reviewAmended", json!({ "device": "d", "at": DAY + 5.0, "itemId": "w", "grade": 3, "replaces": DAY })),
            envelope("e5", "resultLogged", json!({ "challengeId": "c", "verdict": "wrong", "answerGiven": "x", "at": 2.0 * DAY, "shown": "typed" })),
            envelope("e6", "itemAdded", json!({ "id": "x", "kind": "vocab", "term": "x", "meaning": "x", "introducedAt": 0 })),
            envelope("e7", "itemDeleted", json!({ "itemId": "x" })),
            { "not": "an envelope" }
        ] });
        let events = parse_export(&export.to_string()).unwrap();
        assert_eq!(events.len(), 7);
        let profile = busiest_profile(&events).unwrap();
        let folded = input_from_events(&events, &profile);
        assert_eq!(folded.items.len(), 1);
        assert_eq!(folded.reviews.len(), 1);
        assert_eq!(folded.reviews[0].grade, 3.0);
        let seen = observations(&folded);
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].outcome, 0.0);
        assert_eq!(seen[0].help, HelpLevel::step(Step::Typed));
        assert!(parse_export("[]").is_err());
    }
}
