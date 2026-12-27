# Using the app

![Monitor](../images/monitor.jpg)

## Monitor and Multiview

**Monitor** shows one camera as large as possible. **Multiview** shows up to four side by side. Double-click the name of a camera in Multiview to see it large, or use the keys 1 to 4.

Above every picture: connection (green = ready, yellow = connecting or not answering, red = error), name, recording time, recording format, battery and time left on the card. What a camera does not report is left out.

## Recording

The large **REC** button always means everything you see: in *Monitor* the one camera, in *Multiview* all of them ("REC all 3"). The small REC button above each picture works for that camera alone.

- All cameras receive the start command at the same moment. Afterwards the app reports how far apart their confirmations were.
- A recording only counts as started when the camera itself reports it. If one does not, you see which one and why.
- Recordings are always made **in the camera**, on its card. The app does not record the live view.

**Check before recording.** The yellow line at the top compares the cameras: frame rate, resolution, file format, shutter, white balance, storage below 10 minutes and low battery. If the recording format differs, the REC button gets a red frame. It still works, because sometimes the difference is intended.

## Settings of the camera

Below the picture: **ISO, shutter, iris** and **white balance**. The lists show what the camera offers. The shutter is locked on purpose, and everything without a list can only be changed on the camera.

**Touch focus:** click or tap into the picture. In video the camera's continuous AF moves to that point. Hold **Shift** while clicking to focus once, like half-pressing the shutter button (USB only).

## Picture tools

They change only the display, never the recording. All of them run on the graphics card.

| Tool | What it does |
|---|---|
| **Signal** | What the camera sends: V-Log or Rec.709. False color and the built-in LUT depend on it. |
| **LUT** | Off, the built-in V-Log → Rec.709, or your own `.cube` files (3D, up to 65 points). *Load LUT …* copies them into the app. |
| **False Color** | Exposure as colors, see below |
| **Zebra** | Moving stripes on everything brighter than the level, measured on the signal from the camera |
| **Peaking** | Sharp edges in red, with adjustable sensitivity |
| **Magnifier** | 3× enlargement. Click to move the section. |
| **Frame** | Thirds, 2.39:1, 1.85:1, 1:1, 4:5, 9:16 |
| **Scope** | Waveform, RGB parade, vectorscope, histogram |
| **after LUT** | Switches the scope between the signal from the camera and the picture after the LUT |

### False color

![False color](../images/false-color.jpg)

With **V-Log** the colors show **stops above or below middle gray**, so they mean the same on every camera. Gray is middle gray (±½ stop), green one stop below, pink one stop above; blue and violet are deep shadows, yellow to red bright areas, white is more than 5½ stops above.

With **Rec.709** they show brightness in percent: violet below 3, blue 3 to 10, green 38 to 45 (middle gray), pink 52 to 60 (light skin), yellow 90 to 97, red above 97.

### Scopes, peaking and zebra

![Peaking and vectorscope](../images/peaking.jpg)

![Zebra and histogram](../images/zebra.jpg)

The scopes measure the live view, which is a compressed 8-bit picture. They are good for judging exposure and matching cameras, not a replacement for measuring the recorded file.

## Log

![Log](../images/log.jpg)

**Recordings** lists every take with the offset of each camera's confirmation and the duration. **Events** shows connections, errors, markers and what the cameras answered. Set a **marker** with the key M or with a text of your own, e.g. "good take".

**Save as CSV** writes everything into the folder *Logs*. When you quit, the app does this on its own if there were recordings. All times are in UTC.

**Search for timecode** is a research tool for USB. It only reads values and helps to find where a camera hides its running timecode, see the [first tasks](../GOOD_FIRST_ISSUES.md).

## Cameras

![Cameras](../images/cameras.jpg)

Connected cameras with their dropouts, the search in Wi-Fi, connecting by IP address and the simulator. *Disconnect* is locked while a camera is recording.

## Phones and tablets

![Phone](../images/phone.jpg)

The same functions, arranged for a small screen, upright and sideways. Swipe through the tools at the bottom. The display stays on as long as a camera is connected.

## Keys

| Key | Function |
|---|---|
| R | start recording |
| Shift + R | stop recording (two keys, so that nobody stops by accident) |
| 1 – 4 | show this camera large |
| G | Multiview |
| L | LUT on or off |
| F | false color |
| Z | zebra |
| P | peaking |
| X | magnifier |
| M | set a marker |

## Language and about

The app starts in English. To choose another language, click the name of the app at the top left. There you also find the version, the license and the link to the source code.

![About](../images/about.jpg)
