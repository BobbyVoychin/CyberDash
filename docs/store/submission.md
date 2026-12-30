# Texts for the Microsoft Store

Drafts, not submitted. They go into Partner Center once the owner has opened his account. That also gives the final `-Name` and `-Publisher` for `installer/store.ps1`.

## Privacy policy

The Store asks every desktop app for one (policy 10.5.1). The text is [PRIVACY.md](../../PRIVACY.md). While this repository is private its address opens for nobody else, so paste the text itself.

## Why the app needs runFullTrust

> CyberDash is an ordinary desktop program written in Rust with the Win32 API, packaged as MSIX. It draws its own see-through window on the desktop, puts an icon in the notification area, and reads how busy the processor, memory, graphics card, drives and network are through Win32 calls such as performance counters, DXGI, IP Helper and drive queries. A sandboxed app cannot do these things. It runs with the rights of the user, never asks for admin rights, installs no driver or service, and starts no other program to get a reading.

## Notes for certification

> No account or sign-in is needed. After the first start, right-click the dashboard or click its icon in the notification area to open the menu.
>
> The package holds no driver and no service, and works fully without either. If a separately installed Windows service named CyberDashHelper is on the PC, CyberDash also shows the CPU temperature: it signals the service and reads one number from shared memory. That service is optional. The app does not install it, ask for it or link to it; without it the CPU temperature is simply not shown.
>
> "Start with the computer" is off until the user switches it on, and uses a startup task.
>
> The app goes online only for weather, a town search, the user's public IP address, a speed test, and only while the user has them switched on or clicks them. The menu item "Tinfoil hat" switches all of it off.
