---
paths:
  - 'src/lib/writing/**'
  - 'src/routes/write/**'
  - 'crates/sapling-db/src/writing.rs'
  - 'crates/sapling-db/tests/writing.rs'
  - 'crates/sapling-domain/src/writing.rs'
---

# Character writing

Chinese only: the learner writes a character, blanked inside a word they know, stroke by stroke on hanzi-writer. Contract doc: `docs/writing.md`.

- **A memory of its own, and the dependency points one way.** Writing *reads* the learner's words to pick characters and nothing about a word reads writing back. It never writes to `items`, `reviews`, `results`, `challenges`, `difficultyParts` or `difficultyFold`, is not a challenge plugin (not in `sapling-challenges`, not in the session stream), and deleting it touches no word's progress. A writing outcome is never a word's review — `recordCharacterPractice` files a `characterPracticed` and nothing else.

- **The unit is the character**, keyed by the character itself, one Han ideograph (`sapling-domain`'s `writing.rs`: `single_han`, Unicode blocks, no script table). A payload naming anything else, or a level off the ladder (`0..WRITING_LEVELS`), does not parse; `recordCharacterPractice` refuses it.

- **The event and the fold.** `characterPracticed { character, level, mistakes, hinted, itemId, word }` — the level shown, strokes missed, whether a hint or the answer was shown, and the word it was asked inside; the envelope's `id` and `at` are the rest. `sapling-db`'s `writing.rs` keeps one `characterPractices` row per event and folds each character's practices in `(at, event id)` order into `characters` (an FSRS card from `sapling-srs`, unchanged, starting at the first practice's `at`; `reviewCount`; `level`; `lastPractisedAt`, `lastEventId`). The newest practice folds onto the stored card; an older one arriving late refolds the character, so every arrival order agrees. The level is the newest practice's `next_level`.

- **Rust decides the ladder; TypeScript draws it.** Levels: 0 demo (animate once, then quiz with the outline, hint after 1 miss), 1 trace (outline, hint after 3), 2 recall with hints (no outline, hint after 3), 3 recall (no outline, no hints); new characters start at 0. A **fail** is a hint shown or `mistakes ≥ FAIL_MISTAKES` (4); a **clean pass** is no hint and `mistakes ≤ CLEAN_MISTAKES` (1). A clean pass climbs one level, a fail drops one, anything else stays. **Grade** (`grade_of`, from the event's facts, never in TypeScript): a fail is Again; at levels 0–1 the best is Hard (tracing is not recall); at 2–3, 0 mistakes is Good and 1–3 Hard; never Easy. `$lib/writing/levels.ts` maps a level to hanzi-writer's options and nothing else; "Show me" counts as a hint.

- **Candidates are a query.** A new character comes from a word whose card stability is at least `MIN_WORD_STABILITY_DAYS` (7, read as `json_extract(fsrsCard, '$.stability')` — never `strength`, which is display only), strongest word first; deleted words are gone from `items` and so never offer one. `writingSession(newLimit?)` answers every character due at the core's clock, soonest first, each inside its **strongest** word holding it (a due character with no word left is passed over, its fold kept), then up to `NEW_PER_SESSION` (5) never practised.

- **The prompt** (`$lib/writing/prompt.ts`): the word with every occurrence of the character blanked, the character's reading **inside the word** from the local romanizer (`readingInWord`, the whole word tokenized so context settles a polyphone — never a model's, and none while the romanizer is unloaded), and the word's meaning.

- **Stroke data is hanzi-writer's own jsDelivr loader**, never bundled (`hanzi-writer-data` would blow the Pages file limit). A character that does not load (offline) shows a short message and a Skip; nothing is recorded for it. The component (`CharacterWriter.svelte`) emits `{mistakes, hinted}` and writes nothing; `/write` files it through the repository, reveals the word and waits for Next; the level is never shown.

- **Study time.** `studySessions` counts every `characterPractices` row (hinted or not) into a `writing` session per local hour (`characters`, no minutes); `sapling-taal` sends it as Taal `study` at `SECONDS_PER_CHARACTER` (12 s, a minute per five characters). `/write` runs `syncRemotes()` when a session ends and when the page is left, if it filed anything.

- `/write` renders `BackLink` to `/explore`; Explore lists the door only for a Chinese target language, and the route says so for any other. The page is a plain loop, not a `tasks/` task.

- Pinned by `crates/sapling-db/src/writing.rs`' unit tests (grades, transitions), `tests/writing.rs` (candidates, the fold in both arrival orders, no word touched), the `character-writing` golden fixture, `src/lib/db/writing.test.ts` and `src/lib/writing/prompt.test.ts`.
