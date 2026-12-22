---
paths:
  - "src/lib/tasks/**"
  - "src/lib/ui/TaskTray.svelte"
  - "src/lib/ui/TaskLedger.svelte"
---

# Tasks

- Every long job is a task. **The runner owns status, progress and cancellation; a page never copies them.**
- A kind is a module in `kinds/` plus one registry line. An unlisted kind fails `pnpm check` where it is started.
- `startTask(kind, input, onDone?)` returns the task's id; `onDone` gets the result, also after a Retry.
- Kinds that must not overlap are serial: their tasks queue. Different kinds run side by side.
- Retry runs the same task again under the same id.
- Tasks live in memory; a reload forgets them, so a kind must be safe to run again.
- Nothing a task calls may import `$lib/tasks`.
