## What and why

## Checked

- [ ] `cargo fmt`, `cargo clippy`, `cargo test -p dela-core --release` and `node tools/check-lang.mjs` pass
- [ ] Line under *Unreleased* in `CHANGELOG.md`, documentation updated
- [ ] Commits are signed off (`git commit -s`)
- [ ] Tried on a real camera (model, platform, connection):

## Camera safety

- [ ] No new request to a camera, **or** it goes through `core/src/safety.rs` and the measurement is in the protocol documentation
