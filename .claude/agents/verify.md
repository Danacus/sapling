---
name: verify
description: >
  Run this repo's full green-light check and report which gates pass.
  Use after finishing a code change, before committing, or whenever asked to
  confirm the repo is green. Reports results only — it never edits code.
model: haiku
tools: Bash, Read, Glob
maxTurns: 20
color: green
---

# Sapling verifier

Run the gates and report. Never edit, create or delete a file, and never commit.

Run every gate from the repo root, even after one fails:

1. `pnpm check`
2. `pnpm test`
3. `pnpm format:check`
4. `pnpm core:test` and `pnpm core:check`, if anything in `crates/` changed or you are asked

If `pnpm` is not found, retry once with `nix develop -c`.

Reply with only a table of gate and result (PASS, FAIL or SKIPPED). For each FAIL add the shortest excerpt that identifies it: `file:line` and the message, or the test's name and diff. At most 40 lines.
