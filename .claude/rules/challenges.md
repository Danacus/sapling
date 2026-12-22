---
paths:
  - "crates/sapling-challenges/**"
  - "src/lib/challenges/**"
  - "src/routes/learn/**"
---

# Challenges

**Rust decides, TypeScript draws.**

- A type is one plugin, `crates/sapling-challenges/src/types/<type>/`: `mod.rs`, `type.json`, `lessons/*.json`. It owns the stored row, screen, answer, grading, feedback, help levels and generation.
- Its component is `src/lib/challenges/types/<type>/`, registered in `CHALLENGE_COMPONENTS`. A missing one fails `pnpm check`.
- A component renders a typed `screen` and submits a typed answer. It never grades, writes or reads the store.
- Generic code never names a type. Shared controls live in `challenges/blocks/`.
- A **kind** is a shape the model writes for a type. One without lengths is retired: still readable, never written or served. A `local` kind (cue-cloze) is built on the device from the learner's subtitles.
- **Stable forever:** type tags, kind ids and ranks, help-level ids, logged answer text. Stored fields are additive and optional.
- A row carries everything any help level needs. Serving hides, never invents, and keeps stored option order.
- A row that fails its shape check when written is dropped. An unreadable stored row is kept and never served.
- Sound never blocks: failed audio falls back to the text.
- `ClipStage` is the only block that plays a recording.

To add one, use the `add-challenge-type` skill.
