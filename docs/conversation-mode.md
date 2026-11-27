# Conversation mode — design

Status: **spec, not implemented.** Written to be handed to an implementation
agent.

## 1. Why

Sapling currently teaches almost entirely through translation: every challenge
type asks the learner to map between the two languages. Conversation mode adds
the other half — comprehension, production under time pressure, and immersion —
by putting the learner in a role-played conversation with an LLM teacher.

It is the existing chat assistant (`src/lib/assistant/`) with a different system
prompt, a structured reply envelope, and a narrower tool set. The loop, the tool
registry, the `ToolContext` seam, the mock/real dispatch and the page layout are
all reused; nothing about them changes.

## 2. Shape of a session

1. **Start screen.** One optional free-form topic input ("ordering coffee",
   "arguing about football") and a Start button. Blank means "you choose".
2. **Scenario call.** One structured LLM call picks a setting, a role for the
   teacher, a role for the learner, and who speaks first. If the teacher speaks
   first it also emits the opening line.
3. **Scenario card.** Rendered at the top of the transcript: setting, "you are
   …", "I am …". In the learner's native language, so the setup is understood
   before the target language starts.
4. **Turn loop.** Learner writes in the target language → one teacher turn comes
   back → repeat. Persisted: the scene and every completed exchange are rows
   derived from the events log, so a reload resumes the conversation and the
   library lists the ones already played (§6a).

## 3. The teacher's two jobs

**Keep the conversation going.** Reply in character, in the target language, at
the learner's level. Ask questions back; never let the exchange die.

The level is never asked for: it is read off how many words the learner's list
holds (`sapling-llm`'s `level_for` — under 150 beginner, under 600 elementary,
under 2000 intermediate, then advanced), so it grows as the list does. A turn
counts the list the tool context lends; the scene call lends none, so the page
passes the count when the learner presses start. Both the level the prompts
name and the reply's length rule follow it.

**Correct — but only real mistakes.** A correction is a *language* error:
grammar, spelling, agreement, word choice, unnatural phrasing. It is never a
comment on what the learner said. If the learner asks for a pizza in an ice
cream shop, the teacher answers in fiction ("sorry, we only have ice cream") and
emits no correction. The rule has to be stated in the prompt with an example,
because this is the failure mode a model will fall into on its own.

Two rules do the work, and the second is the one that has to be spelled out. The
correction is about the language, never the content — that is the pizza rule
above. And it is the **smallest edit that keeps their meaning**: fix the wrong
word or ending, leave every other word as they wrote it, and keep what they said
even when it is odd, mistaken about the scene, or rude. Without that second
rule, "word choice" and "unnatural phrasing" become a licence to rewrite — a
learner saying *I am not your boss* gets back *I am not the boss here*, which
corrects nothing and silently changes who they were talking about. When in doubt
the correction is null.

Corrections never appear in the spoken reply. They travel in a separate field so
the app can mark them up quietly next to what the learner wrote, and the
conversation itself reads as a conversation.

## 4. Wire formats

Both are pinned with a strict `response_format` on the chat request
(`crates/sapling-llm`'s client), which already coexists with `tools`. Cheap
models sometimes reject structured outputs and the client retries without them,
so the parser must also accept a fenced or bare JSON body — `json.rs`'s
`strip_fences`.
Target-language strings carry their own Latin reading, exactly like the
`TargetText` primitive in generation: `{ text, reading }`, `reading: null` for
Latin-script languages.

Scenario:

```jsonc
{
  "setting": "An ice cream shop on a hot afternoon.", // native language
  "teacherRole": "the person behind the counter",     // native language
  "learnerRole": "a customer",                        // native language
  "firstSpeaker": "teacher" | "learner",
  "opener": { "text": "...", "reading": null } | null // non-null iff teacher first
}
```

Teacher turn:

```jsonc
{
  "reply": { "text": "Wat mag het zijn?", "reading": null },
  "translation": "What can I get you?",   // native language, hidden until tapped
  "heard": { "text": "...", "reading": null } | null, // their message, in the script
  "correction": {
    "corrected": { "text": "...", "reading": null }, // their message, rewritten
    "note": "One word, and 'goeden-'."               // short native sentence, or null
  } | null
}
```

`corrected` is the learner's **whole message** rewritten, not a fragment — the UI
derives the marked-up spans itself by diffing it against what was typed — and it
carries a reading for the same reason the spoken line does, plus one more.

**A learner with no keyboard for the target script types the reading.** Pinyin,
romaji, a bare Latin approximation: on a non-Latin target this is the normal
case, not an edge case. Three things follow, and each of them is load-bearing:

- The prompt must declare romanized input legitimate — read phonetically, never
  corrected for being romanized — and must tell the teacher to *ask* when it
  cannot tell what was meant rather than answer a message it invented.
- `correction.corrected.reading` is the only side of a correction such a learner
  can be aligned against; `alignedForm` in `diff.ts` picks it when what they
  typed is *mostly* Latin-script and the corrected text is not. Mostly, not
  purely: real messages are mixed — someone typing pinyin pastes in the one
  character they know — and a single 主理人 in a line of romanization must not
  throw the alignment back onto the script.
- That comparison is loosened: tone marks folded (`foldDiacritics` from
  `$lib/text`), case ignored, apostrophes dropped, and — as a whole-message
  test in `same_romanization` (`crates/sapling-llm/src/text.rs`) — syllable spacing ignored, so a message that was
  right but spaced differently draws no correction at all. Where a syllable
  boundary falls in pinyin or romaji is a convention the learner cannot guess
  and the model applies inconsistently.

The loosening is scoped to the reading, and that scoping is the whole safety of
it. In the target language's own spelling every mark counts: French `ecole` for
`école` *is* the correction, and folding it would hide the mistake. Nothing here
touches a Latin-script target.

**The unit of the diff is what the script delimits.** A whitespace split is only
a word split where the writing system puts spaces between words. Chinese,
Japanese and the mainland South-East Asian scripts do not, so a learner who
typed 我要什么咖啡 for 我有什么咖啡 handed the aligner a single token and got the
entire sentence struck through and rewritten — the one outcome the inline markup
exists to avoid. So `tokens` in `diff.ts` cuts those scripts one character at a
time and leaves everything else on whitespace, and `spanGap` — the same rule,
kept in `$lib/text` because the template needs the same answer between two
spans that the merge needs inside one, and dictation the same again — puts them back together without inventing spaces the
script does not have. Hangul is deliberately not in that set: Korean spaces its
words.

**And the script is not a reward for getting it wrong.** A learner typing pinyin
only ever saw 我要咖啡 — with its speaker button — when they slipped: a correct
message drew no correction, so it drew no script either, and the one turn worth
imitating was the one turn that showed nothing to imitate. `heard` closes that.
It is the learner's own message written properly in the target language — the
same sentence `corrected` would have carried, minus the claim that anything was
wrong — asked for whenever any part of what they typed was not already in the
script, and null when it was, or when the target is Latin-script anyway.

The two fields are exclusive downstream, and the turn (`conversation.rs`) is what makes them so:

- A surviving correction already carries the sentence in the script, so `heard`
  is dropped rather than rendered twice under one bubble.
- When a "correction" turns out to have corrected nothing (`is_no_op` —
  they typed the reading, and typed it right), its `corrected` line becomes the
  `heard` line instead of being discarded with it. Models fill `corrected` and
  leave `heard` null far more readily than the reverse, and it is the same
  sentence either way.
- A line identical to what they typed is dropped: they wrote the script
  themselves, and echoing it back says nothing.

Cost is one sentence per turn on a non-Latin target, which is what the feature
is worth: without it the script is invisible on every turn the learner gets right.

Both envelopes are serde + `schemars` structs in
`crates/sapling-llm/src/conversation.rs`, sent as strict schemas (every key
required, optional ones nullable); `null` and blank strings are normalized to
absent on parse.

`max_tokens` is set well clear of the worst case on both calls (2000), because
it is a ceiling and not a budget: an unused token is not billed, and the only
thing a tight limit buys is a reply that stops mid-envelope. Truncation is
prevented, not recovered from.

What is left is a model that writes the wrong thing, and prose and a broken
envelope degrade differently. Content that is not JSON *is* the spoken line — a
model that ignored the format still said something in character, so it becomes
`reply.text` with no translation and no correction. An envelope that misses the
schema is not a line, and nothing is salvaged from it: it becomes a
language-neutral pause. The conversation must never break on a malformed turn,
and must never render the envelope.

## 5. Vocabulary

**In.** The learner's word list is rendered into the system prompt as compact
`term (romanization) = meaning` lines, capped at `MAX_CONTEXT_WORDS` (start at
200, most recently introduced first). The instruction is "prefer these words;
going beyond them is allowed when the scene needs it, but do not force new
vocabulary in". Put the static prompt text first and the word block last, so the
cacheable prefix stays stable across turns.

**Out.** The teacher gets exactly one tool: `add_words`, reused verbatim from
the assistant's tools (`crates/sapling-llm/src/tools.rs`) — so it dedupes by card (spelling plus reading, see
`assistant.md`), leaves the word's cards to the core (its `read` card waits in Review) and
captures a sync event, identically to the generation path. It is called when the
learner *produced* a word that is not in their list and used it correctly; never
for words the teacher itself introduced. That is the point of the feature: the
list grows out of what the learner has actually shown they can use.

`list_words` is deliberately **not** exposed — the list is already in the prompt,
and a read round trip per turn is not worth paying for. `update_word` and
`remove_word` are not exposed at all; a role-play teacher has no business
deleting vocabulary.

## 6. Module layout

```
crates/sapling-llm/
  src/conversation.rs   both calls: prompts, envelopes, parse, the turn, the mock
  src/tools.rs          the shared tool loop and add_words
  prompts/scenario.txt, teacher.txt, teacher-words.txt, teacher-no-words.txt
  fixtures/conversation.json   the offline scene and replies
src/lib/conversation/
  index.ts        public surface: startConversation, sendTurn, the types
  diff.ts         diff of typed vs. corrected (word- or character-wise,
                  per script), for the markup
src/routes/converse/+page.svelte       library + start screen
src/routes/converse/[id]/+page.svelte  one transcript, resumable
```

The turn runs the same loop as the chat assistant (`chat.rs`): tool failures
come back to the model as `{error}` results, only a model error or a failing
store escapes, and a turn is atomic. Two deliberate differences:

- **`MAX_TOOL_ROUNDS = 2`, and the last round is asked without tools.** One
  tool, no read-then-write pattern. Offering the tool on every round lets a
  model spend the final round calling it, and the turn then ends with a tool
  result nobody asked about and no line for the learner — a pause the model
  never meant to take. Withdrawing the tool on the last round leaves answering
  as the only thing to do.
- **History replays as dialogue.** Learner turns go back as what they actually
  typed, not the corrected version. Prior teacher turns go back as the whole
  envelope they came from, with `heard` and `correction` paired back from the
  learner message they were about: replayed as a bare line, every prior turn is
  a worked example of the wrong contract, and a cheap model follows the
  examples over the instructions a few turns in.

Nothing in the module imports `$lib/db`; every side effect goes through the
injected `ToolContext`, same seam as the assistant. Persistence is the pages'
job, not this module's — see §6a.

## 6a. Persistence

**The events log is append-only, and so is a conversation.** Nothing is ever
edited: there is no regenerate, no retry of a stored turn, no scenario switch.
So persisting a transcript needs no merge rules beyond insert-or-ignore, and it
follows reading mode's shape exactly — a UUID in the URL, rows derived from the
log, a library page and a resumable detail page.

**The unit is the exchange**, not the turn: one learner message and the teacher
turn that answered it, written together after the reply lands. A message whose
reply failed stays in the page's `$state` and is never written, so stored
history always ends on a teacher line — which is what the turn's dialogue
replay expects to resume from. `heard` and `correction` are stored on the
learner half, because that is the bubble they belong to and the pairing the
replay demonstrates. `learner` is absent only at index 0, where the scenario's
opener seeds the transcript with a line nobody prompted.

Three events, in the house pattern (payload struct in `events.rs`, its
TypeScript generated by `pnpm core:types`, `materialize.rs` rule, `schema.rs` table,
`DERIVED_TABLES`, a `Backend` method, tests against the real in-memory store):

| Event | Payload | Rule |
|---|---|---|
| `conversationStarted` | `{ id, scenario, topic?, createdAt }` | insert-or-ignore into `conversations`, unless tombstoned |
| `turnAdded` | `{ conversationId, index, learner?, teacher }` | insert-or-ignore into `conversationTurns(conversationId, idx, learner, teacher, at)`, unless tombstoned |
| `conversationDeleted` | `{ conversationId }` | tombstone in `conversationTombstones`, delete the conversation and its turns |

Identity is `(conversationId, index)` — derived from the content, nothing
device-local — so the same exchange arriving twice is one row. A `turnAdded`
whose `conversationStarted` has not arrived yet is still inserted: sync carries
no causal order across devices, and a turn dropped for being early would never
come back. Continuing one conversation on two devices at once is an accepted
edge; insert-or-ignore keeps one.

Repositories: `addConversation(c)`, `addExchange(x)`, `getConversations()` (an
aggregate join, so a shelf row costs no transcripts), `getConversation(id)`,
`deleteConversation(id)`.

The stored shapes are structs in `crates/sapling-domain`, generated into
`$lib/types`, and the Rust calls take and return those same structs: a stored
transcript is `sendTurn`'s history as is, and a returned turn is what
`addExchange` stores. `$lib/conversation`'s `Scenario`, `TargetLine`,
`Correction`, `LearnerTurn` and `TeacherTurn` are aliases of them.

Sync comes for free: the three events travel the log like every other fact, and
the backend never reads a payload.

## 7. UI

`src/routes/converse/[id]/+page.svelte`, modeled on
`src/routes/chat/+page.svelte` — same bubble/composer/error/retry structure, the
same turn array in `$state`, loaded from and appended to the store per §6a.
Copy the patterns; only extract a shared component if a piece comes across
unchanged, and do not refactor the chat page as part of this work.
`src/routes/converse/+page.svelte` is the library and the start screen, laid out
as `/read`'s is: the start card opposite the shelf, composer first in source
order so a phone meets it before an empty shelf.

- Scenario card pinned above the transcript.
- Teacher bubbles: target text, a `SpeakButton` (`$lib/ui/SpeakButton.svelte`,
  `lang={profile.targetLanguage}`), the reading underneath when present, and the
  translation behind a tap-to-reveal.
- Learner bubbles: what they typed. When a correction came back, the changed
  spans are marked inline (from `diff.ts`) with the note shown quietly
  underneath — visible, not modal, never interrupting the flow. When the markup
  ran against the reading, the corrected sentence in the target script is shown
  under it, since that script is the thing being learned. When *no* correction
  came back, `heard` is shown in exactly the same place, through the same
  `scriptLine` snippet and with the same speaker button — so the script and its
  audio arrive on a turn they got right, not only on one they got wrong.
  Both arrive with the *next* teacher turn, so the learner's bubble updates in
  place when the reply lands.
- `add_words` calls surface as one subtle line, the same `ActionNote` treatment
  the chat page already gives them.
- Entry point: alongside the existing assistant link on the home page.

## 8. Mock mode

Node tests are always in mock mode and the whole app must stay developable
without a key, so the mock plays the model through the real loop and parser, as
the chat assistant's does: a fixed scenario, a short cycle of canned teacher
replies, a canned correction on one set turn, a canned `heard` line on another
(the two are exclusive, so they need separate turns), and — so the tool path is
genuinely exercised offline — a `term = meaning` line in the learner's message
turned into a real `add_words` call. Deterministic: same input, same reply, same
writes.

## 9. Tests

In `conversation.rs`, against a fake transport and `MemoryTools`:

- prompt building (word block capped and formatted, topic threaded through);
- both parsers: valid, null normalization, malformed-JSON fallback;
- the turn: history replay, the no-op correction becoming `heard`, the tool-less
  last round;
- the mock's correction and `heard` turns.

In TypeScript: `diff.ts`, including no-change and whole-message-rewritten, and
`index.test.ts`, the mock through the wasm build into a real in-memory store.

Green light is `pnpm check`, `pnpm test`, `pnpm format:check`, `pnpm core:test`,
`pnpm core:check`.

## 10. Scope

In, since the first slice landed: persisted transcripts and — with them, for
free — sync of conversations, both per §6a.

Out: auto-play TTS, mid-conversation scenario switching, difficulty adaptation
from conversation performance. Each is additive later; none of them changes the
shapes above.

Documentation to update on landing: `.claude/rules/assistant.md` (add
`src/lib/conversation/**` and `src/routes/converse/**` to `paths:`, plus one
bullet), and the architecture table row in `CLAUDE.md`.
