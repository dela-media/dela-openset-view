# dela OpenSet View

**Camera monitor and multi-camera control, starting with Panasonic Lumix.** Free software for computers, tablets and phones. Created by [Felix Klein, dela-media](https://dela-media.com).

![Multiview: three cameras recording an interview together](docs/images/multiview.jpg)
<sub>Screenshots of the app with simulated cameras. The interview is AI-generated, not footage from real Lumix cameras.</sub>

> **Unofficial.** Not made, supported or approved by Panasonic. LUMIX is a trademark of Panasonic Holdings Corporation. The project relies on interfaces the manufacturer does not document. Use it at your own risk, and never for the first time on a paid job.

## Why this is public

Many people are building an app like this on their own, from zero, for one phone and one camera, and all of them run into the same traps. That is a waste of time and energy. So here is everything we have: a working Mac app, its complete source code, and above all what we learned about the cameras.

**We do not develop it further. The community is invited to.** Take it, extend it, port it, or only take the knowledge for your own program.

| You want to | Start here |
|---|---|
| use the app on a Mac | **[Download](../../releases/latest)**, [Installation](docs/user/installation.md) |
| **use several Lumix in your own Wi-Fi** | **[Step by step](docs/user/multicam-own-network.md)** |
| connect my camera | [S5IIX](docs/user/cameras/s5iix.md), [GH6](docs/user/cameras/gh6.md), [GH5](docs/user/cameras/gh5.md) |
| know how Lumix cameras behave | **[What we learned](docs/KNOWLEDGE.md)**, [Wi-Fi protocol](docs/PROTOCOL_WIFI.md), [USB protocol](docs/PROTOCOL_USB.md) |
| build on it | [Contributing](CONTRIBUTING.md), [Architecture](docs/ARCHITECTURE.md), [open ideas](docs/ROADMAP.md) |
| work with an AI coding tool | [AGENTS.md](AGENTS.md), most tools read it on their own |

## What it does

- **Monitor:** live view with LUTs (.cube), false color, zebra, focus peaking, magnifier and frame guides
- **Scopes:** waveform, RGB parade, vectorscope and histogram, before or after the LUT
- **Multiview:** up to four cameras side by side, started and stopped with one button
- **Check before recording:** warns if frame rate, resolution, file format, shutter or white balance differ
- **Control:** ISO, iris, white balance and touch focus
- **Log:** takes, markers and dropouts, saved as CSV
- **Connection:** USB or Wi-Fi, mixed as you like
- **Simulator:** try everything without a camera

The app sends nothing to the internet. No account, no telemetry.

## State of the project

| Platform | State |
|---|---|
| macOS (Apple silicon) | in use, tested with S5IIX, GH6 and GH5 over USB and Wi-Fi |
| Windows, Linux, Android | **experimental:** packages are built, not yet tested with a camera |
| iPhone, iPad | **experimental:** builds, you install it yourself with Xcode, not yet tested with a camera |

Exactly what was tried on which camera: [docs/CAMERAS.md](docs/CAMERAS.md). You own a Lumix and one of these platforms? A [camera report](../../issues/new/choose) helps the most, and needs no programming.

## Start

1. [Install or build the app](docs/user/installation.md)
2. Connect a camera [over USB](docs/user/connect-usb.md) or [over Wi-Fi](docs/user/connect-wifi.md)
3. [Learn what every function does](docs/user/using-the-app.md)
4. Something does not work? [Troubleshooting](docs/user/troubleshooting.md)

Try the interface in one minute, without a camera and without building the app:

```
cargo run --release -p dela-core --example dev
```

Open http://127.0.0.1:8123 and choose "Try with the simulator".

## Carry it on

Finished iPhone and iPad apps, other makers, several people watching: the [ideas](docs/ROADMAP.md) are written down, the [first tasks](docs/GOOD_FIRST_ISSUES.md) too. A fork needs no permission. If you want to look after this repository, [tell us](CONTRIBUTING.md#who-looks-after-this). All documentation: [docs/README.md](docs/README.md).

One thing is not negotiable: a wrong command can freeze a camera or end a recording. The rules against that are in [docs/PROTOCOL.md](docs/PROTOCOL.md), and tests enforce them.

## License

[GNU General Public License, version 3](LICENSE) or later, with the additional terms in [NOTICE](NOTICE). In short, without replacing the license text:

- Everybody may use the app, also on paid shoots, study it, change it and pass it on.
- Whoever passes on a changed version has to publish its source code under the same license.
- Every version has to name the origin: *Based on dela OpenSet View, created by Felix Klein, dela-media*.

© 2026 Felix Klein, [dela-media](https://dela-media.com), and contributors.
