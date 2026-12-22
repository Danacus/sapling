---
paths:
  - "src/lib/media/**"
  - "embed/**"
  - "crates/sapling-captions/**"
  - "crates/sapling-media/**"
---

# Players and captions

- Everything plays through one `Player` interface: a `<video>`, YouTube's iframe, or on a native host the hosted page in a frame. Callers never learn which.
- Only a reference is stored: a YouTube id or a file's name. A file must be picked again in each tab.
- A failed player leaves the text readable.
- YouTube refuses a player on `tauri://localhost`, so native hosts frame `embed/`, on **its own origin, never in `static/`**. It must stay frameable by anything.
- `embed/` imports the app's own `youtubePlayer`. The frame protocol is versioned: bump it, never extend it.
- YouTube answers the caption request with 403 unless the `Origin` is absent, its own or `null`. The browser therefore uses a sandboxed iframe that fetches only from YouTube's hosts; native hosts use HTTP directly.
- Captions come back as raw `json3`; `sapling-import` parses them.
- Transcribing a recording is desktop only: audio and frames come from GStreamer, not the webview.
