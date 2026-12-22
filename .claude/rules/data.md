---
paths:
  - "src/lib/db/**"
  - "src/lib/srs/**"
  - "src/lib/types.ts"
---

# Data

- `events` is the log. Everything else is a read model the core derives; the UI never reads `events`.
- A screen is one read. `home` and `activity` (`crates/sapling-db/src/screens.rs`) answer whole screens; the page adds words, links and dates.
- Repositories are the only store access, and the window never speaks SQL. `Backend` is generated from Rust into `src/lib/db/generated/`.
- The browser store is SQLite-WASM in OPFS, held by **one tab at a time**. A second tab fails to boot with "Sapling is already open in another tab."
- `db/client.ts` runs every argument through `toPlain()`. Bypass it and a `$state` proxy throws `DataCloneError`.
- The API key and preferences are `localStorage` (`ll.*`), never in the store or an export.
- No FSRS in TypeScript: words arrive with their `cards` view. `isCardDue` (`due <= now`) is the one comparison made here. **Strength is display only.**
- Stored challenges gain **optional fields only**; old rows must parse forever.
- A text's body is an immutable content object named by its hash (`docs/sync.md`). A text whose object has not arrived is returned by no read.
- Exports are version 4: `{version, exportedAt, events, objects}`. An import checks every hash and refuses the whole file on one mismatch. Importing v3 or v4 merges; v1 and v2 replace the word list.
- `resetData` clears events and objects on this device only. The device id survives it.
- Golden fixtures: `src/lib/db/fixtures/README.md`. The diff of `pnpm golden:update` is the review.
