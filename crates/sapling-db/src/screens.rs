//! Whole screens, each answered in one read: the numbers and kinds a page
//! draws. Its words, links and dates are the page's.

use std::collections::BTreeMap;

use serde::Serialize;
use ts_rs::TS;

use crate::core::Core;
use crate::schema::READABLE_TEXTS;
use crate::sql::Result;
use sapling_challenges::word::{maturity_for_strength, Maturity, Word};
use sapling_domain::cards::CardMemory;
use sapling_domain::day::{day_name, day_number, streaks, Streaks};
use sapling_domain::types::{DailyActivity, DeckDay, KnowledgeItem, StudySession};

const WEEK: i64 = 7;
const RESUMED: usize = 3;

/// The Home screen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Home {
    /// As the learner named it; may be blank.
    pub target_language: String,
    pub recommendation: Recommendation,
    /// Card reviews filed today.
    pub reviewed_today: f64,
    pub streak: usize,
    /// The last seven local days, today last.
    pub week: Vec<DayTotal>,
    pub garden: Garden,
    /// The newest texts and conversations together, newest first.
    pub resume: Vec<Resume>,
    /// Whether a text can be written from the learner's own words.
    pub can_write_story: bool,
}

/// The one thing Home suggests doing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Recommendation {
    /// No words yet, and no model to write any.
    AddKey,
    PlantWords,
    /// Cards due or new, across the decks.
    Review {
        cards: f64,
    },
    Practise,
    /// Nothing to review, and no word reviewed today to practise.
    Explore,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct DayTotal {
    pub day: String,
    /// Answers, reviews, lookups and added words together.
    pub total: f64,
}

/// The garden's words by how far along they are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
pub struct Garden {
    pub words: usize,
    pub new: usize,
    pub young: usize,
    pub solid: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Resume {
    Conversation {
        id: String,
        title: String,
        turns: f64,
    },
    Reading {
        id: String,
        title: String,
        /// It has a recording.
        recorded: bool,
    },
}

/// The Activity screen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub today: String,
    pub streak: usize,
    pub longest_streak: usize,
    pub active_days: usize,
    pub answers: f64,
    /// Days with anything on them, oldest first.
    pub days: Vec<ActivityDay>,
    /// Months with an active day, oldest first.
    pub months: Vec<ActivityMonth>,
    /// Absent before the first card review.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub deck: Option<DeckHistory>,
}

/// One local day: what was done, and its study time.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ActivityDay {
    #[serde(flatten)]
    pub counts: DailyActivity,
    /// Everything counted. Study time alone leaves it at 0: such a day is not
    /// an active one.
    pub total: f64,
    /// 0 for nothing, else the quarter (1 to 4) of the month's busiest day.
    pub shade: u8,
    /// Minutes studied, to 0.1.
    pub minutes: f64,
    pub sessions: Vec<StudySession>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ActivityMonth {
    /// `YYYY-MM`.
    pub month: String,
    pub active_days: usize,
    pub answers: f64,
    /// Answers that were correct or almost.
    pub accepted: f64,
    pub reviewed: f64,
    pub lookups: f64,
    pub added: f64,
}

/// The deck at the end of every local day from the first card review to today,
/// as parallel series.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct DeckHistory {
    /// The first day.
    pub from: String,
    pub due: Vec<f64>,
    pub cards: Vec<f64>,
    pub mature: Vec<f64>,
}

fn read_card(item: &KnowledgeItem) -> Option<&CardMemory> {
    item.cards.as_ref()?.read.as_ref()
}

fn total_of(day: &DailyActivity) -> f64 {
    day.answers + day.reviewed + day.lookups + day.added
}

fn shade_of(total: f64, peak: f64) -> u8 {
    if total <= 0.0 {
        return 0;
    }
    (4.0 * total / peak).ceil().clamp(1.0, 4.0) as u8
}

fn garden_of(items: &[KnowledgeItem]) -> Garden {
    let mut garden = Garden {
        words: items.len(),
        ..Garden::default()
    };
    for item in items {
        let strength = read_card(item).map_or(0.0, |card| card.strength);
        *match maturity_for_strength(strength) {
            Maturity::New => &mut garden.new,
            Maturity::Young => &mut garden.young,
            Maturity::Solid => &mut garden.solid,
        } += 1;
    }
    garden
}

fn week_of(days: &[DailyActivity], today: &str) -> Vec<DayTotal> {
    let Some(last) = day_number(today) else {
        return vec![];
    };
    (last - WEEK + 1..=last)
        .map(|number| {
            let day = day_name(number);
            let total = days.iter().find(|d| d.day == day).map_or(0.0, total_of);
            DayTotal { day, total }
        })
        .collect()
}

/// `history` holds only the days a count moved on; each lasts until the next.
fn filled(history: &[DeckDay], today: &str) -> Option<DeckHistory> {
    let first = history.first()?;
    let (from, to) = (day_number(&first.day)?, day_number(today)?);
    let mut deck = DeckHistory {
        from: first.day.clone(),
        due: vec![],
        cards: vec![],
        mature: vec![],
    };
    let mut moved = history.iter().peekable();
    let mut now = first;
    for number in from..=to {
        let day = day_name(number);
        now = moved.next_if(|next| next.day == day).unwrap_or(now);
        deck.due.push(now.due);
        deck.cards.push(now.cards);
        deck.mature.push(now.mature);
    }
    (!deck.due.is_empty()).then_some(deck)
}

impl Core {
    fn streaks_of(&self, days: &[DailyActivity]) -> Streaks {
        streaks(days.iter().map(|day| day.day.as_str()), &self.today())
    }

    /// The day streak now, by what the learner did on each day.
    pub(crate) fn streak(&self) -> Result<usize> {
        Ok(self.streaks_of(&self.daily_activity()?).current)
    }

    /// Everything Home shows, or `None` before onboarding.
    pub fn home(&self, can_generate: bool) -> Result<Option<Home>> {
        let Some(profile) = self.get_profile()? else {
            return Ok(None);
        };
        let items = self.get_all_items()?;
        let days = self.daily_activity()?;
        let today = self.today();
        let learnt = items
            .iter()
            .any(|item| read_card(item).is_some_and(|card| card.reviews > 0.0));
        let practisable = items.iter().any(|item| Word::from(item).in_practice());
        let cards: f64 = self
            .review_decks()?
            .iter()
            .map(|deck| deck.due + deck.new)
            .sum();
        let recommendation = if items.is_empty() {
            if can_generate {
                Recommendation::PlantWords
            } else {
                Recommendation::AddKey
            }
        } else if cards > 0.0 {
            Recommendation::Review { cards }
        } else if practisable {
            Recommendation::Practise
        } else {
            Recommendation::Explore
        };
        Ok(Some(Home {
            target_language: profile.target_language.trim().to_owned(),
            recommendation,
            reviewed_today: days
                .iter()
                .find(|day| day.day == today)
                .map_or(0.0, |day| day.reviewed),
            streak: self.streaks_of(&days).current,
            week: week_of(&days, &today),
            garden: garden_of(&items),
            resume: self.resume()?,
            can_write_story: can_generate && learnt,
        }))
    }

    fn resume(&self) -> Result<Vec<Resume>> {
        let mut rows: Vec<(f64, Resume)> = Vec::new();
        for summary in self.get_conversations()? {
            let scene = summary.conversation;
            let topic = scene.topic.as_deref().map_or("", str::trim);
            let title = if topic.is_empty() {
                scene.scenario.setting.as_str()
            } else {
                topic
            };
            rows.push((
                summary.last_turn_at.unwrap_or(scene.created_at),
                Resume::Conversation {
                    title: title.to_owned(),
                    turns: summary.turn_count,
                    id: scene.id,
                },
            ));
        }
        let texts = self.query(
            &format!(
                "SELECT id, title, createdAt, coalesce(json_array_length(media), 0) AS recordings
                 FROM {READABLE_TEXTS} ORDER BY createdAt DESC LIMIT {RESUMED}"
            ),
            &[],
        )?;
        for row in &texts {
            rows.push((
                row.f64("createdAt")?,
                Resume::Reading {
                    id: row.text("id")?.to_owned(),
                    title: row.text("title")?.to_owned(),
                    recorded: row.f64("recordings")? > 0.0,
                },
            ));
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        rows.truncate(RESUMED);
        Ok(rows.into_iter().map(|(_, resume)| resume).collect())
    }

    /// Everything Activity shows.
    pub fn activity(&self) -> Result<Activity> {
        let today = self.today();
        let active = self.daily_activity()?;
        let streaks = self.streaks_of(&active);

        let mut peaks: BTreeMap<&str, f64> = BTreeMap::new();
        let mut months: BTreeMap<&str, ActivityMonth> = BTreeMap::new();
        for day in &active {
            let key = month_of(&day.day);
            let peak = peaks.entry(key).or_default();
            *peak = peak.max(total_of(day));
            let month = months.entry(key).or_insert_with(|| ActivityMonth {
                month: key.to_owned(),
                ..ActivityMonth::default()
            });
            month.active_days += 1;
            month.answers += day.answers;
            month.accepted += day.correct + day.almost;
            month.reviewed += day.reviewed;
            month.lookups += day.lookups;
            month.added += day.added;
        }

        let mut days: BTreeMap<String, ActivityDay> = active
            .iter()
            .map(|day| {
                let total = total_of(day);
                let entry = ActivityDay {
                    counts: day.clone(),
                    total,
                    shade: shade_of(total, peaks[month_of(&day.day)]),
                    ..ActivityDay::default()
                };
                (day.day.clone(), entry)
            })
            .collect();
        for session in self.study_sessions(0.0)? {
            let day = self.day().local_day(session.at);
            let entry = days.entry(day.clone()).or_default();
            entry.counts.day = day;
            entry.minutes = ((entry.minutes + session.minutes) * 10.0).round() / 10.0;
            entry.sessions.push(session);
        }

        Ok(Activity {
            streak: streaks.current,
            longest_streak: streaks.longest,
            active_days: active.len(),
            answers: active.iter().map(|day| day.answers).sum(),
            days: days.into_values().collect(),
            months: months.into_values().collect(),
            deck: filled(&self.deck_history()?, &today),
            today,
        })
    }
}

fn month_of(day: &str) -> &str {
    day.get(..7).unwrap_or(day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(day: &str, due: f64, cards: f64, mature: f64) -> DeckDay {
        DeckDay {
            day: day.into(),
            due,
            cards,
            mature,
        }
    }

    #[test]
    fn a_deck_series_holds_the_last_counts_up_to_today() {
        assert_eq!(filled(&[], "2024-03-10"), None);
        let history = [
            moved("2024-02-28", 0.0, 1.0, 0.0),
            moved("2024-03-01", 3.0, 4.0, 1.0),
            moved("2024-03-02", 1.0, 4.0, 2.0),
        ];
        let deck = filled(&history, "2024-03-04").unwrap();
        assert_eq!(deck.from, "2024-02-28");
        assert_eq!(deck.due, [0.0, 0.0, 3.0, 1.0, 1.0, 1.0]);
        assert_eq!(deck.cards, [1.0, 1.0, 4.0, 4.0, 4.0, 4.0]);
        assert_eq!(deck.mature, [0.0, 0.0, 1.0, 2.0, 2.0, 2.0]);
        assert_eq!(filled(&history, "2024-02-29").unwrap().due, [0.0, 0.0]);
        assert_eq!(filled(&history, "2024-02-27"), None);
    }

    #[test]
    fn a_shade_is_nothing_or_a_quarter_of_the_peak() {
        let shades = [0.0, 1.0, 3.0, 5.0, 6.0, 10.0].map(|total| shade_of(total, 10.0));
        assert_eq!(shades, [0, 1, 2, 2, 3, 4]);
    }

    #[test]
    fn a_week_is_seven_days_ending_today() {
        let day = DailyActivity {
            day: "2024-03-01".into(),
            answers: 3.0,
            reviewed: 2.0,
            lookups: 4.0,
            added: 1.0,
            ..DailyActivity::default()
        };
        let week = week_of(&[day], "2024-03-02");
        assert_eq!(week.len(), 7);
        assert_eq!(week[0].day, "2024-02-25");
        assert_eq!((week[5].total, week[6].total), (10.0, 0.0));
    }
}
