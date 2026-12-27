# Connecting over USB

**Step by step for your camera:** [S5IIX](cameras/s5iix.md) · [GH6](cameras/gh6.md) · [GH5](cameras/gh5.md)

USB is the most reliable way: a large picture with little delay, no radio, nothing to pair.

## You need

- a Lumix with the USB mode **PC(Tether)**. Tested so far: S5IIX, GH6, GH5, see [tested cameras](../CAMERAS.md).
- a USB cable that carries **data**. Many charging cables do not.
- charged batteries

## Step by step

1. **Quit programs that grab the camera:** Photos, Image Capture, LUMIX Tether, LUMIX Webcam Software. Only one program can talk to a camera at a time.
2. **Set the USB mode on the camera.**

   | Camera | Menu |
   |---|---|
   | S5IIX, GH6 and other recent bodies | **MENU/SET → Setup → IN/OUT → USB → USB Mode → PC(Tether)** |
   | GH5 | **MENU/SET → Setup → USB Mode → PC(Tether)** |

   If it is set to *Select on connection*, the camera asks each time you plug it in. Setting it firmly to *PC(Tether)* saves that step.
3. **Turn the mode dial to video.**
4. **Plug in the cable** and switch the camera on. It appears in the app on its own, usually within a few seconds.

On the camera's display a symbol for the PC connection appears. While connected this way, the camera's Wi-Fi and Bluetooth are off.

## Several cameras over USB

Plug in one after the other, directly or through a hub. Up to four are shown together. A hub with its own power supply is recommended.

The app tells the cameras apart by their USB port, because the serial numbers Lumix cameras report over USB are not reliable. If you move a camera to another port, it counts as a new connection.

## Good to know

- **The cable is pulled while recording:** the camera keeps recording. The app can only reconnect after you have stopped the recording on the camera.
- **Touch focus in video:** set the camera to continuous AF and the lens to AF. A click moves the focus point and the camera follows. How fast it follows is set on the camera (AF speed and sensitivity).
- **Shutter** is shown but cannot be changed in the app, on purpose: nobody should change it by accident while recording.
- **Always quit the app normally.** It says goodbye to every camera first. Otherwise a camera can hang at the next start until you switch it off and on.

It does not work? → [Troubleshooting](troubleshooting.md#usb)
