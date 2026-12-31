# Security

CyberDash only looks at your PC. It changes nothing, and has no account and no tracking. It needs no admin rights, except once if you choose the [CPU temperature](#cpu-temperature).
As it starts, nothing goes online. Four things can, and only when you want them: the weather with its search for towns, your public IP address, a speed test and a check for updates.
One switch, the [Tinfoil hat](#tinfoil-hat), turns off all of them.
This page says exactly what it does, so you can check it.

## What it reads

| What | Where it comes from |
| --- | --- |
| CPU, RAM and GPU use, speed, memory of the graphics, graphics card temperature | Windows' own counters and the graphics driver |
| Names of the busiest apps | the list of running programs, as in Task Manager. The names stay on your PC. |
| Drives: type, space, activity, temperature | Windows. It never opens or lists your files. |
| Network: name, speed, private IP, whether a VPN is on | Windows. It never looks at what you send or receive, and sends nothing to test a connection. |
| Kind and speed of the memory, highest CPU speed | the table your PC's firmware gives to Windows |

It asks Windows directly. It starts no other programs to get a number. CyberDash itself holds no driver and no service: only the separate download for the CPU temperature does.

## Temperatures

| Temperature | Where it comes from | Needs an extra driver |
| --- | --- | --- |
| Graphics card | the driver it already has, through Windows, the same source as Task Manager | no |
| Drives | the drive itself, through Windows. Some do not share it, such as drives behind a RAID driver. | no |
| CPU | a sensor inside the processor | yes, only if you choose it |

One that cannot be read is left out. CyberDash never guesses.

### CPU temperature

Windows does not let ordinary programs read the sensor in the processor; only a driver can. So this is **a separate download**, `CyberDash-CPU-temperature-1.0.2.exe`, that you install only if you want it. Everything else works without it.
It installs two things for the whole PC:

- **[PawnIO](https://pawnio.eu)**, a signed driver by namazso, also used by other sensor programs. It is installed unchanged, with its own installer. Only administrators and Windows itself can use it.
- **The CyberDash helper**, a small Windows service that reads one number: the CPU temperature.

**The risk, plainly:** the driver is powerful. A program that already has admin rights could use it to change processor settings. If you do not need the CPU temperature, do not install this part.

The helper has higher rights than CyberDash, so it can do very little:

- It takes no commands. A program can only wake it, and it then writes the temperature where others can read it and not change it.
- It asks the processor two questions at most, and both only read.
- It never uses the network and keeps no log.
- It sits in Program Files, where only administrators can change it, and keeps two of the many rights a service can have.
- It starts with Windows and sleeps until CyberDash asks. CyberDash looks every 2 seconds whether the helper is there, by its two names and nothing else. After a minute without a question it lets go of the driver.

**Admin rights** are asked for when you install this part and when you remove it. CyberDash itself always runs without them.

**To remove it:** Windows Settings, Apps, **CyberDash CPU temperature**, Uninstall. If CyberDash brought the driver, it asks whether to remove that too; say Yes unless another program uses it.
If another program brought the driver, it stays; it is in the same list as **PawnIO**. Removing CyberDash leaves this part where it is, and the other way round.

## What goes online

The same as a [privacy policy](PRIVACY.md), in plain words.

Only these things, all over an encrypted connection. The weather and your public IP repeat while they are switched on. The others happen once for each click, never by themselves.

| What | Who is asked | What they see | When | How to switch it off |
| --- | --- | --- | --- | --- |
| Weather, of one or both clocks | [Open-Meteo](https://open-meteo.com) | the places of your towns, rounded to about 10 km, and your public IP, as with any website | one request every 30 minutes for both, while Weather or Next 3 days is ticked for a clock with a town; after a failed answer, again a minute later | untick them in the menu, under Clock and Second clock |
| Search for a town | Open-Meteo | the name you typed and the language it is written in; then the rounded places and time zones of the towns it found, to check their time | when you press Enter or click Find. A big city out of Windows' own list needs no search; its name is sent once if you tick its weather. So is a town set before version 1.6.1, to find its time zone. | do not search, or choose a city that shows while you type |
| Your public IP | [Cloudflare](https://1.1.1.1) | your public IP | once an hour, and when your network changes; after a failed answer, again a minute later. Only in Nightmare mode, or if you tick it. Never in Noob, Player or Tryhard otherwise. You can also tick it for your other networks, which no mode does by itself. Then each is asked over its own adapter: once an hour, on a metered network once a day, and never around a VPN or a proxy set in Windows. (A proxy that your network hands out by itself, or a SOCKS proxy named inside a proxy script, cannot be seen.) The address of a VPN stands in its own section if you show it there, and only while the VPN carries your internet traffic; Nightmare ticks that by itself. It is the same one request. | untick Public IP under Networks in the menu |
| Speed test | [Cloudflare](https://speed.cloudflare.com) | your public IP and made-up data, up to 300 MB in all | when you click "Measure for me" or "Measure again". For a network that is not the main one it goes over that network only, and never around a VPN or a proxy set in Windows | do not click it, or type your speed |
| Check for updates | [GitHub](https://github.com) | your public IP and the name CyberDash | when you click it in the About window | do not click it |
| Check for updates, in the CyberDash of the Microsoft Store from version 1.6.4 on | Microsoft, by Windows and not by CyberDash itself | what Windows sends Microsoft for any app of the Store | when you click it in the About window. If there is a new version, "Update now" lets Windows ask you, download and install it. | do not click it |

No PC knows its own public IP, so it has to be asked for. The request holds nothing else about you.
In Nightmare your public IP is on your dashboard, so cover it before you share a picture.

**Network and cloud drives.** If you add one to the dashboard, CyberDash asks Windows about once a minute how full it is, and Windows may ask the server or the drive's own program. A network drive you did not add is left alone.

"Get help" and "Suggest a feature" open your own email program. You see the message and decide whether to send it.

## Tinfoil hat

**With Tinfoil hat on, CyberDash itself sends nothing over the network.** It is in the menu under Settings, and in the panel of the first start.

- Weather, the search for towns, your public IP, the speed test and the check for updates are off. Network and cloud drives are not asked for their space. Links and email are not opened; you get the address to copy.
- Both clocks go on in the time of their towns, which Windows knows by itself.
- Everything that CyberDash sends passes one gate in the code, `src/win/web.rs`. With the hat on the gate refuses, also halfway through a request. The one thing it asks Windows to do online, the update from the Microsoft Store, cannot be clicked then.
- If the settings file is damaged and CyberDash cannot tell whether the hat was on, it stays on until you choose.
- For many PCs, put a file with the single line `tinfoil-hat = yes` at `%APPDATA%\CyberDash\settings.txt` before the first start.
- It speaks for CyberDash only. Windows and your other programs still do what they always do.

Tested on 30 December 2026: ten minutes in Nightmare with everything switched on, looking at the connections of CyberDash about once a second. Out of 549 looks, not one showed a connection.

## What it never does

- no account, advertising, tracking or usage statistics
- no reading of files, passwords, browser history, keyboard or screen
- no downloading or running of code, and no updating by itself. With the version from GitHub, the check for updates only tells you; you download from the page yourself. With the one from the Microsoft Store, Windows downloads and installs the new version from the Store, after you click "Update now" and say yes.
- no open ports: nothing can connect to it
- no log. Your IP address and the name of your network are shown on the screen and never saved.

## What it saves

One text file with your settings: `%APPDATA%\CyberDash\settings.txt`. You can open and read it.
It holds the towns of both clocks with their time zones and rounded places, the internet speed you gave beside the number Windows uses for that network (not its name), the names of adapters and VPNs you picked, and the number Windows uses for the adapter that was in use last. Until you have chosen something for the first time, one line says so, and nothing goes online.
It also notes which sections and details were on the dashboard the last time, as numbers, so that it has its size at once at the next start.

If you choose "Start with the computer", also one task in the Task Scheduler of Windows, from version 1.6.10 on. It is called "CyberDash start" with the number Windows gives your user, and does one thing: it starts this program when you sign in. It is for you only, has ordinary rights and holds no password. The start-up list of Task Manager does not show it: switch it on and off in the menu of CyberDash. An entry of an older version becomes such a task; one you had switched off stays off. Only where Windows refuses the task is there a start-up entry as before, which Task Manager shows.

The CyberDash of the Microsoft Store uses the settings of an installed one, if there are any. Else its file is in its own folder, `%LOCALAPPDATA%\Packages`, and it starts with the computer through a start-up task of its package instead, which Task Manager shows. Windows removes both with the app.

To remove everything: Windows Settings, Apps, CyberDash, Uninstall. That takes the start-up task away as well. The installed one asks whether to delete your settings too. Remove **CyberDash CPU temperature** in the same list, if you have it.

## How it is kept safe

- Written in Rust, a language that prevents many common memory mistakes. The parts that talk to Windows are the exception and are kept small.
- Few outside libraries, all listed in [THIRD-PARTY.md](THIRD-PARTY.md), at fixed versions.
- Answers from the internet and the settings file are treated as untrusted: limited in size and read strictly. Tests feed them spoiled, cut off, random and oversized data.
- Only sites with a valid certificate are believed, and an answer that points to another site is not followed.
- Every release is built and tested on GitHub before it can be published. Libraries are checked for known holes then too, and once a week.
- System parts are loaded only from the Windows folder, so a planted file beside the program is ignored.

## Why you may see a warning

CyberDash is new and not signed: a certificate costs money every year and this app is free. So Windows does not know who made it, and shows an "unknown publisher".
**A warning is a reason to check the file, not to ignore it.** [Check it](#checking-your-download) first, then:

| Who warns | What you see | Why | What to do |
| --- | --- | --- | --- |
| **SmartScreen** | "Windows protected your PC" | [Windows does not know this file yet](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation). Without a signature, every new version starts from zero. | If the checksum is right: **More info**, then **Run anyway**. A PC run by a company may not offer that. |
| **Smart App Control**, on some Windows 11 PCs | The app is blocked, with no button to go on | It allows only apps that are signed or that Microsoft knows. | [There is no way to let one app through](https://support.microsoft.com/en-us/windows/security/threat-malware-protection/smart-app-control-frequently-asked-questions), so CyberDash cannot run there for now. Do not switch the protection off for it. |
| **Your antivirus** | The file is held back, removed or reported | It can be a false alarm: both installers are new and unsigned, and some scanners distrust that alone. | Leave the file where the antivirus put it. Do not switch the antivirus off or add an exception. Write to cyberdash@voychin.pro with the name of the warning and the checksum you got. |
| **A game's anti-cheat** | The game does not start, or names PawnIO | Such tools can refuse drivers. FACEIT [refused older versions of PawnIO](https://github.com/namazso/PawnIO.Setup/issues/1); its maker says this is solved since 2.1.0, and CyberDash brings 2.2.0. We have not tested it with games. | [Remove the CPU temperature part](#cpu-temperature). The rest keeps working. |

On 30 December 2026, 4 of about 70 scanners on VirusTotal flagged each of the two installers of version 1.6.2, with and without the driver, and 1 flagged the package for the Microsoft Store. Results change with every version and every day, so we make no promise about which antivirus programs accept CyberDash.

## Checking your download

Compare the SHA-256 checksum of your file with the right one. If they differ, do not open the file.

```powershell
Get-FileHash .\CyberDash-1.6.10-windows.exe
```

The right one is in the `.sha256` file on the [release page](https://github.com/BobbyVoychin/CyberDash/releases), and in the text file `CyberDash-1.6.10-READ-ME.txt` beside the installers. Check the file for the CPU temperature the same way, and open it straight after: it gets admin rights, and until then any program of yours could change a file in your downloads.

**Got it from somebody?** Use the text file that came with the installer. If you are not sure who sent you the two, ask for the checksum at cyberdash@voychin.pro: whoever changes one file can change the other.

For a file that GitHub built after this repository became public, [GitHub's own tool](https://cli.github.com) can also check that it was built from this code:

```powershell
gh attestation verify .\CyberDash-1.6.10-windows.exe --repo BobbyVoychin/CyberDash
```

Versions built before that have no such proof, 1.6.1 and 1.6.2 among them. The tool then finds nothing, and the checksum is the way to check.

## Reporting a problem

Please [report it privately on GitHub](https://github.com/BobbyVoychin/CyberDash/security/advisories/new), or write to cyberdash@voychin.pro.
The newest version is the one that gets fixes.
