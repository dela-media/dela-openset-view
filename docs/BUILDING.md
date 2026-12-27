# Building

Needed everywhere: [Rust](https://rustup.rs) 1.97 or newer and Git. For packages also [Node.js](https://nodejs.org) 20 or newer, because the Tauri command line tool comes from there. Fetch it once with `npm install`.

```
git clone https://github.com/dela-media/dela-openset-view.git
cd dela-openset-view
```

## Quick start: the interface in a browser

No Node.js, no system libraries, no camera:

```
cargo run --release -p dela-core --example dev
```

Open http://127.0.0.1:8123 and choose "Try with the simulator". Run the command in the main folder, it reads `ui/` from there. Changes in `ui/` show after a reload; changes in `core/` need a restart. Real Lumix cameras in your Wi-Fi work here as well, USB does not.

## Checks before a pull request

```
cargo fmt --all --check
cargo clippy -p dela-core --all-targets --locked -- -D warnings
cargo test -p dela-core --release --locked
node tools/check-lang.mjs
node tools/check-docs.mjs
```

All of them at once: `npm run check`. If you changed `app/`, additionally `cargo clippy -p dela-openset-view -- -D warnings`, which needs the system libraries below.

## Computers

```
npx tauri build        # package in target/release/bundle
npx tauri dev          # start the app during development
```

- **macOS** 12 or newer: Command Line Tools (`xcode-select --install`). `build-macos.command` builds and starts the app with a double click, even without Node.js.
- **Windows** 10 or newer: Visual Studio Build Tools with "Desktop development with C++". WebView2 is part of Windows 11 and installed by the setup otherwise.
- **Linux** (Debian, Ubuntu): `sudo apt install libwebkit2gtk-4.1-dev build-essential libxdo-dev libssl-dev librsvg2-dev`. For USB see [Installation](user/installation.md#linux-experimental).

## Android

Android Studio with SDK and NDK, variables `ANDROID_HOME` and `NDK_HOME`, then:

```
rustup target add aarch64-linux-android
npx tauri android init
npx tauri icon app/icons/icon-1024.png
npx tauri android build --debug --apk --target aarch64
```

`android init` creates `app/gen/android`. It is not part of the repository.

## iPhone and iPad

A Mac with Xcode and an Apple account:

```
rustup target add aarch64-apple-ios
npx tauri ios init
npx tauri icon app/icons/icon-1024.png
npx tauri ios dev --open
```

Choose your team in Xcode and press Run. With a free account the app has to be installed again after 7 days.

## Common problems

| Message | Reason |
|---|---|
| `package … requires rustc 1.97` | `rustup update stable` |
| `webkit2gtk-4.1 was not found` | the Linux packages above are missing. For the browser version you do not need them. |
| the app window stays white after `cargo run -p dela-openset-view` | use `npx tauri dev`, or add `--features custom-protocol` |
| the browser shows nothing at port 8123 | the command was not started in the main folder |
