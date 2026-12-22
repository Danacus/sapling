---
paths:
  - "src/lib/reading/**"
  - "src/lib/ocr/**"
  - "crates/sapling-import/**"
  - "src/routes/read/**"
---

# Reading

The learner calls it **Media**, and things are "imported" or "uploaded".

- **The reader grades nothing.** A tap is a lookup; turning a page writes nothing.
- A stored text is its segments and nothing else. Colours, readings and statuses are derived when drawn.
- `$lib/reading` never imports `$lib/db`.
- Joined tokens must reproduce the input exactly. The learner's words match longest first, over the browser's segmenter.
- Lookups and translations cost money, so only a button or a tap starts one.
- The adaptive-reading roll is kept per card in a `Map` the page owns, so readings do not flicker.
- Times are milliseconds everywhere above the player.
- Study time: a span ends after 2 idle minutes, lasts at most 5, and counts from 5 seconds.

Page viewer (`/read/pdf`):

- It stores only page and zoom, per device. No file, no recognised text.
- Page text comes from the PDF's own layer, else OCR on the device: a worker in the browser, `ocr_page` on a native host.
- OCR lines scoring under 0.5 are dropped, and only words in the target's script count.
- pdf.js's CSS is injected in its own layer, and only while mounted.
