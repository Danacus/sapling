---
paths:
  - "crates/sapling-domain/**"
  - "crates/sapling-challenges/**"
  - "crates/sapling-db/**"
  - "crates/sapling-import/**"
  - "crates/sapling-llm/**"
  - "crates/sapling-protocol/**"
  - "crates/sapling-srs/**"
  - "crates/sapling-sync/**"
  - "crates/sapling-taal/**"
  - "crates/sapling-wasm/**"
  - "crates/sapling-store/**"
  - "Cargo.toml"
  - "src/lib/db/host.ts"
  - "src/lib/db/sqlite.worker.ts"
  - "src/lib/db/backend.testing.ts"
  - "src/lib/db/window-core.ts"
  - "src/lib/llm/core.ts"
  - "src/lib/sync/**"
  - "src/lib/taal/**"
  - "src/lib/remotes/**"
---

# The Rust core

An application API: intents in, what a screen draws out. If TypeScript would join two reads or pass back something the core gave it, add or widen a method instead.

## Crates

- `domain`: events, types, card templates, content hashes. No SQL.
- `srs`: the card state machine over the `fsrs` crate. The only FSRS.
- `challenges`: plugins, grading, difficulty, serving and refill. No SQL, no model call. `research/` is outside the wasm build.
- `import`: a pasted or uploaded text into segments. Pure.
- `db`: schema, merge rules and every `Backend` method over the `Sql` trait. **It never opens a database**, and takes its clock, calendar and ids from the host.
- `protocol`: the `backend!` table for the core, and a `calls!` table each for `llm`, `challenges`, `sync`, `captions` and `taal`. One entry generates the dispatch and the TypeScript.
- `llm`, `sync`, `taal`, `captions`: over an injected HTTP transport. The first three reach the core through `domain`'s `Store` trait: one `call(method, args)`, which a host lends once (`callStore` in `src/lib/db/backend.ts`). Every sync and Taal failure is an outcome value.
- `store`: the native host over rusqlite, and the only crate that uses it.

## Adding a method

One `backend!` entry, the `Core` method in its area's module (`profiles`, `items`, `texts`, `study`, …), and a forward in `src/lib/db/repositories.ts`. Arguments after `;` are optional, and `null` counts as absent. A missing row is `undefined`.

## Merge rules

- A materializer is total, applies an event once by id, and gives the same rows in any arrival order. Last-writer-wins is by `(at, device, event id)`.
- **Changing a fold, a model or a starting value: bump `DERIVED_SCHEMA_VERSION`** (`crates/sapling-db/src/schema.rs`). Every device rebuilds from its log.
- An event this build cannot read is kept, pushed and exported verbatim, just not materialised.
- A new payload field must be named in the struct, or serde drops it: `#[serde(default, deserialize_with = "absent_or", skip_serializing_if = …)]`, and a case in the test that `parse_event(raw) == raw`. An explicit `null` is a parse error.
- Keep `serde_json`'s `float_roundtrip` and `preserve_order`: number formatting is part of a legacy review's identity.

## Boundaries

- TypeScript types come from Rust (`ts_rs::TS`, `pnpm core:types`). Change the struct, never the output.
- `Core` is `!Send`. It runs in the SQLite Worker, practice and grading included; `llm`, `sync`, `taal`, `captions` and the two display facts in `challenges` run in the window's wasm.
- `sapling-db` tests against real SQLite live in `tests/`. Goldens run natively and through wasm; model floats compare within 1e-4.

## Remotes

- Pages call `syncRemotes()` and never name a service. It is single-flight and runs pullers first.
- Push stamps and the pull cursor belong to one room. Pairing with another clears both.
- Taal is send-only: idempotent totals behind a watermark. A 403 is shown, never latched.
