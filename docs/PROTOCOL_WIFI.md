# Wi-Fi protocol of Lumix cameras

What this project knows and uses. Not official and not complete. Read the [safety rules](PROTOCOL.md) first.

*Measured* means: seen on our own cameras (S5IIX firmware 2.74, GH6 3.01, GH5 with camera firmware shown as V3.00). *Source* means: taken over from a [documented project](PROTOCOL.md#where-the-knowledge-comes-from).

## Ports

| Port | Purpose |
|---|---|
| 80, TCP | commands: `GET /cam.cgi?…`, one request per connection |
| 60606, TCP | UPnP description of the device |
| 1900, UDP multicast | search (SSDP) |
| freely chosen by us, UDP | live view, pushed by the camera |

## Finding cameras

`wifi::discover` uses three ways at once, because each of them fails sometimes:

1. **Scan** of all own /24 networks for port 60606, then `GET` of the description.
2. **Status query** on port 80: every Lumix answers `mode=getstate` with `<camrply>`, even before pairing.
3. **SSDP** `M-SEARCH` for `urn:schemas-upnp-org:device:MediaServer:1` and `ssdp:all`. The answer names the address of the description.

| Camera | Path of the description | |
|---|---|---|
| GH6, S5IIX | `/Lumix/Server0/ddd` | measured |
| GH5 | `/<own id>/Server0/ddd`; the id is only announced by SSDP | measured |
| others | `/Server0/ddd` | source |

Fields used: `friendlyName`, `manufacturer`, `modelNumber`, `UDN`, `pana:X_FirmVersion`.

## Pairing

A camera accepts **one** session.

**Newer bodies** (GH6, S5IIX):

```
mode=accctrl&type=req_acc_g
mode=accctrl&type=req_acc_e&value=<UDN in hex>&value2=<our name, UTF-16LE in hex>
```

The second request is repeated every three seconds until the answer is final. Faster asking keeps the GH6 stuck.

| Answer | Meaning |
|---|---|
| `ok_under_research_no_msg,…` | the camera is thinking |
| `ok_under_research,…` | a person has to confirm on the camera |
| `ok,<name>,remote,open,<session>` | done. The session goes into the header `X-SESSION_ID` of every further request. |
| `err_user_refused` | refused. **Never ask again on your own.** |
| `err_critical`, `err_others_requesting` | start again with `req_acc_g`, at most three times |

**Older bodies** (GH5) answer `req_acc_g` with `err_param`. They use

```
mode=accctrl&type=req_acc&value=<own id>&value2=<our name>
```

and no session number.

The name shown on the camera is `CLIENT` in `wifi.rs`. It still says "dela Monitor", the first name of the project. Changing it makes every camera ask for confirmation again.

## Status: `mode=getstate`

Allowed at any time, also after `err_busy`. The app sends it every three seconds, because the camera ends the session after about 12 s of silence.

```xml
<camrply><result>ok</result><state>
  <batt>5/5</batt><batt_per>-1</batt_per><rec>off</rec><cammode>rec</cammode>
  <video_remaincapacity>17493</video_remaincapacity><remaincapacity>5805</remaincapacity>
  <sdcardstatus>write_enable</sdcardstatus><sd_memory>set</sd_memory>
  <version>VD4.80</version><temperature>low</temperature> …
</state></camrply>
```

| Field | Meaning |
|---|---|
| `cammode` | `rec` recording mode, `play` playback |
| `rec` | `on`, `off`. **Missing altogether in playback** (measured on GH6 and S5IIX), where `play` is `stop` instead. |
| `batt` | level; the GH6 sometimes says `-1/5`, which means unknown |
| `video_remaincapacity` | seconds of video left |
| `sdcardstatus`, `sd2_cardstatus` | `write_enable` is good |

The guard treats a camera as "not recording" only if `rec` is `off`, or if `cammode` is `play` and there is no `rec` at all. An empty or unreadable `rec` blocks. This information is valid for 5 s.

## Commands

| Request | Purpose | Notes |
|---|---|---|
| `mode=camcmd&value=recmode` | switch to recording mode | **Freezes a recording S5II.** See below. |
| `mode=camcmd&value=video_recstart` | start recording | success is `rec` = `on` afterwards, not the answer |
| `mode=camcmd&value=video_recstop` | stop recording | takes about 2 s until `rec` = `off` |
| `mode=startstream&value=<UDP port>` | start live view | open the port first. Never again within 8 s. |
| `mode=stopstream` | stop live view, release the camera | |
| `mode=getsetting&type=<t>` | read a value | answer: `<settingvalue <t>="…">` |
| `mode=setsetting&type=<t>&value=<v>` | change a value | the camera snaps to allowed values, so read back |
| `mode=getinfo&type=lens` | lens, with smallest and largest iris | |
| `mode=camctrl&type=touch&value=<x>/<y>&value2=on` | focus point, 0 to 1000 | after 400 ms the same with `0/0` and `off`, otherwise the next touch is refused |

Settings: `iso` (number or `auto`), `shtrspeed` and `focal` (apex values in 1/256: 1/50 s is `1451/256`, f/4 is `1024/256`), `whitebalance` (names such as `daylight`), `videoquality` (read only, e.g. `mov_25p_150mbps_c4k_10bit`). `24p`, `30p` and `60p` in these names stand for 23.98, 29.97 and 59.94.

Errors: `err_busy`, `err_reject`, `err_param` (not supported), `err_critical` (no valid session, or not possible now).

## After pairing

The camera is in recording mode for about 1.5 s and then **jumps to playback on its own** (measured on S5IIX). A `recmode` sent before that is lost. `wifi::settle` therefore watches `getstate` and only continues when recording mode has been stable for 2.5 s.

- On the GH6 `recmode` can take longer than 5 s and is answered at the end (source). A second one in between gets `err_busy`. Hence 15 s time limit and at least 10 s between two attempts.
- **`recmode` rejected** (measured on GH6 and S5IIX, 27 Dec 2026, both after several idle minutes): it takes 5 s, answers `err_critical`, the camera stays in playback, and every further `recmode` gets `err_busy`. The app sends one attempt and then keeps silent. *Assumption, not measured:* the camera was asleep.

## Live view

One UDP packet per frame. Bytes 30 and 31 (big endian) are the length of an information block; the JPEG starts at 32 + this length. On the GH6 the block contains the limits of the iris followed by the current iris (source), which matters because the GH6 does not report its iris otherwise.

## Open questions

- Does any Lumix deliver timecode over Wi-Fi?
- How does the acknowledgement of `video_recstart` relate to the first recorded frame? Offsets between models were almost constant in one test: S5IIX about +0.5 s, GH6 about +1.6 s compared with a GH5.
- What does `getstate` say while the camera sleeps?
