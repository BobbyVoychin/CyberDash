# CyberDash

**CyberDash is a free, lightweight system monitor and desktop dashboard for Windows 11.**
It shows your CPU, RAM, GPU, drives, network, temperatures, weather and time in one small window on your desktop.

![CyberDash in its four modes: Noob, Player, Tryhard and Nightmare](docs/pictures/modes.png)

- **Light.** One small program, about 9 MB of RAM and 0.1% of the CPU.
- **Harmless.** No admin rights, no account, no tracking. Only the weather and your public IP come from the internet, and both can be switched off. [Every detail](SECURITY.md).
- **Yours.** Four modes, four themes, any size, and everything on it can be hidden.

## Install

1. Download `CyberDash-1.6.0-windows.exe` from the [Releases page](https://github.com/BobbyVoychin/CyberDash/releases/latest).
2. Open it. If Windows says it protected your PC, click **More info**, then **Run anyway**. It says that about any new app without a paid certificate; [here is how to check your download](SECURITY.md#checking-your-download).
3. Click **Install**, then **Finish**. CyberDash appears on your desktop.

**Right-click the dashboard** to change anything. Drag it where you want it. Its icon by the clock opens the same menu.

## What it shows

| | Always | In more detail |
| --- | --- | --- |
| **CPU** | use, speed now and at most | temperature\*, busiest apps, busiest core, cores and threads, history |
| **RAM** | use, amount used | free memory, busiest apps, type and speed, history |
| **GPU** | use, memory used | temperature, busiest apps, free memory, speed, history |
| **Drives** | activity, read and write speed | temperature\*, space, response time, history |
| **Network** | download and upload | private and public IP, network name, link speed, history |
| **Time and weather** | time, date, weather now | a second time zone, the next 3 days |

\* The CPU temperature is not there yet: Windows does not give it to ordinary apps. Drive temperatures show when the drive shares them.

Temperatures come in four levels: **Chill** (barely working), **Cosy** (normal and healthy), **Spicy** (hot, keep an eye on it) and **Fried** (too hot, do something). Spicy gets an amber label and Fried a red one, so you notice.

| Mode | For |
| --- | --- |
| **Noob** | the basics |
| **Player** | temperatures, the busiest app, free space and IP addresses. This is how it starts. |
| **Tryhard** | history graphs as well |
| **Nightmare** | everything |

![The four themes: Spectrum, Gold, Matrix and your own colours](docs/pictures/themes.png)

<img src="docs/pictures/menu.png" alt="The right-click menu of CyberDash, with modes, sections, themes and settings" width="320">

## How light is it?

| | Player | Nightmare |
| --- | --- | --- |
| Memory in Task Manager | 8 MB | 10 MB |
| CPU | 0.08% | 0.10% |
| Size of the program | 2.3 MB | the same |

Measured over 60 seconds on 30 December 2026, version 1.6.0, always in view: Windows 11 26H2, AMD Ryzen 7 3700X (8 cores, 16 threads), 64 GB of RAM, Radeon RX 5700 XT.
Covered by another window, it hardly works at all.

## Questions

**Is it safe?** It only reads, and needs no admin rights. To show your public IP it asks Cloudflare, from the first start; untick it in the menu and it stops. [SECURITY.md](SECURITY.md) lists every reading and both things that go online.

**Is it free?** Yes, for personal and other non-commercial use. Using it in a business needs a [licence from the author](#help-and-ideas).

**Why is there no CPU temperature?** Windows gives it only to programs with a special driver. CyberDash installs no driver.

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
