# Camera safety and sources

**Read this before you change anything that talks to a camera.** In a hurry? [What we learned](KNOWLEDGE.md) is the short version.

 Panasonic does not publish these interfaces. A wrong command can freeze a camera until the battery is pulled, end a running recording, or occupy the camera until it is switched off and on.

The commands themselves: [over Wi-Fi](PROTOCOL_WIFI.md) and [over USB](PROTOCOL_USB.md).

## Rules that must never be relaxed

`core/src/safety.rs` checks every single request against these rules. `core/src/sim.rs` records every violation, and the tests fail on any.

1. **Never `recmode` while recording.** The S5II freezes until the battery is pulled.
2. **Do not knock again after `err_user_refused`.** The camera locks up.
3. **After `err_busy` no further commands** until somebody has looked at the camera. Only `getstate` is still allowed.
4. **Pairing again ends a running recording,** therefore never do it automatically.
5. **Never repeat `startstream` within 8 seconds.** It costs the session.
6. **End properly with `stopstream`,** otherwise the session stays occupied. While recording, leave the stream alone.
7. **USB: only the operations on the list** in `safety.rs`. No firmware, format or power commands (0x9406, 0x940D, 0x9606, 0x9607).
8. **USB: close every session before the program ends,** otherwise the camera hangs at the next start. No class reset (0x66), it throws the GH5 and GH6 off the bus.

## Changing a rule or adding a command

Needs a documented measurement on a real camera, in the pull request and in the protocol page:

```
Model and firmware:   DC-GH6, 3.01
Connection:           Wi-Fi, via network
State of the camera:  video mode, not recording, card inserted
Request:              mode=…
Answer, word for word: <camrply>…</camrply>
Repeated:             10 times, also while recording: …
Afterwards:           camera reacts normally, clip on the card is fine
```

Mark what was measured and what is an assumption. Both are welcome, mixing them up is not.

**Not accepted, whatever the measurement says:** commands for firmware, formatting, deleting or power.

## Where the knowledge comes from

This project relies on documented measurements of other projects and on its own tests. Knowledge was taken over, the code is written from scratch. Thank you to:

| Source | License | Camera | Used for |
|---|---|---|---|
| [a-riceeater/lumix-photobooth](https://github.com/a-riceeater/lumix-photobooth) | Apache 2.0 | S5II, firmware 3.6x | Wi-Fi pairing, REC, settings; USB live view |
| [Tom-Joad/PanaControl](https://github.com/Tom-Joad/PanaControl) | MIT | GH6, firmware 3.01 | Wi-Fi sequence, touch AF, iris from the frame header |
| [RokiCinema/Roki-CineMon](https://github.com/RokiCinema/Roki-CineMon) | MIT | S5 | USB: REC, touch AF |
| [doubleloves/lumix-s5m2x-research](https://github.com/doubleloves/lumix-s5m2x-research) | facts only, no code | S5IIX, firmware 2.7 | USB: focus point 0x9416, feedback 0x020001D1 |
| [shutckin/anamorphic-monitor-for-lumix](https://github.com/shutckin/anamorphic-monitor-for-lumix) | MIT | S1R II | USB through ImageCaptureCore |
| [sapoepsilon/lumix-remote](https://github.com/sapoepsilon/lumix-remote) | MIT | S5 | operating several cameras, idea of the simulator |

No code, documents or files from Panasonic's programs, SDK or firmware may enter this repository.
