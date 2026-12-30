# Security

CyberDash only looks at your PC. It changes nothing, needs no admin rights, and has no account and no tracking.
As it starts, nothing goes online. Only two things can, and only when you want them: the weather and your public IP address.
This page says exactly what it does, so you can check it.

## What it reads

| What | Where it comes from |
| --- | --- |
| CPU, RAM and GPU use, speed, graphics card temperature | Windows' own counters and the graphics driver |
| Names of the busiest apps | the list of running programs, as in Task Manager. The names stay on your PC. |
| Drives: type, space, activity, temperature | Windows. It never opens or lists your files. |
| Network: name, speed, private IP | Windows. It never looks at what you send or receive. |
| Kind and speed of the memory, highest CPU speed | the table your PC's firmware gives to Windows |

It asks Windows directly. It starts no other programs to get a number, and installs no driver or service.

## What goes online

Only these two things, both over an encrypted connection. With both off, CyberDash makes no connection at all.

| What | Who is asked | What they see | When | How to switch it off |
| --- | --- | --- | --- | --- |
| Weather | [Open-Meteo](https://open-meteo.com) | the town's place, rounded to about 10 km, and your public IP, as with any website | every 30 minutes, once you have chosen a town. The town name you type is sent when you search for it. | switch Weather off in the menu |
| Your public IP | [Cloudflare](https://1.1.1.1) | your public IP | once an hour, and when your network changes. Only in Nightmare mode, or if you tick it. Never in Noob, Player or Tryhard otherwise. | untick Public IP under Network in the menu |

No PC knows its own public IP, so it has to be asked for. The request holds nothing else about you.
In Nightmare your public IP is on your dashboard, so cover it before you share a picture.

"Get help" and "Suggest a feature" open your own email program. You see the message and decide whether to send it.

## What it never does

- no account, advertising, tracking or usage statistics
- no reading of files, passwords, browser history, keyboard or screen
- no downloading or running of code, and no updating by itself
- no open ports: nothing can connect to it
- no log. Your IP address and network name are shown on the screen and never saved.

## What it saves

One text file with your settings: `%APPDATA%\CyberDash\settings.txt`. You can open and read it.
If you choose "Start with the computer", also one start-up entry for your user, which Task Manager shows.

To remove everything: Windows Settings, Apps, CyberDash, Uninstall. It asks whether to delete your settings too.

## How it is kept safe

- Written in Rust, a language that prevents many common memory mistakes. The parts that talk to Windows are the exception and are kept small.
- Few outside libraries, all listed in [THIRD-PARTY.md](THIRD-PARTY.md), at fixed versions.
- Answers from the internet and the settings file are treated as untrusted: limited in size and read strictly.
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
