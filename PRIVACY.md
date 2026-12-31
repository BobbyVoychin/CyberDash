# Privacy policy

CyberDash for Windows, by Bobby Voychin. In force from 31 December 2026, for version 1.6.2 and later.

**In short:** there is no account, no advertising, no tracking and no server of ours. What CyberDash reads about your PC stays on your PC. It goes online only for the things below, and one switch, the Tinfoil hat, turns all of them off.

## What stays on your PC

- **What it shows:** how busy the processor, memory, graphics card, drives and network are, their temperatures, the names of the busiest programs, the names, kinds and free space of your drives, the names of your network and adapters, your private IP address, and whether a VPN is on. It is shown and then forgotten. There is no log.
- **What it saves:** one text file with your settings. It holds how the dashboard looks and where it stands, the towns of your clocks with their time zones and places rounded to about 10 km, the internet speed you gave or measured, with a number Windows uses for that network, the names of adapters and VPNs you picked, and the number Windows uses for the adapter in use last. You can open it from the About window.
- **What it never reads:** the contents of your files, passwords, browser history, what you type elsewhere, or your screen. It never asks Windows for your location: you choose your towns yourself.

## What goes online

Each request is encrypted and goes straight from your PC to the service. As with any website, the service sees **your public IP address**. The request also says it comes from CyberDash. It holds no name or number for you or your PC, and no cookies. Nothing comes to us.

| What | Who gets it | What they get besides your IP address | When | How to turn it off |
| --- | --- | --- | --- | --- |
| Weather | Open-Meteo | the places of your towns, rounded to about 10 km | every 30 minutes, only while weather is on for a town | untick Weather and Next 3 days in the menu |
| Finding a town | Open-Meteo | the name you typed and its language, then the rounded places and time zones of the towns found. The name of a city you picked from the list goes there only for its weather. | when you search, or switch on the weather of such a city | do not search, or pick a city from the list and leave its weather off |
| Your public IP | Cloudflare | nothing | once an hour and when your network changes, only in Nightmare mode or if you tick it. If you tick it for more than one network, it is asked through each of them. | untick Public IP in the menu |
| Speed test | Cloudflare | up to 300 MB of made-up data | only when you click it | do not click it |
| Check for updates | GitHub. For the version from the Microsoft Store, Windows asks Microsoft instead, from version 1.6.4 on. | GitHub: nothing. Microsoft: what Windows sends it for any app of the Store. | only when you click it. The version from the Microsoft Store before 1.6.4 never does this. | do not click it |

After a failed answer, weather and public IP are tried again a minute later.

What these services do with your IP address is in their own policies: [Open-Meteo](https://open-meteo.com/en/terms), [Cloudflare](https://www.cloudflare.com/privacypolicy/), [GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).

**All off at once:** the **Tinfoil hat**, in the menu under Settings. With Tinfoil hat on, CyberDash itself sends nothing over the network.

**Two things to know:**
- If you put a network or cloud drive on the dashboard, Windows may ask its server how full it is. The Tinfoil hat stops CyberDash asking for it.
- Links open in your browser, and those websites have their own rules.

If you got CyberDash from the Microsoft Store, Microsoft handles the download and updates under [its own policy](https://privacy.microsoft.com/privacystatement).

## If you write to us

"Get help" and "Suggest a feature" open your own email program. The message holds the versions of CyberDash and Windows and the mode you use. You see it first, and nothing is sent unless you send it. We use your address and message only to answer you, never pass them on, and delete them when you ask.

## How to delete everything

- **Version from the Microsoft Store:** uninstall it, and Windows removes its settings too. If you also had the version with an installer, it uses that one's settings, which stay in the folder below.
- **Version with an installer:** uninstall it and answer Yes when it asks about your settings, or delete the folder `%APPDATA%\CyberDash`.
- **CPU temperature, if you installed it:** uninstall "CyberDash CPU temperature" in the same list. It saves nothing about you and never uses the network.

We hold no data from the app, so there is nothing of it for us to show, correct or delete.

## Changes and questions

If this changes, the new text and its date will be here. Questions: cyberdash@voychin.pro.

More detail, such as how to check a download: [SECURITY.md](SECURITY.md).
