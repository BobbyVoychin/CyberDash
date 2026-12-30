# CyberDash

**CyberDash is a free, lightweight system monitor and desktop dashboard for Windows 11.**
It shows your CPU, RAM, GPU, drives, network, temperatures, weather and time in one small window on your desktop.

![CyberDash in its four modes: Noob, Player, Tryhard and Nightmare](docs/pictures/modes.png)

- **Light.** One small program, about 9 MB of RAM and 0.1% of the CPU.
- **Harmless.** No admin rights needed, no account, no tracking. Nothing goes online until you ask for it, such as weather for your town. One switch, the **Tinfoil hat**, keeps it offline for good. [Every detail](SECURITY.md).
- **Yours.** Four modes, four themes, any size, and everything on it can be hidden.

## Install

1. Download `CyberDash-1.6.0-windows.exe` from the [Releases page](https://github.com/BobbyVoychin/CyberDash/releases/latest).
2. Open it. If Windows says it protected your PC, click **More info**, then **Run anyway**. It says that about any new app without a paid certificate; [here is how to check your download](SECURITY.md#checking-your-download).
3. Click **Install**, then **Finish**. CyberDash appears on your desktop.

**Right-click the dashboard** to change anything; size, transparency and the like are under **Settings** there. Drag it where you want it. Its icon by the clock opens the same menu.

## What it shows

| | Always | In more detail |
| --- | --- | --- |
| **CPU** | use, speed now and at most | temperature\*, busiest apps, busiest core, cores and threads, history |
| **RAM** | use, amount used | free memory, busiest apps, type and speed, history |
| **GPU** | use, memory used | temperature, busiest apps, free memory, speed, history |
| **Drives** | space used, read and write speed | temperature\*, activity, free space, response time, history |
| **Network** | download and upload, share of your internet speed | network name, private and public IP, internet speed, history |
| **Time and weather** | time, date, weather now | a second time zone, the next 3 days |

\* For the CPU temperature, tick its box in the installer. Drive temperatures show when the drive shares them.

Temperatures come in four levels: **Chill** (barely working), **Cosy** (normal and healthy), **Spicy** (hot, keep an eye on it) and **Fried** (too hot, do something). Spicy turns red. Fried sets off an alarm around the whole section: red light, a frame and a flame.

<img src="docs/pictures/fried.png" alt="CyberDash warning that the graphics card is too hot, with a red frame and a flame" width="264">

| Mode | For |
| --- | --- |
| **Noob** | the basics |
| **Player** | temperatures, the busiest app and free space. This is how it starts. |
| **Tryhard** | history graphs as well |
| **Nightmare** | everything |

![The four themes: Spectrum, Gold, Matrix and your own colours](docs/pictures/themes.png)

<img src="docs/pictures/menu.png" alt="The right-click menu of CyberDash, with modes, sections and themes" width="320"> <img src="docs/pictures/settings.png" alt="The second page of the menu, with the settings" width="320">

## How light is it?

| | Player | Nightmare |
| --- | --- | --- |
| Memory in Task Manager | 9 MB | 10 MB |
| CPU | 0.08% | 0.11% |
| Size of the program | 2.3 MB | the same |

Measured over 60 seconds on 30 December 2026, version 1.6.0, always in view: Windows 11 26H2, AMD Ryzen 7 3700X (8 cores, 16 threads), 64 GB of RAM, Radeon RX 5700 XT.
Covered by another window, it hardly works at all.

## Questions

**How do I choose my town or a second time zone?** Right-click CyberDash: the boxes are right under **Weather** and **Clock**. Type and press Enter.

**How does it know my internet speed?** You type it once, or click **Measure for me**. It never runs a speed test by itself. If it ever sees a faster speed, it uses that instead.

**How do I update it?** Right-click, **About**, **Check for updates**. It looks only when you click. If there is a new version, download it and install it over the old one; your settings stay.

**Can I use it where nothing may go online?** Yes. Turn on **Tinfoil hat** in the menu, under **Settings**: with it on, CyberDash itself sends nothing over the network.

**Is it safe?** It only reads and has no tracking. It needs no admin rights, except once if you want the CPU temperature. [SECURITY.md](SECURITY.md) lists every reading and everything that can go online.

**Is it free?** Yes, for personal and other non-commercial use. Using it in a business needs a [licence from the author](#help-and-ideas).

**How do I get the CPU temperature?** Run the installer again and tick **Show the CPU temperature**. Windows gives it only to a driver, so this installs the signed [PawnIO](https://pawnio.eu) driver and a small helper, and asks for admin rights once. Some game anti-cheat tools block that driver. If a game complains, remove "CyberDash CPU temperature" and "PawnIO" in Windows Settings, Apps; the rest of CyberDash keeps working.

**Does it work on Windows 10 or a Mac?** It is made and tested on Windows 11. A Mac version is planned.

**How do I remove it?** Windows Settings, Apps, CyberDash, Uninstall.

## Help and ideas

- Right-click CyberDash, **Help and ideas**, or write to **cyberdash@voychin.pro**.
- Or [tell us on GitHub](https://github.com/BobbyVoychin/CyberDash/issues/new/choose).

## Build it yourself

You need [Rust](https://rustup.rs) and Microsoft's C++ build tools.

```powershell
cargo build --release
```

The program is then `target\release\cyberdash.exe`. [docs/PLAN.md](docs/PLAN.md) explains how it works and why.

## Licence

[PolyForm Noncommercial 1.0.0](LICENSE.md). Developed by Bobby Voychin. Work by others: [THIRD-PARTY.md](THIRD-PARTY.md).
Weather data by [Open-Meteo](https://open-meteo.com), CC BY 4.0.
