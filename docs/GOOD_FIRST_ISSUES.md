# First tasks

Small, self-contained tasks to get to know the project. Say in an issue that you are working on one, so that nobody does it twice.

## Without programming

- **Camera report** for a model or platform that is missing in [CAMERAS.md](CAMERAS.md)
- **Follow the instructions** in [docs/user](user/) step by step and report every place where you got stuck
- **Menu names** of your camera, if they differ from the ones in our instructions
- **Translate** the interface, see [the recipe](EXTENDING.md#add-a-language)
- **Measure the start offset:** clap in front of two or three cameras and compare the clips with the log

## Interface (JavaScript, no camera needed)

| Task | Where |
|---|---|
| Zebra with two levels, e.g. skin and highlights | `ui/gl.js`, `ui/app.js` |
| Frame guides of your own, e.g. 2:1 or 4:3 | `ui/index.html`, `guides()` in `ui/app.js` |
| Mirror the picture upside down or sideways, e.g. for a teleprompter | `ui/gl.js` |
| Remove a LUT from within the app | `ui/app.js`, a new command in `engine.rs` |
| Anamorphic desqueeze (1.33×, 1.5×, 1.8×, 2×) | `ui/gl.js`, `fit()` in `ui/app.js` |
| Automatic tests of the interface with the simulator | new, for example with Playwright |

## Core (Rust, no camera needed)

| Task | Where |
|---|---|
| Simulated camera with changing recording formats, to test the comparison | `core/src/sim.rs` |
| An own delay per camera for a common start, once offsets are measured | `Engine::rec` |
| Log as JSON in addition to CSV | `Engine::export` |

## With a camera

| Task | What it needs |
|---|---|
| Find the running timecode | USB, camera set to *FREE RUN*, *Log → Search for timecode* |
| What does `getstate` answer while the camera sleeps? | Wi-Fi, patience |
| Resolution classes for open gate, 6K and 5.8K | USB, the raw row from the log |
| The first real test on Windows, Linux, Android, iPhone or iPad | the platform, see [TESTING.md](TESTING.md#with-a-real-camera) |
