# Character writing

Chinese only. The learner writes one character at a time, stroke by stroke, blanked inside a word they already know. It is Review's **Writing deck**: each character is a `write` card (`docs/cards.md`), with its own FSRS memory folded from its own reviews. It reads the learner's words to choose characters and inside which word to ask them, and never writes to a word's cards.

The screen is `/write`, opened from the Writing deck on the Review tab; its back link goes to `/review`. Explore has no door to it.

## What is stored

One `cardReviewed` per written character, on the card `write:<character>`, filed by `recordWriting`:

| field | |
|---|---|
| `card` | `write:` and one Han ideograph |
| `grade` | computed by the core from the facts below (Grades) |
| `durationMs` | from the card shown to the outcome, capped at a minute |
| `level` | the ladder level it was shown at, 0–3 |
| `mistakes` | strokes missed |
| `hinted` | a stroke hint or the whole answer was shown |
| `itemId`, `word` | the word it was asked inside |

The envelope carries `id` and `at`. It syncs and exports like every event. The card folds in `(at, id)` order with every other card (`cards`, `cardReviews`); its ladder level is the newest review's next level. Older logs hold `characterPracticed` events with the same facts; they fold as `write` reviews of the same card, graded by the same rule, and no device writes them any more. A `write` card belongs to its character: deleting a word leaves it.

## The ladder

| level | shows | hint after |
|---|---|---|
| 0 demo | stroke animation once, then the outline | 1 miss |
| 1 trace | the outline | 3 misses |
| 2 recall with hints | nothing | 3 misses |
| 3 recall | nothing | never |

New characters start at 0. A **fail** is a hint shown or 4 or more mistakes; a **clean pass** is no hint and at most one mistake. A clean pass moves up one level, a fail down one, anything else stays. The ladder and the grade are the `write` template's (`sapling-domain`'s `cards/write.rs`).

## Grades

| | grade |
|---|---|
| fail | Again |
| level 0–1, not a fail | Hard |
| level 2–3, 0 mistakes | Good |
| level 2–3, 1–3 mistakes | Hard |

Never Easy. Tracing is not recall, so a level with the outline caps at Hard.

## A session

The deck's owed cards first — learning steps due, then reviews due, lowest recall chance first — then new characters up to the deck's daily new limit (5 by default, less the first reviews already filed today) and at most five a session. A `write` card enters when some word holding the character has a `read` card at least 7 days stable (the threshold is a setting, and can be off), or when its status is set `active`; a suspended card is never offered. New characters come set-active first, then from the strongest words. Each is asked inside the learner's strongest word holding it, by `read` stability; an owed character with no word left is passed over. The prompt shows that word with the character blanked, the character's reading in the word from the local romanizer, and the word's meaning.

## Study time

Every write, hinted or not, counts toward study time: `studySessions` gives each local hour a `writing` session with its count of characters, and Taal receives it as cards, one per character, which Taal counts as review time (five cards a minute). The page sends it when a session ends or is left.

## Stroke data

hanzi-writer's default loader fetches each character's strokes from jsDelivr. A character that does not load is skipped and nothing is recorded for it.
