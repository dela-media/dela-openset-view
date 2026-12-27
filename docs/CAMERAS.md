# Tested cameras

"Yes" means: tried on a real camera by a person. Everything else is **open**, no matter how likely it is. Please add your results with the form [Camera report](../../../issues/new/choose).

## Cameras

| Camera | Connection | Live view | REC | Touch focus | ISO, iris | White balance | Format check |
|---|---|---|---|---|---|---|---|
| S5IIX | USB, macOS | yes | yes | yes | yes | yes | yes |
| GH6 | USB, macOS | yes | yes | yes | open | yes | yes |
| GH5 | USB, macOS | yes | yes | yes | open | yes | yes |
| S5IIX | Wi-Fi, via network, macOS | yes | yes | yes | open | open | yes |
| GH6 | Wi-Fi, via network, macOS | yes | yes | yes | open | open | yes |
| GH5 | Wi-Fi, via network, macOS | yes | yes | yes | open | open | yes |
| GH6 | Wi-Fi, direct, macOS | yes | open | open | open | open | open |

Tested with the app up to version 0.2.5, S5IIX firmware 2.74 and GH6 firmware 3.01. **Later versions, including 0.3.1, have not been tried on a real camera yet.** The shutter is displayed but locked in the app on purpose.

**Three cameras at once** (S5IIX, GH6, GH5) work over USB and over Wi-Fi, including starting and stopping together, switching off and on, and reconnecting.

| Start acknowledged, compared with the first camera | GH5 | S5IIX | GH6 |
|---|---|---|---|
| USB, 26 Dec 2026 | all within 7 ms | | |
| Wi-Fi, 27 Dec 2026, two takes | 0 | +485 and +484 ms | +1620 and +1658 ms |

These are the times of the acknowledgements, not of the first recorded frames.

## Other Lumix cameras

Every Lumix that offers *PC(Tether)* or *Remote Shooting & View* should be able to connect. That is an expectation, not a result. Particularly interesting: S5, S5II, S1 series, S9, GH7, G9II, BGH1, BS1H.

## Platforms

| Platform | Builds | Tried with a real camera |
|---|---|---|
| macOS (Apple silicon) | yes | yes |
| macOS (Intel) | yes, in the same package | no |
| Linux | yes | no |
| Windows | yes | no |
| Android | yes | no |
| iPhone, iPad | yes, no ready-made package | no |

Everything except macOS is **experimental** until somebody confirms it.
