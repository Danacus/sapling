# Golden fixtures

One directory per scenario pins the merge rules for every implementation of the core:

- `events.json`: the log, plus `meta` (`deviceId`, `now`, `orderFree`, `note`)
- `objects.json`, optional: content objects, stored after the log
- `expected.json`: every read, written by `pnpm golden:update`

`src/lib/db/golden.test.ts` runs them through wasm and `crates/sapling-db/tests/golden.rs` natively. Both also apply the log twice, round-trip an export, and replay in reverse when `orderFree` is set. The time zone is UTC, and model floats compare within 1e-4.

To add one, write `events.json` and run `pnpm golden:update`. Avoid ties in reads without a defined order. After a deliberate rule change the diff of `expected.json` is the review; never rebless to make a test pass.
