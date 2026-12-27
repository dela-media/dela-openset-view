# Architecture

One core in Rust that knows everything about cameras, one interface in plain web technology, and a thin shell around them for each platform.

```mermaid
flowchart LR
  UI["ui/<br>HTML, CSS, JS, WebGL 2"] -->|"dispatch(cmd, args)"| E["engine.rs<br>cameras, takes, log"]
  E -->|Cmd| W["one worker thread<br>per camera"]
  W --> WF["wifi.rs<br>cam.cgi, UDP picture"]
  W --> P["ptp.rs<br>USB commands"]
  WF --> S["safety.rs"]
  P --> S
  S --> H["http.rs"] --> C1["Lumix over Wi-Fi"]
  S --> T["usb/ (Transport)"] --> C2["Lumix over USB"]
  WF -.newest frame.-> CAM["camera.rs<br>state and frame"]
  P -.newest frame.-> CAM
  CAM -.JPEG.-> UI
```

## Where is what

```
core/                 everything about cameras, without any interface (Rust)
  src/engine.rs       all cameras, common recording, logs. dispatch() is the only way in
  src/camera.rs       state of one camera, newest frame, frame statistics, command types
  src/safety.rs       decides whether a request may be sent to a camera
  src/wifi.rs         Lumix over Wi-Fi: search, pairing, commands, live view
  src/http.rs         tiny HTTP client with a hard deadline
  src/ptp.rs          Lumix over USB: what is said to the camera
  src/usb/            how it gets there, one way per platform
  src/sim.rs          simulated cameras that also behave badly
  src/power.rs        keeps the computer from slowing the app down or falling asleep
  src/i18n.rs         translations
  examples/dev.rs     development server: the interface in a browser
  tests/wifi.rs       the real Wi-Fi code against simulated cameras
app/                  Tauri 2 shell: window, folders, orderly goodbye
  android-usb/        Android only: permission and opening of USB cameras (Kotlin)
ui/                   the interface, no framework, no build step
  app.js              state, tiles, recording, comparison, controls
  api.js              connection to the core: Tauri in the app, HTTP during development
  gl.js               picture tools as one WebGL shader
  scopes.js, lut.js   scopes, .cube reader, built-in LUT
  i18n.js, lang/      translations, shared with the core
packaging/            udev rule for Linux
tools/                check of translations, licenses of dependencies
```

## What happens when somebody presses REC

1. `ui/app.js` calls `api('rec', { ids: [1, 2], on: true })`.
2. `Engine::rec` chooses a moment 250 ms ahead and sends `Cmd::Rec { at }` to the worker of every camera.
3. Every worker sleeps until that moment and sends its command: `video_recstart` over Wi-Fi, `0x940C` over USB. All of them pass `safety.rs`.
4. The worker notes when the camera acknowledged and then asks until the camera **reports** that it is recording (at most 4 s). Only that counts as success.
5. The engine writes a take with all times and returns one result per camera.
6. The interface shows who is recording and how far apart the acknowledgements were.

The offset is that of the acknowledgements. How it relates to the first recorded frame differs between models and has not been measured yet.

## How a picture gets on the screen

1. The worker receives a JPEG: over USB on request (`0x9706`), over Wi-Fi as UDP packets the camera pushes.
2. `Camera::push_frame` replaces the stored frame. There is no queue: whoever is slow gets the newest picture, never an old one.
3. Every tile in the interface asks with `frame { after: <last number> }`. The core answers as soon as there is a newer frame, at the latest after 700 ms.
4. The browser decodes the JPEG, `gl.js` draws it with LUT, false color, peaking and zebra in one pass. About eleven times a second a 320×180 version is read back for the scope.

State is separate from pictures: the interface asks for `status` every 400 ms.

## Threads

| Thread | Task |
|---|---|
| one per camera | connection, commands and status, strictly one after the other |
| one more per Wi-Fi camera | receives the UDP picture |
| USB search | watches what is plugged in |
| calls from the interface | wait for answers, never on the main thread |

A camera ends when `Camera::stop` is set: the worker finishes its current request, says goodbye and closes the session. `Engine::shutdown` waits up to 8 s for all of them. This matters, see rules 6 and 8 in [PROTOCOL.md](PROTOCOL.md).

## States of a camera

```mermaid
stateDiagram-v2
  [*] --> connecting
  connecting --> ready
  connecting --> error
  ready --> silent: no answer
  silent --> ready: answers again
  ready --> locked: err_busy
  locked --> ready: person has checked, unlock
  silent --> error: USB gone or session lost
  ready --> off: disconnected
  error --> [*]
  off --> [*]
```

Commands are only accepted in `ready`. In `silent` nothing is repeated and nothing is paired again, because the camera may be recording.

## USB per platform

| Platform | Way | File |
|---|---|---|
| macOS | ImageCaptureCore, from the second Lumix on raw USB | `usb/apple.rs`, `usb/bulk.rs` |
| iPadOS, iOS | ImageCaptureCore | `usb/apple.rs` |
| Windows | Windows Portable Devices, or raw USB if WinUSB is installed | `usb/wpd.rs`, `usb/bulk.rs` |
| Linux | raw USB | `usb/bulk.rs` |
| Android | raw USB on a connection opened by Android | `usb/android.rs`, `usb/bulk.rs` |

Each of them only provides `ptp::Transport`: send one operation, return code and data. What is said to the camera is the same everywhere. `usb/stream.rs` packs PTP into raw USB transfers. `usb/hub.rs` keeps one connection per camera on all platforms except Apple's, where the system reports cameras itself.

Why macOS needs two ways: Apple builds the device id from the first 16 characters of the serial number. On Lumix they are all zero, so macOS reports several cameras as one. The app connects the others directly.

## Principles

- **The camera comes first.** One request at a time per camera. Nothing is repeated on its own that could endanger a recording.
- **Every request passes `safety.rs`.** Do not build a second way to the camera.
- **Believe the camera, not the command.** Success is what the status says afterwards.
- **The picture never waits.** Over USB, status queries are squeezed in one by one between two frames.
- **Say what to do.** An error message names the cause and the next step for the person at the camera.
- **Nothing leaves the network of the set.** No telemetry, no fonts or scripts from outside.
- **Few dependencies.** The interface has none at all.

## Why these technologies

| Decision | Reason |
|---|---|
| Rust core | one code base for five systems, direct access to USB, no pauses |
| Tauri 2 | uses the browser of the system, small packages, desktop and mobile |
| Web interface without a framework | anybody can read and change it, nothing to build, no updates to chase |
| WebGL 2 | LUT and false color in real time on every device |
| English text as translation key | the code stays readable, a missing translation is still understandable |

## Idea: several people watching

One phone at every camera, directors' monitors that see all of them. A Lumix accepts only one session, so the device at the camera has to pass on picture and commands: hardware H.264 over WebRTC, commands back through the same device. Not started, see [ROADMAP.md](ROADMAP.md).
