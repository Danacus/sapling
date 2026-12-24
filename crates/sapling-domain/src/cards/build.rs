//! `build`: one Han character, put together from its parts, blanked inside a
//! word the learner knows. The facts grade it, never a button.

use sapling_srs::Grade;

use super::write::Written;
use super::{Deck, Entry, Face, GradedBy, Subject, Template, TemplateSpec};
use crate::writing::WRITING_LEVELS;

pub const SPEC: TemplateSpec = TemplateSpec {
    template: Template::Build,
    subject: Subject::Character,
    deck: Deck::Writing,
    entry: Entry::AnyWordReadStability(7.0),
    retention: 0.9,
    new_per_day: 5,
    graded_by: GradedBy::Facts,
    front: &[Face::Meaning, Face::Reading],
    back: &[Face::Term],
};

/// Wrong parts at which an answer is a fail: with so few tiles, more is
/// guessing.
const FAIL_MISTAKES: u32 = 3;

fn failed(w: Written) -> bool {
    w.hinted || w.mistakes >= FAIL_MISTAKES
}

/// At level 0 all but one part is given, so the best is Hard. Never Easy.
pub fn grade_of(w: Written) -> Grade {
    if failed(w) {
        Grade::Again
    } else if w.level == 0 || w.mistakes > 0 {
        Grade::Hard
    } else {
        Grade::Good
    }
}

/// Up one with no wrong part, down one on a fail.
pub fn next_level(w: Written) -> u8 {
    if failed(w) {
        w.level.saturating_sub(1)
    } else if w.mistakes == 0 {
        (w.level + 1).min(WRITING_LEVELS - 1)
    } else {
        w.level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn built(level: u8, mistakes: u32, hinted: bool) -> (Grade, u8) {
        let w = Written {
            level,
            mistakes,
            hinted,
        };
        (grade_of(w), next_level(w))
    }

    #[test]
    fn the_facts_grade_and_move_the_ladder() {
        assert_eq!(built(0, 0, false), (Grade::Hard, 1));
        assert_eq!(built(1, 0, false), (Grade::Good, 2));
        assert_eq!(built(3, 0, false), (Grade::Good, 3), "the top holds");
        assert_eq!(built(2, 1, false), (Grade::Hard, 2));
        assert_eq!(built(2, 3, false), (Grade::Again, 1));
        assert_eq!(built(2, 0, true), (Grade::Again, 1));
        assert_eq!(built(0, 0, true), (Grade::Again, 0), "the bottom holds");
    }
}
