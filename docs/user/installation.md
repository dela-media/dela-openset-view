# Installation

There are two ways: download a finished package, or build the app yourself. Packages appear on the [Releases page](../../../../releases) as soon as the first version is published. Until then, please [build it](../BUILDING.md).

## macOS (12 or newer)

1. Open the `.dmg` and drag **dela OpenSet View** into **Applications**.
2. The app is not signed with a paid Apple certificate, so macOS refuses the first start. Open **System Settings → Privacy & Security**, scroll down and choose **Open Anyway**. This is needed once.
3. macOS asks whether the app may find devices on the local network. Allow it, otherwise Wi-Fi cameras stay invisible.
4. For USB, macOS may also ask for access to the camera. Allow it too.

You can change both later in **System Settings → Privacy & Security**, under *Local Network* and *Camera*.

**Building on a Mac without Xcode:** install the Command Line Tools (`xcode-select --install`) and [Rust](https://rustup.rs), then double-click `build-macos.command`. It builds, checks and starts the app.

## Windows (10 or newer), experimental

Run the installer `…-setup.exe`. Windows SmartScreen warns because the installer is not signed: **More info → Run anyway**. When the firewall asks, allow access in private networks, otherwise the picture over Wi-Fi does not arrive.

## Linux, experimental

- **Debian, Ubuntu:** `sudo apt install ./<package>.deb`. The package also installs the rule that gives you access to the camera over USB. Plug in the camera again afterwards.
- **Other distributions:** make the `.AppImage` executable and start it. For USB copy [`70-lumix-tether.rules`](../../packaging/linux/70-lumix-tether.rules) to `/etc/udev/rules.d/`, run `sudo udevadm control --reload` and plug in the camera again.

## Android (7 or newer), experimental

Install the `.apk` by hand and allow installing from this source. Wi-Fi works on phones and tablets, USB needs a device with USB host support (OTG).

## iPhone and iPad (iOS 15 or newer), experimental

There is no ready-made package yet, because installing needs an Apple account. With a Mac and Xcode you can put the app on your own device, see [Building](../BUILDING.md#iphone-and-ipad).

## Where the app keeps its files

| Platform | Folder |
|---|---|
| macOS | `Movies/dela OpenSet View` |
| Windows, Linux | `Videos/dela OpenSet View` |
| iPhone, iPad | *Files* app → On My iPhone → dela OpenSet View |
| Android | documents folder of the app |

`Logs` holds the CSV files, `LUTs` your LUTs. The names of folders and columns follow the language of the app. Settings of the interface, such as the LUT in use, are stored inside the app.

## Removing the app

Delete the app and, if you no longer need logs and LUTs, the folder above. Nothing else is installed.
