# Changelog

The format follows [Keep a Changelog](https://keepachangelog.com). Dates are year-month-day.

## Unreleased

- Instructions step by step for S5IIX, GH6 and GH5, and for several cameras in one Wi-Fi network

## 0.3.1 – 2026-12-27

- The app always starts in English. Other languages can be chosen on the About page
- The simulator shows an interview filmed by three cameras instead of a test chart, and starts with three cameras. Own pictures can be used too
- The license and the notices come with the packages as files, installers no longer ask to accept them
- The project is handed over to the community: [what we learned](docs/KNOWLEDGE.md) in one page, [AGENTS.md](AGENTS.md) for AI coding tools, open ideas instead of a plan
- `npm install` fetches the tool for building, in the same version for everybody

## 0.3.0 – 2026-12-27

Prepared for publication as a community project.

- **License:** GNU General Public License, version 3 or later, with additional terms that keep the origin visible ([NOTICE](NOTICE))
- **Documentation:** complete and in English, for users and developers; every public item in the core is documented
- About page names the author, the license and the source code
- Script for building on a Mac is now called `build-macos.command`
- The connection kind in the status of the core is called `wifi` instead of `wlan`

## 0.2.6 – 2026-12-27

- REC and other buttons react to the first click. If the display was refreshed (every 0.4 s) in the middle of a click, the click was lost
- Mac: the first click on an inactive window works right away instead of only bringing the window to the front
- Wi-Fi search asks again if a camera does not tell its name at once
- Confirmed: S5IIX, GH6 and GH5 together over one network, with common start and stop and reconnecting

## 0.2.5 – 2026-12-27

- The simulator shows a picture on the Mac. Its packets were larger than macOS sends by default. Real cameras were not affected

## 0.2.4 – 2026-12-27

- GH5 over Wi-Fi is found with name and model. It keeps its description under a path of its own, which the app now asks the camera for
- If a camera rejects recording mode, the app does not push on but says what to do at the camera
- Mac: while a camera is connected, macOS may not slow the app down in the background and does not fall asleep on its own (precaution)

## 0.2.3 – 2026-12-27

- Wi-Fi search waits longer for slow cameras, also asks by multicast (SSDP) and recognizes a Lumix by its status answer
- S5IIX over Wi-Fi: in playback the camera leaves out whether it is recording. The safety check now knows this, measured on GH6 and S5IIX
- The battery level is hidden if the camera does not know it
- The log shows which networks were searched and what answered

## 0.2.2 – 2026-12-27

- GH6 over Wi-Fi: the safety check no longer blocks the change to recording mode
- The log shows the camera's answers word for word while connecting

## 0.2.1 – 2026-12-27

- GH6 over Wi-Fi: more time for the change to recording mode, pauses between attempts
- The camera is released again after a failed attempt

## 0.2.0 – 2026-12-26

- New name: dela OpenSet View (before: dela Monitor)
- Interface in English and German
- Layout for phones and tablets, upright and sideways; the display stays on while a camera is connected
- USB split by platform: unchanged on the Mac; new and not yet tested with a camera: Windows, Linux, Android, iPhone, iPad
- Every command passes one central safety check, and the simulator reports every violation

## 0.1.0 to 0.1.10 – 2026-12-26

First versions for the Mac, tried out with S5IIX, GH6 and GH5.

- Monitor for one camera, Multiview for up to four, common recording with feedback per camera, log as CSV
- LUT, false color, zebra, peaking, magnifier, frame guides, waveform, RGB parade, vectorscope, histogram
- ISO, iris, white balance, touch focus for video; the shutter is locked on purpose
- Several Lumix over USB on one Mac, although macOS takes them for a single one
- Comparison of recording formats before recording
- Simulator
