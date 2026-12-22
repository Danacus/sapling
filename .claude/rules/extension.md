---
paths:
  - "extension/**"
  - "src/lib/extension/**"
  - "src/routes/words/inbox/**"
  - "src/lib/ui/WordHarvest.svelte"
---

# Firefox companion

Building, loading and settings are in `docs/extension.md`.

- It **never opens the database**, and carries no wasm core and no sync. It talks to an open Sapling tab over `window.postMessage`, checking origin and source.
- The protocol (`src/lib/extension/protocol.ts`) is versioned: bump it, never extend it.
- The inbox lives only in `storage.local`, and the background script is its only writer.
- Underlines use the CSS Custom Highlight API. The page's DOM is never rewritten.
- Import leaf modules, never the `$lib/reading` or `$lib/db` index: each script must build to one self-contained file.
