# Challenge difficulty

Practice picks challenges by the chance the learner gets them right, aiming at 90% (Easier), 80% (Normal) or 70% (Harder). The numbers are in `crates/sapling-challenges/data/model.json`, the model in `ratings.rs`, serving in `stream.rs`, refill in `topup.rs`, and the stored ratings in `crates/sapling-db/src/learned.rs`.

## Model

```
chance = sigmoid(word − challenge − slope × (length − middle length))
word   = scale × ln(1 + stability) + base
```

- **Word**: the FSRS stability of the card the kind exercises (`recall` for typed translation, `read` for the rest), or of `read` until that card has a review. A challenge on several words uses their average.
- **Challenge**: one rating per kind and help level. Every kind starts equal.
- **Slope**: one per kind. A row is judged at the length it was asked for.
- Every rating has a margin. An answer moves it by how surprising it was, and shrinks the margin. A challenge rating's margin widens again with idle days.
- An answer counts 1 for right, 0.5 for almost, 0 for wrong. An overturned one counts as its new verdict.

## Serving and refill

Each challenge rating is rolled once inside its margin, and the available option nearest the target wins. An unsure rating rolls wide and so gets tried now and then; that is the only exploration. Rolls are seeded by stream position.

Refill uses the same roll. A word with fewer than two available rows gets the two kinds nearest the target, written at the middle of their length range. The model is told a length, never a difficulty.

A cue cloze is cut on the device from the learner's own subtitles. If a word has no usable line, the nearest kind the model writes takes its place.

## Derived data

Ratings are folded from the logged answers in `(at, id)` order, each against the card's memory just before it. Anything older than the newest answer makes the fold replay. Changing the model or a starting value needs a bump of `DERIVED_SCHEMA_VERSION`; stored challenges never change.

## Calibrating

```sh
cargo run -p sapling-challenges --bin calibrate -- export.json [--profile ID] [--search]
cargo run --release -p sapling-challenges --bin calibrate -- --simulated [--scenario base|trap|growth|new-kind|all] [--seeds N]
```

The first replays a profile export, predicts each answer before learning from it, and reports log loss, Brier score and calibration bands. `--search` tries other starting values and only prints them. The second practises a simulated learner whose true numbers are known.
