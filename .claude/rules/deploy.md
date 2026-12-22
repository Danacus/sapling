---
paths:
  - "static/**"
  - "src/service-worker.ts"
  - "vite.config.ts"
  - "worker/**"
  - "wrangler.jsonc"
  - "embed/**"
  - ".github/workflows/**"
---

# Deploying

`.github/workflows/deploy.yml` builds and deploys the app and the embed page as two Cloudflare Pages projects; Pages' own git integration is off. The Worker (`sapling-sync`) deploys separately, with `pnpm sync:deploy` or Workers Builds.

- **A missing `/_app/immutable/*` file must be a 404**, never the SPA shell: a cached 200 poisons that URL for a year. See `static/_redirects`.
- No COOP/COEP, which would block the YouTube frame. No CSP; one would need `youtube.com` in `script-src`, `youtube-nocookie.com` in `frame-src` and `i.ytimg.com` in `img-src`.
- The embed page sends no `X-Frame-Options` and no `frame-ancestors`.
- The Worker orders and relays. It never merges or reads a payload, and imports nothing from outside `worker/`.
- `worker/phrase.ts` must agree with `crates/sapling-sync/src/phrase.rs`; `crates/sapling-sync/fixtures/phrases.json` tests both. If they drift, two devices land in different rooms.

Repository variables: `CLOUDFLARE_PAGES_PROJECT`, `CLOUDFLARE_PAGES_EMBED_PROJECT`, `VITE_SYNC_URL`, `VITE_YOUTUBE_EMBED_URL`. Secrets: `CLOUDFLARE_API_TOKEN`, `CLOUDFLARE_ACCOUNT_ID`, and the four `ANDROID_*` in `docs/desktop.md`.
