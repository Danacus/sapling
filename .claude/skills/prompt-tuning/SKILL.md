---
name: prompt-tuning
description: >
  Change what the generation model writes — lesson quality, tone, difficulty,
  answerability, readings. Use when challenges come out bland, too easy or hard,
  ambiguous, mis-romanized, or otherwise wrong in *content* rather than in code,
  and when editing a promptSpec, paramsSpec, rulesSpec, correctiveSpec or
  escalationSpec in crates/sapling-challenges/src/types/<type>/lessons/, or the
  shared preamble in crates/sapling-llm/prompts/lesson.txt.
---

# Tuning the generation prompt

Fix content problems in the prompt before adding a validator. One request writes one kind, and its prompt is the shared preamble plus that kind's own specs.

| To change | Edit |
|---|---|
| A kind's fields and example | `promptSpec` in `crates/sapling-challenges/src/types/<type>/lessons/<kind>.json` |
| What its parameters mean | `paramsSpec`, same file |
| Any other rule about it | `rulesSpec`, same file, even if another kind needs the same rule |
| Its retry message | `correctiveSpec`, inside `crates/sapling-llm/prompts/lesson-corrective.txt` |
| How a dispute is explained | `escalationSpec`, inside `prompts/escalation.txt` |
| Rules for every kind | `crates/sapling-llm/prompts/lesson.txt`; it names no kind |
| Length | the kind's range in the plugin's `type.json` |
| Which kinds are written, and how many | code: `topup.rs` and `ratings.rs` in `crates/sapling-challenges/src/` |

Rules:

- Prompts are static. Learner data goes in the user message.
- The model gets a length, never a difficulty scale, an accuracy or "make it easier".
- State rules per reply. A request sees only its own words, so "across the batch" means nothing to it.
- Keep the blocks on voice, readings, answerability, item citation and size. If you cut one, say so.
- The resolver, in each plugin, drops broken rows and quietly cleans cosmetic ones. A cosmetic defect that reaches the learner is a prompt bug; a vanished challenge is a schema bug.
- A wrong reading in Mandarin is the local romanizer's, not the prompt's.

Check:

- [ ] `pnpm core:test` and `pnpm test`
- [ ] Judged on a **freshly generated** batch. Stored challenges never change, and mock fixtures do not show whether the model obeys.
