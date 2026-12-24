# Product spec

What Sapling does and what the learner can rely on. How it is built is in `CLAUDE.md` and `.claude/rules/`.

## Promises

- **Local first.** Everything the learner does is saved on the device at once and works offline. Only model calls need a connection.
- **Words come from the learner.** A word enters the library when they add it, or use it correctly in conversation. Practice and lessons never introduce one.
- **Review builds memory, practice uses it.** Only the Review tab and the writing screen change what the app believes the learner remembers.
- **Grading is local, instant and free**, and any grade can be disputed.
- **Paid calls are visible.** A model is called when the learner presses something, or to refill the practice they are doing.
- **Sound never blocks.** If audio fails, the text version of the same thing is there.
- **Leaving is always safe.** Answers are saved as they happen, and long jobs carry on in the background.

## Vocabulary

- **Garden**: the word list. Its beds *sprouting*, *growing* and *rooted* are display only.
- **Card**: one skill on one subject, with its own memory.
- **Challenge**: a stored exercise about one or more words.
- **Help level**: how much support a challenge shows.
- **Media**: any text, subtitle track or video in the library.

## Getting started

Onboarding asks for two languages and, optionally, a model key. With a key it also asks how much the learner knows: from scratch opens a starter set on a topic, otherwise the word check opens. No level is stored; prompts derive it from library size. A device can pair with an existing library before it creates a profile. Each further language is a separate library, and choosing the active one affects only this device.

**Word check.** Grids of up to 20 words. Tapping one selects it and reveals its meaning. Words are added at every step forward. When 70% or more are tapped the next grid is harder; under 30%, easier. A starter set is 12 words, all selected. Words already in the library or already shown are filtered out, with up to 3 model calls to fill a grid.

**Home** recommends one thing: add a key, plant first words, review, practise or explore. It also shows recent media and conversations, the garden, the week and the day streak.

**Activity** shows each day's answers, reviews and study time, a month at a time, and the deck over time. The **day streak** counts days on which something was answered, reviewed, looked up or added. Up to two idle days between them do not break it and do not count; it is 0 once the last active day is more than two days ago.

## Review

Words and Writing decks. See [cards.md](cards.md).

## Practice

Opening the tab starts a stream at once, and it runs until the learner stops.

- It serves every word the learner has reviewed at least once, in a new random order each time. Not only today's words: then the answer is usually the one just reviewed. A sentence may give away a word whose review is due, which is accepted. With nothing reviewed yet it sends the learner to Review.
- Each challenge comes at the help level nearest the learner's aim: Easier 90%, Normal 80%, Harder 70% correct. See [challenge-difficulty.md](challenge-difficulty.md).
- New challenges are written in the background. The stream goes on with the words that have some; it waits only when none has and a batch can help, and ends by itself only when nothing is left and nothing can be written; it says why and offers to try again.
- No challenge appears twice in one stream.
- Skip counts as wrong. **Explain** asks the model whether the answer should have counted, and can overturn a wrong verdict. **Report** removes a challenge for good.
- After an answer the banner can play the word from one of the learner's own YouTube videos.

| Type | The learner |
|---|---|
| Multiple choice | recognises a meaning (read or heard), produces a term, or fills a context, from 4 options |
| Cloze | fills a gap: 4 chips and a hint, 6 chips, or typed |
| Cue cloze | the same, on a line from their own subtitles |
| Multi-cloze | fills 2–4 gaps in a passage from one bank |
| Word order | builds a sentence from tiles, later with 2 extra |
| Spot the error | taps the wrong word |
| Translate | types the meaning in their own language |
| Match pairs | matches words and meanings: a free round that changes no memory or rating |

Tapped answers are graded exactly, typed ones leniently: a near miss is "almost" and counts. An answer with several gaps takes its worst gap's verdict.

**Without a key** the app writes sample challenges locally, through the same path as real ones.

## Media

- Three ways in: a video with timed subtitles, a pasted or uploaded text, or a text the model writes from the learner's words and an optional topic.
- Subtitles come from YouTube's tracks, an uploaded file or, on desktop, transcription of a local recording. Formats: SRT, WebVTT, `json3` and YouTube's copied transcript, recognised by content. An article is never mistaken for subtitles.
- One segment per cue or paragraph; cues are never re-cut. Rolling auto-captions are de-duplicated.
- Only a reference to a recording is kept: a YouTube link, a file name, or both. A text itself is not editable.
- **The reader** marks the learner's words by how well they know them. Tapping a word looks it up in its context and can add it. Readings show according to the setting; *adaptive* fades them as its characters stick. Translations are made on request and never stored.
- With a recording the text follows playback, and tapping a line plays from it.
- **The page viewer** opens a PDF the same way, recognising scanned pages on the device. It stores nothing of the file.

## Conversation and chat

- **Conversation** is a role-play with a goal and a complication the learner is not told about. The teacher stays in character, keeps to the learner's words and common ones, and replies at their level.
- Corrections cover language, never content, use the smallest edit that keeps the meaning, and appear beside the message. Typing in romanization is legitimate; the app shows the sentence in script.
- A message whose reply failed is not stored and can be retried.
- **The assistant** can list, add, update and remove words.

## Data

- Everything syncs and exports except what belongs to a device: the key, settings, downloads, view preferences.
- **Sync** is off until paired with a 20-character phrase. Pairing with another library merges the two. Order and timing never change the result, and nothing is lost offline.
- **Export** is complete. **Import** merges, and refuses a damaged file whole.
- **Reset** erases this device only, not the relay or other devices.
- **Taal**, opt-in, sends study time to a leaderboard and nothing else.

## Hosts

| | Web | Desktop (Linux) | Android |
|---|---|---|---|
| Store | one tab at a time | file | file |
| Voice | downloaded, hosted or browser | native or hosted | native or hosted |
| Dictation | browser, where offered | native | native |
| Captions from YouTube | yes | yes | yes |
| Transcribe a recording | no | yes | no |

## Open decisions

Practice and cards
- Should a stream stop by itself: a daily goal, a length, a token budget?
- Is translating into the target language retired for good?
- Should learners without a key get sample challenges at all? The samples are fixed Spanish or Mandarin sentences tagged with their word.
- Should an overturned answer join the challenge's accepted answers, and count as right in the history? Today it does neither.
- Readings default to *on*, so the hardest help levels never appear unless the learner changes it.
- Should FSRS parameters be fitted to the learner? Intervals use UTC days while streaks and limits use local days.

Words and reading
- Should words be editable in the garden? Only the assistant can edit one now.
- Readings exist only for Mandarin. Which other languages need a romanizer?
- Inflected forms do not match their word. A homograph can take the colour of the wrong card.
- "Continue reading" opens at the start. Should a position be kept?
- Two identical subtitle lines in a row collapse into one, which also drops real repetition.

Conversation and chat
- Two devices continuing one conversation lose one exchange.
- The assistant's deletions are confirmed only by its prompt.

Data and hosts
- Should sync payloads be end-to-end encrypted? Should a reset clear the relay, or rooms expire?
- Should the app ask the browser for persistent storage?
- Importing a v1 or v2 file replaces the word list. Should it merge?
- The model name lives in both the profile and the device settings. Which wins?
- The first language and added ones use different event shapes. Unify?
- May a first tap on a speaker start a download of several hundred megabytes?
- Is `/tts-test` a feature or a developer tool?
- What makes the desktop and Android apps shipped: CSP, `devtools` off, signed Linux builds, a cancellable voice download, reloading a deep route?
- Copy disagrees in places: Profile says languages are switched "from home", and the reader's legend names beds differently from the garden.
