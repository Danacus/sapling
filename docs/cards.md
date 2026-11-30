# Cards

Memory lives in cards, and only the Review tab and the writing screen grade them. A card is one skill on one subject — reading a word, recalling it, hearing it, writing a character — with one FSRS state folded from its own reviews. Everything else (practice, the reader, the extension, the assistant, the garden) **reads** card memory and never writes it.

The model is Anki's: a subject is a note, a template is a card type, a card is one pair of them.

## Subjects, templates, cards

- **Subject**: what is learned. A word (`items`) or a Han character. A subject holds no memory: `items` has no FSRS columns.
- **Template**: a Rust registry member, one module each. It defines the subject it applies to, when its cards enter (below), what each face shows (as content; TypeScript draws it), how a review is graded, and its FSRS settings.
- **Card**: one template on one subject. Its id is `{template}:{subject}` — `read:<itemId>`, `recall:<itemId>`, `listen:<itemId>`, `write:<character>`. A card is never stored as a fact. It exists while its template applies to its subject.

| Template | Subject | Front | Back | Graded by |
|---|---|---|---|---|
| `read` | word | the term in its script; context's line, the word marked | reading, meaning, notes; audio plays; context heard | the learner, Again/Hard/Good/Easy |
| `recall` | word | the meaning | term, reading; audio plays; context | the learner |
| `listen` | word | audio only (replayable) | term, reading, meaning; context | the learner |
| `write` | Han character (Chinese only) | the writing ladder (`docs/writing.md`) | the word revealed | the writer: `grade_of` from the practice's facts |

A word without a term or a meaning has no cards (a read attaches an empty `cards`). `ItemKind` plays no part: every word gets the same templates. Readings on a face are the local romanizer's, inside the word, as everywhere.

**Context** is the word heard in a real recording: one subtitle cue holding it from the learner's imported YouTube videos (`clipsFor`, `docs/video-clips.md` §5), picked at random from the best tier, shown as "Heard in" the video's title with the cue's line — read by the local romanizer as a whole line, the word kept as one token — and played with its own recording only when the learner presses Play. On a `read` card it is a sentence card's sentence, as in Anki: the front shows the cue's line alone under the term, the word marked and no reading, and the back turns it into "Heard in" with the line's reading and the recording. Recognising a word in a sentence is the reading the app is for, and FSRS fits whatever the learner reviews under; a learner who got a word only from its sentence grades it Hard or Again. On `recall` and `listen` it stays on the back, since the line would hold the answer. **One clip per term for the session**: the first time a card holding the word comes up (or is asked ahead, for the next few in the queue) one is picked, and every later showing — front and back, after an undo, a sibling — is that one, so the sentence on the front is the one heard on the back. With no such cue the face shows nothing; with a player that fails, the back keeps the line and drops the recording. `write` has none.

Audio that fails degrades silently. A `listen` card whose audio cannot play on this device is skipped for the session, not graded.

## Entering

A card **enters** when it may be introduced as new. Entry is decided at read time from the subject's other cards; nothing stores it.

| Template | Enters when (default) |
|---|---|
| `read` | the word is added |
| `recall` | the word's `read` card has stability ≥ 7 days |
| `listen` | the word's `read` card has stability ≥ 3 days |
| `write` | some word holding the character has `read` stability ≥ 7 days |

- Each threshold is a setting per template — `entry` is days of `read` stability, or `"off"` — and any template can be off: off means its rule never enters a card. `read` enters on adding, so its number means nothing; only off does.
- A per-card **status** overrides the rule: `auto` (the rule decides; the default), `active` (entered now, whatever the rule says — "add recall for this word now"), `suspended` (never shown; also how a learner says "never recall this word").
- **Entry is one way.** A card with any review stays in the deck even if its rule stops holding or its template is switched off. Only `suspended` takes it out, and lifting the suspension brings it back with its history.

## Reviewing

### The queue

The Review tab has two decks: **Words** (`read`, `recall`, `listen`) and **Writing** (`write`, the writing screen). Each shows its due and new counts. A deck's queue is, in order:

1. Learning and relearning cards whose step is due now, earliest first. These are never held back.
2. Review cards due now, in the deck's **review order**, ties by id:
   - *Weakest first* (the default): lowest current retrievability first, the card nearest forgetting.
   - *Most saveable first*: highest retrievability first. With a backlog, these are the cards still cheap to keep, before they slip as well.
   - *Oldest due first*: earliest `due` first.

   Then the deck's **daily review limit**, if it has one (none by default): only that many review cards a day, less the reviews already spent today. A review spends the limit when its card was in the review state as it was graded — a lapse spends it, a new card's learning steps and a relearning step do not. It is counted exactly, by replaying each card reviewed today. An undone review gives its place back.
3. New cards — entered, never reviewed, not suspended — up to the deck's daily new limit (Words: 20; Writing: 5). Count first reviews filed today, across that deck's templates. `read` cards come first, by the word's `introducedAt`; then cards entered by a rule or set `active`, strongest `read` first, ties by id. **While the review limit holds any review card back, no new card is offered**: a backlog is worked down, never grown.

The deck counts both what is queued and what is owed. While the limit holds cards back the Review tab reads "N today · M owed" instead of "N due · K new", and the finished screen says how many wait for tomorrow.

The review order and limit are the Words deck's. The Writing deck keeps weakest first and no limit.

A day is the local day the app uses for streaks and activity.

**Siblings are buried.** Once one card of a word has been reviewed today, its other word cards are not shown again today. The reviewed card's own learning steps still come back. `write` cards are not siblings of anything.

### Options

`/review/options` edits the whole of the review settings and saves them as one object: the Words deck's new cards per day, reviews per day (blank for no limit) and review order; each word template's retention (70–99%) and entry threshold in days of `read` stability, or off (`read` only on or off); and, for a Chinese target, the Writing deck's new characters per day. What the page does not show — the `write` template, the Writing deck elsewhere — is saved as it was. The Words deck on the Review tab links to it.

### A review

- The front shows. **Show answer** (space) turns it over. **Again / Hard / Good / Easy** (keys 1–4) grades it. Each button shows the interval it would give, as the core computes it. Show answer and the four grades share one slot at the foot of the screen — pinned just above the phone's tab bar, sticky over a tall back — so the thumb that turned the card over is already on the grades; at 72rem and wider they sit under the card instead. Again and Good are the large buttons. The keys keep working after a click into the context face's player.
- A grade files one `cardReviewed`. Its duration is from front shown to grade, capped at 60 s.
- **Undo** (in the top bar, out of the thumb's way) reverts the last review of this session (`cardReviewUndone`), and the card comes back to the front.
- A `write` card is reviewed on the writing screen. It files `cardReviewed` with the practice's facts, and Rust computes the grade from those facts.

### FSRS

- One implementation: `sapling-srs`, unchanged in its state machine. Each template has its own desired retention (default 0.9) and its own FSRS parameters (default: the model's defaults).
- A card's state is the fold of its reviews in `(at, id)` order under its template's current settings — the newest folds onto the stored card, anything older refolds it. Retention moves intervals, never the memory state, so a settings change refolds the cards of each template whose retention changed, which is Anki's "reschedule on change".
- **Leech**: a card with 8 or more lapses is flagged. The flag is derived, shown on the words page, and never suspends anything by itself.

## Facts

| event | payload | merge |
|---|---|---|
| `cardReviewed` | `card`, `grade` (1–4), `durationMs`; `legacy?` (an imported old history); `write` adds `level`, `mistakes`, `hinted`, `itemId`, `word` | every one folds; order `(at, event id)` |
| `cardReviewUndone` | `reviewId` (the `cardReviewed`'s event id) | that review leaves the fold, whenever it arrives |
| `cardStatusSet` | `card`, `status` (`auto`/`active`/`suspended`) | last writer wins by `(at, device, event id)` |
| `reviewSettingsSet` | per template: `entry` (days, or `"off"`), `retention`; per deck: `newPerDay`, `reviewsPerDay?` (absent: no limit), `reviewOrder?` (`weakest`/`strongest`/`due`; absent: `weakest`); a template or deck left out is at its default | last writer wins by `(at, device, event id)`, whole object |

The envelope carries `id` and `at`. A payload naming a card whose template does not exist, a `write` card that is not one Han character or lacks its facts, a grade outside 1–4, a status that is not one, a retention outside (0, 1), a limit that is negative or not finite, or a review order that is not one, does not parse.

A deleted word takes its `read`/`recall`/`listen` cards, their reviews and statuses with it, and a review of it arriving later is dropped. A word-card review of a word the log never adds folds, but no read shows it. A `write` card belongs to its character and survives any one word.

## Read model

- `cards`: one row per card with any review. It holds `template`, `subject`, the FSRS card (lapses inside it), the review count, first and last review, and the `write` ladder level.
- `cardReviews`: one row per folded review: its id (the `cardReviewed`'s event id, or a legacy review's `(item, at, device)` key), card, `template`, `subject`, `at`, grade, duration, `legacy`, facts.
- `cardUndos`: every undone review id, so a review arriving after its undo stays out.
- `reviewTime`: each word-card review's `at` and duration, not undone — kept when its word is deleted, for study time.
- `cardStatuses`: the winning `cardStatusSet` per card.
- `reviewSettings`: the winning `reviewSettingsSet`.
- `items` keeps content only (term, meaning, romanization, notes, kind, introducedAt, updatedAt).
- `reviews`, `characters` and `characterPractices` are gone. Their facts fold into the two tables above (Legacy facts, below).

### The memory view

Every read that hands out a word attaches its cards: `cards: { read?, recall?, listen?, reviewedToday? }`. Each card holds `{ state, due?, retrievability, stability, strength, reviews, lapses, status, entered, leech, lastReview? }`, all derived by the core at read time; `reviewedToday` is the newest review of any of the word's cards today. A character's `write` card is read the same way by character. `isDue` stays a frontend comparison. Strength stays display only.

## Who reads what

- **Practice** (`docs/challenge-difficulty.md`) is read-only. An answer files its result and serve stamp, never a review. Overturns re-verdict the result and nothing else.
  - Practice serves only words whose `read` card has at least one review: learn in Review, then use the word in practice.
  - Its order: the words this stream has served least first — practice moves no card, so without it the head would never move on; then words with any card reviewed today, most recent first; then the rest, lowest `read` retrievability first; ties by id. Serving and refill still read that one list through one predicate.
  - A row resting under three days is available only to a word reviewed today.
  - Each challenge kind names the template it exercises. Multiple choice, cloze, cue cloze, multi cloze, spot the error and match pairs exercise `read`; typed translation exercises `recall`; a listening kind would exercise `listen`. The difficulty model's word side reads that card's stability and memory, falling back to `read` when the card has no review.
  - Match rounds' "early word" is `read` strength below 0.3.
  - Practice time is study time as before.
- **The reader** is read-only. Colours and statuses come from `read`. A tap records a lookup (`lookups`) and nothing else. There is no page-confirm grading and no reading receipt.
- **The garden** (`/words`) shows each word's cards side by side and is where status is set: add a card now, suspend, unsuspend. Filters and sorts work per template, with `read` as the default. Beds and bars use `read` strength.
- **Home** recommends Review when anything is due or new ("N to review"), otherwise Practice or Explore. "Reviewed today" counts `cardReviewed`.
- **The extension, the assistant's tools, word check and activity** read `read` where they read "the word's card" today.
- **Study time**: `studySessions` gives each local hour a `review` session with the count (`reviews`) and summed `durationMs` (`minutes`) of that hour's word-card reviews; legacy `itemReviewed`s are left out, since they were practice answers that `results` already counts. Those minutes outlive the word: a deleted word's reviews leave its cards but stay in study time, as reading spans do, because a total already handed to a leaderboard must not shrink. `write` reviews stay `writing` sessions, counted as today. Taal receives `review` and `writing` as cards, one per review or character — Taal's rule for flashcards, which it turns into review minutes itself (five a minute); the minutes are not sent, or they would count twice.

## Legacy facts

The log keeps every old event, and the fold reads them as cards:

- `itemReviewed` folds as a `read:<itemId>` review with `legacy` set, and `reviewAmended` replaces the review it names as before. These came from practice, the reader and imports. They seed the `read` card's state, and **parameter fitting skips them**.
- `characterPracticed` folds as a `write:<character>` review (not legacy: it is the same grading), with its facts and `grade_of` grade.
- No device writes either event again. A v1/v2 export file's item `history` imports as `cardReviewed` on `read`, each at its own moment, with `legacy` set. An export writes cards' reviews.

Nothing is migrated in place. Every device derives the same cards from the same log, whatever order it arrived in.
