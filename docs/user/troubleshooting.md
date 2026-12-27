# Troubleshooting

Problems of a single model: [S5IIX](cameras/s5iix.md) · [GH6](cameras/gh6.md) · [GH5](cameras/gh5.md)

> **A camera is frozen,** the display is black or no button works: take the battery out briefly. Stop testing, save the log and please tell us what you did last. This must not happen, and we want to find out why.

The most useful information is always in the app under **Log**.

## USB

| Problem | What helps |
|---|---|
| The camera does not appear | USB mode on **PC(Tether)**? A cable with data lines? Another port? Quit Photos, Image Capture and LUMIX Tether, then switch the camera off and on. |
| "The camera does not answer. Is the USB mode set to "PC (Tether)"?" | Another program holds the camera, or the last connection was not closed. Quit the other program, switch the camera off and on. |
| "No live view" | The camera is in another USB mode or in a menu. Set the mode, leave the menu, reconnect. |
| "Connected, but no picture" | The camera is in playback or in a menu. Press the shutter button halfway. |
| Linux: the camera appears, but cannot be opened | The access rule is missing, see [Installation](installation.md#linux-experimental). |
| Only one of several cameras appears | Wait 10 seconds. If it stays that way, open the log: it compares the USB bus with the cameras the system reports. Please send it to us. |
| Touch focus does nothing | Continuous AF on? Lens on AF? "The camera is set to manual focus" means the camera itself reports it. |

## Wi-Fi

| Problem | What helps |
|---|---|
| The search finds nothing | Is the camera waiting for a connection (*Control With Smartphone*, on the GH5 *Remote Shooting & View*)? Are both in the same network? Guest networks separate devices. On macOS, iPhone and iPad allow access to the **local network**. |
| One camera is missing | Search again, or enter its address. The log says which networks were searched and what answered. |
| "Please confirm the connection on the camera" | Look at the camera and choose *Yes*. |
| "The camera refused" | Somebody chose *No*, or the camera has given up. Start *New Connection* on the camera again, then reconnect. The app does not ask twice on its own, because that can lock up the camera. |
| "The camera does not leave playback, perhaps it is asleep" | Press the shutter button halfway, or switch the camera off and on and start remote shooting again. Switch off the [sleep mode](connect-wifi.md#before-the-first-time). |
| "The camera reports "busy"" | Look at its display and close any message. Then choose **Checked, release** in the app. Until then the app sends no further command. |
| "The camera is still occupied" | An earlier connection was not ended. Switch the camera off and on. |
| "Radio gap: the camera keeps recording" | Nothing to do. The app continues when the camera is back. |
| "Session lost, the camera is probably still recording" | Check the camera first. Reconnecting ends a running recording. |
| The picture stutters | Shorter distance, 5 GHz, your own router. *Cameras* shows the number of dropouts. |
| Windows: connected, but no picture | The firewall blocks it. Allow the app in private networks. |

## Recording

| Problem | What helps |
|---|---|
| "The camera acknowledged, but is not recording" | Check the card, its write protection and the video mode. |
| The REC button has a red frame | The recording formats differ. The line at the top says how. |
| "The camera refuses … Check video mode and memory card" | Turn the mode dial to video, check the card. |

## Reporting a problem

Use the [form for problems](../../../../issues/new/choose) and attach the CSV from **Log → Save as CSV**. It contains the names of your cameras, addresses in your local network and your markers, but no pictures and no complete serial numbers. Please read it before you publish it.
