# Connecting the Panasonic Lumix GH6

Step by step over USB, directly over Wi-Fi, and in a Wi-Fi network of your own together with other cameras. With the error messages we ran into, so that you do not have to.

Model DC-GH6, tested with firmware 3.01, macOS. Other cameras: [S5IIX](s5iix.md), [GH5](gh5.md)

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

1. **MENU/SET → Setup → IN/OUT → Wi-Fi → Wi-Fi Function → New Connection → Control With Smartphone**
   (Some of Panasonic's pages call the last entry *Remote Shooting & View*. On our GH6 with firmware 3.01 it is *Control With Smartphone*.)
2. The camera now waits for a phone and shows its own network name. **Do not join it.** Press **DISP.** instead. Without this step the camera only offers a direct connection.
3. Choose **Via Network** and press **MENU/SET**.
4. Choose **From List**. The camera searches for networks and lists them. Press **DISP.** to search again. Yours is not in the list? Choose **Manual Input** and enter its name.
5. Pick your Wi-Fi. Enter its password, then **Set**.
6. The camera connects. Leave it waiting.

Instead of *From List* there are also *WPS (Push-Button)* and *WPS (PIN code)*, for routers with WPS.

The GH6 can use networks with **WPA3**, WPA2, WPA2/WPA or without encryption.

**In the app:**

7. Connect your computer to the **same** Wi-Fi.
8. **Cameras → Search network**. It takes a few seconds.
9. Press **Connect** next to the GH6.
10. If the camera asks, choose **Yes** on its display.
11. The camera may show playback for a moment. Wait about 10 seconds and do not press anything.

**It worked if** you see the live picture and the green dot next to the name.

**Next time** choose one of these ways:

- Steps 1 to 3 again. The camera connects to the last network by itself. For another one press **DISP.**
- **Wi-Fi Function → Select a destination from History**, then the entry. Save an entry you need often: select it there, press the right cursor button and give it a name. It then appears under *Select a destination from Favorite*.

**To disconnect on the camera:** Wi-Fi Function → **Yes**.

The camera keeps the network. Before you sell or lend it, reset the network settings with *Reset* in the setup menu. That also deletes History and Favorite.

More than one camera? → [Several Lumix in one network](../multicam-own-network.md)

## 3. Directly, without a router

Good for **one** camera on the road.

1. **MENU/SET → Setup → IN/OUT → Wi-Fi → Wi-Fi Function → New Connection → Control With Smartphone**
2. The camera shows its network name (SSID) and, if switched on, a password. You switch the password on under **MENU/SET → Setup → IN/OUT → Wi-Fi → Wi-Fi Setup → Wi-Fi Password**. Without it anybody nearby can join.
3. Join this network on your computer, like any other Wi-Fi. "No internet" is correct.
4. In the app: **Cameras → Search network**, then **Connect**.
5. If the camera asks, choose **Yes**.

## What we ran into with the GH6

### The menu only offers a smartphone, not my Wi-Fi

- **What we saw:** after *Control With Smartphone* the GH6 shows its own network and waits for a phone. That anything else is possible is easy to overlook.
- **What to do:** press **DISP.** on exactly this screen. Now *Via Network* and *Direct* appear.

### "The camera does not switch to recording mode" or "busy"

- **What we saw:** the GH6 can take longer than 5 seconds to change from playback to recording mode. A second command during that time only earns `err_busy`.
- **What to do:** wait, do not press anything. The app gives the camera 45 seconds. If a message remains on the camera display, close it, then choose **Checked, release** or **Reconnect** in the app.
- **For developers:** wait up to 15 s for the answer, leave at least 10 s between two attempts, and believe only the state, not the answer.

### The camera stays in playback

- **What we saw:** after several idle minutes the GH6 rejected recording mode with `err_critical`. We suspect that it was asleep, but did not measure that.
- **What to do:** press the shutter button halfway, or switch the camera off and on, then choose *Control With Smartphone → DISP. → Via Network* again. Switch sleep mode off, so that it does not happen again.

### The battery level is missing

The GH6 sometimes reports `-1/5`, which means "unknown". The app then hides the level. Look at the camera.

## Error messages

| Message in the app | Reason | What to do |
|---|---|---|
| "The camera does not answer. Is the USB mode set to "PC (Tether)"?" | wrong USB mode, or another program holds the camera | Set the mode, quit the other program, switch the camera off and on |
| "No live view … Set the USB mode to "PC (Tether)" and reconnect." | wrong USB mode or a menu is open | Set the mode, leave the menu, reconnect |
| "Connected, but no picture (camera in the menu or in playback?)" | menu or playback | Press the shutter button halfway |
| "No Lumix at this address. Is the camera on and in the same Wi-Fi?" | different networks, a guest network, or the camera sleeps | Same network for both, no guest network, wake the camera |
| "Please confirm the connection on the camera" | the camera waits for you | Choose *Yes* on its display |
| "The camera refused …" | *No* was chosen, or the camera gave up waiting | Choose *New Connection → Control With Smartphone → DISP. → Via Network* again on the camera, then reconnect. The app never asks twice by itself, that can lock up a Lumix |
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
| ISO and iris | not tried | not tried |
| White balance | yes | not tried |
| Direct connection to the network of the camera | – | live view yes, the rest not tried |

Answered a common start about 1.6 s after the GH5 over Wi-Fi (two takes), the slowest of our three. Over USB all cameras answered within 7 ms.

"Not tried" means exactly that. Please [report](../../../../../issues/new/choose) what you find out.

Menu names are taken from Panasonic's manual for the GH6: [Connecting to a smartphone](https://eww.pavc.panasonic.co.jp/dscoi/DC-GH6/html/DC-GH6_DVQP2441_eng/0125.html), [Via Network, Direct, History](https://eww.pavc.panasonic.co.jp/dscoi/DC-GH6/html/DC-GH6_DVQP2441_eng/0128.html), [Setup menu](https://eww.pavc.panasonic.co.jp/dscoi/DC-GH6/html/DC-GH6_DVQP2441_eng/0115.html). The notes on the [firmware updates](https://eww.pavc.panasonic.co.jp/dscoi/DC-GH6/html/DC-GH6_DVQP2441_eng/0151.html) 2.0 to 3.0 list no change of these menus. The entry *Control With Smartphone* was checked on the camera on 28 December 2026.
