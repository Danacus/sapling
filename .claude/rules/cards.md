---
paths:
  - "crates/sapling-domain/src/cards/**"
  - "crates/sapling-domain/src/writing.rs"
  - "crates/sapling-db/src/cards/*.rs"
  - "crates/sapling-db/src/writing.rs"
  - "crates/sapling-db/tests/cards.rs"
  - "crates/sapling-db/tests/writing.rs"
  - "src/routes/review/**"
  - "src/routes/write/**"
  - "src/lib/srs/**"
  - "src/lib/words/**"
  - "src/lib/writing/**"
---

# Cards and writing

Behaviour is in `docs/cards.md`. What bites:

- **Only Review and the writing screen grade a card.** Everything else reads the `cards` view attached to a word.
- A card is one template on one subject, `{template}:{subject}`: `read`, `script`, `recall`, `listen` per word, `write` per Han character. Outside Review, "the word's card" is `read`.
- `read` shows the reading, `script` hides it. Never take `read` as proof that the characters are known.
- Its state is the fold of its reviews in `(at, id)` order. An undo removes a review whichever arrives first.
- Entry, leech and queue are derived at read time, never stored. Only status and settings are stored, last writer wins.
- The core builds the queue; the page draws faces and files grades. `reviewDecks` answers only the decks the language has: Writing needs a Chinese target.
- Legacy `itemReviewed` folds as `read` and `characterPracticed` as `write`. Nothing writes them any more.
- Deleting a word removes its cards but keeps its study time. A `write` card belongs to the character and stays.

Writing:

- Chinese only, and part of Review: not a challenge, not in practice.
- Rust picks the characters, the level and the grade (`grade_of`). TypeScript configures hanzi-writer and reports mistakes and hints.
- Stroke data loads from jsDelivr and is never bundled.
- Romanize a character inside its word, never alone.
