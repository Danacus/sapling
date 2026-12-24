//! `read`: the term under its reading; the learner recalls its meaning.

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
    // sentence card is in Anki; its recording waits for the back.
    front: &[Face::Term, Face::Reading, Face::Context],
    back: &[Face::Meaning, Face::Notes, Face::Audio],
};
