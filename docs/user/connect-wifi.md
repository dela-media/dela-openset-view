# Connecting over Wi-Fi

**Step by step for your camera:** [S5IIX](cameras/s5iix.md) · [GH6](cameras/gh6.md) · [GH5](cameras/gh5.md) · **[Several cameras in your own network](multicam-own-network.md)**

There are two ways. Choose by the number of cameras:

| | Camera's own network ("Direct") | Common network ("Via Network") |
|---|---|---|
| Good for | one camera, on the road, no router | several cameras, multicam |
| Needs | nothing else | a router or hotspot |
| Your device | joins the camera's network and has no internet meanwhile | stays in its usual Wi-Fi |

**Only one device or app can control a Lumix at a time.** Close LUMIX Sync, LUMIX Lab and other apps before you connect.

## Before the first time

Switch off **sleep mode** on the camera. A sleeping camera does not accept the connection, or loses it in the middle of a take.

*MENU/SET → Setup → Monitor / Display → Power Save Mode*: set **Sleep Mode** to OFF and, if your camera has it, **Sleep Mode(Wi-Fi)** to OFF. On the GH5 the menu is called *Economy*.

## Start remote shooting on the camera

| Camera | Menu |
|---|---|
| S5IIX | **MENU/SET → Setup → IN/OUT → LAN / Wi-Fi → Wi-Fi Function → Control With Smartphone** |
| GH6 and other recent bodies | **MENU/SET → Setup → IN/OUT → Wi-Fi → Wi-Fi Function → New Connection → Remote Shooting & View** |
| GH5 | **MENU/SET → Setup → Wi-Fi → Wi-Fi Function → New Connection → Remote Shooting & View** |

Depending on the firmware the last entry is called *Control with Smartphone*. The camera now shows its network name (SSID) and waits.

## Way 1: one camera, directly

1. Start remote shooting as above. The camera shows its **SSID** and, if switched on, a password.
2. Join this network on your computer, tablet or phone, as you would join any Wi-Fi.
3. In the app: **Cameras → Search network**, then **Connect**.
4. If the camera asks, confirm the connection on its display.

Your device reports "no internet". That is correct. Some phones leave such a network on their own; tell them to stay.

## Way 2: several cameras in one network

Do this once for every camera:

1. Start remote shooting as above.
2. When the camera shows its own network, press **DISP.**
3. Choose **Via Network**.
4. Choose how to find the router: **From List**, pick your Wi-Fi and enter its password. *WPS* works too if your router supports it.
5. The camera connects and waits.

Next time the camera uses the same network again. To change it, press **DISP.** after choosing *Via Network*.

In the app, with your device in the **same** network: **Cameras → Search network**. The search takes a few seconds and lists every Lumix that waits. Connect them one after the other.

After pairing, the camera changes to playback for a moment and then back to recording. That is normal and takes a few seconds, on the GH6 sometimes longer. Do not press anything on the camera during that time.

## If the search finds nothing

You can also enter the address of the camera: **Cameras → IP address → Connect**. Your router lists the addresses of all devices.

## Advice for the set

- **Use your own router.** A small travel router on 5 GHz, only for the cameras and the app, is far better than the Wi-Fi of a location. Guest networks usually separate devices from each other, and the app then finds nothing.
- **Radio gaps do not stop a recording.** The camera keeps recording on its card. The app shows "Radio gap" and continues when the camera is back.
- **Do not reconnect a camera that is still recording.** Pairing again ends the recording. The app never does it on its own and warns you.
- **The picture is not encrypted.** Lumix cameras send it openly. Anybody in the same Wi-Fi can see it, so protect the network with a password.
- **Start offset:** cameras confirm the start at different speeds. In one test (two takes, 27 December 2026) the S5IIX confirmed about 0.5 s and the GH6 about 1.6 s after the GH5. This is the time of the confirmation, not necessarily of the first frame. Clap once, or use timecode, for syncing.

It does not work? → [Troubleshooting](troubleshooting.md#wi-fi)
