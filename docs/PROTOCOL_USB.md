# USB protocol of Lumix cameras

What this project knows and uses in the USB mode **PC(Tether)**. Not official and not complete. Read the [safety rules](PROTOCOL.md) first.

The cameras speak PTP (Picture Transfer Protocol, ISO 15740) with Panasonic's own operations. USB vendor `0x04DA`, product `0x2382` for every Lumix in this mode.

## Containers

Over raw USB (`usb/stream.rs`): `u32 length, u16 kind, u16 code, u32 transaction`, then the content. Kinds: 1 command, 2 data, 3 response. All numbers are little endian. Apple's and Microsoft's services do this themselves.

Panasonic's data is a sequence of members: `u32 id, u32 length, content`. `ptp::member` finds one, `ptp::encode` builds one.

Response codes: `0x2001` OK, `0x2019` busy, `0x201D` invalid parameter, `0x201E` session already open.

## Course of a connection

| Step | Operation |
|---|---|
| open the PTP session (raw USB only) | `0x1002 (1)` |
| open Panasonic's session | `0x9102 (0x00010001)` |
| choose the size of the live view | read `0x9414 (0x0D800012)`, write `0x9415 (0x0D800011)` |
| live view on | `0x9412 (0x0D000010)` |
| again and again: one frame | `0x9706` |
| live view off | `0x9412 (0x0D000011)` |
| close Panasonic's session | `0x9103 (0x00010001)` |
| close the PTP session (raw USB only) | `0x1003` |

Between two frames there is room for **one** short query. Several in a row make the picture stutter.

## Operations in use

| Operation | Parameter | Purpose |
|---|---|---|
| `0x9108` | code of a value | current and allowed values |
| `0x9402` | group | read a group of values |
| `0x9403` | code | write a value |
| `0x9405` | `0x03000024` | single AF, like half-pressing the shutter |
| `0x9408` | `0x06000010` | recording format |
| `0x940C` | `0x07000011` start, `0x07000012` stop | recording |
| `0x9414` | group | state, see below |
| `0x9416` | see touch focus | focus point |
| `0x9401`, `0x940A` | group | only read by the search for timecode |

Everything else is refused by `safety::usb_allowed`.

## Values

| Value | Group | Code | Bytes | Notation |
|---|---|---|---|---|
| ISO | `0x02000020` | `0x02000021` | 4 | number; `0xFFFFFFFF` auto |
| Shutter | `0x02000030` | `0x02000031` | 4 | 1/x × 1000: 50000 is 1/50; with bit 31 set: seconds × 1000 |
| Iris | `0x02000040` | `0x02000041` | 2 | f-number × 10 |
| White balance | `0x02000050` | `0x02000051` | 2 | see `label` in `ptp.rs` |
| AF mode | `0x02000070` | `0x02000071` | 2 | 3 is manual focus |
| AF area | `0x02000070` | `0x02000072` | 2 | differs between models |

The answer to `0x9108`: at offset 4 a u32 `n`; the current value is at `n × 4 + 8`, followed by a u32 count and the allowed values. The camera acknowledges nonsense values with OK too, so the app only sends values from this list.

| State (`0x9414`) | Meaning |
|---|---|
| `0x12000013` | 1 = recording |
| `0x12000012` | seconds left on the card |
| `0x16000010`, member `0x16000011` | battery in percent |

## Live view

The answer to `0x9706` contains the member `0x17000001`; its second u32 is the offset of the JPEG. If that does not fit, the app searches for `FF D8 FF`.

## Touch focus in video

1. Set the point: `0x9416 (0x030000A1)` with x and y as u16 from 0 to 1000.
2. Release it: `0x9416 (0x030000A4)` without content.

The camera's continuous AF does the rest, also while recording. The S5 uses `0x9416 (0x03000026)` with x, y and 1 instead (source). If the current AF area accepts no point, the app tries the areas the camera offers, but never while recording, and restores the original one when disconnecting. `0x9405 (0x03000024)` belongs to photography and is only sent for *Shift + click*.

## Recording format

`0x9408 (0x06000010)` contains:

| Member | Content |
|---|---|
| `0x06000013` | number of the current format |
| `0x06000014` | file type: 2 MP4, 3 MOV, 6 ProRes, 7 MP4 Lite |
| `0x0600001A` | table: u16 count, u16 row length, u16 current number, then rows: number, fps × 100, flags, resolution class (3 C4K, 4 4K, 8 FHD), codec, … |

The GH5 sends only the number. Numbers are shared between models, so the app looks them up in the tables of other connected cameras and in the list `KNOWN` in `ptp.rs`.

## Measured on our own cameras

- **Several Lumix on one Mac:** the first 16 characters of the serial number are zero, macOS therefore reports only one camera. The others are addressed directly and told apart by their USB port.
- **Cable pulled while recording:** the camera keeps recording. Reconnecting is only possible after the recording has been stopped (S5IIX).
- **Three cameras at once** on one Mac (S5IIX, GH6, GH5): start acknowledged within 7 ms.
- **GH5:** previews with 30 frames per second even if it records 25p.

## Open questions

- **Timecode:** no running timecode in 43 value groups of the S5IIX. To be repeated with the camera set to *FREE RUN*. *Search for timecode* in the log does it.
- Resolution classes other than 3, 4 and 8, for example open gate and 6K. The log shows the raw row, please send it.
