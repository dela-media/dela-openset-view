# Releasing (maintainers)

1. **Version:** only in `Cargo.toml` (`[workspace.package]`), then `cargo check` once to update `Cargo.lock`. We use [semantic versioning](https://semver.org); before 1.0 a new middle number may break things.
2. **CHANGELOG.md:** move the entries from *Unreleased* to the new version with its date.
3. **CAMERAS.md:** up to date?
4. **Try it** with at least one real camera on macOS, over USB and Wi-Fi: connect, record, stop, reconnect, quit.
5. Commit to `main` and wait until *Check* is green.
6. **Tag:** `git tag v0.3.1 && git push origin v0.3.1`. The workflow *Build* creates packages for all platforms, installs and starts those for computers, and prepares a **draft** release with the text from `.github/release-notes.md`. If you create the release with its tag on the website instead, the packages are attached to it.
7. Download the packages, start at least one of them, write the notes, publish the draft.

The workflow also attaches `THIRD-PARTY-LICENSES.txt`, made by `node tools/third-party.mjs`. It has to accompany the packages, because they contain the libraries.

## Signing

Packages are not signed with paid certificates yet. macOS and Windows therefore warn at the first start, see [Installation](user/installation.md). The Android package is signed with a test key and cannot be published in a store.

## App stores

[NOTICE](../NOTICE) contains an additional permission for app stores, because their terms and the GPL do not fit together otherwise. The complete source code has to stay public.
