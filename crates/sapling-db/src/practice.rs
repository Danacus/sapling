//! Practice: the one live session, held in memory. It decides what to serve,
//! grades and files answers, and says what a refill should write.
//!
//! It reads card memory and never writes it. An answer is stamped when it is
//! given, so a challenge shown but not answered comes back another time.

use std::collections::{BTreeSet, HashSet, VecDeque};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use sapling_challenges::brief::{BatchArgs, Dispute, KnownItem, RefillPlan};
use sapling_challenges::fits::Serving;
use sapling_challenges::help::HelpLevel;
use sapling_challenges::local::write_local;
use sapling_challenges::ratings::{Ratings, StoredRating};
use sapling_challenges::serve::RomanizationMode;
use sapling_challenges::stream::{self, Judge, MATCH_PAIRS_EVERY};
use sapling_challenges::topup::{plan_top_up, short_of_stock, Scope};
use sapling_challenges::{Challenge, ChallengeAnswer, Graded, PoolRow, Rng, Served, Word};
use sapling_domain::events::{
    ChallengeAdded, ChallengeReported, ChallengeServed, Payload, ResultOverturned,
};
use sapling_domain::types::{ChallengeResult, KnowledgeItem, LearnerProfile, Verdict};

use crate::clips::Clip;
use crate::core::Core;
use crate::sql::{Error, Result, Row};

/// `answerGiven` of a skip, which counts as a miss everywhere.
const SKIP_ANSWER: &str = "(skipped)";

/// How many recent answers the learner's pace is the median of.
const PACE_WINDOW: usize = 10;

/// What only the window knows about this device.
#[derive(Debug, Clone, Copy, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PracticeDevice {
    pub romanization_mode: RomanizationMode,
    /// The learner wants listening and the device can speak the language.
    pub audio: bool,
    /// The target language is written with readings beside it.
    pub readings: bool,
}

/// What only the window knows about this moment.
#[derive(Debug, Clone, Copy, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PracticeConditions {
    /// A batch could be written now: online, or in mock mode.
    pub can_write: bool,
    /// A top-up task is queued or running.
    pub refilling: bool,
}

/// What practice shows next.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PracticeStep {
    Challenge(Box<PracticeChallenge>),
    /// The most urgent word has nothing, and a batch can help it.
    Waiting {
        /// Start a top-up: none is under way.
        refill: bool,
    },
    Ended {
        reason: PracticeEnd,
        /// Why the last batch failed, for `writeFailed`.
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        message: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PracticeChallenge {
    pub challenge: Challenge,
    pub served: Served,
    /// Whether it exercises words: a match round is neither skipped nor disputed.
    pub reviews: bool,
    /// Whether it can be reported.
    pub pooled: bool,
    /// The learner's words occurring in it, for the tokenizer to group around.
    pub terms: Vec<String>,
    /// Start a top-up: the words ahead want one and none is under way.
    pub refill: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PracticeEnd {
    NoWords,
    /// No word has been learnt in Review yet.
    NothingLearnt,
    Offline,
    WriteFailed,
    /// Batches came back without anything for the words that need it.
    NothingWritten,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct PracticeSummary {
    pub answered: usize,
    /// Answers that counted: correct or almost.
    pub accepted: usize,
    /// Words practised that were not new.
    pub strengthened: usize,
    pub streak: usize,
    /// Words practised for the first time, learnt in Review today.
    pub new_words: Vec<PractisedWord>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct PractisedWord {
    pub id: String,
    pub term: String,
    pub meaning: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub romanization: Option<String>,
}

/// The live session, and the refill under way — which outlives a session, as
/// the learner may leave and come back while it is written.
#[derive(Default)]
pub(crate) struct Practice {
    session: Option<Session>,
    refill: Option<Refill>,
    /// How long the last batch took.
    batch_ms: Option<f64>,
}

struct Refill {
    id: String,
    words: Vec<String>,
    planned_at: f64,
    /// Rows already built locally for it.
    built: usize,
}

struct Session {
    device: PracticeDevice,
    /// The ratings are rolled at `rolls` + challenges served, so every pick and
    /// plan at one position agree.
    rolls: u64,
    rng: Rng,
    served: Vec<String>,
    /// Words a refill was asked for and nothing has been served of since: asked
    /// for once, so a word batches keep dropping cannot loop.
    asked: Vec<String>,
    paces: VecDeque<f64>,
    early_since_round: usize,
    current: Option<Current>,
    answers: Vec<Answer>,
    /// The last batch failed, with this message; cleared by the next plan.
    failed: Option<String>,
}

struct Current {
    challenge: Challenge,
    level: HelpLevel,
    shown_at: f64,
    early: bool,
    answered: bool,
}

struct Answer {
    challenge_id: String,
    at: f64,
    logged: String,
    /// None for a match round, which exercises no word.
    item_ids: Vec<String>,
    verdict: Verdict,
}

impl Session {
    fn new(device: PracticeDevice, seed: Option<u64>) -> Session {
        let mut rng = Rng::from_seed(seed);
        Session {
            device,
            rolls: rng.next_u64(),
            rng,
            served: Vec::new(),
            asked: Vec::new(),
            paces: VecDeque::new(),
            early_since_round: 0,
            current: None,
            answers: Vec::new(),
            failed: None,
        }
    }

    fn roll(&self) -> Rng {
        Rng::seeded(self.rolls.wrapping_add(self.served.len() as u64))
    }

    fn pace(&self) -> Option<f64> {
        let mut sorted: Vec<f64> = self.paces.iter().copied().collect();
        sorted.sort_by(f64::total_cmp);
        sorted.get(sorted.len().saturating_sub(1) / 2).copied()
    }

    fn scope(&self, batch_ms: Option<f64>) -> Scope<'_> {
        Scope {
            served: &self.served,
            asked: &self.asked,
            limit: Some(stream::low_water_mark(self.pace(), batch_ms)),
            cued: &[],
        }
    }

    fn give_back(&mut self, words: &[String]) {
        self.asked.retain(|word| !words.contains(word));
    }

    fn unanswered(&mut self) -> Result<&mut Current> {
        self.current
            .as_mut()
            .filter(|current| !current.answered)
            .ok_or_else(|| Error("There is no challenge to answer.".into()))
    }
}

impl Practice {
    fn session(&mut self) -> Result<&mut Session> {
        self.session
            .as_mut()
            .ok_or_else(|| Error("Practice has not started.".into()))
    }

    fn give_back(&mut self, words: &[String]) {
        if let Some(session) = &mut self.session {
            session.give_back(words);
        }
    }

    /// Takes the refill under way if it is this one.
    fn take_refill(&mut self, id: &str) -> Option<Refill> {
        self.refill.take_if(|refill| refill.id == id)
    }
}

/// Everything a decision reads, as of one instant.
struct View {
    now: f64,
    pool: Vec<PoolRow>,
    items: Vec<KnowledgeItem>,
    words: Vec<Word>,
    ratings: Ratings,
    serving: Serving,
}

impl View {
    fn judge(&self) -> Judge<'_> {
        Judge {
            serving: &self.serving,
            ratings: &self.ratings,
        }
    }
}

impl Core {
    fn view(&self, device: PracticeDevice) -> Result<View> {
        let items = self.get_all_items()?;
        let aim = self.get_profile()?.and_then(|profile| profile.aim);
        Ok(View {
            now: self.now(),
            pool: self.pool()?,
            words: items.iter().map(Word::from).collect(),
            items,
            ratings: Ratings::from_stored(&self.get_ratings()?),
            serving: Serving {
                aim: aim.unwrap_or_default(),
                romanization_mode: device.romanization_mode,
                audio: device.audio,
                readings: device.readings,
            },
        })
    }

    /// Every pooled challenge not reported that this build can read.
    fn pool(&self) -> Result<Vec<PoolRow>> {
        self.query("SELECT * FROM challenges WHERE reported = 0", &[])?
            .iter()
            .filter_map(|row| pool_row(row).transpose())
            .collect()
    }

    /// The difficulty model's ratings; one not listed is still at its start.
    pub fn get_ratings(&self) -> Result<Vec<StoredRating>> {
        crate::learned::read_ratings(self.sql())
    }

    /// A fresh session. `seed` replays its draws.
    pub fn start_practice(&self, device: PracticeDevice, seed: Option<u64>) {
        self.practice().session = Some(Session::new(device, seed));
    }

    /// Forgets the session and any refill: the library under them changed.
    pub(crate) fn drop_practice(&self) {
        *self.practice() = Practice::default();
    }

    /// The most urgent word's challenge. A word with nothing is waited for
    /// while a batch can help it, else passed for the next word with something;
    /// practice ends only when no word has anything.
    pub fn next_challenge(&self, conditions: PracticeConditions) -> Result<PracticeStep> {
        let mut practice = self.practice();
        let batch_ms = practice.batch_ms;
        let session = practice.session()?;
        session.current = None;
        let view = self.view(session.device)?;
        let PracticeConditions {
            can_write,
            refilling,
        } = conditions;

        let head = |session: &Session, pass| {
            stream::head(
                &view.pool,
                &view.words,
                view.now,
                view.judge(),
                &session.served,
                pass,
                &mut session.roll(),
            )
        };
        let Some(mut found) = head(session, false) else {
            let reason = if view.items.is_empty() {
                PracticeEnd::NoWords
            } else {
                PracticeEnd::NothingLearnt
            };
            return Ok(PracticeStep::Ended {
                reason,
                message: None,
            });
        };
        if found.next.is_none() {
            let asked = session.asked.contains(&found.word);
            let helps = can_write && !asked && session.failed.is_none();
            if refilling || helps {
                return Ok(PracticeStep::Waiting { refill: !refilling });
            }
            found = head(session, true).unwrap_or(found);
        }
        let Some(next) = found.next else {
            // Trying again asks afresh.
            session.asked.clear();
            let message = session.failed.take();
            let reason = match (&message, can_write) {
                (Some(_), _) => PracticeEnd::WriteFailed,
                (None, false) => PracticeEnd::Offline,
                (None, true) => PracticeEnd::NothingWritten,
            };
            return Ok(PracticeStep::Ended { reason, message });
        };

        let round = if session.early_since_round >= MATCH_PAIRS_EVERY {
            session.early_since_round = 0;
            stream::match_round(&view.words, &mut session.rng).map(Challenge::MatchPairs)
        } else {
            None
        };
        let (challenge, shown) = match round {
            Some(round) => (round, None),
            None => {
                let challenge = view.pool[next.at].challenge.clone();
                session.served.push(challenge.id().to_owned());
                session.give_back(challenge.item_ids());
                (challenge, HelpLevel::parse(&next.shown))
            }
        };
        let level = shown.unwrap_or_else(|| HelpLevel::step(challenge.steps()[0]));
        let scope = session.scope(batch_ms);
        let refill = can_write
            && !refilling
            && !short_of_stock(&view.pool, &view.words, view.now, scope).is_empty();
        let step = PracticeChallenge {
            served: challenge.serve(level),
            reviews: challenge.reviews(),
            pooled: challenge.pooled(),
            terms: terms_in(&challenge, &view.items)?,
            refill,
            challenge: challenge.clone(),
        };
        session.current = Some(Current {
            early: stream::is_early(challenge.item_ids(), &view.words),
            challenge,
            level,
            shown_at: view.now,
            answered: false,
        });
        Ok(PracticeStep::Challenge(Box::new(step)))
    }

    /// Grades the answer to the current challenge and files it.
    pub fn answer_challenge(&self, answer: &ChallengeAnswer) -> Result<Graded> {
        let mut practice = self.practice();
        let session = practice.session()?;
        let current = session.unanswered()?;
        let graded = current
            .challenge
            .grade(current.level, answer)
            .map_err(Error)?;
        self.file_answer(session, &graded)?;
        Ok(graded)
    }

    /// Files the current challenge as a miss, answering what was right.
    pub fn skip_challenge(&self) -> Result<Graded> {
        let mut practice = self.practice();
        let session = practice.session()?;
        let current = session.unanswered()?;
        let right = current.challenge.correct_answer(current.level);
        let graded = Graded {
            verdict: Verdict::Wrong,
            closest_accepted: None,
            item_verdicts: None,
            logged: SKIP_ANSWER.to_owned(),
            ..current
                .challenge
                .grade(current.level, &right)
                .map_err(Error)?
        };
        self.file_answer(session, &graded)?;
        Ok(graded)
    }

    /// The result and, for a pooled row, its serve stamp in one transaction.
    fn file_answer(&self, session: &mut Session, graded: &Graded) -> Result<()> {
        let at = self.now();
        let current = session.unanswered()?;
        let challenge = &current.challenge;
        let mut facts = vec![Payload::ResultLogged(ChallengeResult {
            challenge_id: challenge.id().to_owned(),
            verdict: graded.verdict,
            answer_given: graded.logged.clone(),
            at,
            shown: Some(current.level.id()),
        })];
        if challenge.pooled() {
            facts.push(Payload::ChallengeServed(ChallengeServed {
                challenge_id: challenge.id().to_owned(),
                at,
            }));
        }
        self.commit_all(facts)?;

        current.answered = true;
        let challenge_id = challenge.id().to_owned();
        let reviews = challenge.reviews();
        let (early, took) = (current.early, at - current.shown_at);
        let item_ids = if reviews {
            challenge.item_ids().to_vec()
        } else {
            Vec::new()
        };
        session.answers.push(Answer {
            challenge_id,
            at,
            logged: graded.logged.clone(),
            item_ids,
            verdict: graded.verdict,
        });
        if reviews {
            session.early_since_round += usize::from(early);
            if took > 0.0 {
                session.paces.push_back(took);
                if session.paces.len() > PACE_WINDOW {
                    session.paces.pop_front();
                }
            }
        }
        Ok(())
    }

    /// The current challenge and the answer just given, for the learner to
    /// ask about; `None` before it is answered.
    pub fn dispute(&self) -> Result<Option<Dispute>> {
        let mut practice = self.practice();
        let session = practice.session()?;
        let current = session.current.as_ref().filter(|c| c.answered);
        let (Some(current), Some(answer), Some(profile)) =
            (current, session.answers.last(), self.get_profile()?)
        else {
            return Ok(None);
        };
        Ok(Some(Dispute {
            profile: LearnerProfile::from(&profile),
            challenge: current.challenge.clone(),
            shown: current.challenge.serve(current.level).screen,
            answer_given: answer.logged.clone(),
            verdict: answer.verdict,
            answered_at: answer.at,
        }))
    }

    /// A wrong answer of this session should have counted: from now on it
    /// does, for the summary and the difficulty model. Answers whether it
    /// changed anything; the learner may have moved on since.
    pub fn overturn_answer(&self, challenge_id: &str, answered_at: f64) -> Result<bool> {
        let mut practice = self.practice();
        let Some(answer) = practice.session.as_mut().and_then(|session| {
            session.answers.iter_mut().find(|answer| {
                answer.challenge_id == challenge_id
                    && answer.at == answered_at
                    && answer.verdict == Verdict::Wrong
                    && !answer.item_ids.is_empty()
            })
        }) else {
            return Ok(false);
        };
        self.commit(Payload::ResultOverturned(ResultOverturned {
            challenge_id: challenge_id.to_owned(),
            answered_at,
            verdict: Verdict::Correct,
        }))?;
        answer.verdict = Verdict::Correct;
        Ok(true)
    }

    /// Flags the current challenge as broken: it is never served again.
    pub fn report_challenge(&self) -> Result<()> {
        let mut practice = self.practice();
        match &practice.session()?.current {
            Some(current) if current.challenge.pooled() => {
                self.commit(Payload::ChallengeReported(ChallengeReported {
                    challenge_id: current.challenge.id().to_owned(),
                }))
            }
            _ => Ok(()),
        }
    }

    /// One of the answered words heard in an imported video, at random among
    /// the best cues, the challenge's own sentence winning.
    pub fn practice_clip(&self) -> Result<Option<Clip>> {
        let mut practice = self.practice();
        let session = practice.session()?;
        let Some(current) = session.current.as_ref().filter(|c| c.challenge.reviews()) else {
            return Ok(None);
        };
        let mut terms = Vec::new();
        for id in current.challenge.item_ids() {
            terms.extend(self.get_item(id)?.map(|item| item.term));
        }
        let sentence = current.challenge.audio_texts().pop();
        let mut clips = self.clips_for(&terms, sentence.as_deref())?;
        session.rng.shuffle(&mut clips);
        Ok(clips.pop())
    }

    pub fn practice_summary(&self) -> Result<PracticeSummary> {
        let mut practice = self.practice();
        let answers = &practice.session()?.answers;
        let practised: HashSet<&str> = answers
            .iter()
            .flat_map(|answer| answer.item_ids.iter().map(String::as_str))
            .collect();
        let new_words: Vec<PractisedWord> = self
            .get_all_items()?
            .into_iter()
            .filter(|item| practised.contains(item.id.as_str()) && first_learnt_today(item))
            .map(|item| PractisedWord {
                id: item.id,
                term: item.term,
                meaning: item.meaning,
                romanization: item.romanization,
            })
            .collect();
        Ok(PracticeSummary {
            answered: answers.len(),
            accepted: answers
                .iter()
                .filter(|answer| answer.verdict != Verdict::Wrong)
                .count(),
            strengthened: practised.len() - new_words.len(),
            streak: self.streak()?,
            new_words,
        })
    }

    /// Stores the rows that can be built from the learner's own cues and
    /// answers the rest, or `None` when the model has nothing to write. A plan
    /// replaces any before it.
    pub fn plan_refill(&self) -> Result<Option<RefillPlan>> {
        let planned = self.plan();
        if let (Err(error), Some(session)) = (&planned, &mut self.practice().session) {
            session.failed = Some(error.to_string());
        }
        planned
    }

    fn plan(&self) -> Result<Option<RefillPlan>> {
        let mut practice = self.practice();
        if let Some(stale) = practice.refill.take() {
            practice.give_back(&stale.words);
        }
        let batch_ms = practice.batch_ms;
        let (Some(session), Some(profile)) = (&mut practice.session, self.get_profile()?) else {
            return Ok(None);
        };
        session.failed = None;
        let view = self.view(session.device)?;
        let scope = session.scope(batch_ms);
        let short: Vec<String> = short_of_stock(&view.pool, &view.words, view.now, scope)
            .into_iter()
            .map(|word| word.id.clone())
            .collect();
        if short.is_empty() {
            return Ok(None);
        }
        let cues = self.cues_for(&short)?;
        let cued: Vec<String> = cues.iter().map(|cue| cue.item_id.clone()).collect();
        let rng = &mut session.roll();
        let scope = Scope {
            cued: &cued,
            ..scope
        };
        let (pool, words, judge) = (&view.pool, &view.words, view.judge());
        let wants = plan_top_up(pool, words, view.now, judge, scope, rng);
        let local = write_local(&wants, &cues, pool, words, judge, view.now, rng);
        self.add_to_pool(&local.challenges)?;

        let mut wanted: BTreeSet<String> = wants.into_iter().map(|want| want.item.id).collect();
        // The most urgent word counts as asked for even when no kind suits it,
        // or practice would wait for it for ever.
        wanted.extend(short.into_iter().next());
        let asked: Vec<String> = wanted.into_iter().collect();
        session.asked.extend(asked.iter().cloned());
        if local.wants.is_empty() {
            return Ok(None);
        }
        let id = self.new_id();
        practice.refill = Some(Refill {
            id: id.clone(),
            words: asked,
            planned_at: view.now,
            built: local.challenges.len(),
        });
        let known = view.items.into_iter().map(|item| KnownItem {
            id: item.id,
            term: item.term,
            romanization: item.romanization,
        });
        Ok(Some(RefillPlan {
            id,
            request: BatchArgs {
                profile: LearnerProfile::from(&profile),
                wants: local.wants,
                known_items: known.collect(),
            },
        }))
    }

    /// Stores what a refill wrote. Answers how many challenges it added, the
    /// locally built ones included; none when its library is no longer open.
    pub fn store_refill(&self, id: &str, challenges: &[Challenge]) -> Result<usize> {
        let mut practice = self.practice();
        if practice.refill.as_ref().is_none_or(|r| r.id != id) {
            return Ok(0);
        }
        self.add_to_pool(challenges)?;
        let Some(refill) = practice.take_refill(id) else {
            return Ok(0);
        };
        practice.batch_ms = Some(self.now() - refill.planned_at);
        Ok(refill.built + challenges.len())
    }

    /// A refill wrote nothing: its words may be asked for again.
    pub fn abandon_refill(&self, id: &str, message: &str) {
        let mut practice = self.practice();
        if let Some(refill) = practice.take_refill(id) {
            practice.give_back(&refill.words);
            if let Some(session) = &mut practice.session {
                session.failed = Some(message.to_owned());
            }
        }
    }

    /// `generatedAt` is offset by index, so a batch keeps its order.
    fn add_to_pool(&self, challenges: &[Challenge]) -> Result<()> {
        let now = self.now();
        let facts = challenges
            .iter()
            .enumerate()
            .map(|(index, challenge)| {
                Ok(Payload::ChallengeAdded(ChallengeAdded {
                    challenge: Some(serde_json::to_value(challenge)?),
                    generated_at: now + index as f64,
                    topic: None,
                }))
            })
            .collect::<Result<_>>()?;
        self.commit_all(facts)
    }
}

/// `None` for a row this build cannot read, which is never served.
fn pool_row(row: &Row) -> Result<Option<PoolRow>> {
    let content: Value = row.json("content")?;
    let Ok(challenge) = Challenge::from_value(content) else {
        return Ok(None);
    };
    Ok(Some(PoolRow {
        challenge,
        generated_at: row.f64("generatedAt")?,
        times_served: row.f64("timesServed")?,
        last_served_at: row.opt_f64("lastServedAt")?,
        reported: row.f64("reported")? == 1.0,
        topic: None,
    }))
}

fn terms_in(challenge: &Challenge, items: &[KnowledgeItem]) -> Result<Vec<String>> {
    let content = serde_json::to_string(challenge)?;
    Ok(items
        .iter()
        .map(|item| item.term.trim())
        .filter(|term| !term.is_empty() && content.contains(term))
        .map(str::to_owned)
        .collect())
}

fn first_learnt_today(item: &KnowledgeItem) -> bool {
    item.cards.as_ref().is_some_and(|cards| {
        cards.reviewed_today.is_some() && cards.read.as_ref().is_some_and(|c| c.reviews == 1.0)
    })
}
