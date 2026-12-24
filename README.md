# Sapling

A language-learning app that keeps everything on your device. You collect words from what you read, watch and say, learn them as spaced-repetition cards, and practise them in exercises a language model writes about exactly those words.

- **Review**: Anki-style cards for reading, recalling and hearing a word, plus building Chinese characters from their parts, scheduled with FSRS.
- **Practice**: a continuous stream of exercises about words you have learnt, pitched at a success rate you choose and graded on the device.
- **Media**: read texts, subtitles, videos and textbook PDFs with your own words marked. Tap a word to look it up or add it.
- **Converse and chat**: role-play with corrections, and an assistant that can manage your word list.
- **Languages**: several at once, each with its own words.

There is no account. The app works offline except for model calls, which go from your browser to [OpenRouter](https://openrouter.ai) with your own key. Without a key it runs on built-in sample content. Sync between devices is optional and goes through a small relay you can host yourself.

## Develop

With Nix and direnv, `cd` into the repo; otherwise run `nix develop`. Then:

```sh
pnpm install
pnpm dev
```

```sh
pnpm check && pnpm test && pnpm format:check   # TypeScript gates
pnpm core:test && pnpm core:check              # Rust gates
```

Optional build variables:

| Variable | Purpose |
|---|---|
| `VITE_SYNC_URL` | URL of the sync Worker. Unset: no sync |
| `VITE_YOUTUBE_EMBED_URL` | Full URL of the hosted player page, needed for YouTube in the desktop and Android apps |

## Desktop and Android

```sh
nix run .                                       # the desktop app, built with Nix
nix develop .#desktop -c pnpm desktop:dev       # development window
```

Every push to `main` publishes a prerelease with an AppImage and an APK. See [docs/desktop.md](docs/desktop.md).

## Layout

| Path | Contents |
|---|---|
| `crates/` | The Rust core, model calls, sync client and native host |
| `src/` | The Svelte app |
| `worker/` | The sync relay (Cloudflare Worker) |
| `embed/` | The hosted YouTube player page |
| `extension/` | The Firefox companion |
| `tools/` | Standalone subtitle scripts |

## Documentation

- [docs/spec.md](docs/spec.md): what the app does and guarantees
- [docs/cards.md](docs/cards.md): cards, review and writing
- [docs/challenge-difficulty.md](docs/challenge-difficulty.md): how practice picks and learns difficulty
- [docs/sync.md](docs/sync.md): the log, content objects and the relay
- [docs/desktop.md](docs/desktop.md): desktop and Android runbook
- [docs/extension.md](docs/extension.md): the Firefox companion
- [CLAUDE.md](CLAUDE.md) and `.claude/rules/`: conventions and contracts per area
