# Interface to the core

Everything the interface can do goes through one function:

```rust
Engine::dispatch(&self, cmd: &str, args: &serde_json::Value) -> Result<Reply, String>
```

`Reply` is JSON or bytes. An error is a finished sentence in the language of the user.

| Way | How | Used by |
|---|---|---|
| In the app | Tauri commands `api` (JSON) and `bytes` | `app/src/lib.rs`, `ui/api.js` |
| During development | `POST /api/<cmd>` with the arguments as JSON; an error comes with code 400 | `core/examples/dev.rs` |

The development server only listens on 127.0.0.1 and has no access control. It is not meant for a network.

Try it:

```
cargo run --release -p dela-core --example dev
curl -d '{"count":2}' http://127.0.0.1:8123/api/sim
curl -d '{}' http://127.0.0.1:8123/api/status
```

## Commands

### Cameras

| Command | Arguments | Answer |
|---|---|---|
| `status` | – | everything the interface shows, see below |
| `discover` | – | list of `{address, name, model, firmware}`. Takes several seconds. Only reads, does not pair. |
| `connect` | `address`: IPv4 address, optionally `ip:http:upnp` | `{id}`. Returns at once, progress is in `status`. |
| `reconnect` | `id` | `{id}` with a new id; `{}` for USB, where the search starts again |
| `disconnect` | `id`, `force` | `{}`. Refused while the camera is recording, unless `force` is true. |
| `unlock` | `id` | `{}`. A person has checked a camera in state `locked`. |
| `sim` | `count`: 1 to 4 | `{}`. Starts simulated cameras and connects them. |

USB cameras appear on their own.

### Pictures

| Command | Arguments | Answer |
|---|---|---|
| `frame` | `id`, `after`: number of the last frame, 0 at the beginning | bytes: frame number (u64, little endian), time in ms since 1970 (f64, little endian), JPEG. **Empty** if there was nothing new for 700 ms. |

A new connection starts counting again. Compare numbers for "different", not for "greater".

### Control

| Command | Arguments | Answer |
|---|---|---|
| `rec` | `ids`, `on` | `{spreadMs, cams: [{id, name, ok, message}]}`. Waits until every camera has confirmed or failed. Cameras already in the desired state receive nothing. |
| `set` | `id`, `key`: `iso`, `shutter`, `iris` or `wb`, `value`: one of the `options` | `{}` |
| `af` | `id`, `x`, `y`: 0 to 1 from the top left, `once`: additionally focus once (USB) | `{}` |
| `afreport` | `id`, `gap`, `skipped` | `{}`. Writes a measurement of the last focus pull to the log. |
| `scan` | `id` | `{}`. Search for running values such as timecode, result in the log. USB only, not while recording, read only. |

### Log and files

| Command | Arguments | Answer |
|---|---|---|
| `mark` | `text`, `cam` (optional) | `{}` |
| `export` | – | `{path}` of the CSV file |
| `luts` | – | names of the stored `.cube` files |
| `lut_get` | `name` | bytes of the file |
| `lut_save` | `name`, `text` | `{}` |
| `lang` | `code` | `{code}` that is used from now on; unknown codes become `en` |

LUT names are plain file names. Paths are refused.

### Only in the app

| Command | Arguments | Answer |
|---|---|---|
| `open` | `page`: `home` or `source` | opens one of the fixed pages in the system browser |
| `reveal` | `path` | shows a file in the file manager (computers only) |

## `status`

```jsonc
{
  "version": "0.3.1",
  "now": 1798380000000.0,          // clock of the core, ms since 1970
  "cams": [{
    "id": 1,
    "kind": "wifi",                // usb, wifi or sim
    "address": "192.168.1.20",     // or "USB" and the port
    "name": "GH6-1234AB",
    "model": "DC-GH6",
    "firmware": "3.01",
    "status": "ready",             // connecting, ready, silent, locked, error, off
    "message": "Connected",        // translated, for people
    "rec": false,
    "recSince": 0.0,               // ms since 1970
    "battery": "4/5",              // "80 %" over USB, "" if unknown
    "remain": 8983,                // seconds left on the card, null if unknown
    "format": { "fps": "25p", "res": "4K", "file": "MOV" },   // null until read, "" for unknown parts
    "settings": {
      "iso": { "value": "640", "label": "640", "options": [["auto", "Auto"], ["640", "640"]] }
    },                             // only what the camera offers; no options = read only
    "fps": 25.0,                   // live view, not the recording
    "frames": 1234,
    "gaps": 0,                     // pauses of more than 200 ms
    "longestGap": 0,               // ms
    "frameAge": 12                 // ms, null before the first frame
  }],
  "takes": [{                      // newest first, at most 40
    "no": 1, "name": "GH6-1234AB",
    "sent": 1798380000000.0, "acked": 1798380000050.0,   // acked is 0 if the camera never did
    "stop": null, "ok": true, "note": ""
  }],
  "events": [{                     // newest first, at most 60
    "t": 1798380000000.0,
    "kind": "info",                // info, hint, error, marker, connect, disconnect
    "cam": "GH6-1234AB", "text": "…"
  }]
}
```

The `value` of a setting is the camera's own notation and differs between USB and Wi-Fi. Never interpret it, just send it back. `label` is English; the interface translates it.

There is no promise of stability for outside programs yet. If you want to build something on it, please open an issue first.
