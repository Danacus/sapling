---
paths:
  - "src/app.css"
  - "src/lib/ui/**"
  - "src/routes/**/+page.svelte"
  - "src/routes/+layout.svelte"
---

# Layout

- Phone first. **Exactly two breakpoints, 48rem and 72rem, always `min-width`.**
- Width buys a second column, a wider gutter or density, **never a longer line of prose**. Recordings and page images are the exception.
- A page is `.shell` plus at most one width modifier. Columns come from `.spread`, `.spread-full`, or `.spread-flow` with `use:balanceColumns`.
- In a page's own styles, never set `max-width` or the `padding` shorthand on `.shell`; they beat the global rule at every width. Set `padding-block`.
- Grid tracks that hold text are `minmax(0, 1fr)`.
- Every route needs a way back to a fixed parent, never `history.back()`: a `PageHeader` with `back`, or a `BackLink`. The primary destinations are the exceptions, listed in `src/routes/back-link.test.ts`, which enforces it.
- Compose pages from `$lib/ui`: `load()` with `Loaded`, `Action` with `InlineStatus`, `PageHeader`, `SectionCard`, `CardHead`, `Chips`, `SwitchRow`, `Icon`. A page does not redeclare a class or a focus rule that `app.css` has.
- Stacking: navigation, sheets and the feedback banner 20, task tray 25, word popover 40.
- A word card is a popover from 48rem and a sheet below.

# Identity

The app is a garden, by day in the light theme and by night in the dark one.

- **`Meadow` is the one illustration.** It draws the learner's real counts, and adding a word never moves a plant (`meadow.ts`). Home has it, and the Garden page puts its bare sky over the beds; do not decorate other pages with it.
- **The Garden page is one plant per word** (`words/plot.ts`). A word keeps its flower, and becomes a tree at 60 days of stability; its `read` card also sets the bed, the height, the droop (due) and the snail (leech). What is drawn outdoors takes its colours from `.scenery`.
- Colour has jobs: green grows and is right, `--accent` (blossom) is new, `--warn` (pollen) is a streak or a notice, `--sky` is picked or focused. A choice never wears green or red before it is graded. Tints are the `-soft` tokens; no gradients, no washes.
- `--leaf` is the shape of the brand: icon badges (`.leaf`), the navigation's marker, the vine, the petals. Cards and controls keep the plain radii.
- `--font` is Andika, because it has every pinyin tone mark, Vietnamese and Cyrillic; check that before changing it. `--font-display` is for titles, big numbers and prompts.
- Labels are sentence case, never tracked-out capitals. An eyebrow says something the title does not, or is left out. Dashes mean an empty slot to fill.
- Motion shows what an action did: a card turns over, the vine gains a leaf, a page slides the way it lies in the navigation (`destinations.ts`). Do not add entrances to every card. Everything stops under `prefers-reduced-motion`; JS durations go through `motionMs`.
