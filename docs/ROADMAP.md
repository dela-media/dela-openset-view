# Open ideas

We are not developing the app further. This page is for whoever carries on: what would help most on a film set, and what we already know about it. Take what you like, in any order. Small tasks are in [GOOD_FIRST_ISSUES.md](GOOD_FIRST_ISSUES.md).

The thought behind it: one free monitor and control for every device and for cameras of every maker, so that nobody has to start from zero again.

1. **iPhone and iPad.** The most important devices on a set. Test with real cameras over USB-C and Wi-Fi, adapt the operation to touch and small screens, then TestFlight and the App Store.
2. **Other makers.** First a common interface for camera drivers, then for example Sony, see below.
3. **Lumix everywhere.** Confirm Windows, Linux and Android with real cameras ([CAMERAS.md](CAMERAS.md)).
4. **Several cameras as one.** Copy settings from one camera to the others, common timecode where the camera allows it.
5. **Several people watching.** A phone at every camera, directors' monitors that see all of them ([ARCHITECTURE.md](ARCHITECTURE.md)).

## Example: Sony Alpha and FX

**Goal:** a Sony and a Lumix side by side in Multiview, started with one button.

**Why Sony first**
- Sony cameras speak PTP with own extensions, like Lumix over USB. Our transport for all platforms (`core/src/usb`) can be reused.
- [AlphaWire](https://github.com/watsonmw/alphawire) (MIT, compatible with our GPL) already shows live view and control for older and newer Alpha bodies over USB and network. A good source, with credit.

**Steps**, each one a pull request of its own:

| Step | What | Camera needed |
|---|---|---|
| 1 | Common interface: move everything that is only true for Lumix (`ptp.rs`, `wifi.rs`, format numbers, rules in `safety.rs`) behind a "camera driver". No visible change. | no, simulator and tests |
| 2 | Simulated Sony camera, including its bad habits | no |
| 3 | USB: connect, live view | yes |
| 4 | REC, status, recording format | yes |
| 5 | ISO, iris, white balance, touch focus | yes |
| 6 | Wi-Fi (PTP/IP) with the camera's user name and password | yes |
| 7 | S-Log3 for false color and a built-in LUT | no |

**Rules**
- A list of allowed commands per maker, enforced like for Lumix. Nothing without a measurement on a real camera.
- No maker's SDK in the repository. Their licenses do not fit the GPL.
- The license of Sony's own command reference is to be clarified before anybody uses it. Until then only openly licensed sources and own measurements.

Step 1 should come first and from one hand, otherwise everybody works against a moving target.

## Later

| Maker | Way | Open question |
|---|---|---|
| Blackmagic | official REST interface, publicly documented | does it deliver a live picture, and on which models? |
| Canon EOS R | CCAPI over HTTP | license and confidentiality of the description |
| Nikon Z, Fujifilm X | PTP | who has a camera and time? |

Any camera with HDMI could be shown through a USB capture device. Picture only, no control.
