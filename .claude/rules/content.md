---
paths:
  - "src/lib/asr/**"
  - "src/lib/romanize/**"
  - "src/lib/tts/**"
  - "static/tts/**"
  - "static/asr/**"
  - "src/lib/text/language*"
  - "src/lib/ui/LanguagePicker.svelte"
---

# Readings, speech, dictation

- **Readings are the local romanizer's, never a model's**, not even as a fallback. Only Mandarin has one (pinyin-pro); Cantonese is excluded.
- Romanize the whole line, then slice: context decides 行 and 长. A word with no line uses its stored reading, then the romanizer on the term alone.
- Languages route by tag. An unsupported one gets no voice, never an English one.
- **Sound never blocks play.** Every speech failure is silent in play; `speechFailure()` keeps the reason and `/tts-test` shows it. WebKitGTK has no browser voice, so the downloaded one stands in there.
- The hosted voice (`tts/online.ts`) is billed per character. Its clips are cached on every host, **one bucket per model**, so a new model remakes them. The voice fixes the language: list only voices OpenRouter offers, under the language they speak.
- `static/tts/sherpa-worker.js` and `static/asr/pcm-worklet.js` are plain JS outside Vite. Keep them that way.
- The browser voice is fp32 Kokoro; int8 yields NaN in wasm.
- Dictation is input, not grading: the transcript fills the composer and the learner sends it.
- `listen` ends in exactly one `onEnd`. `dictationAvailable(lang)` is async and must run first.
- Recognition is the native host's where it covers the language, else Web Speech. The fallback is typing.
