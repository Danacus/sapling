# hardsub-ocr

Reads burnt-in subtitles off a video into an `.srt`, with PaddleOCR. Look for a real subtitle track first (`ffprobe`, `yt-dlp --list-subs`).

```sh
nix-shell -p python312 stdenv.cc.cc.lib zlib libGL glib --run ./setup.sh   # once
./run.sh video.mp4 --lang ch --band 0.25                                   # band: the bottom share of the picture to read
```

- Always go through `run.sh`; it sets the library path.
- If an AV1 video fails to decode, transcode it to H.264 first.
- oneDNN is off because it crashes some models. `--onednn` turns it on.
