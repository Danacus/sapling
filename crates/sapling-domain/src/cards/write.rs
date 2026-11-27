//! `write`: one Han character, written blanked inside a word the learner
//! knows, on the writing ladder (`docs/writing.md`). The writer's facts grade
//! it, never a button.

use sapling_srs::Grade;

use super::{Deck, Entry, Face, GradedBy, Subject, Template, TemplateSpec};
use crate::writing::WRITING_LEVELS;

pub const SPEC: TemplateSpec = TemplateSpec {
    template: Template::Write,
    subject: Subject::Character,
    deck: Deck::Writing,
    entry: Entry::AnyWordReadStability(7.0),
    retention: 0.9,
    new_per_day: 5,
    graded_by: GradedBy::Facts,
    front: &[Face::Meaning, Face::Reading],
    back: &[Face::Term],
};

/// Mistakes at which an answer is a fail whatever else happened.
pub const FAIL_MISTAKES: u32 = 4;

/// Mistakes a clean pass may have.
pub const CLEAN_MISTAKES: u32 = 1;

/// The top of the ladder: recall with no outline and no hints.
const TOP_LEVEL: u8 = WRITING_LEVELS - 1;

/// Below this the outline is shown (demo, trace), so the best grade is Hard.
const RECALL_LEVEL: u8 = 2;

/// What one written character came to: the level shown, strokes missed, and
/// whether a hint (or the answer) was shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Written {
    pub level: u8,
    pub mistakes: u32,
    pub hinted: bool,
}

fn failed(w: Written) -> bool {
    w.hinted || w.mistakes >= FAIL_MISTAKES
}

/// The grade a practice files. A hint or many mistakes is Again; with the
/// outline visible the best is Hard, since tracing is not recall; from memory
/// a clean write is Good and a few slips Hard. Never Easy.
pub fn grade_of(w: Written) -> Grade {
    if failed(w) {
        Grade::Again
    } else if w.level < RECALL_LEVEL || w.mistakes > 0 {
        Grade::Hard
    } else {
        Grade::Good
    }
}

/// The level after a practice: a clean pass (no hint, at most one mistake)
/// climbs one, a fail drops one, anything else stays.
pub fn next_level(w: Written) -> u8 {
    if failed(w) {
        w.level.saturating_sub(1)
    } else if w.mistakes <= CLEAN_MISTAKES {
        (w.level + 1).min(TOP_LEVEL)
    } else {
        w.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn practice(level: u8, mistakes: u32, hinted: bool) -> Written {
        Written {
            level,
            mistakes,
            hinted,
        }
    }

    #[test]
    fn a_hint_or_many_mistakes_is_again() {
        for level in 0..WRITING_LEVELS {
            assert_eq!(grade_of(practice(level, 0, true)), Grade::Again);
            assert_eq!(
                grade_of(practice(level, FAIL_MISTAKES, false)),
                Grade::Again
            );
        }
    }

    #[test]
    fn tracing_is_at_best_hard() {
        for level in [0, 1] {
            assert_eq!(grade_of(practice(level, 0, false)), Grade::Hard);
            assert_eq!(grade_of(practice(level, 3, false)), Grade::Hard);
        }
    }

    #[test]
    fn recall_is_good_when_clean_and_hard_with_a_few_slips() {
        for level in [2, 3] {
            assert_eq!(grade_of(practice(level, 0, false)), Grade::Good);
            assert_eq!(grade_of(practice(level, 1, false)), Grade::Hard);
            assert_eq!(grade_of(practice(level, 3, false)), Grade::Hard);
        }
    }

    #[test]
    fn a_clean_pass_climbs_and_a_fail_drops() {
        assert_eq!(next_level(practice(0, 0, false)), 1);
        assert_eq!(next_level(practice(1, 1, false)), 2);
        assert_eq!(next_level(practice(2, 0, false)), 3);
        assert_eq!(next_level(practice(3, 0, false)), 3, "the top holds");
        assert_eq!(next_level(practice(2, 2, false)), 2);
        assert_eq!(next_level(practice(2, 0, true)), 1, "a hint is a fail");
        assert_eq!(next_level(practice(3, FAIL_MISTAKES, false)), 2);
        assert_eq!(next_level(practice(0, 1, true)), 0, "the bottom holds");
    }
}
