# Security

CyberDash only looks at your PC. It changes nothing, and has no account and no tracking. It needs no admin rights, except once if you choose the [CPU temperature](#cpu-temperature).
As it starts, nothing goes online. Four things can, and only when you want them: the weather, your public IP address, a speed test and a check for updates.
One switch, the [Tinfoil hat](#tinfoil-hat), turns off all of them.
This page says exactly what it does, so you can check it.

## What it reads

| What | Where it comes from |
| --- | --- |
| CPU, RAM and GPU use, speed, graphics card temperature | Windows' own counters and the graphics driver |
| Names of the busiest apps | the list of running programs, as in Task Manager. The names stay on your PC. |
| Drives: type, space, activity, temperature | Windows. It never opens or lists your files. |
| Network: name, speed, private IP, whether a VPN is on | Windows. It never looks at what you send or receive, and sends nothing to test a connection. |
| Kind and speed of the memory, highest CPU speed | the table your PC's firmware gives to Windows |

It asks Windows directly. It starts no other programs to get a number. It installs a driver and a service only if you tick the box for the CPU temperature.

## CPU temperature

Windows gives this only to a driver, so it is a separate choice in the installer, off by default. Ticking it installs two things for the whole PC:

- **[PawnIO](https://pawnio.eu)**, a signed driver by namazso, also used by other sensor programs. Only administrators and Windows itself can use it. It is powerful: a program that already has admin rights could use it to change processor settings.
- **The CyberDash helper**, a small service that reads one number: the CPU temperature.

The helper has higher rights than CyberDash, so it can do very little:

- It takes no commands. A program can only wake it, and it then writes the temperature where others can read it and not change it.
- It never uses the network and keeps no log.
- It sits in Program Files, where only administrators can change it, and keeps two of the many rights a service can have.
- While CyberDash does not ask, it sleeps and lets go of the driver.

Removing CyberDash removes the helper too, and the driver if CyberDash brought it. You can also remove "CyberDash CPU temperature" and "PawnIO" alone in Windows Settings, Apps.

## What goes online

Only these four things, all over an encrypted connection. The first two repeat while they are switched on. The other two happen once for each click, never by themselves.

| What | Who is asked | What they see | When | How to switch it off |
| --- | --- | --- | --- | --- |
| Weather | [Open-Meteo](https://open-meteo.com) | the town's place, rounded to about 10 km, and your public IP, as with any website | every 30 minutes, once you have chosen a town; after a failed answer, again a minute later. The town name you type is sent when you search for it. | switch Weather off in the menu |
| Your public IP | [Cloudflare](https://1.1.1.1) | your public IP | once an hour, and when your network changes; after a failed answer, again a minute later. Only in Nightmare mode, or if you tick it. Never in Noob, Player or Tryhard otherwise. | untick Public IP under Network in the menu |
| Speed test | [Cloudflare](https://speed.cloudflare.com) | your public IP and made-up data, up to 300 MB in all | when you click "Measure for me" or "Measure again" | do not click it, or type your speed |
| Check for updates | [GitHub](https://github.com) | your public IP and the name CyberDash | when you click it in the About window | do not click it |

No PC knows its own public IP, so it has to be asked for. The request holds nothing else about you.
In Nightmare your public IP is on your dashboard, so cover it before you share a picture.

**Network and cloud drives.** If you add one to the dashboard, CyberDash asks Windows about once a minute how full it is, and Windows may ask the server or the drive's own program. A network drive you did not add is left alone.

"Get help" and "Suggest a feature" open your own email program. You see the message and decide whether to send it.

## Tinfoil hat

**With Tinfoil hat on, CyberDash itself sends nothing over the network.** It is in the menu under Settings, and in the panel of the first start.

- Weather, the town search, your public IP, the speed test and the check for updates are off. Network and cloud drives are not asked for their space. Links and email are not opened; you get the address to copy.
- Everything that goes online passes one gate in the code, `src/win/web.rs`. With the hat on the gate refuses, also halfway through a request.
- If the settings file is damaged and CyberDash cannot tell whether the hat was on, it stays on until you choose.
- For many PCs, put a file with the single line `tinfoil-hat = yes` at `%APPDATA%\CyberDash\settings.txt` before the first start.
- It speaks for CyberDash only. Windows and your other programs still do what they always do.

Tested on 30 December 2026: ten minutes in Nightmare with everything switched on, looking at the connections of CyberDash about once a second. Out of 549 looks, not one showed a connection.

## What it never does

- no account, advertising, tracking or usage statistics
- no reading of files, passwords, browser history, keyboard or screen
- no downloading or running of code, and no updating by itself. The check for updates only tells you; you download from the page yourself.
- no open ports: nothing can connect to it
- no log. Your IP address and the name of your network are shown on the screen and never saved.

## What it saves

One text file with your settings: `%APPDATA%\CyberDash\settings.txt`. You can open and read it.
It holds the town, the internet speed you gave beside the number Windows uses for that network (not its name), and the names of adapters you picked.
If you choose "Start with the computer", also one start-up entry for your user, which Task Manager shows.

To remove everything: Windows Settings, Apps, CyberDash, Uninstall. It asks whether to delete your settings too.

## How it is kept safe

- Written in Rust, a language that prevents many common memory mistakes. The parts that talk to Windows are the exception and are kept small.
- Few outside libraries, all listed in [THIRD-PARTY.md](THIRD-PARTY.md), at fixed versions.
- Answers from the internet and the settings file are treated as untrusted: limited in size and read strictly. Tests feed them spoiled, cut off, random and oversized data.
- Only sites with a valid certificate are believed, and an answer that points to another site is not followed.
- Every change is built and tested on GitHub. Libraries are checked for known holes on every change and once a week.
- System parts are loaded only from the Windows folder, so a planted file beside the program is ignored.

## Checking your download

Windows may warn about an "unknown publisher". That is because the installer is not signed: a certificate costs money every year and this app is free.
The warning is not about something found in the file. To check that you have the real one, compare its SHA-256 with the `.sha256` file on the
[release page](https://github.com/BobbyVoychin/CyberDash/releases):

```powershell
Get-FileHash .\CyberDash-1.6.0-windows.exe
```

With [GitHub's own tool](https://cli.github.com) you can also check that GitHub built it from this code:

```powershell
gh attestation verify .\CyberDash-1.6.0-windows.exe --repo BobbyVoychin/CyberDash
```

## Reporting a problem

Please [report it privately on GitHub](https://github.com/BobbyVoychin/CyberDash/security/advisories/new), or write to cyberdash@voychin.pro.
The newest version is the one that gets fixes.
