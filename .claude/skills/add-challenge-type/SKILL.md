---
name: add-challenge-type
description: >
  Add a new challenge plugin or a generation kind to an existing plugin.
  Use for new question/exercise types, stored challenge union members, or model wire kinds.
argument-hint: [type-or-kind]
---

# Adding a challenge type or kind

Add a **kind** when the model writes a new prompt shape for an existing type. Add a **type** only when the stored shape, screen, answer or grading really differs.

## A kind

In `crates/sapling-challenges/src/types/<type>/`:

1. `mod.rs`: the wire struct (`Deserialize + JsonSchema`) and its resolver. Clean cosmetic defects; reject anything that would make the row wrong.
2. `type.json`: the kind, with a new rank. Leave existing ranks alone. No difficulty numbers. Without lengths it counts as retired.
3. `lessons/<kind>.json`: its specs and fixtures, registered in the plugin's `LESSONS`.
4. Tests for the resolver and the fixtures.

A **local** kind has no lesson; add a builder in `local.rs` instead.

## A type

1. `crates/sapling-challenges/src/types/<type>/mod.rs`: the stored struct with a stable tag, `Screen`, `Answer`, and `ChallengePlugin` in full. `type.json`, and `lessons/` if the model writes it.
2. One tuple in `challenge_types!` in `types/mod.rs`. No other generic Rust changes.
3. `src/lib/challenges/types/<type>/<Component>.svelte`, with props `ChallengeProps<'tag'>`: draw `screen`, submit the answer, use `graded` for feedback. Shared controls go in `challenges/blocks/`.
4. One entry in `CHALLENGE_COMPONENTS` in `src/lib/challenges/types/index.ts`.
5. Tests beside the plugin and the component. The conformance suite covers every registered type; extend its samples if the shape needs it.

## Gates

`pnpm check`, `pnpm test`, `pnpm format:check`, `pnpm core:check`, `pnpm core:test`. If a golden file changes, stop: stored rows, ids, logged text and seeded order must not move.
