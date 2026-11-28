//! `read`: the term in its script; the learner recalls its reading and meaning.

use super::{Deck, Entry, Face, GradedBy, Subject, Template, TemplateSpec};

pub const SPEC: TemplateSpec = TemplateSpec {
    template: Template::Read,
    subject: Subject::Word,
    deck: Deck::Words,
    entry: Entry::Added,
    retention: 0.9,
    new_per_day: 20,
    graded_by: GradedBy::Learner,
    // The context sentence is on the front (the word marked in it), as a
    // sentence card is in Anki; its recording and reading wait for the back.
    front: &[Face::Term, Face::Context],
    back: &[Face::Reading, Face::Meaning, Face::Notes, Face::Audio],
};
