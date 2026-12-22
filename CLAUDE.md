# CLAUDE.md

**Sapling** is a local-first language-learning app: a static SPA over a Rust core and an on-device SQLite log. The package is still called `language-learning`.

## Principle

**The backend holds everything; the frontend sends intents and draws the answer.**

- Rust is an application API, not a data API. Decisions, folds and session state live in the core.
- A call takes ids and what the learner typed or tapped, never data the core already has. It returns only what a screen draws. A screen needs one read, not several joined in TypeScript.
- Model calls are Rust use cases over the core ("write a text on this topic", "send this turn of conversation X", "top up the pool"): Rust reads what it needs through one store handle, calls the model through the injected transport and stores the result. That layer runs in the window's wasm, because `fetch` and the API key are there.
- TypeScript draws, owns the browser engines (audio, players, OCR, pdf.js, romanizer, word segmentation, handwriting) and runs the tasks.

## Commands

direnv loads the flake (Node 22, pnpm, Rust). Use `nix develop -c` only when it has not.

```sh
pnpm dev                  # dev server
pnpm build                # static build -> build/
pnpm check                # wasm + types, svelte-check, tsc for worker, embed and extension
pnpm test [file]          # vitest
pnpm golden:update        # rebless the golden fixtures after a deliberate rule change
pnpm core:test            # cargo test
pnpm core:check           # clippy -D warnings + cargo fmt --check
pnpm core:wasm            # core -> src/lib/db/wasm/       (gitignored; run by dev/build/check/test)
pnpm core:types           # Rust types -> src/lib/db/generated/  (gitignored; same)
pnpm format[:check]       # prettier
pnpm sync:dev|deploy      # sync Worker
pnpm embed:dev|build      # hosted YouTube page
pnpm extension:dev|build  # Firefox companion
nix develop .#desktop -c pnpm desktop:dev|build|check   # Tauri host
```

Desktop packages, the AppImage and the APK: `docs/desktop.md`. Scoring the difficulty model: `docs/challenge-difficulty.md`.

## Working rules

- **Never use a git worktree.** Work on `main` or a branch off it, in this checkout. Worktrees branch from `origin/main` and miss unpushed work.
- Prefer `Edit`/`Write` over `sed` and heredocs: rules load on `Read`, prettier runs on edit. Never hand-align code.
- `pnpm` only. An undecided build script in `pnpm-workspace.yaml` fails CI.
- Flakes see only files that are `git add`ed. Never run `nix build` as a routine check.
- Comments are sparse: a line or two, only for a why the code cannot show.
- Investigation notes and measurements go in the commit message. `docs/` holds contracts and runbooks only.
- `.claude/rules/*.md` are the contracts per area and load by path. Change them in the same change as the code.
- Agents: `locate` (find things), `verify` (run the gates), `build` (implement a scoped slice). An agent with an explicit `tools:` list loses `Skill` unless it is listed.
- Skills: `add-challenge-type`, `add-assistant-tool`, `prompt-tuning`, `gotchas` (read it when a failure makes no sense).

## Architecture

SvelteKit 2, Svelte 5 with runes forced, `adapter-static`, `ssr=false`. There is no `svelte.config.js`; Kit and vitest are configured in `vite.config.ts`. An append-only event log is the truth, and every other table is derived from it, identically whatever order events arrive in.

| Area | What it is | Rule |
|---|---|---|
| `crates/sapling-{domain,db,srs,challenges,import}` | Events, store, merge rules, FSRS, challenges, text import | `core.md`, `data.md` |
| `crates/sapling-{protocol,wasm}` | The method tables, their generated TypeScript, the wasm build | `core.md` |
| `src/lib/db/` | The client of the core; the only store access | `data.md` |
| `crates/sapling-domain/src/cards/`, `/review`, `/write` | Memory. Only Review and the writing screen grade cards | `cards.md` |
| `crates/sapling-db/src/practice.rs`, `/learn` | Practice: one stream until the learner stops; never grades a card | `session.md` |
| `crates/sapling-challenges`, `src/lib/challenges/` | Challenge plugins: Rust decides, a Svelte component draws | `challenges.md` |
| `crates/sapling-llm`, `src/lib/llm/` | Model calls. The model writes content, never presentation | `llm.md` |
| `sapling-llm`'s `chat.rs`, `tools.rs`, `conversation.rs`; `/chat`, `/converse` | Chat with tools; role-play | `assistant.md` |
| `src/lib/reading/`, `src/lib/ocr/`, `/read` | Media library, reader, page viewer. Grades nothing | `reading.md` |
| `src/lib/media/`, `embed/`, `crates/sapling-captions` | Players, captions, clips | `media.md` |
| `src/lib/{romanize,tts,asr}/` | Readings, speech out, dictation in | `content.md` |
| `src/lib/tasks/` | Every long job, its status and cancellation | `tasks.md` |
| `src/lib/remotes/`, `crates/sapling-{sync,taal}`, `worker/` | Sync through a relay that never merges; the Taal leaderboard | `core.md`, `docs/sync.md` |
| `extension/` | Firefox companion; talks to an open tab, never the database | `extension.md` |
| `crates/sapling-{desktop,store,speech,ocr,models,media}` | The Tauri host: desktop and Android | `desktop.md` |
| `src/app.css`, routes | Phone first, two breakpoints | `layout.md` |
| `static/`, CI | Pages, Worker, embed, releases | `deploy.md` |

Every area is a registry with one module per member, and a forgotten registration fails a gate. What the app should do is `docs/spec.md`.

## Testing

Vitest in the node environment, `src/**/*.test.ts`: no network, no browser APIs, always mock mode, against the real core over in-memory SQLite. The golden fixtures in `src/lib/db/fixtures/` pin the merge rules for both `cargo test` and vitest. Before handing work over: `pnpm check`, `pnpm test`, `pnpm format:check`, plus `pnpm core:test` and `pnpm core:check` when Rust changed.

Automated browser and app runs must be silent. Chromium takes `--mute-audio`; a headless Firefox profile needs `media.webspeech.synth.enabled=false` and `media.volume_scale="0.0"` in its `user.js`.
