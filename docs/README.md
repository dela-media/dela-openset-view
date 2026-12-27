# Documentation

## For people who use the app

| Page | What it answers |
|---|---|
| [Installation](user/installation.md) | How do I get the app onto my computer or phone? |
| **[Several cameras in your own Wi-Fi](user/multicam-own-network.md)** | How do I watch and start several Lumix together, without cables? |
| [S5IIX](user/cameras/s5iix.md), [GH6](user/cameras/gh6.md), [GH5](user/cameras/gh5.md) | Step by step for this camera, with every error we met |
| [Connect over USB](user/connect-usb.md) | Which cable and which camera setting? |
| [Connect over Wi-Fi](user/connect-wifi.md) | One camera directly, or several in one network? |
| [Using the app](user/using-the-app.md) | What does every button do? |
| [Troubleshooting](user/troubleshooting.md) | What does this message mean, and what can I do? |
| [Tested cameras](CAMERAS.md) | What works with my camera? |

## For people who work on the code, or on a camera app of their own

Read them in this order:

| Page | What it answers |
|---|---|
| **[What we learned](KNOWLEDGE.md)** | Which traps are there, and how do we avoid them? Useful for every camera app. |
| [Contributing](../CONTRIBUTING.md) | How do I take part, and what is expected? |
| [Building](BUILDING.md) | What do I install, and how do I build for each platform? |
| [Architecture](ARCHITECTURE.md) | How do the parts fit together? What happens between a click and the camera? |
| [Camera safety and sources](PROTOCOL.md) | Which commands are dangerous, and how do we know? **Read before touching camera code.** |
| [Interface to the core](API.md) | Every command and every field between interface and core |
| [Wi-Fi protocol](PROTOCOL_WIFI.md) | Every request over Wi-Fi, with answers |
| [USB protocol](PROTOCOL_USB.md) | Every operation over USB, with data layouts |
| [Simulator and tests](TESTING.md) | How do I test without a camera, and with one? |
| [Extending](EXTENDING.md) | Recipes: a new model, setting, tool, language, platform or maker |
| [Open ideas](ROADMAP.md) | What would help most, and what is known about it? |
| [First tasks](GOOD_FIRST_ISSUES.md) | Where can I start? |
| [Releasing](RELEASING.md) | How does a version come out? (maintainers) |

The documentation of the Rust code itself: `cargo doc --no-deps -p dela-core --open`. Every public item has to be documented, the compiler checks it.
