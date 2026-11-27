# Character writing

Chinese only. The learner writes one character at a time, stroke by stroke, blanked inside a word they already know. It is a separate memory: it reads the learner's words to choose characters and never writes to them.

## What is stored

One event, `characterPracticed`:

| field | |
|---|---|
| `character` | one Han ideograph — the key |
| `level` | the ladder level it was shown at, 0–3 |
| `mistakes` | strokes missed |
| `hinted` | a stroke hint or the whole answer was shown |
| `itemId`, `word` | the word it was asked inside |

The envelope carries `id` and `at`. It syncs and exports like every event. The read model is two tables: `characterPractices` (one row per event) and `characters` (per character: an FSRS card, a review count, the level, the last practice), folded in `(at, event id)` order, so every device and every arrival order agrees. No word table is written.

## The ladder

| level | shows | hint after |
|---|---|---|
| 0 demo | stroke animation once, then the outline | 1 miss |
| 1 trace | the outline | 3 misses |
| 2 recall with hints | nothing | 3 misses |
| 3 recall | nothing | never |

New characters start at 0. A **fail** is a hint shown or 4 or more mistakes; a **clean pass** is no hint and at most one mistake. A clean pass moves up one level, a fail down one, anything else stays.

## Grades

| | grade |
|---|---|
| fail | Again |
| level 0–1, not a fail | Hard |
| level 2–3, 0 mistakes | Good |
| level 2–3, 1–3 mistakes | Hard |

Never Easy. Tracing is not recall, so a level with the outline caps at Hard.

## A session

Every character due now, soonest first, then up to five never practised. A new character comes from a word whose FSRS stability is at least 7 days, strongest word first. Each is asked inside the learner's strongest word holding it; a due character with no word left is skipped. The prompt shows that word with the character blanked, the character's reading in the word from the local romanizer, and the word's meaning.

## Study time

Every practice, hinted or not, counts toward study time: `studySessions` gives each local hour a `writing` session with its count of characters, and Taal receives it as study at a minute per five characters. The page sends it when a session ends or is left.

## Stroke data

hanzi-writer's default loader fetches each character's strokes from jsDelivr. A character that does not load is skipped and nothing is recorded for it.
