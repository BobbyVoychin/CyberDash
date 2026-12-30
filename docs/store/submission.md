# Texts for the Microsoft Store

Drafts, not submitted. They go into Partner Center with the first submission, which has to be in before about 30 March 2027 to keep the name.

## Privacy policy

The Store asks every desktop app for one (policy 10.5.1). The text is [PRIVACY.md](../../PRIVACY.md); once this repository is public, its address will do.

## Why the app needs runFullTrust

At most 500 characters.

> CyberDash is an ordinary desktop program written in Rust with the Win32 API. It draws its own see-through window on the desktop, puts an icon in the notification area, and reads how busy the processor, memory, graphics card, drives and network are through Win32 calls such as performance counters, DXGI, IP Helper and drive queries. A sandboxed app cannot do these things. It runs with the rights of the user, never asks for admin rights and installs no driver or service.

## Notes for certification

> No account or sign-in is needed. After the first start, right-click the dashboard or click its icon in the notification area to open the menu.
>
> The package holds no driver and no service, and works fully without either. If a separately installed Windows service named CyberDashHelper is on the PC, CyberDash also shows the CPU temperature: it signals the service and reads one number from shared memory. That service is optional. The app does not install it or ask for it, and has no direct link to it; About opens the project's page on GitHub, which describes it. Without it the CPU temperature is simply not shown.
>
> "Start with the computer" is off until the user switches it on, and uses a startup task.
>
> The app goes online only for weather, a town search, the user's public IP address, a speed test and a check for updates, and only while the user has them switched on or clicks them. "Check for updates" in About asks the Store through Windows.Services.Store, and "Update now" lets Windows ask the user and install the update from the Store. The menu item "Tinfoil hat" switches all of it off.
