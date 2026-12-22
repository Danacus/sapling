---
paths:
  - "src/lib/llm/**"
  - "crates/sapling-llm/**"
  - "crates/sapling-challenges/src/types/**/lessons/**"
  - "crates/sapling-challenges/src/generation.rs"
  - "src/routes/explore/check/**"
---

# Model calls

- A model call is a use case: it takes an intent, reads what it needs from the core, calls the model and stores the result. The page passes ids and typed input, never word lists.
- It reaches the core only through the `Store` handle, by `Backend` method name. The API key travels in the endpoint of the call and never reaches the store.
- Nothing is stored until the reply parses. A failure is an `LlmError`; an abort rejects with the signal's reason.
- The model writes content, never presentation, and never introduces a word: a lesson is about words the learner already has.
- One request covers one kind. Prompts are static data: `crates/sapling-llm/prompts/` and each plugin's `lessons/`. Learner data goes in the user message.
- A bad reply gets one corrective retry. After that the request is dropped and counted, and the rest of the batch stands.
- Never take a reading from the model where a local romanizer exists.
- Lists of words to avoid are hints. Filter the reply.
- Mock mode sends fixtures through the real parser; node tests use it. Rust tests fake the transport and keep the store real (`testing.rs`).

To change what it writes, use the `prompt-tuning` skill.
