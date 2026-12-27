# Connecting the Panasonic Lumix S5IIX

Step by step over USB, directly over Wi-Fi, and in a Wi-Fi network of your own together with other cameras. With the error messages we ran into, so that you do not have to.

Model DC-S5M2X, tested with firmware 2.74, macOS. Other cameras: [GH6](gh6.md), [GH5](gh5.md)

| I want to | Go to |
|---|---|
| the most reliable connection | [USB](#1-usb) |
| **several cameras at once, without cables** | [Your own Wi-Fi network](#2-your-own-wi-fi-network) |
| one camera without a router | [Directly](#3-directly-without-a-router) |
| solve a problem | [Error messages](#error-messages) |

## Prepare the camera once

1. **MENU/SET → Setup → Monitor / Display → Power Save Mode**: set *Sleep Mode* and *Sleep Mode(Wi-Fi)* to **OFF**. A sleeping camera does not connect, or drops out later. To wake it, press the shutter button halfway.
2. Turn the mode dial to **video**, insert a card and a charged battery.
3. Quit everything else that talks to the camera: LUMIX Sync, LUMIX Lab, LUMIX Tether, Photos, Image Capture. **A Lumix accepts only one program at a time.**

## 1. USB

You need:

- a USB cable that carries **data**. Many charging cables do not.

Then:

1. On the camera: **MENU/SET → Setup → IN/OUT → USB → USB Mode → PC(Tether)**. In the setting *Select on connection* the camera asks each time instead.
2. Start the app.
3. Plug in the cable and switch the camera on.
4. The camera appears on its own within a few seconds. Wi-Fi and Bluetooth of the camera are off meanwhile.

**It worked if** you see the live picture and the green dot next to the name.

Several cameras: plug in one after the other, up to four, preferably on a hub with its own power supply.

## 2. Your own Wi-Fi network

The camera joins **your** Wi-Fi, for example at home or from a travel router. Your computer stays in the same network, keeps its internet, and can control several cameras at once.

**On the camera, once:**

1. Press **MENU/SET** and go to **Setup** (wrench) **→ IN/OUT → LAN / Wi-Fi**.
2. Choose **Wi-Fi Function**. (*LAN / Wi-Fi Setup* below it is for passwords and names, you do not need it here.)
3. Choose **Control With Smartphone**. The two entries below it, *Select a destination from History* and *from Favorite*, are for later.
4. The camera asks you to scan a QR code or to enter its password on a phone. **Do neither.** This would be the direct connection for a single device. Look at the bottom of the screen: next to **DISP.** it says "Change method". Press **DISP.**
5. The screen "Select a connection method" offers **Via Network** and *Direct*. Choose **Via Network**.
6. The first time: choose **From List**. The camera lists the Wi-Fi networks around it. Pick yours, enter its password and connect. (*WPS* is the alternative if your router has such a button.)
   The camera **saves the network and its password.** From then on it skips this step and connects at once. The wrong one? Press **DISP.** ("Change destination") while it is connecting.
7. The camera shows the name of your Wi-Fi and "Connecting…".
8. "The network connection is complete" appears, and the camera asks you to start LUMIX Sync. **Do not start LUMIX Sync.** The camera is now waiting for any app, also for this one. Leave it on this screen.

> Your menu looks different? Panasonic's instructions describe another way, probably from an earlier firmware: **Wi-Fi → Wi-Fi Function → New Connection → Remote Shooting & View**, then **DISP.** as well. The hints next to DISP. are translated from a German menu, the English wording may differ slightly.

**In the app:**

9. Connect your computer to the **same** Wi-Fi.
10. **Cameras → Search network**. It takes a few seconds.
11. Press **Connect** next to the S5IIX.
12. If the camera asks, choose **Yes** on its display.
13. The camera may show playback for a moment. Wait about 10 seconds and do not press anything.

**It worked if** you see the live picture and the green dot next to the name.

**Next time** you do not need the password again. Either go through steps 1 to 5, and the camera connects by itself, or open the saved connection under **Wi-Fi Function → Select a destination from History**.

The password stays in the camera. Before you sell or lend it, reset the network settings in the setup menu.

More than one camera? → [Several Lumix in one network](../multicam-own-network.md)

## 3. Directly, without a router

Good for **one** camera on the road.

1. **MENU/SET → Setup → IN/OUT → LAN / Wi-Fi → Wi-Fi Function → Control With Smartphone**
2. The camera shows its network name (SSID) and, if switched on, a password. You switch the password on under **LAN / Wi-Fi Setup → Wi-Fi Password**. Without it anybody nearby can join.
3. Join this network on your computer, like any other Wi-Fi. "No internet" is correct.
4. In the app: **Cameras → Search network**, then **Connect**.
5. If the camera asks, choose **Yes**.

## What we ran into with the S5IIX

### Playback appears right after connecting

- **What we saw:** about 1.5 s after pairing the S5IIX jumps to playback by itself. Then the app switches it back to recording mode.
- **What to do:** nothing. Do not press a button for about 10 seconds.
- **For developers:** a command for recording mode sent before the jump is lost. In playback the field `rec` is missing from the answer to `getstate`. Our first versions waited for it and never connected.

### The camera stays in playback and then reports "busy"

- **What we saw:** the S5IIX had waited for several minutes. It rejected recording mode with `err_critical` and answered every further attempt with `err_busy`. We suspect that it was asleep, but did not measure that.
- **What to do:** press the shutter button halfway, or switch the camera off and on, then choose *Control With Smartphone → DISP. → Via Network* again. Switch sleep mode off, so that it does not happen again.

### The USB cable was pulled while recording

- **What we saw:** the camera goes on recording, but does not come back to the app.
- **What to do:** stop the recording **on the camera**, then it reconnects.

## Error messages

| Message in the app | Reason | What to do |
|---|---|---|
| "The camera does not answer. Is the USB mode set to "PC (Tether)"?" | wrong USB mode, or another program holds the camera | Set the mode, quit the other program, switch the camera off and on |
| "No live view … Set the USB mode to "PC (Tether)" and reconnect." | wrong USB mode or a menu is open | Set the mode, leave the menu, reconnect |
| "Connected, but no picture (camera in the menu or in playback?)" | menu or playback | Press the shutter button halfway |
| "No Lumix at this address. Is the camera on and in the same Wi-Fi?" | different networks, a guest network, or the camera sleeps | Same network for both, no guest network, wake the camera |
| "Please confirm the connection on the camera" | the camera waits for you | Choose *Yes* on its display |
| "The camera refused …" | *No* was chosen, or the camera gave up waiting | Choose *Control With Smartphone → DISP. → Via Network* again on the camera, then reconnect. The app never asks twice by itself, that can lock up a Lumix |
| "The camera accepts no connection. Please restart "Remote Shooting → Via Network" there." | an old session is still open | Start the connection again on the camera, or switch it off and on |
| "The camera does not leave playback, perhaps it is asleep …" | rejected recording mode | Shutter button halfway, or off and on, then *Control With Smartphone → DISP. → Via Network* again |
| "The camera is busy. Please close the message on the camera display." | a message waits on the camera | Close it, then **Checked, release** in the app |
| "The camera is still occupied. Please switch it off and on again." | the last connection was not ended | Off and on |
| "Radio gap: the camera keeps recording" | short loss of the signal | Nothing, the app continues by itself |
| "Session lost, the camera is probably still recording …" | longer loss of the signal | **Look at the camera first.** Reconnecting ends a running recording |
| "The camera acknowledged, but is not recording" | card full, locked or missing, or not in video mode | Check card and mode dial |

> **The camera is frozen and no button works?** Take the battery out for a moment. Then please [tell us](../../../../../issues/new/choose) what happened last.

Nothing here helps? → [Troubleshooting](../troubleshooting.md)

## What was tested with this camera

| | USB | Wi-Fi |
|---|---|---|
| Live view, REC, touch focus, check of formats | yes | yes |
| ISO and iris | yes | not tried |
| White balance | yes | not tried |
| Direct connection to the network of the camera | – | not tried on this camera |

Answered a common start about 0.5 s after the GH5 over Wi-Fi (two takes). Over USB all cameras answered within 7 ms.

"Not tried" means exactly that. Please [report](../../../../../issues/new/choose) what you find out.

The steps in your own Wi-Fi network were followed on the camera itself on 27 December 2026. Other menus follow Panasonic's documentation: [Wi-Fi connection of the DC-S5M2X](https://av.jpn.support.panasonic.com/support/global/cs/soft/lumix_sync/en/DC-S5M2X/connect_wf.html). The wording can differ between firmware versions.
