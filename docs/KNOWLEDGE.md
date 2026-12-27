# What we learned

Controlling Lumix cameras from a program of your own is possible, but the interfaces are not documented by the maker. This page collects what cost us the most time, so that it does not cost you the same. It is useful even if you never touch our code.

**Use these facts in any program, whatever its license.** The license of this project is about its code and its texts. A mention is nice, a correction even nicer.

Unless marked otherwise, everything here was seen on our own S5IIX, GH6 and GH5 in December 2026. *Source* means: taken over from [others](PROTOCOL.md#where-the-knowledge-comes-from). Details are in the pages about [Wi-Fi](PROTOCOL_WIFI.md) and [USB](PROTOCOL_USB.md).

## The short version

1. Decide between Wi-Fi (HTTP on port 80, pictures over UDP) and USB (PTP with own operations, camera set to *PC(Tether)*). Both give live view, REC and settings. USB answers faster, Wi-Fi needs no cable.
2. A camera accepts **one** controlling program at a time. Close the session properly, or the camera stays occupied.
3. Send one request at a time, and as few as possible.
4. Believe what the camera *reports*, not what it *acknowledges*.
5. Build a simulated camera first.

## What can hang a camera

| Trap | What happens | What to do |
|---|---|---|
| `recmode` while recording (source, S5II) | freezes until the battery is pulled | check `getstate` directly before, refuse if in doubt |
| asking again after `err_user_refused` (source) | the camera locks up | stop, let a person decide |
| `startstream` again within 8 s | the session is lost | wait |
| pairing again during a recording (source) | ends the recording | never reconnect like this automatically |
| ending the program without closing the USB session | hangs at the next start | close it on every way out, also after errors |
| USB class reset | throws GH5 and GH6 off the bus | do not use it |

All of them are enforced in one place, `core/src/safety.rs`. One gate that every request has to pass is the best decision we made.

## Wi-Fi

- **Several cameras need *Via Network*.** A Lumix opens its own network by default. On the screen where the camera waits for a phone press **DISP.** and it offers to join yours, see [the instructions](user/multicam-own-network.md).
- **The GH5 hides its description.** The path starts with an id of its own that it only announces by multicast (SSDP). GH6 and S5IIX use `/Lumix/Server0/ddd`. Without the description a scan still finds the camera, but not its name: every Lumix we tried answers `GET /cam.cgi?mode=getstate`, even before pairing. The older pairing of the GH5 does not need the description, the newer one does.
- **In playback the field `rec` is missing**, not `off`. Whoever waits for `off` waits forever. That kept our GH6 out for two versions.
- **After pairing the camera jumps to playback by itself** after about 1.5 s. A command sent before that is lost. Wait until the mode has been stable for 2.5 s.
- **A camera that idled for minutes can refuse recording mode** with `err_critical`, and answers `err_busy` from then on. Try once, then ask the person to wake the camera. Repeating makes it worse.
- **After about 12 s of silence the session is gone.** We ask for the state every 3 s.
- **REC worked when `rec` changes**, not when the command is answered.
- **A focus point has to be released** after about 400 ms with `0/0` and `off`, or the next touch is refused.
- **Names of formats round:** `24p`, `30p` and `60p` mean 23.98, 29.97 and 59.94.

## USB

- **macOS shows only one of several Lumix.** It builds its device id from the first 16 characters of the serial number, and on a Lumix they are all zero. Address the others directly and tell them apart by their port.
- **The camera acknowledges nonsense.** Only write values from the list of allowed values it delivers.
- **Between two pictures there is room for one short query.** Several in a row make the picture stutter.
- **Touch focus in video is not half-pressing the shutter.** Set the point, release it, and leave the rest to continuous AF.
- **Pull the cable while recording** and the camera keeps recording. Reconnecting works only after the recording was stopped (S5IIX).

## Several cameras

- Give every camera a thread of its own and let all send at the same planned moment. Our commands leave within a few milliseconds.
- **The answers do not come together.** Over USB within 7 ms. Over Wi-Fi the S5IIX answered about 0.5 s and the GH6 about 1.6 s after the GH5, almost constant over two takes. How this relates to the first recorded frame is **not measured**. Sync with sound, a clap or timecode.
- Compare frame rate, resolution, file format, shutter and white balance *before* recording. It costs nothing and saves takes.

## Pictures and interface

- Live view is a stream of JPEGs, over Wi-Fi one per UDP packet. Draw them with **one** WebGL shader that does LUT, false color, zebra and peaking.
- The picture carries the profile of the camera, e.g. V-Log. Scopes and false color therefore need to know whether they look before or after the LUT.
- **A REC button that is redrawn while the mouse is down loses the click.** Ours reacted only at the third try. Do not redraw while a button is held.
- On macOS the first click into a window in the background only activates it. For a monitor, switch that off (`acceptFirstMouse` in Tauri).

## Testing without a camera

- Simulate a camera **on the network**, with real HTTP and UDP, including its bad habits. Then the same code runs in the test and on the set.
- **A simulator only knows what you taught it.** Ours sent `rec` in playback, all tests were green, and the real GH6 did not connect. Change the simulator first, see the test fail, then fix the program.
- macOS refuses UDP packets above 9216 bytes unless the socket is told otherwise. This only concerns the simulator, which sends pictures, not the app.
- Answer HTTP in one piece. Written in several small parts, an answer can wait for a confirmation.
- On a busy test computer measure when commands *leave*. When a simulated camera answers says more about the computer than about your program.

## Platforms

- One core in Rust and one interface in HTML build for macOS, Windows, Linux, Android and iOS. **Only macOS was tried with cameras.**
- **iPhone and iPad:** searching by multicast needs [permission from Apple](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.networking.multicast). The scan of the network should find the cameras without it, the GH5 then without its name. That is an expectation, nobody has tried it. With a free Apple account an app stops working after 7 days.
- **Android** opens USB devices only after asking the person, and the device needs USB host support.
- **GPL and app stores** do not fit together by themselves. We added a permission to [NOTICE](../NOTICE) from the start, because later every author would have to agree.

## What nobody knows yet

- Where does a Lumix report running timecode? 43 groups of values on the S5IIX were searched over USB without success, not yet with *FREE RUN*.
- How far apart are the first recorded frames of several cameras?
- What does the camera answer while it sleeps?
- How do other models behave? See [tested cameras](CAMERAS.md).

Found an answer? Please add it here with model, firmware and [how you measured it](PROTOCOL.md#changing-a-rule-or-adding-a-command).
