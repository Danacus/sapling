# Cards

A subject is what is learned (a word or a Han character). A template is a skill on it. A card is one template on one subject, `{template}:{subject}`, with one FSRS state folded from its own reviews.

| Template | Front | Back | Enters when |
|---|---|---|---|
| `read` | the term under its reading, in a line from the learner's videos if there is one | meaning, notes, audio | the word is added |
| `script` | the same, without the reading | reading, meaning, notes, audio | `read` is stable for 7 days |
| `recall` | the meaning | term, reading, audio | `read` is stable for 7 days |
| `listen` | audio only | term, reading, meaning | `read` is stable for 3 days |
| `build` | a word with one character blanked, and parts to pick from | the word, and why the character is built so | a word holding the character has `read` stable for 7 days |
| `write` | a word with one character blanked | the word | the same, and only if stroke writing is on |

- A word without a term or a meaning has no cards.
- Only a word with a reading to hide has a `script` card: it stores one, or it is Chinese and the device romanizes it. For any other word `read` shows the term alone.
- `read` says how well a word is known with its reading shown, so adaptive readings in the reader fade by `script`.
- Thresholds are settings, and a template can be off. A card with a review stays in the deck whatever the settings say.
- Status per card: `auto`, `active` (in now) or `suspended` (never shown).
- 8 lapses make a leech. That is a flag and suspends nothing.
- A `listen` card that cannot play here is skipped for the session, not graded.
- The video line shown on a face stays the same for the whole session, front and back.

## The queue

1. Learning steps that are due. Never held back.
2. Due reviews, weakest first by default; or strongest first, or oldest due first. An optional daily limit applies.
3. New cards up to the daily limit (Words 20, Writing 5), `read` first. None while the review limit is holding reviews back.

Once one card of a word is reviewed, its siblings wait until tomorrow. A day is the learner's local day.

## Reviewing

- The learner grades Again, Hard, Good or Easy (1–4). Each button shows the interval it would give.
- A review's time is capped at one minute. Undo takes back the last review of the session.
- Each template has its own retention, 0.9 by default. Changing it moves intervals, not memory.

## Events

| Event | Payload | Rule |
|---|---|---|
| `cardReviewed` | `card`, `grade`, `durationMs`, `legacy?`; `build` and `write` add `level`, `mistakes`, `hinted`, `itemId`, `word` | all fold, by `(at, id)` |
| `cardReviewUndone` | `reviewId` | removes that review whenever it arrives |
| `cardStatusSet` | `card`, `status` | last writer wins |
| `reviewSettingsSet` | the settings, whole | last writer wins |

Old logs hold `itemReviewed` and `reviewAmended`, which fold as `read`, and `characterPracticed`, which folds as `write`. No device writes them. Those answers were given with readings on screen, which is why none counts as `script`. Deleting a word drops its cards and any later review of it, but its study time stays: a total already sent to a leaderboard must not shrink.

## Writing

Chinese only, at `/write`. The deck asks `build` cards. Stroke writing is an option, off by default: while it is off no `write` card is shown or counted, and its history is kept. The two are separate skills with separate histories. With both on, a character comes on one of its cards a day, and new ones share one daily limit.

At most 5 new characters a session.

### Building

The learner picks the character's parts from a tray. A right part goes to its own place by itself. The wrong tiles are parts that would make another character there (清 and 情 beside 请), never the same part in the other script.

| Level | Asks | Tiles | Shows |
|---|---|---|---|
| 0 | one part, the meaning part if there is one | 4, with meanings | the rest of the character |
| 1 | every part | 6, with meanings | the shape |
| 2 | every part | 8 | the shape |
| 3 | every part | 8 | nothing |

- A **fail** is "Show me", or 3 or more wrong parts: down a level, graded Again.
- No wrong part: up a level. Good, or Hard at level 0. One or two wrong parts: Hard, same level.
- The finished character shows what each part does and up to 3 known words that share one.
- A character that is one simple shape (人, 不) has no `build` card.
- The parts, their English meanings and the memory aids come from Make Me a Hanzi. An aid is not always the true history.

### Strokes

| Level | Shows | Hint after |
|---|---|---|
| 0 | an animation, then the outline | 1 miss |
| 1 | the outline | 3 misses |
| 2 | nothing | 3 misses |
| 3 | nothing | never |

- A **fail** is any hint, or 4 or more mistakes: down a level, graded Again.
- A **clean pass** is no hint and at most 1 mistake: up a level.
- Without a fail, levels 0–1 grade Hard. Levels 2–3 grade Good with no mistakes and Hard otherwise. Never Easy.
- A character whose strokes do not load is skipped and nothing is recorded.
