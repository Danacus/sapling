# Golden fixtures

One directory per scenario. `events.json` is the input: rows exactly as they
would arrive off sync (`seq` included), plus a `meta` block. `expected.json` is
the blessed output: what every read method on the `Backend` returns after the
log is applied. `golden.test.ts` discovers every directory here.

`objects.json`, when present, is the content objects the device holds — a map
from `sha256:<hex>` to the bytes, as a string. Both runners store them with
`putObjects` *after* applying the log (as a sync fetch would, so a text that
names one must become readable without a rebuild). The export/import check
stores nothing by hand: a v4 export carries every object its events reference,
so the fresh backend reads what the original does. An object that does not
verify is a fixture bug. A fixture without the file holds
none.

The files are language-neutral on purpose. Another implementation of `core.ts`
must reproduce every `expected.json` from its `events.json` before it may
replace this one.

## `meta`

- `deviceId` — the device the backend is opened as. The replay path never
  mints events, so it does not affect the reads; it is here for a future core.
- `now` — what the core's clock answers. Pinned so `exportedAt` is stable.
- `orderFree` — whether every rule the log exercises is arrival-order
  independent. When `true`, the test also applies the rows in reverse and
  expects identical reads. When `false`, `note` says which rule is not:
  a serve or report before its `challengeAdded`, and a legacy `reviewAmended`
  before the review it replaces, both depend on log order. A `cardReviewUndone`
  agrees with its review in either order.

## How the reads are probed

Reads are always taken under `TZ=UTC` (`getDailyActivity` and `deckHistory`
bucket by local day, `studySessions` by local hour).

- No-argument reads are recorded as returned.
- `getAllItems` is recorded once. It and `getItem` carry `cards`, each word's
  card memory the core derives at read time, taken against `meta.now`.
  `getReviewSettings`, `reviewQueue`, `reviewDecks` and `deckHistory` are
  recorded as returned, also against `meta.now`.
- `getItem`, `getText`, `getConversation` are called once per
  id the log mentions for that kind (added, legacy-reviewed, updated, deleted,
  revised, looked up, turned), and recorded as a map from id to result; a
  missing row is `null`.
- `missingObjects` is recorded as returned (hash order).
- `clipsFor` is called once per term an `itemAdded` names, with that term
  alone and no sentence, and recorded as a map from term to result; no clip
  is `[]`.
- `getChallengesByIds` is called once with every challenge id the log mentions.
- `recentResults` uses limit 5; `pendingEvents` uses limit 100;
  `studySessions` uses `since` 0; `writingSession` takes its default new
  limit, against `meta.now`.
- `getRatings` is recorded as returned. It is learned from the stabilities
  the FSRS model computed, so it compares with the same tolerance as the
  model's floats (`stability`, `difficulty`, `retrievability`, `strength`).
- `exportData` is recorded parsed, not as the string.
- Reads the protocol leaves unordered — `getAllItems`, `getPool`,
  `getChallengesByIds`, `getKnownTerms` — are sorted by id or term in code-unit
  order before recording. Ordered reads are recorded as returned, so fixtures
  avoid ties in their sort keys (`createdAt`, `at`).

## Fixtures

- `broad` — every event type once but `resultOverturned` (which `overturn`
  covers), `studied` (which `study-sessions` covers), `characterPracticed`
  (which `character-writing` covers) and the card events (which `cards`
  covers), one device. Six pool challenge types plus one of an unknown type
  that must stay in the log and out of the pool; a re-graded review; a
  reported challenge; results either side of midnight UTC; texts with YouTube
  and file media; a word marked then unmarked; a deleted conversation. Its
  texts are all inline; the content-object shapes are the next three.
- `content-objects-mixed` — one log, three bodies: inline `segments`, the
  legacy `sentences` shape, and `content` naming an object in `objects.json`.
  All three read alike, and `clipsFor` finds a word only inside the object.
- `text-revisions` — `textRevised` last-write-wins by `(at, device, event
  id)` in both arrival orders: two devices revising in one millisecond (the
  later device wins), an older revision arriving last and losing, an inline
  text revised to an object, a revision and a delete racing (deleted stays
  deleted), and a revision of a text never added (inert).
- `text-media` — `textMediaSet` replacing a text's recordings whole,
  last-write-wins by `(at, device, event id)` in both arrival orders: two
  devices setting one text in the same millisecond (the later device wins),
  an older empty set arriving last and losing; an import-time YouTube link
  removed, so `clipsFor` stops finding its cue; a text imported with no
  recording gaining a file from a set that arrives before it, then a set
  naming two links (inert, it does not parse); a set and a delete racing
  (deleted stays deleted); and a set on a text never added (inert).
- `textbooks` — `textbookAdded` and `textbookDeleted` rows, some objects held
  and one not: the rows stay in the log (`pendingEvents`, `exportData`, the
  held objects exported with them), nothing materializes them, and
  `missingObjects` asks for none of their objects.
- `object-absent` — only one of three objects is held: a text naming an
  absent object, and an inline text whose current revision is absent, are
  returned by no read (`clipsFor` included), and `missingObjects` lists both.
- `overturn` — two answers an escalation overturned, as an older build wrote
  them: the wrong word's `Again` superseded by a `Good` at the answer's own
  instant (a legacy `reviewAmended` with the replaced review's identity, which
  still folds as a `read` review; the app's own overturn only re-verdicts now)
  and a `resultOverturned` naming the answer by challenge and
  `at`. One is a cloze overturned to `correct`; the other a two-word passage
  graded `almost` on one gap and `wrong` on the other, overturned to `almost`,
  whose overturn sits *ahead* of its answer in the log. The difficulty numbers
  are those of answers accepted on the spot; `recentResults` still shows what
  was answered.
- `two-devices-lww` — profile and word marks from two devices, the newer copy
  arriving first for half of them; reviews from two devices landing out of time
  order, so the card must fold the same whichever arrives first.
- `item-updates-lww` — two devices patching the same items, newest `at` winning
  per field in both arrival orders: a later patch that leaves `meaning` alone
  does not erase an earlier one that set it, and a patch that arrives before
  its add waits in the log until the item lands.
- `tombstones-first` — deletes that arrive before the add they delete, for an
  item, a text and a conversation; a review and a conversation turn that
  arrive before their parent and count once it lands.
- `stale-and-duplicate-reviews` — a review older than one already folded (a
  refold), the same review under a fresh event id (a legacy import), the same
  event redelivered, and a review of an item the log never adds.
- `activity-days` — three UTC days for `getDailyActivity`, each a different
  mix: a drill day (three answers, one per verdict, and the legacy reviews an
  older build filed with them — `reviewed` counts card reviews), a
  reading-only day (two lookups and the legacy review a lookup filed, no
  answer, so a day exists with `count` 0), and a day on which one word was
  added and nothing else. A review of an item the log never adds makes no
  day: `reviewed` counts a word card's review only while its word is in the garden,
  which is also what keeps the read arrival-order free around a tombstone.
- `study-sessions` — `studySessions` over every source: two devices' `studied`
  spans, one crossing an hour and one of no length; answers in two hours; a
  conversation whose turns make a run across noon and a run of one; the text
  deleted afterwards, its minutes kept.
- `character-writing` — legacy `characterPracticed` folded as `write` card
  reviews per character in `(at, event id)` order from two devices, the
  newest arriving first; a hinted practice at the bottom of the ladder; a
  character whose only word was deleted afterwards (kept in `getCharacters`,
  never in `writingSession`); a practice naming two characters (logged, folds
  nothing). `writingSession` asks the owed characters inside their strongest
  words, then the one new character a word whose `read` card is a week stable
  offers. No word's card moves.
- `cards` — cards from two devices, in either arrival order: a word's `read`
  reviews folding into one card; a `recall` review and the undo that takes it
  out (either may arrive first) and an undo naming a review never filed
  (inert); a `write` card from a review carrying the writer's facts;
  `cardStatusSet` last-writer-wins by `(at, device, event id)` — a tie in one
  millisecond the later device wins, an older suspension losing to a newer
  `auto`; `reviewSettingsSet` last-writer-wins whole, the older one (listen
  off) losing; a deleted word taking its card, and a review arriving after the
  delete; a review of a word the log never adds (folded, never shown); and a
  review today, so `reviewQueue` buries that word's siblings and `studySessions`
  carries `review` minutes.
- `legacy-cards` — legacy facts read as cards: `itemReviewed` folds as a
  legacy `read` review keyed `(item, at, device)` — a duplicate under a fresh
  event id collapses — and `reviewAmended` replaces the review it names, so it
  must follow it in the log (`orderFree: false`); `characterPracticed` folds
  as a `write` review graded from its facts (not legacy); a `cardReviewed`
  lands on the same `read` card the legacy reviews seeded.
- `version-skew` — rows this build cannot read: `wordShelved`, a kind only a
  newer build writes; two `itemAdded` payloads carrying `notes: null`, which
  the schema rejects; and four card events that do not parse — a review of a
  template that does not exist, a status that is not one, settings with a
  retention of 2, and a `write` card naming two characters. All twelve rows
  are in `exportData`, field for field; none of them reaches the read model. `item-skewed` is never added, so
  the patch naming it waits in the log; `item-shared` has its unreadable add
  *ahead* of a readable one in log order, so the refold a tied patch triggers
  has to take the base it can read. (`pendingEvents` is `[]` here as in every
  fixture — the rows arrive through `applyRemote` already carrying a `seq`, so
  none is unpushed. The pending side is covered by `core.rs`'s own tests and
  by `sync/run.test.ts`.)

Every fixture also checks that applying the log twice reads the same, that an
export imported into a fresh backend reads the same, and that the exported log
equals the input log field for field.

## Reblessing

```sh
pnpm golden:update
```

rewrites every `expected.json` from the current core. Only do it after a
deliberate change to the merge rules or a read; the diff is the review.

The file is written by the **wasm** build, the one the browser loads. Every
value in it is then matched character for character by both runners, with one
exception: `tests/golden.rs` compares the numbers that come out of the
`f32` model — a card's `stability` and `difficulty`, and the
`retrievability` and `strength` read off them, and the ratings learned from
them — with a relative tolerance of `1e-4`, because the FSRS model computes in `f32` and `exp`/`powf`
differ by an ulp or two between the host's libm and the one wasm links. That is
a difference around the seventh significant digit; anything larger, and
anything at all in another field (`due` and the queue's `intervals` included —
whole minutes), is a finding about the core.
