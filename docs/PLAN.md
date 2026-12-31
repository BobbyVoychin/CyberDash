# CyberDash: plan for version 1.6.10

A small, very light system dashboard for the Windows desktop. The first release is 1.6.1; 1.6.0 was built but never released.

**Mac is set aside** (30 December 2026), as nothing is built for it. What this plan says about Mac is research, kept for later. Reopen if: enough people ask for it.
Look: open `docs/mockup/index.html` in a browser. The first design. The app has moved on since: for the clocks, the date and the weather look at `docs/pictures`, and where this plan says something else, the plan wins. To see it on your own wallpaper, run `docs/mockup/preview.ps1`.
Logo: `assets/logo.svg`, with `logo.ico` and `logo.png` made from it.

## What it does
- Shows time, an optional second clock, weather in both places (now, and 3 days for the first), CPU (use, speed, cores), RAM, GPU, drives (space used, activity) and network. Always in this order.
- **Every hardware section is built the same way**, so all are the same height. The first line is what you would act on, the second the runner-up and the technical detail:

| | Main number and bar | Beside the name | Graph | First line | | Second line | |
| --- | --- | --- | --- | --- | --- | --- | --- |
| CPU | use | speed | use | top app | busiest core | second app | cores and threads |
| RAM | use | used of total | use | top app | free | second app | type and speed |
| GPU | use | memory used of total | use | top app | free memory | second app | speed, "0.8 of 1.9 GHz", or the name where the driver gives none |
| Drive | space used | read and write speed | read and write | activity, small bar | free space | response time | total space |
| Network | share of the internet speed in use | down and up | down and up | network name | private IP | internet speed | public IP |

- Drives: how full one is matters, how busy it is hardly ever does, so space used is the big number. Activity is always written with its word ("29% active"), and its small bar never turns red, because busy is normal.
- The temperature of CPU, GPU and drives goes **under the icon**, the number and its word. Without a reading the place stays empty and nothing else moves.
- **A clock alone stands in the middle** (31 December 2026), in every mode, with the date in the middle under it. As soon as something stands beside it, such as a second clock or the weather, it goes to the left as before.
  - What is ticked decides, not what has arrived: while the weather loads or fails its place is kept, so the clock does not jump. With the tinfoil hat on there is no weather, so the clock is in the middle. The same for a town whose place is not certain.
  - The next days without a time stand under the date, so the date is in the middle.
  - All digits are equally wide, so the clock stays where it is while they change. It moves a little only when the hour gets another digit.
- Left out on purpose: RAM slots, the name of a graphics card that has a speed to show (pointing at the icon says it), swap, and top apps for drives and network, which Windows gives only with admin rights.
- Read and write are spelled out ("read 120 write 45 MB/s"); down and up use arrows. Numbers are bright. The first word or arrow has the colour of the solid graph line, the second the paler colour of the dashed one.
  Speeds are always in MB/s, everywhere: "read 7400 write 45 MB/s", "read 120 write 0.4 MB/s". The unit never changes, so any two speeds compare at a glance. One decimal below 10; anything above zero but under 0.1 is "<0.1", never zero.
  If both speeds of a pair are 10,000 or more, leave the unit out so the line fits.
- Ten tick boxes for CPU, GPU and drives: icon, main number, bar, live figure, graph, temperature, and the four in the two lines. RAM and network have nine, without a temperature.
- Four ready-made modes, each adding to the one before:
  - **Noob**: icon, main number, bar and live figure. Time and date. The weather now and the next 3 days, where the weather is on (the days since 30 December 2026).
  - **Player**: adds the temperature and the first line.
  - **Tryhard**: adds the history graphs.
  - **Nightmare**: adds the second line.
  - No mode switches the weather or the second clock on: the one goes online, the other needs a town. They stay as the user left them.
  - **The first start opens in Noob** (31 December 2026, before that Player), only when there is no settings file. After that the app opens as the user left it. A file without a clear mode, because it is old or damaged, still gives Player, so nobody who has one changes mode.
  - In Noob and Player no history is kept, because hidden items are not measured. Graphs start filling when they are switched on.
  Ticking single details after that is fine; the menu then says "your own mix".
- **Time and date are written the way Windows is set**, never our own way: 12 or 24 hours, AM and PM, the language, order and commas of the date, the short names of days and months. No setting of ours for it.
  - The dashboard shows "Wed 30 Dec" without the year (30 December 2026), "Wed, Dec 30" in the US and "12月30日 (水)" in Japan. The day of the week is white and a little bolder. Pointing at it shows the whole date with the year, and screen readers read that one.
  The time format is that of the clock on the taskbar. The weather is in Fahrenheit where Windows measures the American way. Temperatures inside the PC stay in Celsius.
- Letters the bundled font does not have, such as Korean or Arabic, are drawn by Windows, so there are never empty boxes.
- Top and second app: the two apps using the most CPU, RAM and GPU. GPU per app comes from the `GPU Engine` counters, tested on Windows 11 without admin rights. An app counts with its busiest part of the GPU, as in Task Manager, so it never has more than the GPU itself. The use is the average of the five seconds between two looks, like the CPU, and an app that used nothing keeps its place at 0% until another one takes it or it is closed. If there is none yet, the app that used the GPU the longest so far stands there at 0%, from Windows' own count (31 December 2026): on a quiet PC often only one app uses the GPU in any one second, so the second place went empty.
  All processes of one app count together (Chrome runs many). Read with one system call every 5 seconds. Names stay on the PC.
- History graphs for CPU, RAM, GPU, each drive (read and write) and network (download and upload; the dashed line is the second one).
  - The right-click menu sets how far back they go: 1 minute (default), 30 minutes, 1 hour or 2 hours. One setting for all graphs. Pointing at a graph shows the range; it is not written on the dashboard.
  - CPU, RAM and GPU graphs run from 0 to 100%. Drive and network graphs scale to the highest speed in the range, written beside the top of the graph ("24 MB/s").
  - Each graph has 60 points: one a second for 1 minute, one every 30, 60 or 120 seconds for the longer ranges. Each point keeps its average and its highest value, so short bursts still count in the peak.
  - All four ranges fill while the graphs are on, in a small fixed amount of memory. Nothing is saved to disk, so history starts again when the app does.
- Network: says Wi-Fi or Ethernet, with its icon, the network name and private IP; Nightmare adds internet speed and public IP.
  - **The percentage is a share of the real internet speed**, not of the link, which says little. Download and upload are compared with their own speed and the fuller one counts.
    The user gives both speeds, once for each network, by typing or measuring. On the first start a small panel, "Quick setup", asks for them by itself: "All of it is optional. With your internet speed, CyberDash shows how much of it you are using." (31 December 2026; opened from the menu it is still called "How fast is your internet?".) It can be skipped and does not ask again; the menu has it under Settings.
    A faster speed counts when it was held for 5 seconds, is more than 2% above, and is not above the link. Never corrected downwards. Until a speed is typed, the share is that of the link.
    Kept under the number Windows gives the network, never its name.
  - **"Measure for me"** does it for them, with Cloudflare's public speed test (`speed.cloudflare.com`): four connections, up to 5 seconds each way, never more than 300 MB in all. The first second does not count. What the line keeps up counts, not its best moment: the average, or the middle one of the half seconds when that is lower. The result goes into the two boxes; the user saves it.
    - One click is one test, the first one too. Never at start, on a timer, after a network change, after sleep or as a retry. A test in the code makes sure nothing else can start it. It can be stopped, and closing the panel stops it.
    - The button is only in the panel, which the menu opens: there it says "Measure again" when a speed is known. On a metered connection the panel advises typing.
    - Refused under the tinfoil hat, also halfway.
    - Only what the other side has confirmed counts as uploaded (31 December 2026, version 1.6.8). Before, it was what had been handed to Windows, and up to 14 MB of that was seen still waiting on this PC. Windows' own statistics of the connection tell the difference. Over one adapter it does not give them, so there the part that may wait is kept at a fixed size and left out.
    - Download may use 155 MB and upload 125 MB, before 190 and 90: the upload of a fast line was over after a second and a half.
    - For the main network it measures the connection Windows uses for the internet, so with a VPN on, that of the VPN.
    - **Each real network can have its own speed** (1.6.8): in the menu under Networks, in the part that opens below it. It counts for its percentage and stands in the place of the link speed. A test goes over that adapter and no other, as its public IP does, and only on a click there. While a VPN or a proxy would be gone around, the button is off and says why; one that comes on during a test ends it within a quarter of a second. Virtual networks and VPNs have none.
    - A faster speed that is seen later corrects only that of the main network. Saving a new speed forgets one that was seen.
    - **After several tests in a row Cloudflare refuses for a while** (31 December 2026, version 1.6.9): "429 Too Many Requests", with the time to wait. The button is then off with the minutes left, for every network with the same way out to the internet, until that time or until the app ends. Without a time it is off for 5 minutes. The time comes from outside: nonsense counts as unknown, and nothing is longer than a day. CyberDash does not try again by itself and does not look for a way around it.
    - A line that is refused or breaks ends the test, because the others alone look slower than they are. What was measured before counts only when it was 2 seconds or more; otherwise there is no result and the speed known before stays.
    - **It asks for less** (1.6.9): one small request of 1 MB shows how much is worth asking for, as in Cloudflare's own test, and each way ends after 2.5 seconds when the last three half seconds were within a tenth of each other. A steady line of 50 Mbps uses about 33 MB, 300 Mbps 192 MB, 1000 Mbps 282 MB; an uneven one more, never above 300 MB. Which requests Cloudflare counts is not in its public code or documents.
    - Cloudflare publishes no rule for or against other apps using this server, and may close it to us. Chosen knowing that (30 December 2026). The address is in one place, `src/speedtest.rs`. Reopen if: Cloudflare objects; then a small server of our own, which their terms do not forbid. M-Lab is out, because it publishes the IP addresses of those who test.
  - VPN and made-up adapters (Tailscale, VMware) have no percentage and no bar, because nobody knows how much they could carry.
  - **The main network** (31 December 2026, version 1.6.7) is the one Windows sends the internet traffic through, also a made-up one that carries it, such as a Hyper-V switch. Below a VPN it is the real connection with the cheapest way out. Without any way out: one with internet, then a connected one, Wi-Fi first. Or always one network picked by the user.
    Before, "Automatic" took the Wi-Fi first, while the public IP was asked over the way Windows goes. With a hotspot on Wi-Fi and a cable, the section could show the hotspot with the public IP of the cable. Found in the code, not seen on a PC.
    When two are equally good, the one shown stays until Windows has kept the other for 10 seconds.
    The same networks stay on the dashboard when another one becomes the main one: if that one had a section of its own, the old one gets one. This also carries over what a user of 1.6.6 had.
  - "offline" (connected, no internet) or "disconnected" is written beside the name. Nothing is said when all is well. Windows' own answer is used (Network List Manager); the app sends no test traffic.
    A made-up adapter (VMware) that only reaches this PC is doing its job, so it is never "offline" for that.
  - **A VPN says "connected" or "disconnected"**, because people want to be sure of it. Both stand on the right, where others have the percentage: "connected" in grey, "disconnected" in amber, never red. The word stays when the number is unticked. It comes from Windows alone: the adapter is up and has an address. No ping, no lookup, and the VPN program is not asked, so it does not prove that the tunnel works; pointing at it says so.
    Quitting a VPN program is not always disconnecting: Tailscale set to run unattended stays connected without its icon, and then "connected" is the truth. Pointing at it says that too.
    Some VPNs take their adapter away when they are off. A shown one then stays as "disconnected", so its name is kept in the settings file.
  - Every other network can be added as a section of its own, off by default, with its private IP. All are under "Networks" in the menu, see there.
  - Kinds in plain words: Wi-Fi, Ethernet, Mobile, Phone (USB), VPN, Bluetooth, Virtual machine, Bridge, Virtual. From what Windows reports. The name of the driver only counts when it is well known (VMware, VirtualBox, Hyper-V, WireGuard, the USB network of an iPhone or Samsung phone); what is not sure is "Virtual".
    Other phones share over a general driver that says nothing about a phone, so they are Ethernet.
  - Windows tells the app when an adapter or address changes, so it hardly ever has to look.
  - Name: from the Windows Network List Manager, which also names wired networks. Tested on Windows 11: gives the Wi-Fi name without admin rights. Do not use the Wi-Fi calls, which can need location permission.
  - Private IP: from the operating system (`GetAdaptersAddresses`), for the same connection.
  - Public IP: no PC knows its own, so it has to be asked for online. On in Nightmare mode, off in all others until the user ticks it. Unticked, nothing is asked; the menu says so. One small HTTPS request to Cloudflare (`https://1.1.1.1/cdn-cgi/trace`), when the network changes and once an hour. No key, nothing else sent. Tested.
    If there is no answer, hide the line. Never write addresses or network names to a log or to Copy details.
    - **Each network can show its own** (31 December 2026): every network has the tick, and the address stands there only while it is true for that network. When it is not, its place is given back: no dash, no old address. Off in every mode, Nightmare too, and no mode switches it on, except for a VPN that is shown: on in Nightmare.
    - **A VPN, a virtual adapter and a bridge have an address only while Windows sends the internet traffic through them.** So Windscribe while connected, but not Tailscale without an exit node, and not a VPN for one company only. Windows is asked which way it would take to four addresses far apart, over IPv4 and over IPv6 (`GetBestInterfaceEx`, which sends nothing). Only when all agree is it an answer, so the two half routes that many VPNs use are seen as well.
      Looking for a default route is not enough for that, and the word VPN in a name says nothing about where the traffic goes.
    - With such a VPN on, its address stands in the VPN's own section when that is shown with the tick on, and the main network leaves its own out. When the VPN is not shown, the main one shows it, and pointing at it says it is the VPN's. It is one request and one answer either way. When the four do not agree, a VPN shows none.
    - After a VPN connects, drops or changes, the old address goes at once and the new one is asked for. If Windows gives only a small sign, such as another route, it is asked again at most every 30 seconds. A VPN that changes its exit without any sign, such as another exit node in Tailscale, can show the old address for up to an hour.
    - It is asked over that adapter or not at all: with Windows' own `StreamSocket`, which takes the adapter and does the encryption and the certificate checks. Windows only promises to try the adapter, so the local end of the connection is compared before anything is asked. No admin rights, no other program, no proxy. The same goes for a main network that the user fixed while another one is in use.
      `WINHTTP_OPTION_NETWORK_INTERFACE_AFFINITY` works too, but Microsoft does not document it.
    - **Never around a VPN**: while a VPN carries the internet traffic, over IPv4 or IPv6, only the main one is asked, the way Windows goes. The same while the traffic goes over an adapter CyberDash does not know, because it may be a VPN, and while Windows is set to use a proxy, which these requests would go around. With a SOCKS proxy alone no network is asked, because Windows' own web requests cannot use one. A proxy that only the network itself hands out, or one named inside a proxy script, cannot be seen. Checked before connecting, four times a second while waiting, and before showing the answer. An adapter with the name of a well-known VPN counts as one, also when its driver says it is hardware. A VPN that only carries its own network, such as Tailscale, is not in the way.
    - Once an hour and when that network changes. After a second failed answer in a row, an hour later; on a metered network, once a day.
    - Tested on a PC with Wi-Fi only: it answers over the Wi-Fi, and the five made-up and VPN adapters are refused. Two networks with internet at once, and a VPN going on, were only tested with made-up data: a full VPN, the two half routes, one for some addresses only, one that drops, one that changes its server, and two at once.
    - On the first start nothing is asked until something is chosen, also when CyberDash is closed and opened again in between.
- RAM: type and running speed ("DDR4, 3200 MT/s").
- CPU: speed now and at most ("4.1 of 4.4 GHz") in every mode. The highest speed comes from the firmware table (SMBIOS type 4). Missing or lower than the speed now: only the speed now is shown.
- GPU: live and highest speed from `D3DKMTQueryAdapterInfo` with `KMTQAITYPE_NODEPERFDATA`; works without admin rights, checked at idle only. Its fan reading was 0 and is not used.
- GPU: memory used and total ("1.3 of 8 GB"). Total comes from DXGI (`DedicatedVideoMemory`), rounded to a whole GB; tested on Windows 11 without admin rights.
  - **Graphics inside the processor share the RAM and look the same as a card** (30 December 2026; before that only the amount used was shown): "1.2 of 8 GB" and "6.8 GB free". Pointing at the icon or the free memory says that it is shared.
    - Whether they are inside the processor is what Windows says (DXCore, `IsIntegrated`). If it does not know: less than half a GB of own memory. Before that every chip with half a GB or more set aside counted as a card, as some from AMD do.
    - Used: what was set aside as the PC starts plus what is borrowed (both counters of `GPU Adapter Memory`). Total: `DedicatedVideoMemory` plus `SharedSystemMemory`, "the most system memory the adapter may use" (Microsoft). So the two always belong together, however the maker divided them. Free is never below 0 or above the total.
    - Windows chooses how much that is; on a PC with 64 GB of RAM and a card it says 48 GB, so on a laptop it can be more than half of the RAM.
    - Speed and temperature come from the same call as for a card: no guess, no extra library, no driver. Without a temperature its place stays empty.
    - **A GPU whose driver gives no speed shows its name there**, such as "Iris Xe" (30 December 2026), so every section keeps two lines. It goes with the tick of Speed. A card that gave a speed once never shows its name there, so a missed reading only leaves the place empty.
    - Names are cut to what matters: no maker, no "GPU", no memory in brackets. "Intel(R) Graphics" stays "Intel Graphics".
    - Tried for real only on a PC with a card. The sums are tested with made-up numbers of all three kinds.
- **Everything on the dashboard can be hidden**, by section or by detail. The rest closes up by itself: details move into the free place, empty lines go, and the dashboard gets shorter.
  A section with nothing left in it disappears. Switching it back on restores it as in the chosen mode.
- Hidden items are not measured, so hiding things also saves work.
- Right-click menu: our own small window, drawn only while open. One page with everything on it: a second page for the settings was tried and dropped (30 December 2026). From top to bottom:
  - How much to show: Noob, Player, Tryhard or Nightmare. One line under them says what the mode adds, also while pointing at another one.
  - Sections: each with its icon and colour, how many details are on ("6 of 9", also when it is all of them: only 1.6.7 left that out), an on/off switch, and an arrow that opens its tick boxes. The tray icon opens the same menu, so hidden things can always be brought back.
  - Theme: four colour circles. Custom opens its palette underneath and closes any open section, so the menu stays short. Settings: graph range, size, transparency (0 to 90%), internet speed, tinfoil hat, always on top and start with the computer (all three switches off by default). Help and ideas, About and Quit.
  - **Networks** (31 December 2026) is one line for all of them, with an icon that is neither the Wi-Fi sign nor the globe of the second clock. It took the place of "Network", "Other networks" and "Network adapter" under Settings. It opens to "Main network: Automatic", where another can be fixed, and the list; each has its switch and details, and none is there twice. With one network there is no list, only its section.
    - Listed at once are the networks on the dashboard, the connected real ones and the connected VPNs. What is not connected or made by software stands behind "Show 4 more", so the list stays short. The main one and one that was fixed are always listed.
    - The main one has a gold "Main" beside its name, and "Main network" a star, so the pin belongs to "Always on top" alone. CyberDash shows the names Windows gives and guesses nothing from them.
    Order: Wi-Fi, Ethernet, mobile, phone, VPN, Bluetooth, virtual machines, bridge, other virtual, so by how likely they are in daily use. Wi-Fi is on top also when the cable is the main one. Within a kind: connected first, then by name.
  - **Tinfoil hat**: "CyberDash sends nothing over the network". Works with all four modes; it is not a fifth one.
    - All requests go through one gate in the code (`src/win/web.rs`), which refuses them while the hat is on, also halfway through one.
    - Weather is hidden and its place given back; the search for towns, the public IP, the speed test and the check for updates are off. The second line of every network goes. In the menu these stay, grey, with "off: Tinfoil hat". Taking the hat off brings everything back as it was.
    - Both clocks go on, each in its own time zone, which Windows knows. Big cities can still be chosen, from Windows' own list.
    - Typing the internet speed still works, and so do the live speeds, which are Windows' own counters.
    - Network and cloud drives are not asked for their space, since that can go over the network. They say "paused".
    - Links and email are not opened. The address is shown with a Copy button.
    - The first panel offers it too. Without a settings file nothing goes online until that panel is answered or a setting is changed.
    - Only a clear `tinfoil-hat = no` in the settings file takes it off. A damaged file, or one without that line, means on. The single line `tinfoil-hat = yes` is enough to set up many PCs.
    - A small hat in the top corner of the dashboard shows that it is on. It moves nothing.
  - It opens beside the dashboard, never on top of it: the side with more room, then above or below, always whole on the same screen. From the tray icon it opens at the tray.
  - Size: a slider from 80 to 200%, and never more than about 90% of the screen. It sticks a little to every 10% and more to 100%. Arrow keys move it 1%, Page Up and Down 10%, a double click goes back to 100%. The corner nearest the edge of the screen stays where it is, and the menu stands still while dragging.
  - Works with the keyboard and screen readers. Changes show at once. All settings are kept in one text file.
- Icons are our own two-tone drawings. Bars are smooth, with a gradient, a soft glow and a bright tip. The glow is worked out once per row and column of a bar, which made it cheap enough to draw every second. Red means 90% or more in every theme, and colours only the number and its bar.
- **Two clocks, one town each** (30 December 2026). The menu starts with "Clock" and "Second clock". There is no Weather line any more: weather belongs to a clock. This replaces the second time zone under Clock, which the mock-up still shows.
  - One town gives a clock both its time and its weather. The two can never be set apart, so the weather of one place never stands beside the time of another.
  - Clock has the ticks Time, Date, Weather and Next 3 days. Second clock has Weather. Under them stands the time zone, such as "Time zone of Sofia: UTC+2".
  - The first clock follows its town, also when the PC travels. Without a town it has the time of the PC and no weather. Its list offers "No town: the time of this PC" to go back.
  - The second clock does not need the first: it has its weather also while the first has none. Its switch asks for a town when there is none yet, and choosing one switches it on.
  - Choosing a town never switches the weather on. On a new install the weather ticks are off.
  - How far the clocks are apart is not shown (30 December 2026): "+2h" and its tick were built and taken out again, to make room for a bigger second clock.
- The town button stands in the line of each clock, with a pin and the town, or "Set town". A click turns it into a box in the same line. Big cities are found while typing, in Windows' own list. Enter takes the first of them; "Find" searches for any town, and a line under the big cities says so. Without a big city Enter searches too. Esc, or a click elsewhere, changes nothing.
  - The results lie over the lines below, so the menu keeps its height. On a small screen it scrolls to them. Each says how far the town is from UTC.
  - **Every town has its country** (31 December 2026). Windows' list names cities only, so `src/cities.rs` holds the country of each: "London, United Kingdom". Nothing is asked for it, so it also works with the tinfoil hat on.
    - Countries are written as the search writes them. What is a country or an island itself stands alone, such as "Fiji". A test names any city Windows adds; until then it shows without a country.
    - Its weather is still looked up by the name of the city alone, so the same places are found as before.
    - A city saved by an older version gets its country when the settings are read, and keeps its zone and place.
    - The line of a clock shows the country where it fits, else the town alone; pointing at it shows the whole name. The dashboard has the town only.
  - Nothing on the dashboard itself can be clicked.
- The search for towns, the same for both clocks:
  - Only on Enter or "Find", with at most two requests, both to Open-Meteo: the towns, then what time it is there. A town whose time Windows has differently is left out, never shown with a wrong time.
  - Windows' own table of time zone names is out of date for 13 zones; the app corrects those (`MOVED` in `src/win/system.rs`).
  - "Richmond, UK" and "Springfield, Ohio" work. Towns with the same name get their county, then their district, then their rounded place, such as "(55.0°, 34.3°)".
  - The service finds a name only in the language it is asked for. The app picks that from the letters typed; where several languages share them, from the letters only some of them have, then from the languages the PC is used with. So "Лещен", "Αθήνα" and "北京" are found.
  - Not every name is in the service's list. Local names in Latin letters, such as "Firenze", are often missing, and so are some large cities in Japanese and Korean. The menu then says to try the English name. A third request in another language was turned down: two are the limit. Reopen if: people ask for it.
- On the dashboard the second clock is smaller, at the right edge: its town above its time, and the weather there beside it. A long name moves to the left. AM and PM are very small on both clocks. Where the degrees do not fit, the icon stands alone.
- One request to Open-Meteo every 30 minutes for both towns together.
- A city from Windows' list comes without its place. Only when its weather is ticked is it looked up, once, by its name, and then kept in the settings. It counts only if it is a town, Windows says it is in exactly that time zone, and it is the first answer or has exactly that name. Else there is no weather and the menu says so, never a guess: "Alaska" would have shown Anchorage.
- Settings from before 1.6.1 are taken over: the town, the second time zone and what was hidden. The old town had no time zone. It is looked up once by its name and rounded place, and until then the clock has the time of the PC. Where the weather was off it stays off.
- The weather row and the second clock were made 10 to 15% bigger (30 December 2026), so they differ from the mock-up. The degrees of the next days get smaller only when they would touch, such as "-12° -18°", all three alike. A long town name is cut before the first day.
- The town of the first clock, under its weather, is white and a little bolder; that of the second stays grey, so it is clear which is yours (30 December 2026). No pin beside it: the name needs the room. Pointing at it shows the whole name.
- **Without a second clock the weather stands beside the first one** (30 December 2026), which makes the dashboard 50 px shorter:
  - The next 3 days are at the right, the high above the low, so frost and Fahrenheit fit with AM and PM. The weather now is a line under the date: icon, degrees, town.
  - With the second clock on, or without the time, the weather has a row of its own under the clock. Without the next days the weather now stands beside the clock.
- In the row under the clock, with the next days shown, "Now" stands above the current weather, on the line of the weekdays.
- **Other GPUs** (31 December 2026): a PC with more than one lists the others under "Other GPUs" in the menu, off by default, as with drives and networks. With one GPU there is no such line.
  - While none of them is on, "GPU" shows the busiest one, as before. Once one is on, each keeps its own section: "GPU" is the main one (a card before graphics inside the processor, then the one with the most memory), the others are "GPU 2", "GPU 3". Pointing at the icon says the name.
  - Software graphics and screens made up by a program do not count: Windows marks them (`KMTQAITYPE_ADAPTERTYPE`), and they may carry the name of the real card.
  - Tried on a PC with one card, with the software graphics of Windows in place of the second; not yet on a PC with two real ones.
  - More than one CPU: Windows gives one list of threads, so all of them count as one CPU. That is for servers and large workstations, so there are no separate sections. Reopen if: somebody with such a PC asks.
- Drives: every SSD and hard disk with a letter has a section by itself, external ones too. All others (USB sticks, memory cards, network and cloud drives, virtual disks) wait under "Other drives" in the menu, off by default.
  - The icon shows the type, words only when pointing at it. Only what Windows reports: NVMe when the connection says so, SSD or hard disk when Windows knows. Never guessed from a name or speed. A cloud drive is known by its name, when there is no disk behind it.
  - A drive without a disk behind it has no activity.
  - A network drive is only asked for its space while it is shown.
  - Slow drives are asked in the background, about once a minute, so they never hold up the dashboard. A sleeping hard disk is not woken.
- Weather updates every 30 minutes, and once when the PC wakes up if the last update is older than that. Without a town, or with all weather ticks off, it never updates and never goes online.
- Mode icons are small faces: a baby with a dummy (Noob), a gamer with a headset (Player), a sweating one with a headband (Tryhard) and a horned skull (Nightmare).
- Themes: Spectrum (the default: a different colour for each section), Gold (`#E2B04A`), Matrix and Custom.
- Custom: pick "All" or one section, then a colour. 13 ready colours, plus any colour through a small picker of our own with a box for the colour code.
  It starts from the colours of the theme in use, and is remembered when switching to another theme and back. No red among the ready colours, because red means 90% or more.
- Lives in the tray by the clock on Windows and in the menu bar on Mac, with no taskbar button. The icon opens the same menu, plus Quit.
- Option to start with the computer, off by default, for the current user only (no admin rights).
  - **A task of the Task Scheduler instead of a start-up entry** (31 December 2026, 1.6.10). Windows waits about 20 seconds with the entries, then starts them one by one and gives each up to 30 seconds. Behind nine others CyberDash started 141 seconds after the sign-in. A task at sign-in does not wait in that queue. No admin rights are needed for it: tried on Windows 11.
  - Made through COM (`src/win/startup.rs`), no other program. Ordinary rights, no password, no delay, also on battery, no time limit, normal priority, one copy at a time. The name holds the number of the user, because all users of a PC share one list.
  - An entry from before becomes a task at the next start, but only when it is on and starts this very copy. Switched off in Task Manager, it stays off. The task is made and checked first, then the entry goes, so there are never both. Where Windows refuses the task, the entry stays the way.
  - The tick in the menu shows what is true now: off when the task was switched off or deleted elsewhere, or starts another copy. A copy with `--settings` has a task of its own and leaves the usual one alone.
  - The uninstaller takes away the tasks that start its own copy (`CyberDash.exe --forget-start`); an update keeps them.
  - Turned down: asking for admin rights, `schtasks` or PowerShell, a delay. Reopen if: antivirus programs take a task worse than an entry.
- **The picture comes before the numbers** (31 December 2026, 1.6.10). It was shown only after everything was read once, and the first look at the graphics card alone takes over a second.
  - Now the window comes with the clock and empty places, and nothing is read before that. The clock, CPU and RAM come first, then drives, network and at the end the graphics card.
  - Nothing jumps: the settings file keeps, as numbers, which sections and details were there the last time (`seen.` lines), and their places are kept for the first minute. The very first start does not know them, so it waits for the numbers, at most 2 seconds.
  - Measured from the start of the program to the first picture: quiet PC 1.4 seconds before, 0.08 now; 20 busy programs beside it 2.2 before, 0.2 to 0.3 now.
- **Starting before Windows is ready** (1.6.10): the icon by the clock is tried again for two minutes, away from the window, and once more when the taskbar comes; the dashboard goes back under the other windows each second of the first minute; its own screen may come later; weather and public IP that failed are asked again as soon as the connection is back.
- About window: version, when it was made, "Check for updates", "Developed by Bobby Voychin", system, the support address, copyright and licence, links to the website, licence, settings file and weather source, and a Copy details button.
- Help and ideas: "Get help" and "Suggest a feature" open the user's own email program with a message to `cyberdash@voychin.pro`, holding only the app version, Windows version and mode. The app sends nothing itself. The address can be copied.
- Rounded corners. Ubuntu font, bundled with its licence.

## How it is built
- Rust, written from scratch, for Windows (one codebase with Mac if that comes back). Own window, drawn with tiny-skia. No web view.
- **Readings come straight from the operating system's own calls**, inside the app. It never starts PowerShell, WMI or any other program to get a number.
- Tested on Windows 11 without admin rights: RAM type and speed from the firmware table (`GetSystemFirmwareTable`, SMBIOS type 17, read once at start);
  drive read, write and activity from `IOCTL_DISK_PERFORMANCE`, also behind the AMD RAID driver.
  Drive activity is the share of time the drive had something to do: 100% minus its idle time (`IdleTime` over `QueryTime`). Same meaning as "Active time" in Task Manager; matched Windows' own counter within 0.1 in 16 samples, at low load.
  Drive response time is the time spent reading and writing over the number of reads and writes. The same as Windows' `Avg. Disk sec/Transfer` in 5 samples out of 5.
  Adapters and link speed: `GetAdaptersAddresses` and `GetIfEntry2`. Tested on Wi-Fi; wired still to try. The speed of a VPN link is made up by the VPN, so it is hidden.
- As few libraries as possible. Each one needs a reason:
  - `tiny-skia` draws the shapes; `ttf-parser` reads the letters from the bundled font; Microsoft's `windows` and `windows-core` call Windows.
    `ttf-parser` is no longer maintained (RUSTSEC-2026-0192, no known hole). Kept, because it only reads the font inside the app. Move to `skrifa` if a hole is found or it stops building.
  - `winresource` puts the icon and version into the program file. It is used only while building.
  - Written ourselves because they are small: the settings file, reading the replies from the internet (JSON), letter drawing, up and down arrows (the font has none). HTTPS uses WinHTTP, which is part of Windows.
- Windows build: Microsoft's own compiler tools (`x86_64-pc-windows-msvc`), the usual choice, so what is tested is what ships.
- Code: drawing, layout and settings in `src/ui`, `src/model.rs` and `src/settings.rs`, the same for every system. Everything for Windows is in `src/win`. `examples/picture.rs` draws the dashboard to a PNG for comparing with the mock-up.
- Targets, to be measured: under 5 MB on disk, under 30 MB of RAM, close to 0% CPU. One update a second; no drawing when covered.

## Temperatures
| | Look | Means | CPU and GPU | SSD | Hard disk |
| --- | --- | --- | --- | --- | --- |
| **Chill** | plain | barely working | below 60 C | below 45 C | below 40 C |
| **Cosy** | plain | normal and healthy | from 60 C | from 45 C | from 40 C |
| **Spicy** | red text | hot, keep an eye on it | from 80 C | from 60 C | from 50 C |
| **Fried** | alarm | too hot, do something | from 90 C | from 70 C | from 55 C |

- Pointing at it gives the plain meaning and the limits, so the joke never hides a warning.
- Chill and Cosy have no colour of their own: the number is bright and the word muted, like the text beside it, so they never clash with the icon.
- Spicy only turns the number and word red. Many PCs get there in an ordinary game, so more would soon be ignored.
- Fried makes the whole section look alarming: a frame with a red light inside, a flame instead of the icon, and dark text on a filled red label.
  - It starts after 5 seconds, so a short spike raises no alarm. The light swells slowly three times and then stays; no swelling when Windows is set to show no animations. A screen reader says it once: "CPU 95 degrees, Fried: too hot".
  - **It cannot be taken for high use**, which only colours the number and the bar. Heat has a red of its own and never touches those two. So "100% at 60 degrees" and "20% at 95 degrees" look nothing alike.
  - No temperature shown means no alarm, so there is none in Noob, but for the CPU with its helper.
- It goes up a level at once, and down only when 2 degrees below it, so the word does not flicker.
- Use the device's own limits instead when it reports sensible ones.
- GPU: `D3DKMTQueryAdapterInfo` with `KMTQAITYPE_ADAPTERPERFDATA`. Tested on Windows 11 with a Radeon RX 5700 XT: works without admin rights. Its reported limits were nonsense.
- Drives: `IOCTL_STORAGE_QUERY_PROPERTY` with `StorageDeviceTemperatureProperty`. Failed on a PC with the AMD StoreMI/RAID driver. Still to test on a normal NVMe drive.
- CPU on Windows: nothing in Windows gives this to an ordinary app; it takes a signed driver.
  - **A separate download** (30 December 2026), `CyberDash-CPU-temperature-<its version>.exe`. It asks for admin rights once. The app itself holds no driver, so it can be in the Microsoft Store.
  - This replaces two decisions: one installer with a tick box for it, and "the user must never have to install another app for it". The reason is what VirusTotal said on 30 December 2026: the 1.6.1 installer, which held the other one inside, was flagged by 3 of 63 scanners, Microsoft's among them (`Trojan:Win32/Wacatac.B!ml`). Its parts alone: the app 1 of 69, the installer for the temperature 3 of 68, PawnIO's own 0 of 69, and Microsoft's scanner found nothing in any of them. Our reading, not proven: an unsigned installer inside an unsigned installer looks like a trick.
  - **Result of the split** (VirusTotal, 30 December 2026, files of 1.6.2 built on the owner's PC): Microsoft's scanner finds nothing in any of the three.
    | File | Flagged by |
    | --- | --- |
    | Package for the Store | 1 of 67: Bkav. Three of the four below cannot read this kind of file |
    | Ordinary installer, no driver inside | 4 of 69: Arctic Wolf, DeepInstinct, SecureAge, Skyhigh |
    | Installer for the CPU temperature | 4 of 68: the same four |
  - The same four flag both installers, with and without the driver, and the app on its own (1.6.1) was flagged by Bkav alone. That points at the unsigned installer around the files, not at the driver. Not proven: no signed installer was tried. So the docs do not blame the driver for virus alarms.
  - **The two installers stay apart** (settled 30 December 2026). The file that held both is the only one Microsoft's scanner flagged, and whoever does not want the temperature gets no admin prompt and no trouble with anti-cheat tools. Open: whether the ordinary installer goes once the page in the Store is live.
  - The packaged app wakes the helper and reads its number like any other program: tried on 30 December 2026.
  - **No link to it in the app.** The Store allows add-ons, "excluding non-Microsoft drivers or NT services" (policy 10.1.5), and no app that depends on one (10.2.4). Without it the temperature is simply not there, so CyberDash does not depend on it. Only the README explains it.
  - What the README has to say about it: one admin prompt; SmartScreen and Smart App Control, while it is unsigned; a few virus scanners; some anti-cheat tools.
  - It then installs the signed PawnIO driver and a tiny CyberDash helper service. The helper reads the temperature and hands over that number only. It accepts no commands and has no network access.
  - The main app keeps running without admin rights. Each part is removed on its own, as the helper may serve the CyberDash of the Store too. Removing an installed 1.6.1 or older still takes the helper along: whoever moves to the Store removes that first and installs the temperature after.
  - Never use WinRing0: Microsoft Defender flags it as a vulnerable driver.
  - **How it is built** (`src/win/helper.rs`, `installer/temperature.iss`): the helper lives in Program Files, because a service in a folder the user can change would give any program admin rights.
  - **The temperature appears by itself** (30 December 2026): CyberDash looks every 2 seconds for the two names of the helper, before 1.6.4 every 30. No restart, no question, and the installer of the helper starts nothing: it has admin rights, and CyberDash must never get them.
    - The first time the helper is found, the CPU temperature is switched on in every mode, also in Noob. The settings remember that (`cpu-temperature-found`), so it happens once: hidden after that, it stays hidden. In Player and above it was on by itself, so a hidden one was hidden on purpose and stays so. In Noob nobody can tell, so it is shown.
    - From then on, choosing Noob leaves the CPU temperature as it is, and Noob still counts as chosen.
    - While the whole CPU section is off nothing is looked for.
  - The app can only wake the helper. The helper then writes one number into memory that others can read and not change. Asked nothing for a minute, it lets go of the driver and sleeps.
  - It keeps two of the system's rights, asks the processor two questions at most, both only reading, and takes turns with other sensor programs.
  - PawnIO's installer may be passed on unmodified; it says so itself. Its two reading parts are LGPL 2.1 and stay separate files. `installer/fetch.ps1` fetches the exact files and checks them.
  - The helper has its own version number, so an update of CyberDash asks for admin rights only when the helper itself changed.
  - Works on a Ryzen 7 3700X (30 December 2026): 74 degrees with the PC in use, 79 with twelve more busy programs, the helper at 0.8 MB and without connections. Not compared with another program. Not yet tried on an Intel PC: the numbers are read as Intel's manual says.
  - Early Ryzens that report 10 to 27 degrees too much are corrected by name, from the maker's list.
  - Known side effect: some game anti-cheat tools have blocked PawnIO. FACEIT did because of its old signature; its maker says solved since 2.1.0. Not tested here.
- Drives behind a RAID driver: left out. PawnIO has no module for drives, so the helper cannot read them either; they show no temperature. Reopen if: such a module appears.
- RAM temperature: left out. Most DDR4 has no sensor, and looking for one uses the same wires as the software of the mainboard. Reopen if: a safe, read-only way turns up on memory that has a sensor.
- Mac (set aside): Stats reads these sensors; follow its method.
- Hide a temperature that cannot be read. Never estimate one.

## Projects to learn from
| Project | Licence | Learn from it |
| --- | --- | --- |
| [Rainmeter](https://github.com/rainmeter/rainmeter) (Windows, C++) | GPL-2.0 | One shared PDH query, collected once a second (`Library/MeasureUsageMonitor.cpp`); window and tray behaviour |
| [Stats](https://github.com/exelban/stats) (Mac, Swift) | MIT | GPU use from `IOAccelerator`; live CPU speed on Apple chips from IOReport (`Modules/GPU`, `Modules/CPU`) |
| [sysinfo](https://github.com/GuillaumeGomez/sysinfo) (both, Rust) | MIT | Direct system calls for CPU, memory, network and drives |
| [bottom](https://github.com/ClementTsang/bottom) (both, Rust) | MIT | How a small Rust monitor is organised and tested |
| [btop](https://github.com/aristocratos/btop) (C++) | Apache-2.0 | Clear layout, Mac readings |

- Ideas are free to use from all of them. Code would be reused only from the MIT and Apache projects, with their notice kept in `THIRD-PARTY.md`. So far none is.
- Nothing is copied or translated from Rainmeter: its code belongs to others, and the rights in CyberDash stay in one hand.

## Security
**In the app**
- The app runs without admin rights. No accounts, keys, tracking or open ports. It never downloads or runs code.
- The only part with higher rights is the optional CPU temperature helper (see Temperatures).
- Four things use the internet. Two by themselves: weather (of the towns of both clocks, where it is ticked), and the public IP if it is shown. Two only on a click: the speed test and the check for updates. Weather and public IP off, as on the first start, means no internet traffic at all. A network drive that is shown is asked for its space through Windows. The tinfoil hat stops all of it.
- Weather: Open-Meteo over HTTPS, every 30 minutes, with a rounded location for the
  towns the user chose.
- Each connection ends with its answer. Windows would keep it open for another minute, also after the tinfoil hat goes on. The hat also ends what is under way, in whatever state it is.
- Tests feed spoiled, cut off, random and oversized data to everything that reads from outside. Certificates that are expired, for another site or made at home are refused (`cargo test bad_certificates -- --ignored`, goes online).
- Names from outside lose hidden and direction-changing letters and are cut to 80, so none can pass for another or hold up the drawing.
- Replies from the weather and public IP services and the settings file are treated as untrusted: size limits, strict reading, no crash on bad data.

**On GitHub, automatic**
- `.github/workflows/checks.yml`, once for each release, every week and for proposals from others: style and tests on one machine, then the build on another, so that libraries only the tests use never run where the published files are made, and a third that tries the finished installers. Also installing, updating and removing the app, known holes in libraries (Dependabot and cargo-deny, which reads the same list as cargo-audit), allowed sources and licences (cargo-deny),
  leaked secrets (secret scanning with push protection).
- `.github/workflows/scan.yml`: code scanning (CodeQL). On its own, because a release calls the checks and may not hand them more rights than it has.
- GitHub gives code scanning, secret scanning and build attestation for free only to public repositories, so those three start when this one is public.
- `.github/workflows/release.yml`: a tag such as `v1.6.1` runs all checks and prepares a draft release with both installers, their SHA-256 and build attestation (not in a private repository, where GitHub offers none). Its text is in `docs/releases`. It is published by hand.
- **One full run for each release** (31 December 2026), the one its tag starts, with Microsoft's own check of the package. Before, the same commit was tested three times: on its branch, for the release and on `main`. The draft is only made when everything passed, and `main` moves after it is published. `.github/workflows/main.yml` then sees that the commit was released and starts nothing; any other commit on `main` is checked in full.
  - When a tag fails there is no draft. The tag goes away, the fault is fixed in a new commit, and that one gets the tag.
- Before a release: the owner checks the files with several antivirus engines. The README does not claim that any of them accepts CyberDash.
- Actions pinned by commit, minimum permissions, locked library versions, a few days' wait before routine updates.
- Dependabot proposes library updates. Nothing merges by itself.

## Installing and updating
- **Microsoft Store** (30 December 2026): the same program as an MSIX package, made by `installer/store.ps1` from `installer/store.xml`. The Store signs it for free, so there is no SmartScreen warning, and keeps it up to date. Not submitted yet: that needs the owner's yes.
  - The account is open and the name CyberDash is reserved (30 December 2026). Microsoft keeps it for three months, so **the first submission has to be in before about 30 March 2027**. The package carries the name and publisher the Store gave it. Store ID `9N4XRMQ13FX4`; its page will be https://apps.microsoft.com/detail/9N4XRMQ13FX4.
  - The texts for it are in `docs/store/submission.md`: why it needs `runFullTrust`, and the note about the helper. The Store asks for a privacy policy (10.5.1): `PRIVACY.md`, its text approved by the owner on 30 December 2026, the two additions of 1.6.7 (asked through each network that is ticked, and the number of the adapter in use last) on 31 December. Keep it true with every change, like `SECURITY.md`.
  - `installer/store-check.ps1` runs Microsoft's own check, the App Certification Kit. It needs admin rights and a test signature the PC trusts, so it runs only on GitHub's machine, once for each release.
    - 1.6.2 passed (30 December 2026). One optional test failed, which the Store does not count: "Blocked executables", because the app can open links and email (`ShellExecuteW`), and because the letters "CSI" are somewhere in the program. It starts no program of that name.
  - The first Store version is 1.6.3. A test on a clean PC before it was dropped (30 December 2026): the owner tries the version from the Store on another PC once it is live.
  - When the Store updates CyberDash while it runs, Windows closes it and starts it again (`RegisterApplicationRestart`, 1.6.3). Not after a crash or a restart of the PC, and only for the package. Seen working only once there is a second version in the Store.
  - Upload the package that GitHub built, not one from the owner's PC: the program holds the folder names of the PC that built it.
  - What differs is in `src/win/store.rs` and is found out while running, so there is one program and not two: "Start with the computer" is a task of the package, and the updates come from the Store.
  - **"Update now" in About** (1.6.4, 30 December 2026): "Check for updates" asks the Store (`StoreContext`), and "Update now" lets Windows ask the user, download and install. Only on a click, and off with the tinfoil hat on. The window never waits for the Store; after a minute without an answer it says so.
    - Microsoft limits the check to one in 30 minutes and ten a day, and then repeats the last answer. A new version can take some hours to be found.
    - The Store does not say which version it has, so the button has no number.
    - **Not tried for real**: that needs a second version in the Store. Tried: a copy that is not from the Store gets "Could not check" in half a second.
    - The copy from GitHub still only opens the page and never downloads or starts anything.
  - Settings: those of an installed copy are used on and saved in the same place (tried with a small package on 30 December 2026: the file is replaced where it is, not in a hidden copy), so nothing is lost and only one of the two runs at a time. A new user gets the file in the folder of the package, because Windows hides anything new a package writes in `%APPDATA%` from other programs, Notepad too.
  - Switched off in Task Manager, Windows lets no app switch its start back on. CyberDash then opens the page of Windows Settings where the user can.
- Until the page in the Store is there, the ordinary installer stays the way to get CyberDash. After that: decide whether it stays.
- Windows installer: Inno Setup, `installer/cyberdash.iss`, built on GitHub. For the current user only, so no admin rights. Windows 11 only, since Windows 10 is not tested.
  It closes a running CyberDash first (`CyberDash.exe --quit`). Every copy that runs from the same file is closed, and no other. Uninstalling removes the start-up task or entry and asks whether to delete the settings.
- `SECURITY.md` says in plain words what is read, where temperatures come from, what goes online, why a warning may appear, and how to check a download. Keep it true with every change.
- Somebody may get the installer without this page. So `installer/READ-ME.txt` goes beside it, with its checksum filled in by the build. Always pass on both files.
- The pictures in the README are drawn by the app's own code with made-up numbers: `cargo run --example picture -- docs/pictures readme`.
- Windows `.exe` on the Releases page (Mac `.dmg`: set aside). Both downloads are at the very top of the README, the ordinary installer first and the optional CPU temperature second, then what each one is (30 December 2026). Each is linked once more, under Install and under CPU temperature. All four links hold the version of the release, the one of the CPU temperature too, so change them with every release. The README guide is a few plain steps, no technical words,
  including what to click when the system warns about an unknown developer.
- **A shortcut on the desktop** (1.6.4, 30 December 2026): offered on the last page of the installer, ticked. Only on a first install, so one that was deleted does not come back with an update; a silent install makes none; the uninstaller removes only the one it made. A shortcut of the same name that is there already is left alone, and then nothing is offered. Tried with its window by `installer/test-shortcut.ps1`, on a trial that stands beside the real CyberDash.
- **Updates: only when the user asks.** The copy from GitHub: "Check for updates" in the About window asks GitHub once for the number of the newest release. If it is higher, a link opens the page of the releases in the browser; the user downloads and installs as the first time, and the settings stay.
  The app never checks by itself, and never downloads or starts anything. Without an answer it says "Could not check. Try again or write to us". Reopen if: many people stay on a version with a security hole.
- Later: Microsoft Store, which signs the app and updates it. On Mac (set aside) the app says when a new version is out (off when weather is off).

## Routine
Settled 31 December 2026:
- Each change is built and installed on the owner's PC first, over the copy there. Nothing is pushed.
- "Push to GitHub" from the owner is one yes for all of it: the next version number, the checks, the release, `main`, the same version on that PC, and the update for the Microsoft Store.
- To tell these copies apart, About says when each was made (31 December 2026), and "Copy details" too:
  - A copy built to try out: "Local version, updated 31 Dec 2026, 00:35". It is one only when `CYBERDASH_LOCAL` holds that time while building, new for each build. No workflow sets it.
  - A published version, which is the default: "Updated 31 Dec 2026", the day of its commit, taken from git by `build.rs`. Without git there is no date.
  - The checks stop when the program on GitHub calls itself a local version, or has no day. The installers and the package for the Store are made after that.
- Asked again only for a change of the privacy policy, new rights, a new service, or a failed check.
- **A local build takes 15 to 20 minutes** from the wish to installed, 30 for risky parts: network, start-up, installer, helper, updates, unsafe code (31 December 2026).
  - In it: the change, the tests, the check script once, and one review of the change beside the tests. Real faults are fixed and tested again, then it is installed and looked at once. One round, nothing outside the change; small remarks wait for the release.
  - A real fault in security or data is never put off, also when it takes longer.
  - Before a release only: docs, pictures, the test of the installer, timing, rare cases and the run on GitHub.
  - Still to do before 1.6.10 is released: the test of the installer on GitHub, with the start-up task made, run and removed; a start on battery; a task made while CyberDash runs as admin; an account that is no admin at all; a real sign-in.
- **Checks** (31 December 2026): `checks\after-change.ps1` runs once for every local build, before the install, about a minute beside the tests. Nothing is installed when it fails. With `-Full` it runs once before a release, goes online as well, and tries the installer and the package for the Store.
  - It looks at style, all tests, new doors (`checks/doors.txt` lists what was approved; a line goes in by hand, and the commit says why) and odd behaviour: copies on a desktop nobody sees, where everything in the menu is pressed.
  - A failure is fixed at its cause, with a test that fails without the fix. A check is never made easier to get through it. No new kind of check unless a real fault got through.
  - A change to the network, files read from outside, the helper, the installer, updates or unsafe code is also read once more for what somebody could misuse, the change only.
  - It cannot see the lookup of a name, which Windows makes for every program.
  - The first runs found that the menu used 26 MB more each time a screen reader went through all of it, and that closing CyberDash could take up to five seconds while Windows was still loading a part of itself. CyberDash now saves and ends at once.
- The Store takes one version at a time and checks each. The package for it is the one GitHub built, never one from a PC.

## Licence
GNU GPL, version 3 only, copyright Bobby Voychin, since 30 December 2026. Before that, in development, it was PolyForm Noncommercial.
- Why: anyone may use, study, change and share CyberDash, businesses too, and whoever shares a changed version shares its code as well.
- `LICENSE` is the unchanged text. `LICENSE-ADDITIONS.md` adds only what its section 7 allows: the credit "Based on CyberDash by Bobby Voychin" stays visible, changed versions are marked as changed, and the name and logo are not part of the licence. It also permits the Ubuntu font inside the program, because that font must stay under its own licence.
- The GPL wants the app to say so itself. The About window has the copyright, "no warranty" and the licence, in two lines the mock-up does not have. "GPL version 3" opens the text installed beside the program.
- Checked: every library may be part of a GPL 3 program (MIT, Apache 2.0, BSD). `cargo-deny` refuses any other licence.
- PawnIO is a separate program that is only installed along, unchanged. Its source comes with it in `PawnIO-source.zip` (0.3 MB), so the terms of its GPL and LGPL parts are met without depending on somebody else's page.
- Code from others is taken only after a written agreement about the rights, so that they stay in one hand.

## Contact
- `cyberdash@voychin.pro` for help and ideas: in the app, the README and the issue forms. The only address used anywhere.
- Bugs and ideas can also go to GitHub Issues. Security reports go through GitHub's private vulnerability reporting.
- Call it "free and open source".

## Small choices made while building (30 December 2026)
- Settings file: `%APPDATA%\CyberDash\settings.txt`, plain text, one setting a line. Unknown or broken lines are ignored. `--settings <file>` uses another file, for testing. One copy runs for each settings file: starting it again opens the menu of the one that runs. "Start with the computer" keeps the file it was switched on with.
- Starting CyberDash a second time opens the menu of the running one.
- Drives take turns with the drive colours of the theme. Network turns red at 90%, like everything else.
- When the two details of a line do not fit, the longer one is shortened. Pointing at it shows all of it.
- An app name is shortened before its figure. App lines keep their place while no app is busy.
- On a very small screen the size may go below 80%, down to 60%, so the whole dashboard fits.
- A drive that Windows cannot name (eMMC, some RAID sets) counts as a normal one.
- The program needs nothing else installed: the C++ runtime is built in, and system libraries are only loaded from the Windows folder.
- Weather that cannot be updated stays for up to 2 more hours, then goes. A failed request is tried again after a minute.
- Windows' counters for the CPU speed take about 1.5 seconds to load the first time, so the speed appears a moment after the rest.
- Weather icons for fog, snow, showers and thunder are added in the same style; the mock-up had only the common ones.
- Screen readers: our own small part for Microsoft UI Automation. Each section is read as one sentence; every control in the menu can be used.
- When a screen is unplugged the dashboard moves to one that is there, and goes back when it returns.

## Measured
On Windows 11, 8 cores and 16 threads, 30 December 2026, over 60 seconds, with other programs busy (version 1.6.1; covered by a window: 1.6.0):
| | Target | Measured |
| --- | --- | --- |
| Size on disk | under 5 MB | 2.4 MB |
| Memory (Task Manager) | under 30 MB | 9 MB in Player, 10 MB in Nightmare |
| CPU, Player, in view | close to 0% | 0.08% in Task Manager (13.0 ms a second) |
| CPU, Nightmare, in view | close to 0% | 0.11% in Task Manager (17.4 ms a second) |
| CPU, covered by a window | close to 0% | about 0.01% (0.8 ms a second, Player) |

## Known limits
- An empty disc or card drive: Windows can ask for a disc when a program wants its name. CyberDash switches that off as it starts (`SetErrorMode`, 1.6.3).
- Mac (set aside): live CPU speed uses IOReport, which Apple does not document, so a macOS update could break it and the App Store may refuse it. Hide the speed if it fails.
- Mac (set aside): drive speeds and connection type need checking on a real Mac.
- CPU temperature on Windows and drive temperature behind some RAID drivers: see Temperatures.

## Order
1. Windows app. 2. Measure it. 3. Checks and installer. 4. README guide and release 1.6.1. 5. The package for the Store and the CPU temperature on its own, 1.6.2. 6. Last corrections before the Store, 1.6.3. 7. What a first install on a laptop showed, 1.6.4. 8. A calmer first start, 1.6.5. 9. More than one GPU, 1.6.6. 10. One line for all networks, each with its own public IP, 1.6.7. 11. A speed test that does not flatter, for each network, 1.6.8. 12. It says when Cloudflare refuses, and uses less, 1.6.9. 13. There as soon as you sign in, 1.6.10.

## Later
Not built yet, and nothing here holds up 1.6.10.
- **CPU temperature limits that follow the model** (30 December 2026). Today every CPU and GPU has the same: Cosy from 60, Spicy from 80, Fried from 90. Some newer CPUs are made to run at about 95 degrees under full load, so normal heat would be called Fried.
  - Idea: take the CPU's own maximum and set Spicy and Fried a fixed distance below it. Model not known: keep 60, 80, 90.
  - Intel: the helper already reads the maximum, as Intel chips tell only how far below it they are (`src/heat.rs`), but does not pass it on. Passing it on changes the helper, so that update asks for admin rights once.
  - AMD: probably a small list by model, from AMD's own pages.
  - Check first: the maximum on a real Intel PC, the real figures for each AMD family, and that a chip which normally sits at its maximum does not raise the alarm all the time.
  - The GPU stays as it is until one reports sensible limits. Drives already use their own where they report them.
