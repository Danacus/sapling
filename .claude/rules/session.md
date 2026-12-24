---
paths:
  - "src/routes/learn/**"
  - "crates/sapling-db/src/practice.rs"
  - "crates/sapling-challenges/src/stream.rs"
  - "crates/sapling-challenges/src/topup.rs"
  - "crates/sapling-challenges/src/pool.rs"
  - "crates/sapling-challenges/src/ratings.rs"
---

# Practice

**The core owns the session.** The page starts it, asks for the next challenge, submits what the learner did and draws what comes back: `startPractice`, `nextChallenge`, `answerChallenge`, `planRefill`, `storeRefill` (`crates/sapling-db/src/practice.rs`). TypeScript holds no list, pool, rating or seed.

- One stream until the learner stops. Leaving the tab ends it.
- Practice **reads card memory and never writes it**, and never introduces a word. It serves every word with a reviewed `read` card (`Word::is_learnt`), due or not, match rounds included. Do not narrow this to today's words: the answer is then the word just reviewed.
- Order: served least this stream, then a shuffle seeded per stream (`stream::shuffle`). **Serving and refill use this one list and one predicate.**
- Available: playable, active kind, served under 3 times, and not yet shown this stream.
- A word with nothing gives way to the next one with something, and is served once its batch lands. The stream waits only when no word has anything.
- Refill runs one batch at a time, for upcoming words with fewer than 2 available rows. A word is asked for once until something of its is served; a failed or cancelled batch gives its words back.
- Difficulty only orders and never makes a row unavailable. Rolls are seeded per stream position, so peek and pick agree. Model: `docs/challenge-difficulty.md`.
- An answer is one transaction: the result and the serve stamp. An overturn (`resultOverturned`) re-verdicts that result and nothing else.
- Every fourth early challenge is followed by a match round. It is built locally and is not pooled.
- Refill is a background task, so practice starts and continues without the network.
