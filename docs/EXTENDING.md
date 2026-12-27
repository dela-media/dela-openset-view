# Extending the app

Recipes for the most common changes. The [rules for contributions](../CONTRIBUTING.md) apply to all of them.

## Support another Lumix

Most models should connect without a change. So first try, then report.

1. Connect it and go through the [list for real cameras](TESTING.md#with-a-real-camera).
2. If something fails, save the log. It contains the camera's answers word for word.
3. Teach the **simulator** the new behavior (`core/src/sim.rs`) and write a test that fails.
4. Fix `wifi.rs` or `ptp.rs`. Decide by what the camera *says*, not by its model name, wherever possible.
5. Add a row to [CAMERAS.md](CAMERAS.md) and what you measured to the protocol page.

An unknown recording format shows up as "format 29" or stays empty. The log has the raw row; add the class in `movie_format` or the number in `KNOWN`.

## Add a camera setting

Example: exposure compensation.

1. **Measure** how the camera reports and accepts it, see [the template](PROTOCOL.md#changing-a-rule-or-adding-a-command).
2. **Allow it** in `safety.rs`: `usb_allowed` for USB, `WifiGuard::check` for Wi-Fi. Extend the tests there.
3. **USB:** a row in `PROPS` and labels in `label` (`ptp.rs`). **Wi-Fi:** a row in `KEYS` and a branch in `describe_setting` (`wifi.rs`).
4. **Simulator:** a start value in `SimCamera::start`.
5. **Interface:** a row in `KEYS` (`ui/app.js`). The list appears on its own for cameras that report the value.
6. **Name** in `Engine::dispatch` under `set`, for error messages. Translation in `ui/lang/`.

## Add a picture tool

The whole picture is drawn by one shader in `ui/gl.js`.

1. Add a `uniform` and the calculation in `FS`. `raw` is the signal from the camera, `c` the color on its way to the screen.
2. Set the uniform in `View.draw`.
3. Add the setting to `prefs` and to `s` in `frame()` (`ui/app.js`).
4. Add a button in `ui/index.html` with `data-tool="…"`. Switching and remembering then work on their own.
5. For false color also the legend (`STOPS`, `IRE`).

Tools for more than the display, such as scopes, read the small picture from `View.measure`, see `ui/scopes.js`.

## Add a language

1. Copy `ui/lang/de.json` to `ui/lang/<code>.json` and translate the right-hand side. Keep `{placeholders}`.
2. `core/src/i18n.rs`: a line in `CATALOGS`. If your language writes 29,97 with a comma, extend `decimal`.
3. `ui/i18n.js`: a line in `LANGS`.
4. `app/Info.plist`: a line in `CFBundleLocalizations`.
5. `node tools/check-lang.mjs` reports what is missing.

New texts in the code are English: `tr!("Camera not found")` in Rust, `t('Camera not found')` in JavaScript, with `{name}` for values.

## Add a USB platform

Provide something that implements `usb::hub::Session` (send one operation, close), a function that lists what is plugged in, and call `hub::start` in `usb/mod.rs`. If the system gives you raw bulk pipes, implement `usb::stream::Pipe` and use `Direct`. `usb/bulk.rs` and `usb/wpd.rs` are examples of both ways.

## Add another maker

The aim is several makers in one Multiview. Today the core assumes Lumix in several places, so there is a preparatory step, see [ROADMAP.md](ROADMAP.md#example-sony-alpha-and-fx). What every driver will have to provide is already visible:

| Task | Today for Lumix |
|---|---|
| find cameras | `wifi::discover`, `usb::start` |
| run a connection in its own thread until `Camera::stopping` | `wifi::run`, `ptp::run` |
| deliver pictures | `Camera::push_frame` with JPEG |
| report state, format, values | `Camera::set_status`, `set_rec`, `put_setting`, `State::format` |
| carry out commands and answer each one | `Cmd` |
| a list of what may be sent | `safety.rs` |
| a simulated camera with the maker's bad habits | `sim.rs` |

A driver written against these calls will need little change later.

## Use the core in a program of your own

`dela-core` has no interface and knows nothing about Tauri:

```rust
let engine = dela_core::Engine::new("data".into());
dela_core::usb::start(engine.clone());
engine.dispatch("connect", &serde_json::json!({ "address": "192.168.1.20" }))?;
// …
engine.shutdown();   // never forget: releases the cameras
```

All commands are in [API.md](API.md). The license then applies to your program as a whole when you pass it on.
