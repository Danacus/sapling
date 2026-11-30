---
paths:
  - 'src/lib/writing/**'
  - 'src/routes/write/**'
  - 'crates/sapling-db/src/writing.rs'
  - 'crates/sapling-db/tests/writing.rs'
  - 'crates/sapling-domain/src/writing.rs'
  - 'crates/sapling-domain/src/cards/write.rs'
---

# Character writing

Chinese only: the learner writes a character, blanked inside a word they know, stroke by stroke on hanzi-writer. It is the Review tab's **Writing deck** — `write` cards (`cards.md`). Contract doc: `docs/writing.md`.

- **A card of its own, and the dependency points one way.** A `write` card belongs to its character and reads the learner's words only to pick characters and the word to ask one inside; nothing about a word's cards reads it back. It never writes `items`, a word's cards, `results`, `challenges` or the difficulty tables, is not a challenge plugin, and survives the deletion of any one word.

- **The unit is the character**, keyed `write:<character>`, one Han ideograph (`sapling-domain`'s `writing.rs`: `single_han`, Unicode blocks, no script table). A review naming anything else, or a level off the ladder (`0..WRITING_LEVELS`), does not parse; `recordWriting` refuses it.

- **Filing.** `recordWriting({ character, level, mistakes, hinted, itemId, word, durationMs })` files one `cardReviewed { card: "write:<c>", grade, durationMs, level, mistakes, hinted, itemId, word }` and answers `{reviewId}`; the grade is `grade_of` over the facts, computed in Rust. The card folds like any other (`cards.rs`); its ladder level is `next_level` of its newest review's facts. An old `characterPracticed` folds as the same kind of review (not legacy).

- **Rust decides the ladder; TypeScript draws it** (`sapling-domain`'s `cards/write.rs`). Levels: 0 demo (animate once, then quiz with the outline, hint after 1 miss), 1 trace (outline, hint after 3), 2 recall with hints (no outline, hint after 3), 3 recall (no outline, no hints); new characters start at 0. A **fail** is a hint shown or `mistakes ≥ FAIL_MISTAKES` (4); a **clean pass** is no hint and `mistakes ≤ CLEAN_MISTAKES` (1). A clean pass climbs one level, a fail drops one, anything else stays. **Grade** (`grade_of`): a fail is Again; at levels 0–1 the best is Hard (tracing is not recall); at 2–3, 0 mistakes is Good and 1–3 Hard; never Easy. `$lib/writing/levels.ts` maps a level to hanzi-writer's options and nothing else; "Show me" counts as a hint.

- **The session is the deck's queue** (`writing.rs`' `session`, `writingSession(newLimit?)`): every owed `write` card — learning steps by due, then reviews lowest retrievability first — each asked inside its **strongest** word holding it (by the word's `read` stability; a card with no word left is passed over, its fold kept), then new characters up to the Writing deck's `newPerDay` (5) less its first reviews today, and `newLimit` (`NEW_PER_SESSION`, 5) — `active` ones first, then those of words whose `read` stability (read off `cards`, never `strength`) reaches the `write` entry threshold (7 days by default, a setting), strongest word first. A `suspended` card is never offered. The same query answers `reviewDecks`' Writing counts.

- **The prompt** (`$lib/writing/prompt.ts`): the word with every occurrence of the character blanked, the character's reading **inside the word** from the local romanizer (`readingInWord`, the whole word tokenized so context settles a polyphone — never a model's, and none while the romanizer is unloaded), and the word's meaning.

- **Stroke data is hanzi-writer's own jsDelivr loader**, never bundled (`hanzi-writer-data` would blow the Pages file limit). A character that does not load (offline) shows a short message and a Skip; nothing is filed for it. The component (`CharacterWriter.svelte`) emits `{mistakes, hinted}` and writes nothing; `/write` files it through the repository with the time since the card was shown, reveals the word and waits for Next; the level is never shown.

- **Study time.** `studySessions` counts every `write` card review (hinted or not) into a `writing` session per local hour (`characters`, no minutes); `sapling-taal` sends it as Taal `cards`, one per character, which Taal counts as `review` (five a minute). `/write` runs `syncRemotes()` when a session ends and when the page is left, if it filed anything.

- `/write` renders `BackLink` to `/review`, whose Writing deck is its only door and is listed only for a Chinese target language; the route says so for any other. The page is a plain loop, not a `tasks/` task.

- Pinned by `sapling-domain`'s `cards/write.rs` unit tests (grades, transitions), `crates/sapling-db/tests/writing.rs` (candidates, the fold in both arrival orders, a legacy practice and a new review on one card, no word touched), the `character-writing`, `cards` and `legacy-cards` golden fixtures, `src/lib/db/writing.test.ts` and `src/lib/writing/prompt.test.ts`.
