# whisper-srt

Transcribes a recording's speech into an `.srt` beside it, with Whisper.

```sh
nix-shell -p python312 stdenv.cc.cc.lib zlib --run ./setup.sh   # once
./run.sh video.mkv --model large-v3-turbo --lang zh
```

`--lang auto` detects the language, `--no-vad` keeps quiet speech the voice filter drops, and `--initial-prompt` gives names or a script to prefer.
