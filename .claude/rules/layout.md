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
