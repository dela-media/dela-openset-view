# Simulator and tests

## Without a camera

The simulator (`core/src/sim.rs`) is not a mock inside the code but a camera on the network: real HTTP, real UDP, real JPEG pictures on 127.0.0.1. The app talks to it exactly as to a Lumix. It reproduces the traps we know:

- jumps to playback after pairing and leaves out `rec` there
- ends the session after 12 s of silence
- answers a repeated `startstream` with `err_busy`
- "freezes" if it receives `recmode` while recording
- writes every broken [rule](PROTOCOL.md) into `violations`

Start it in the app with *Try with the simulator*, or in the browser:

```
cargo run --release -p dela-core --example dev      # http://127.0.0.1:8123
```

**The simulator only knows what somebody has measured.** It once delivered a field that real cameras leave out, and the tests were green while the GH6 did not connect. If a camera behaves differently, change the simulator first, watch the test fail, then fix the code.

There is no simulated USB camera on the bus. USB is tested with a fake `Transport` in `ptp.rs` and a fake `Pipe` in `usb/stream.rs`.

## Automatic tests

```
cargo test -p dela-core --release      # about two minutes
```

| Where | What |
|---|---|
| `core/tests/wifi.rs` | complete sequences with up to four simulated cameras: common recording, radio gap, refusal, busy, slow and sleeping cameras, quitting while recording |
| `core/src/safety.rs` | every rule, including answers word for word from real cameras |
| `core/src/ptp.rs` | USB sequence, formats, labels |
| `core/src/usb/stream.rs`, `hub.rs` | packing, leftovers of old connections, plugging and unplugging |
| other modules | parsers, times, CSV, translations |

Write a test like this:

```rust
let e = Engine::new(std::env::temp_dir().join("dela-my-test"));
let sims = Cameras(vec![SimCamera::start("DC-GH6", 1).unwrap()]);
sims[0].inner.lock().unwrap().asleep = true;                       // provoke the situation
call(&e, "connect", json!({ "address": sims[0].address() })).unwrap();
wait(&e, 20, |s| s["cams"][0]["status"] == "error");               // expect a result
```

Wrap cameras in `Cameras`: it checks at the end that no rule was broken.

The interface has no automatic tests yet, which would be a [good task](GOOD_FIRST_ISSUES.md).

## With a real camera

Use an empty card, keep a second battery ready, never test on a job. If a camera freezes: take out the battery briefly, stop testing, save the log.

Copy this list into your camera report:

```
Camera, firmware:
Platform, app version:
Connection: USB / Wi-Fi direct / Wi-Fi via network

[ ] is found, connects, picture is running
[ ] name, battery, time left, recording format are correct
[ ] REC and stop from the app, clip on the card is complete
[ ] ISO, iris, white balance can be changed
[ ] touch focus with continuous AF, also while recording
[ ] switch the camera off and on: comes back or can be reconnected
[ ] quit the app and start it again: camera connects again
[ ] 10 minutes of recording without a dropout
Wi-Fi:
[ ] router off for 20 seconds while recording: the recording continues
USB:
[ ] cable pulled while recording: the recording continues
Several cameras:
[ ] all start and stop together
[ ] clap in front of all cameras: offset between the clips = … frames
```

What has been confirmed so far is in [CAMERAS.md](CAMERAS.md). Still open on our own cameras:

- three cameras recording for 45 minutes: dropouts, heat, battery
- a router that disappears while recording
- offset of the clips compared with the offset in the log
- changing ISO, iris and white balance over Wi-Fi
- search for timecode with *FREE RUN*
