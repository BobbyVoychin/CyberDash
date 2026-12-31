# CyberDash

**CyberDash is a free, open source, lightweight system monitor and desktop dashboard for Windows 11.**
It shows your CPU, RAM, GPU, drives, network, temperatures, weather and time in one small window on your desktop.

## Download for Windows 11

| | Download | Who needs it |
| --- | --- | --- |
| **1. CyberDash** | **[CyberDash-1.6.10-windows.exe](https://github.com/BobbyVoychin/CyberDash/releases/download/v1.6.10/CyberDash-1.6.10-windows.exe)** (3 MB) | Everyone. This is the standard installer, with the whole app. |
| **2. CPU temperature** (optional) | **[CyberDash-CPU-temperature-1.0.2.exe](https://github.com/BobbyVoychin/CyberDash/releases/download/v1.6.10/CyberDash-CPU-temperature-1.0.2.exe)** (5.5 MB) | Only if you also want the temperature of your processor. Install CyberDash first. |

Both are free. [How to install](#install) · [Checksums and what is new](https://github.com/BobbyVoychin/CyberDash/releases/latest)

![CyberDash in its four modes: Noob, Player, Tryhard and Nightmare](docs/pictures/modes.png)

### What is what

- **CyberDash** is the app. It shows everything on this page except the CPU temperature. No admin rights, no driver.
- **CPU temperature** is an add-on, not a second app. Windows gives that one number only to a driver, so the add-on installs one, with a small helper, and asks for admin rights once. It is separate so that nobody gets a driver they did not ask for. Some games may refuse the driver: [read this first](#cpu-temperature).
- **Not sure?** Take only the first. You can add the second at any time.

### Why CyberDash

- **Light.** One small program, about 9 MB of RAM and 0.1% of the CPU.
- **Harmless.** No admin rights needed, no account, no tracking. Nothing goes online until you ask for it, such as weather for your town, or choose Nightmare, which also shows your public IP. One switch, the **Tinfoil hat**, keeps it offline for good. [Every detail](SECURITY.md) and the [privacy policy](PRIVACY.md).
- **Yours.** Four modes, four themes, any size, and everything on it can be hidden.

## Install

1. Download [CyberDash](https://github.com/BobbyVoychin/CyberDash/releases/download/v1.6.10/CyberDash-1.6.10-windows.exe). Every version is on the [Releases page](https://github.com/BobbyVoychin/CyberDash/releases/latest).
2. Open it. If Windows says it protected your PC, it does not know this new app yet. [Check your download](SECURITY.md#checking-your-download), then click **More info**, **Run anyway**. [Other warnings](SECURITY.md#why-you-may-see-a-warning).
3. Click **Install**, then **Finish**. CyberDash appears on your desktop. The last page also offers a shortcut there; untick it if you do not want one. An update does not ask again.

**To have it ready when you sign in**, switch on **Start with the computer** in the menu, under Settings. It then starts at once instead of waiting behind your other start-up apps, so it is not in the start-up list of Task Manager: this switch turns it on and off.

**Right-click the dashboard** to change anything. Drag it where you want it. Its icon by the clock opens the same menu.

## What it shows

| | Always | In more detail |
| --- | --- | --- |
| **CPU** | use, speed now and at most | temperature\*, busiest apps, busiest core, cores and threads, history |
| **RAM** | use, amount used | free memory, busiest apps, type and speed, history |
| **GPU** | use, memory used\*\* | temperature, busiest apps, free memory, speed, history. Other GPUs can be switched on in the menu |
| **Drives** | space used, read and write speed | temperature\*, activity, free space, response time, history |
| **Network** | download and upload, share of your internet speed | network name, private and public IP, internet speed, history |
| **Time and weather** | time and date of the PC or of a town you choose | weather now and the next 3 days, a second clock for another town with the weather there. Without a second clock the weather moves up beside the time. |

\* The CPU temperature needs [the optional add-on](#cpu-temperature). Drive temperatures show when the drive shares them.

\*\* Graphics inside the processor have no memory of their own and use a part of the RAM. Then this is how much of it they use, and the most they may use. Not every driver gives a speed; then you see the name of the GPU there. A temperature that is missing is left out.

Temperatures come in four levels: **Chill** (barely working), **Cosy** (normal and healthy), **Spicy** (hot, keep an eye on it) and **Fried** (too hot, do something). Spicy turns red. Fried sets off an alarm around the whole section: red light, a frame and a flame.

<img src="docs/pictures/fried.png" alt="CyberDash warning that the graphics card is too hot, with a red frame and a flame" width="264">

| Mode | For |
| --- | --- |
| **Noob** | the basics. This is how it starts. |
| **Player** | temperatures, the busiest app and free space |
| **Tryhard** | history graphs as well |
| **Nightmare** | everything |

![The four themes: Spectrum, Gold, Matrix and your own colours](docs/pictures/themes.png)

<img src="docs/pictures/menu.png" alt="The right-click menu of CyberDash, with modes, sections, themes and settings" width="320">

## CPU temperature

This is the optional add-on. Everything else works without it.

1. Download [CPU temperature](https://github.com/BobbyVoychin/CyberDash/releases/download/v1.6.10/CyberDash-CPU-temperature-1.0.2.exe) and [check it](SECURITY.md#checking-your-download).
2. Open it. It asks for admin rights once, then installs the signed [PawnIO](https://pawnio.eu) driver and a small helper.
3. The temperature appears by itself under the CPU icon, in every mode: in a moment if CyberDash is open, or else when you next start it. If you hide it, it stays hidden.

Know this first:

- **Windows may warn you**, as the file is not signed. A PC with Smart App Control on does not allow it at all.
- **A few virus scanners may complain** about it, as about the ordinary installer: both are new and unsigned.
- **Some games may refuse the driver.** FACEIT has blocked older versions of it.

[What it does, its risk and how to remove it](SECURITY.md#cpu-temperature). The graphics card and drives need none of this.

## How light is it?

| | Player | Nightmare |
| --- | --- | --- |
| Memory in Task Manager | 9 MB | 10 MB |
| CPU | 0.08% | 0.11% |
| Size of the program | 2.4 MB | the same |

Measured over 60 seconds on 30 December 2026, version 1.6.1, always in view: Windows 11 26H2, AMD Ryzen 7 3700X (8 cores, 16 threads), 64 GB of RAM, Radeon RX 5700 XT.
Covered by another window, it hardly works at all.

## Questions

**How do I set my town, or a second clock?** Right-click CyberDash and click **Set town** beside **Clock** or **Second clock**. Type a town and choose it from the list. If yours is not there, or you mean another one of that name, click **Find**. The town sets the time. For its weather, open the arrow in the same line and tick **Weather**.

**My town is not found?** Try its English name, or add the country or region, as in "Richmond, UK". Names in other alphabets work too, such as "София", though not every town is in the list.

**How does it know my internet speed?** You type it once, or click **Measure for me**. Under **Networks** in the menu each network can have its own. It never runs a speed test by itself. If it ever sees a faster speed, it uses that instead.

**How do I update it?** Right-click, **About**, **Check for updates**. It looks only when you click.
- From this page: if there is a new version, download it and install it over the old one; your settings stay.
- From the Microsoft Store, from version 1.6.4 on: click **Update now**. Windows asks you, then updates CyberDash and starts it again. The Store may also update it by itself, as with any app. That is a setting of the Store. A new version can take a few hours to show up there.

**I quit my VPN and it still says connected?** Then the VPN is most likely still on. Some, such as Tailscale set to run unattended, keep working after you quit their icon. Choose **Disconnect** in the VPN program first.

**I use Wi-Fi and a cable. Which one does it show?** The one your PC uses for the internet. Under **Networks** in the menu you can fix another one as the main network, show the others too, and tick a public IP for each.

**Can I use it where nothing may go online?** Yes. Turn on **Tinfoil hat** in the menu: with it on, CyberDash itself sends nothing over the network.

**Is it safe?** It only reads and has no tracking. It needs no admin rights, except once if you want the CPU temperature. [SECURITY.md](SECURITY.md) lists every reading and everything that can go online.

**Is it free?** Yes, for everyone, at home and at work. It is open source: you may also change it and share it, under the [terms of the GPL](#licence).


**Why does Windows, my antivirus or a game complain?** CyberDash is new and its installers are unsigned, and a few virus scanners distrust that. The driver for the CPU temperature is another matter: some game anti-cheat tools have refused it. A warning is a reason to check the file, not to ignore it. [What each one means and what to do](SECURITY.md#why-you-may-see-a-warning).

**Does it work on Windows 10 or a Mac?** No, it is for Windows 11.

**How do I remove it?** Windows Settings, Apps, CyberDash, Uninstall. The CPU temperature is in the same list, as **CyberDash CPU temperature**.

## Help and ideas

- Right-click CyberDash, **Help and ideas**, or write to **cyberdash@voychin.pro**.
- Or [tell us on GitHub](https://github.com/BobbyVoychin/CyberDash/issues/new/choose).
- Want to change the code here? Tell us first: code from others is taken only after a written agreement about the rights. Your own version needs no agreement.

## Build it yourself

You need [Git](https://git-scm.com), [Rust](https://rustup.rs) 1.90 or newer, and Microsoft's [C++ build tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/).

```powershell
git clone https://github.com/BobbyVoychin/CyberDash
cd CyberDash
cargo build --release
```

The program is then `target\release\cyberdash.exe`; it runs without installing. `cargo test` runs the tests.

For the installers you also need [Inno Setup 6](https://jrsoftware.org/isdl.php), with its `ISCC.exe` in your path:

```powershell
installer\fetch.ps1
ISCC.exe installer\temperature.iss
ISCC.exe /DVersion=1.6.10 installer\cyberdash.iss
```

Both are then in `target\installer`. `installer\store.ps1` makes the package for the Microsoft Store; it needs the Windows SDK, which comes with the C++ build tools. [docs/PLAN.md](docs/PLAN.md) explains how everything works and why.

## Licence

Copyright (C) 2026 Bobby Voychin. CyberDash is free software under the [GNU General Public License, version 3](LICENSE), with a few [additional terms](LICENSE-ADDITIONS.md). It comes with no warranty.

- You may use it for anything, look at the code, change it and share it.
- If you share it, changed or not, share its code too, under the same licence.
- A changed version says that it is changed, keeps "Based on CyberDash by Bobby Voychin" in its About window, and needs its own name and logo.

The licence itself counts, not this summary. Work by others: [THIRD-PARTY.md](THIRD-PARTY.md).
Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.
