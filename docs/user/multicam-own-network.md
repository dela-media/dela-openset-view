# Several Lumix cameras in your own Wi-Fi

Watch and start up to four Lumix cameras together, without cables, in your home network or with a small travel router. Tested with a S5IIX, a GH6 and a GH5 at the same time.

![Three simulated cameras recording together](../images/multiview.jpg)

## The idea

By default every Lumix opens a network **of its own** and waits for one phone. Your computer can only be in one Wi-Fi at a time, so this ends with a single camera.

The way out is one button that is easy to overlook: on the screen where the camera waits for a phone, press **DISP.** and choose **Via Network**. The camera then joins **your** network like any other device.

```
 default:          phone ))) camera              one camera, no internet

 via network:      S5IIX  )))
                   GH6    )))  your router  ((( computer with the app
                   GH5    )))                  all cameras, one REC button
```

## Step by step

### 1. The network

- **Use your own router.** At home the normal Wi-Fi is fine. On location take a small travel router, only for cameras and app. It needs no internet.
- **No guest network.** Guest networks usually separate the devices from each other, and the app finds nothing. In the router this is also called *client isolation* or *AP isolation*.
- Protect it with a password. Lumix cameras send their picture unencrypted, everybody in the same network can see it.
- **Encryption:** WPA2, or a mixed mode of WPA2 and WPA3. The manual of the GH5 does not list WPA3.
- **5 GHz** is usually less crowded than 2.4 GHz, if your cameras and your country allow it.

### 2. Every camera, once

1. Switch off sleep mode. The menu for each camera is in its own instructions, see below.
2. Turn the mode dial to video.
3. Open the menu:

   | Camera | Menu |
   |---|---|
   | S5IIX | Setup → IN/OUT → LAN / Wi-Fi → **Wi-Fi Function → Control With Smartphone** |
   | GH6 | Setup → IN/OUT → Wi-Fi → **Wi-Fi Function → New Connection → Control With Smartphone** |
   | GH5 | Setup → Wi-Fi → **Wi-Fi Function → New Connection → Remote Shooting & View** |

4. The camera waits for a phone. Do not scan or join anything, press **DISP.**
5. **Via Network → From List**. The camera lists the networks around it: pick yours, enter its password, connect. It saves both, so you do this only once.
6. Leave the camera waiting. The S5IIX reports "The network connection is complete" and asks you to start LUMIX Sync: do not start it.

Exact menus and known problems:

| Camera | Instructions |
|---|---|
| S5IIX | [cameras/s5iix.md](cameras/s5iix.md) |
| GH6 | [cameras/gh6.md](cameras/gh6.md) |
| GH5 | [cameras/gh5.md](cameras/gh5.md) |
| others | not tried by us, please [report](../../../../issues/new/choose) differences |

### 3. The app

1. Connect the computer to the same network.
2. macOS asks whether the app may access the **local network**: allow it.
3. **Cameras → Search network**
4. Press **Connect**, one camera after the other. Wait for the picture before you go on to the next one.
5. Choose **Multiview** at the top.

### 4. Before you record

1. Look at the line at the top. The app compares frame rate, resolution, file format, shutter and white balance, and warns if they differ.
2. Make a test: **REC all**, wait a few seconds, **Stop all**. Check that every camera has the clip.
3. **Clap once at the start of every take.** The cameras do not confirm the start at the same moment. In our test the S5IIX answered about 0.5 s and the GH6 about 1.6 s after the GH5. How far apart the first frames are has not been measured.

## Next time

Switch the cameras on, go through the same menu up to **DISP. → Via Network**. They have saved the network and its password. Or open the saved connection under *Select a destination from History*. Then **Search network**.

## If a camera is missing

Go through this list from the top:

1. Is the camera still on its waiting screen, or has it gone to sleep? Press the shutter button halfway and start again.
2. Did you press **DISP.** and choose *Via Network*? If the camera shows its own network name, it is still waiting for a direct connection.
3. Are camera and computer in the same network, not in a guest network?
4. Is another program or phone connected, for example LUMIX Sync on a phone nearby? Quit it.
5. Search a second time. The answer of a camera can get lost.
6. Look up the address of the camera in your router and enter it under **Cameras → IP address**.
7. Is the app allowed to use the local network? On the Mac: System Settings → Privacy & Security → Local Network.
8. Open **Log**. It says which networks were searched and what answered.

## If something happens while recording

| Situation | What it means |
|---|---|
| The picture freezes, "Radio gap" | The camera **goes on recording** on its card. The app continues when the signal is back. |
| "Session lost, the camera is probably still recording" | Do not reconnect yet. That ends the recording. Finish the take on the camera first. |
| You want to close the app | Stop the recording first. |

All messages: [Troubleshooting](troubleshooting.md). For developers: [Wi-Fi protocol](../PROTOCOL_WIFI.md) and [what we learned](../KNOWLEDGE.md).
