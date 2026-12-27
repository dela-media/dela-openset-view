# Connecting the Panasonic Lumix GH5

Step by step over USB, directly over Wi-Fi, and in a Wi-Fi network of your own together with other cameras. With the error messages we ran into, so that you do not have to.

Model DC-GH5, tested with macOS. Other cameras: [S5IIX](s5iix.md), [GH6](gh6.md)

| I want to | Go to |
|---|---|
| the most reliable connection | [USB](#1-usb) |
| **several cameras at once, without cables** | [Your own Wi-Fi network](#2-your-own-wi-fi-network) |
| one camera without a router | [Directly](#3-directly-without-a-router) |
| solve a problem | [Error messages](#error-messages) |

## Prepare the camera once

1. **MENU/SET → Setup → Economy**: set *Sleep Mode* and *Sleep Mode(Wi-Fi)* to **OFF**. A sleeping camera does not connect, or drops out later. To wake it, press the shutter button halfway.
2. Turn the mode dial to **video**, insert a card and a charged battery.
3. Quit everything else that talks to the camera: LUMIX Sync, LUMIX Lab, LUMIX Tether, Photos, Image Capture. **A Lumix accepts only one program at a time.**

## 1. USB

You need:

- a USB cable that carries **data**. Many charging cables do not.
- **firmware 2.0 or newer.** Older versions have no *PC(Tether)*. You see yours under **Setup → Version Disp.**
- Panasonic asks for the supplied cable and a USB 3.0 port

Then:

1. On the camera: **MENU/SET → Setup → USB Mode → PC(Tether)**. In the setting *Select on connection* the camera asks each time instead.
2. Start the app.
3. Plug in the cable and switch the camera on.
4. The camera appears on its own within a few seconds. Wi-Fi and Bluetooth of the camera are off meanwhile.

**It worked if** you see the live picture and the green dot next to the name.

Several cameras: plug in one after the other, up to four, preferably on a hub with its own power supply.

## 2. Your own Wi-Fi network

The camera joins **your** Wi-Fi, for example at home or from a travel router. Your computer stays in the same network, keeps its internet, and can control several cameras at once.

**On the camera, once:**

1. **MENU/SET → Setup → Wi-Fi → Wi-Fi Function → New Connection → Remote Shooting & View**
   (In a German menu the last entry is called *Aufnahme & Ansicht über Fernbedienung*.)
2. The camera now waits for a phone and shows its own network name. **Do not join it.** Press **DISP.** instead. Without this step the camera only offers a direct connection.
3. Choose **Via Network**.
4. Choose **From List**. The camera searches for networks and lists them. Press **DISP.** to search again. Yours is not in the list? Choose **Manual Input** and enter its name.
5. Pick your Wi-Fi and enter its password.
6. The camera connects. Leave it waiting.

Instead of *From List* there are also *WPS (Push-Button)* and *WPS (PIN code)*, for routers with WPS.

> **Check your router:** the manual of the GH5 lists WPA2, WPA2/WPA and no encryption, but **not WPA3**. If your router only allows WPA3, switch it to WPA2 or to a mixed mode of WPA2 and WPA3.

**Shortcut:** the **Wi-Fi button** (Fn7 at the time of purchase) replaces the way through the menu. Press **Wi-Fi**, then **DISP.**, then **New Connection → Remote Shooting & View**, then **DISP.** again, and go on with step 3.

**In the app:**

7. Connect your computer to the **same** Wi-Fi.
8. **Cameras → Search network**. It takes a few seconds.
9. Press **Connect** next to the GH5.
10. If the camera asks, choose **Yes** on its display.
11. The camera may show playback for a moment. Wait about 10 seconds and do not press anything.

**It worked if** you see the live picture and the green dot next to the name.

**Next time** you do not need the password again, the camera has saved it. Choose one of these ways:

- Steps 1 to 3 again. The camera connects to the last network by itself. For another one press **DISP.**
- **Setup → Wi-Fi → Wi-Fi Function → Select a destination from History**, then the entry. Save an entry you need often: select it there, press the right cursor button and give it a name. It then appears under *Select a destination from Favorite*.

**To disconnect on the camera:** switch to recording mode, then Setup → Wi-Fi → Wi-Fi Function → **Yes**.

The password stays in the camera. Before you sell or lend it: **Setup → Reset Network Settings**.

More than one camera? → [Several Lumix in one network](../multicam-own-network.md)

## 3. Directly, without a router

Good for **one** camera on the road.

1. **MENU/SET → Setup → Wi-Fi → Wi-Fi Function → New Connection → Remote Shooting & View**
2. The camera shows its network name (SSID) and, if switched on, a password. You switch the password on under **MENU/SET → Setup → Wi-Fi → Wi-Fi Setup → Wi-Fi Password**. Without it anybody nearby can join.
3. Join this network on your computer, like any other Wi-Fi. "No internet" is correct.
4. In the app: **Cameras → Search network**, then **Connect**.
5. If the camera asks, choose **Yes**.

## What we ran into with the GH5

### The camera is in the Wi-Fi, but the app does not find it

- **What we saw:** router and camera both said "connected", other Lumix cameras appeared, the GH5 did not. It keeps its description at an address of its own and only announces it by multicast.
- **What to do:** use version 0.2.4 of the app or newer, and choose **Search network** a second time. If it still does not appear, look up its address in your router and enter it under **Cameras → IP address**.
- **For developers:** the path is `/<own id>/Server0/ddd`, not `/Lumix/Server0/ddd`. Without multicast `GET /cam.cgi?mode=getstate` on port 80 still finds the camera.

### The camera appears as "Lumix" with an IP address instead of its name

Its announcement got lost, for example because the router blocks multicast. Connect it anyway: the older pairing of the GH5 does not need the name. (That follows from the protocol, we have not tried it.)

### Menus differ from other instructions

On the GH5 there is no *IN/OUT* in the setup menu. *Wi-Fi* and *USB Mode* are directly in **Setup**, and the power saving menu is called *Economy*.

### The preview runs at 30 frames per second, but I record 25p

That is normal for the GH5. The preview has its own frame rate, the recording keeps the format you set.

## Error messages

| Message in the app | Reason | What to do |
|---|---|---|
| "The camera does not answer. Is the USB mode set to "PC (Tether)"?" | wrong USB mode, or another program holds the camera | Set the mode, quit the other program, switch the camera off and on |
| "No live view … Set the USB mode to "PC (Tether)" and reconnect." | wrong USB mode or a menu is open | Set the mode, leave the menu, reconnect |
| "Connected, but no picture (camera in the menu or in playback?)" | menu or playback | Press the shutter button halfway |
| "No Lumix at this address. Is the camera on and in the same Wi-Fi?" | different networks, a guest network, or the camera sleeps | Same network for both, no guest network, wake the camera |
| "Please confirm the connection on the camera" | the camera waits for you | Choose *Yes* on its display |
| "The camera refused …" | *No* was chosen, or the camera gave up waiting | Choose *New Connection → Remote Shooting & View → DISP. → Via Network* again on the camera, then reconnect. The app never asks twice by itself, that can lock up a Lumix |
| "The camera accepts no connection. Please restart "Remote Shooting → Via Network" there." | an old session is still open | Start the connection again on the camera, or switch it off and on |
| "The camera does not leave playback, perhaps it is asleep …" | rejected recording mode | Shutter button halfway, or off and on, then *New Connection → Remote Shooting & View → DISP. → Via Network* again |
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
| Direct connection to the network of the camera | – | not tried on this camera |

The first of our three cameras to answer a common start over Wi-Fi. Over USB all cameras answered within 7 ms.

"Not tried" means exactly that. Please [report](../../../../../issues/new/choose) what you find out.

Menu names are taken from Panasonic's manual for the GH5: [Changing the connection method](https://www.manualowl.com/m/Panasonic/LUMIX-GH5/Manual/624840?page=272), [Via Network](https://www.manualowl.com/m/Panasonic/LUMIX-GH5/Manual/624840?page=300), [From List](https://www.manualowl.com/m/Panasonic/LUMIX-GH5/Manual/624840?page=301), [History and Favorite](https://www.manualowl.com/m/Panasonic/LUMIX-GH5/Manual/624840?page=303), [Economy](https://www.manualslib.com/manual/1252486/Panasonic-Dc-Gh5.html?page=237), and from the [notes on firmware 2.0](https://av.jpn.support.panasonic.com/share2/eww/en/dsc/fts/pdf/GH5_V20_ENG.pdf) for USB. The entry *Remote Shooting & View* was checked on the camera on 28 December 2026.
