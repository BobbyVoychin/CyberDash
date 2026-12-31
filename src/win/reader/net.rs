// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The network adapters of this PC: kind, name, speed, address and whether they reach the internet.

use super::Want;
use crate::model::{Section, part, plain};
use crate::readings::{self, Link, Readings, State};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::*;
use windows::Win32::Networking::NetworkListManager::*;
use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_NAMED_PROXY, WINHTTP_CURRENT_USER_IE_PROXY_CONFIG, WINHTTP_PROXY_INFO, WinHttpGetDefaultProxyConfiguration,
    WinHttpGetIEProxyConfigForCurrentUser,
};
use windows::Win32::Networking::WinSock::*;
use windows::Win32::System::Com::*;
use windows::core::{GUID, Interface, PWSTR};

/// Windows tells when an adapter or an address changes, so this look is only for safety. Seconds.
const LOOK_EVERY: u32 = 120;
/// Seconds between two questions about which adapters reach the internet.
const ASK_EVERY: u32 = 15;
/// Seconds in which it is asked each second after a change, as Windows takes a moment to know the
/// new network.
const ASK_AGAIN: u32 = 6;
/// Seconds Windows has to keep its way before one of two equally good networks takes over.
const STEADY: u32 = 10;

/// The fewest seconds between two signs that a VPN has moved, so that a PC where much changes does
/// not ask for its public IP again and again.
const SIGNS_EVERY: u32 = 30;

/// Set by Windows, from a thread of its own.
static CHANGED: AtomicBool = AtomicBool::new(true);
/// The same for something that came or went: a VPN that changes its server often shows only that.
static CAME_OR_WENT: AtomicBool = AtomicBool::new(false);

fn heard(what: MIB_NOTIFICATION_TYPE) {
    CHANGED.store(true, Relaxed);
    if what == MibAddInstance || what == MibDeleteInstance {
        CAME_OR_WENT.store(true, Relaxed);
    }
}

extern "system" fn interface_changed(_: *const c_void, _: *const MIB_IPINTERFACE_ROW, what: MIB_NOTIFICATION_TYPE) {
    heard(what);
}

extern "system" fn address_changed(_: *const c_void, _: *const MIB_UNICASTIPADDRESS_ROW, what: MIB_NOTIFICATION_TYPE) {
    heard(what);
}

/// Many a VPN keeps a route to its server beside the tunnel.
extern "system" fn route_changed(_: *const c_void, _: *const MIB_IPFORWARD_ROW2, what: MIB_NOTIFICATION_TYPE) {
    heard(what);
}

#[derive(Clone, Default, Debug, PartialEq)]
struct Adapter {
    id: u128,
    index: u32,
    title: String,
    link: Link,
    up: bool,
    /// What Windows says; nothing when it does not say.
    internet: Option<bool>,
    /// The number and the name of the network.
    network: Option<(u128, String)>,
    ip: Option<String>,
    /// Windows' price for the way to the internet over it, the lowest is used; nothing without one.
    cost: Option<u32>,
    /// Windows knows of a limit or a price in money.
    metered: bool,
}

#[derive(Default)]
pub struct Net {
    adapters: Vec<Adapter>,
    last: HashMap<u128, (u64, u64, Instant)>,
    routes: Routes,
    /// The addresses in use, and since how many looks the way is the same.
    used: [Option<String>; 2],
    /// The number of the network in use, the last one that was known.
    network: Option<u128>,
    /// What Windows sends web requests through instead of asking itself. Empty without one.
    proxy: String,
    /// Looks left in which Windows is asked about the networks each time.
    again: u32,
    steady: u32,
    /// The one that was in use last.
    main: u128,
    /// Windows' own network list, and what it said about this PC as a whole.
    list: Option<INetworkListManager>,
    reach: i32,
    metered: bool,
    tick: u32,
    /// The look at which a sign that a VPN has moved counted last.
    sign: Option<u32>,
    /// Goes up each time another connection or address is used.
    pub changes: u32,
}

/// Addresses all over the internet, to see which way Windows would go there. Nothing is sent to
/// them. The first is the one that says the public IP, the others are large public name servers. A
/// VPN may carry only some addresses, or have one route for each half of them.
const FAR: [&str; 4] = ["1.1.1.1", "9.9.9.9", "193.0.14.129", "198.41.0.4"];
const FAR6: [&str; 4] = ["2606:4700:4700::1111", "2620:fe::fe", "2001:7fd::1", "2001:503:ba3e::2:30"];

fn far(address: &str) -> SOCKADDR_INET {
    match address.parse() {
        Ok(std::net::IpAddr::V6(v6)) => SOCKADDR_INET { Ipv6: SOCKADDR_IN6 { sin6_family: AF_INET6, sin6_addr: v6.into(), ..Default::default() } },
        Ok(std::net::IpAddr::V4(v4)) => SOCKADDR_INET { Ipv4: SOCKADDR_IN { sin_family: AF_INET, sin_addr: v4.into(), ..Default::default() } },
        Err(_) => SOCKADDR_INET::default(),
    }
}

/// The adapters Windows would use to reach the internet: for each address far away, first over IPv4
/// and then over IPv6.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Routes([[Option<u32>; 4]; 2]);

impl Routes {
    fn now() -> Self {
        Routes([FAR, FAR6].map(|all| {
            all.map(|to| {
                let mut index = 0;
                (unsafe { GetBestInterfaceEx(&far(to) as *const _ as _, &mut index) } == 0).then_some(index)
            })
        }))
    }

    /// The one most of it goes over.
    fn main(self) -> Option<u32> {
        let most = |all: [Option<u32>; 4]| all.into_iter().flatten().rev().max_by_key(|i| all.iter().filter(|a| **a == Some(*i)).count());
        most(self.0[0]).or(most(self.0[1]))
    }

    /// The one that carries all of it, as far as can be seen. Only over IPv4, since that is how the
    /// public IP is asked for.
    fn carrier(self, all: &[Adapter]) -> Option<&Adapter> {
        let first = self.0[0][0]?;
        self.0[0].iter().all(|i| *i == Some(first)).then(|| all.iter().find(|a| a.index == first))?
    }

    /// Something may hide this PC from the internet, so nothing may go out beside it. That is a VPN,
    /// and also what cannot be told from one.
    fn are_hidden(self, all: &[Adapter]) -> bool {
        let hides = |i: &u32| all.iter().find(|a| a.index == *i).is_none_or(|a| matches!(a.link, Link::Vpn | Link::Virtual | Link::None));
        self.0.iter().flatten().flatten().any(hides)
    }

    fn vpn(self, all: &[Adapter]) -> Option<u128> {
        self.carrier(all).filter(|a| a.link == Link::Vpn).map(|a| a.id)
    }
}

/// The proxies in the settings of Windows: a script, one of the user and one of the whole PC. Some
/// programs that hide a PC set one and leave the routes alone. Empty without any. One that the
/// network itself hands out is not in there.
fn proxy() -> String {
    let take = |text: PWSTR| {
        if text.is_null() {
            return String::new();
        }
        let read = String::from_utf16_lossy(unsafe { text.as_wide() });
        _ = unsafe { GlobalFree(Some(HGLOBAL(text.0 as _))) };
        read.trim().to_string()
    };
    let (mut user, mut machine) = (WINHTTP_CURRENT_USER_IE_PROXY_CONFIG::default(), WINHTTP_PROXY_INFO::default());
    let mut all = Vec::new();
    if unsafe { WinHttpGetIEProxyConfigForCurrentUser(&mut user) }.is_ok() {
        all.extend([take(user.lpszAutoConfigUrl), take(user.lpszProxy)]);
        take(user.lpszProxyBypass);
    }
    if unsafe { WinHttpGetDefaultProxyConfiguration(&mut machine) }.is_ok() {
        let name = take(machine.lpszProxy);
        take(machine.lpszProxyBypass);
        all.extend((machine.dwAccessType == WINHTTP_ACCESS_TYPE_NAMED_PROXY).then_some(name));
    }
    all.retain(|t| !t.is_empty());
    all.join("\n")
}

/// Windows' own web requests know no SOCKS and go around such a proxy, while a browser uses it.
/// Each line is a setting of its own, and one is enough: it is not certain which Windows takes.
fn only_socks(proxy: &str) -> bool {
    proxy.to_lowercase().lines().any(|setting| {
        let each = || setting.split([';', ' ']).filter(|p| !p.is_empty());
        let usable = |p: &str| !p.contains("socks") && (!p.contains('=') || p.starts_with("https="));
        each().any(|p| p.contains("socks")) && !each().any(usable)
    })
}

/// Asked right before something goes out over one adapter, and before its answer is shown.
pub fn is_hidden() -> bool {
    !proxy().is_empty() || Routes::now().are_hidden(&look())
}

/// What the way to the internet over this adapter costs; nothing when it has none.
fn cost(row: &MIB_IF_ROW2) -> Option<u32> {
    [FAR[0], FAR6[0]].map(far).iter().find_map(|to| {
        let (mut route, mut from) = (MIB_IPFORWARD_ROW2::default(), SOCKADDR_INET::default());
        let mut own = MIB_IPINTERFACE_ROW { Family: unsafe { to.si_family }, InterfaceIndex: row.InterfaceIndex, ..Default::default() };
        unsafe {
            GetBestRoute2(None, row.InterfaceIndex, None, to, 0, &mut route, &mut from).ok().ok()?;
            GetIpInterfaceEntry(&mut own).ok().ok()?;
        }
        (route.InterfaceIndex == row.InterfaceIndex).then(|| route.Metric.saturating_add(own.Metric))
    })
}

/// Names of drivers that say more than Windows does. In small letters.
const KNOWN: [(Link, &[&str]); 5] = [
    (Link::Phone, &["apple mobile device ethernet", "samsung mobile usb remote ndis"]),
    // the cable of a PC that is a virtual machine itself
    (Link::Ethernet, &["microsoft hyper-v network adapter"]),
    (Link::Machine, &["vmware virtual ethernet", "virtualbox", "hyper-v virtual ethernet"]),
    (Link::Bridge, &["microsoft mac bridge", "network bridge"]),
    (
        Link::Vpn,
        &[
            "vpn",
            "tap-win",
            "wintun",
            "wireguard",
            "tailscale",
            "zerotier",
            "windscribe",
            "nordlynx",
            "cloudflare warp",
            "fortinet",
            "anyconnect",
            "cisco secure client",
            "pangp",
            "pulse secure",
            "juniper networks virtual",
            "check point virtual",
            "sonicwall",
            "hamachi",
        ],
    ),
];

/// `real` means there is hardware behind it. Nothing for adapters that are only parts of others.
/// What is not known for sure is "virtual".
fn kind(what: u32, real: bool, bluetooth: bool, driver: &str) -> Option<Link> {
    let driver = driver.to_lowercase();
    let known = KNOWN.iter().find(|(_, names)| names.iter().any(|n| driver.contains(n))).map(|k| k.0);
    match what {
        // loopback, and tunnels Windows makes for itself
        24 | 131 => None,
        71 if !real => None, // Wi-Fi Direct, a second face of the Wi-Fi adapter
        71 => Some(Link::Wifi),
        243 | 244 => Some(Link::Mobile),
        // made by software: WireGuard, OpenVPN, dial-up and other tunnels
        23 | 53 => Some(Link::Vpn),
        // some VPNs say that there is hardware behind them
        _ if matches!(known, Some(Link::Phone | Link::Vpn)) => known,
        _ if real => Some(Link::Ethernet),
        _ if bluetooth => Some(Link::Bluetooth),
        _ => known.or(Some(Link::Virtual)),
    }
}

/// All adapters that can carry a network, with their addresses.
fn look() -> Vec<Adapter> {
    let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
    let mut size = 32 * 1024;
    let mut data = Vec::new();
    // it grows when an adapter is added between two tries
    for _ in 0..3 {
        data = vec![0u64; size as usize / 8 + 1];
        match unsafe { GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(data.as_mut_ptr() as _), &mut size) } {
            0 => break,
            _ => data.clear(),
        }
    }
    let mut all = Vec::new();
    let mut next = if data.is_empty() { std::ptr::null() } else { data.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH };
    while let Some(a) = unsafe { next.as_ref() } {
        next = a.Next;
        let index = unsafe { a.Anonymous1.Anonymous.IfIndex };
        // a connection with only IPv6 has its number elsewhere
        let mut row = MIB_IF_ROW2 { InterfaceIndex: if index != 0 { index } else { a.Ipv6IfIndex }, ..Default::default() };
        if unsafe { GetIfEntry2(&mut row) }.is_err() {
            continue;
        }
        let real = row.InterfaceAndOperStatusFlags._bitfield & 1 == 1;
        let driver = String::from_utf16_lossy(&row.Description);
        let Some(link) = kind(row.Type, real, row.PhysicalMediumType == NdisPhysicalMediumBluetooth, &driver) else { continue };
        let up = row.OperStatus == IfOperStatusUp;
        all.push(Adapter {
            id: row.InterfaceGuid.to_u128(),
            index: row.InterfaceIndex,
            title: plain(&unsafe { a.FriendlyName.to_string() }.unwrap_or_default()),
            link,
            up,
            ip: if up { address(a) } else { None },
            cost: if up { cost(&row) } else { None },
            ..Adapter::default()
        });
    }
    all
}

fn address(a: &IP_ADAPTER_ADDRESSES_LH) -> Option<String> {
    let (mut v4, mut v6) = (None, None);
    let mut next = a.FirstUnicastAddress as *const IP_ADAPTER_UNICAST_ADDRESS_LH;
    while let Some(one) = unsafe { next.as_ref() } {
        next = one.Next;
        let Some(ip) = (unsafe { (one.Address.lpSockaddr as *const SOCKADDR_INET).as_ref() }) else { continue };
        match unsafe { ip.si_family } {
            AF_INET => v4 = v4.or(Some(std::net::Ipv4Addr::from(unsafe { ip.Ipv4.sin_addr }).to_string())),
            AF_INET6 => {
                let ip = std::net::Ipv6Addr::from(unsafe { ip.Ipv6.sin6_addr });
                // one that only works inside this network says little
                if v6.is_none() && !ip.is_unicast_link_local() {
                    v6 = Some(ip.to_string());
                }
            }
            _ => {}
        }
    }
    v4.or(v6)
}

/// Adds what Windows' own network list knows: the name of the network and whether it reaches the
/// internet. For Wi-Fi the name is that of the Wi-Fi network, and unlike the Wi-Fi functions this
/// needs no permission for the location. Windows does the checking; nothing is sent from here.
fn ask_windows(list: &INetworkListManager, all: &mut [Adapter]) -> Option<()> {
    unsafe {
        let connections = list.GetNetworkConnections().ok()?;
        // the list only holds what is connected
        all.iter_mut().for_each(|a| (a.internet, a.network) = (Some(false), None));
        loop {
            let mut one = [None];
            let mut n = 0;
            connections.Next(&mut one, Some(&mut n)).ok()?;
            let c: INetworkConnection = one[0].take().filter(|_| n == 1)?;
            let Ok(id) = c.GetAdapterId() else { continue };
            let Some(a) = all.iter_mut().find(|a| a.id == GUID::to_u128(&id)) else { continue };
            let reach = c.GetConnectivity().map_or(0, |v| v.0);
            a.internet = Some(reach & (NLM_CONNECTIVITY_IPV4_INTERNET.0 | NLM_CONNECTIVITY_IPV6_INTERNET.0) != 0);
            a.metered = c.cast::<INetworkConnectionCost>().is_ok_and(|c| is_metered(c.GetCost()));
            a.network = c.GetNetwork().ok().and_then(|n| Some((n.GetNetworkId().ok()?.to_u128(), plain(&String::from_utf16_lossy(&n.GetName().ok()?)))));
        }
    }
}

/// Whether Windows knows of a limit or a price for what goes over a connection.
fn is_metered(cost: windows::core::Result<u32>) -> bool {
    cost.is_ok_and(|cost| !matches!(NLM_CONNECTION_COST(cost as i32), NLM_CONNECTION_COST_UNKNOWN | NLM_CONNECTION_COST_UNRESTRICTED))
}

/// `route` is the adapter everything for the internet goes through.
fn state(a: &Adapter, tunnel: bool, route: Option<u32>) -> State {
    match a.internet {
        _ if !a.up => State::Disconnected,
        // a VPN is on or off, and that is all Windows knows: some leave an adapter without an
        // address behind. Nothing is sent to find out more.
        _ if a.link == Link::Vpn => {
            if a.ip.is_some() {
                State::Online
            } else {
                State::Disconnected
            }
        }
        // a VPN that takes all traffic can hide that the connection under it works
        Some(false) if a.link.is_physical() && !tunnel => State::Offline,
        // VMware and others often only reach this PC, and then they work as they should
        Some(false) if !a.link.is_physical() && route == Some(a.index) => State::Offline,
        _ => State::Online,
    }
}

fn has_internet(a: &Adapter, tunnel: bool) -> bool {
    a.up && (a.internet != Some(false) || tunnel && a.link.is_physical())
}

/// The main network when nothing is in use: with internet before without, connected before not,
/// Wi-Fi before cable.
fn choose(all: &[Adapter], tunnel: bool) -> Option<&Adapter> {
    let rank = |a: &Adapter| (has_internet(a, tunnel), a.up && a.link.is_physical(), a.link.is_physical(), Reverse(a.link));
    // the first of two equal ones, so it does not jump
    all.iter().filter(|a| a.link != Link::Vpn).rev().max_by_key(|a| rank(a)).or(all.first())
}

/// The network what this PC sends to the internet goes over; below a VPN the real one. `before` is
/// the one it was, and `steady` whether Windows has kept its way for a while: of two that cost the
/// same it may take the one and then the other.
fn in_use(all: &[Adapter], route: Option<u32>, before: u128, steady: bool) -> Option<&Adapter> {
    let cheapest = || all.iter().filter(|a| a.up && a.link != Link::Vpn && a.cost.is_some()).min_by_key(|a| (a.cost, a.id != before, a.link));
    let best = all.iter().find(|a| Some(a.index) == route)?;
    let best = if best.link == Link::Vpn { cheapest()? } else { best };
    let same = |a: &&Adapter| a.id == before && a.up && a.cost.is_some() && a.cost == best.cost;
    all.iter().find(same).filter(|_| !steady).or(Some(best))
}

/// Whether this is another network than the last one that was known. Windows needs a moment to
/// find out which one it is, and that alone is no change.
fn another(last: &mut Option<u128>, now: Option<u128>) -> bool {
    now.is_some_and(|n| last.replace(n).is_some_and(|l| l != n))
}

/// How the public IP of a network can be asked for.
#[derive(Clone, PartialEq, Debug)]
pub enum Road {
    Closed,
    /// The way Windows goes by itself. The text changes when the way does.
    Usual(String),
    /// Over this adapter and no other.
    Own(String),
}

/// `below` is for the main network when a VPN on top of it has no place of its own for its address.
fn road(all: &[Adapter], routes: Routes, proxy: &str, id: u128, below: bool, changes: u32) -> Road {
    let Some(a) = all.iter().find(|a| a.id == id) else { return Road::Closed };
    match routes.carrier(all) {
        _ if only_socks(proxy) => Road::Closed,
        Some(c) if c.id == id || below && c.link == Link::Vpn && a.link != Link::Vpn => Road::Usual(changes.to_string()),
        _ if !proxy.is_empty() || routes.are_hidden(all) || !a.link.is_physical() || a.cost.is_none() => Road::Closed,
        _ => Road::Own(format!("{:?} {:?}", a.network, a.ip)),
    }
}

impl Net {
    pub fn read(&mut self, want: &Want, new: &mut Readings) {
        let routes = Routes::now();
        let moved = routes != self.routes;
        self.routes = routes;
        self.steady = if moved { 0 } else { self.steady.saturating_add(1) };
        let route = routes.main();
        let shown = want.main(Section::Net) || new.adapters.iter().any(|a| want.main(Section::Adapter(a.id)));
        self.update(moved, shown);
        let tunnel = self.adapters.iter().any(|a| a.link == Link::Vpn && a.up && a.internet == Some(true));
        let used = in_use(&self.adapters, route, self.main, self.steady > STEADY);
        new.automatic = used.or_else(|| choose(&self.adapters, tunnel)).map_or(0, |a| a.id);
        self.main = new.automatic;
        let address = [used, self.adapters.iter().find(|a| Some(a.index) == route)].map(|a| a.and_then(|a| a.ip.clone()));
        // a VPN can change its server, and with that the public IP, without another route or address
        let vpn = routes.vpn(&self.adapters);
        let rested = self.sign.is_none_or(|t| self.tick.wrapping_sub(t) >= SIGNS_EVERY);
        let sign = vpn.is_some() && rested && CAME_OR_WENT.swap(false, Relaxed);
        if vpn.is_none() {
            CAME_OR_WENT.store(false, Relaxed);
        }
        let proxy = proxy();
        // the next network may give this PC the very same address
        let network = used.and_then(|a| Some(a.network.as_ref()?.0));
        let other = another(&mut self.network, network);
        if moved || sign || other || address != self.used || proxy != self.proxy {
            self.proxy = proxy;
            self.sign = Some(self.tick);
            (self.used, self.changes) = (address, self.changes.wrapping_add(1));
        }
        let chosen = want.settings.adapter.as_ref();
        let main_id = chosen.map_or(new.automatic, |c| c.0);
        let main = self.adapters.iter().find(|a| a.id == main_id);
        let in_use = used.map(|a| a.id);
        let id = main.map(|a| a.id);
        let before = |id: u128| [&new.net].into_iter().chain(&new.adapters).find(|n| n.id == id).cloned().unwrap_or_default();
        let missing = || readings::Net {
            id: chosen.map_or(0, |c| c.0),
            title: chosen.map_or(String::new(), |c| c.1.clone()),
            link: if want.settings.vpns.contains_key(&main_id) { Link::Vpn } else { Link::None },
            state: State::Disconnected,
            ..Default::default()
        };
        let mut now = main.map_or_else(missing, |a| fill(a, before(a.id), state(a, tunnel, route), &mut self.last, want.main(Section::Net)));
        now.metered |= self.metered && now.id == new.automatic;
        now.ip_of_vpn = vpn.is_some_and(|v| v != now.id);
        new.vpn_in_use = vpn;
        let others = self.adapters.iter().filter(|a| Some(a.id) != id);
        let mut others: Vec<_> = others.map(|a| fill(a, before(a.id), state(a, tunnel, route), &mut self.last, want.main(Section::Adapter(a.id)))).collect();
        // some VPNs take their adapter away with them
        let gone = want.settings.vpns.iter().filter(|(id, _)| self.adapters.iter().all(|a| a.id != **id) && now.id != **id);
        others.extend(gone.map(|(id, title)| readings::Net {
            id: *id,
            title: title.clone(),
            link: Link::Vpn,
            state: State::Disconnected,
            ..Default::default()
        }));
        now.in_use = in_use == Some(now.id);
        others.iter_mut().for_each(|n| n.in_use = in_use == Some(n.id));
        for n in [&mut now].into_iter().chain(&mut others) {
            n.alone = matches!(self.road(n, false), Road::Own(_));
        }
        others.sort_by_cached_key(readings::Net::place);
        (new.net, new.adapters) = (now, others);
        if !want.part(Section::Net, part::FIRST) {
            new.net.name = None;
        }
    }

    /// The way to ask for the public IP of a network. The one that carries the traffic for the
    /// internet shows what websites see, also when that is a VPN, and nothing goes out beside a VPN.
    /// The main network shows the address of a VPN on top of it when that has no place of its own.
    pub fn road(&self, n: &readings::Net, below: bool) -> Road {
        if n.state == State::Online { road(&self.adapters, self.routes, &self.proxy, n.id, below, self.changes) } else { Road::Closed }
    }

    /// Asked once an answer is there: whether Windows still goes the way it went before.
    pub fn same_way(&self) -> impl FnOnce() -> bool + Send + use<> {
        let before = self.routes;
        move || Routes::now() == before
    }

    /// Looks at the adapters again when something changed.
    fn update(&mut self, moved: bool, shown: bool) {
        if self.list.is_none() && self.tick.is_multiple_of(ASK_EVERY) {
            self.list = unsafe { CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL) }.ok();
        }
        if self.tick == 0 {
            // kept until the app ends
            let (mut a, mut b, mut c) = (HANDLE::default(), HANDLE::default(), HANDLE::default());
            unsafe {
                _ = NotifyIpInterfaceChange(AF_UNSPEC, Some(interface_changed), None, 0, &mut a);
                _ = NotifyUnicastIpAddressChange(AF_UNSPEC, Some(address_changed), None, 0, &mut b);
                _ = NotifyRouteChange2(AF_UNSPEC, Some(route_changed), std::ptr::null(), 0, &mut c);
            }
        }
        let mut ask = shown && self.tick.is_multiple_of(ASK_EVERY);
        if CHANGED.swap(false, Relaxed) || moved || self.tick.is_multiple_of(LOOK_EVERY) {
            self.look();
            self.again = ASK_AGAIN;
        }
        if self.again > 0 {
            self.again -= 1;
            ask = true;
        }
        if let Some(list) = &self.list {
            // a quick question first; the full one only when the answer is another
            if shown && self.tick.is_multiple_of(2) {
                let reach = unsafe { list.GetConnectivity() }.map_or(0, |v| v.0);
                ask |= std::mem::replace(&mut self.reach, reach) != reach;
            }
            if ask {
                _ = ask_windows(list, &mut self.adapters);
                // the one in use
                self.metered = list.cast::<INetworkCostManager>().is_ok_and(|c| {
                    let mut cost = 0;
                    is_metered(unsafe { c.GetCost(&mut cost, std::ptr::null()) }.map(|_| cost))
                });
            }
        }
        self.tick = self.tick.wrapping_add(1);
    }

    fn look(&mut self) {
        let mut all = look();
        // until Windows is asked again, what it said before still holds
        for a in &mut all {
            if let Some(old) = self.adapters.iter().find(|o| o.id == a.id && o.up == a.up) {
                (a.internet, a.network, a.metered) = (old.internet, old.network.clone(), old.metered);
            }
        }
        all.sort_by_cached_key(|a| (a.link, !a.up, a.title.to_lowercase()));
        self.last.retain(|id, _| all.iter().any(|a| a.id == *id));
        self.adapters = all;
    }
}

/// The readings of one adapter. Speeds are only taken when they are shown.
fn fill(a: &Adapter, mut out: readings::Net, state: State, last: &mut HashMap<u128, (u64, u64, Instant)>, shown: bool) -> readings::Net {
    (out.id, out.title, out.link) = (a.id, a.title.clone(), a.link);
    out.state = state;
    out.name = a.network.as_ref().map(|n| n.1.clone()).filter(|n| !n.is_empty());
    out.network = a.network.as_ref().map(|n| n.0).filter(|_| a.link.is_physical());
    out.private_ip = a.ip.clone();
    out.metered = a.metered;
    // filled in later
    out.public_ip = None;
    if !shown {
        last.remove(&a.id);
        (out.down, out.up) = (None, None);
        return out;
    }
    let mut row = MIB_IF_ROW2 { InterfaceIndex: a.index, ..Default::default() };
    // pulled out, or switched off a moment ago
    if unsafe { GetIfEntry2(&mut row) }.is_err() || row.OperStatus != IfOperStatusUp {
        last.remove(&a.id);
        return readings::Net { id: a.id, title: a.title.clone(), link: a.link, state: State::Disconnected, ..Default::default() };
    }
    let now = Instant::now();
    if let Some((down, up, when)) = last.insert(a.id, (row.InOctets, row.OutOctets, now)) {
        let seconds = (now - when).as_secs_f64().max(0.01);
        let speed = |from: u64, to: u64| (to.saturating_sub(from) as f64 / seconds / 1e6) as f32;
        (out.down, out.up) = (Some(speed(down, row.InOctets)), Some(speed(up, row.OutOctets)));
    }
    // the speed a tunnel or a made-up adapter claims to have means nothing
    let speed = row.ReceiveLinkSpeed.max(row.TransmitLinkSpeed);
    out.speed = (a.link.is_physical() && speed > 0 && speed != u64::MAX).then_some(speed);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(id: u128, link: Link, up: bool, internet: bool) -> Adapter {
        Adapter { id, index: id as u32, link, up, internet: Some(internet), ip: up.then(|| "192.0.2.1".into()), ..Adapter::default() }
    }

    fn costs(cost: u32, a: Adapter) -> Adapter {
        Adapter { cost: Some(cost), ..a }
    }

    fn picked(all: &[Adapter]) -> (u128, State) {
        let tunnel = all.iter().any(|a| a.link == Link::Vpn && a.up && a.internet == Some(true));
        let a = choose(all, tunnel).unwrap();
        (a.id, state(a, tunnel, None))
    }

    #[test]
    fn the_adapter_with_internet_is_shown() {
        let (wifi, cable) = (|up, net| one(1, Link::Wifi, up, net), |up, net| one(2, Link::Ethernet, up, net));
        assert_eq!(picked(&[cable(true, true), wifi(true, true)]), (1, State::Online), "Wi-Fi first when both work");
        assert_eq!(picked(&[wifi(true, false), cable(true, true)]), (2, State::Online), "the one that works");
        assert_eq!(picked(&[cable(true, false), wifi(true, false)]), (1, State::Offline));
        assert_eq!(picked(&[wifi(false, false), cable(true, false)]), (2, State::Offline), "connected before not");
        assert_eq!(picked(&[cable(false, false), wifi(false, false)]), (1, State::Disconnected));
    }

    /// The network in use, as its number, for this route and the one before.
    fn used(all: &[Adapter], route: u32, before: u128, steady: bool) -> Option<u128> {
        in_use(all, Some(route), before, steady).map(|a| a.id)
    }

    #[test]
    fn the_main_network_is_the_one_windows_uses() {
        // a hotspot on Wi-Fi and a cable, both with internet
        let both = [costs(50, one(1, Link::Wifi, true, true)), costs(25, one(2, Link::Ethernet, true, true))];
        assert_eq!((used(&both, 2, 1, false), used(&both, 1, 2, false)), (Some(2), Some(1)), "at once, whatever was shown before");
        // a Hyper-V switch or some other made-up adapter that carries it all
        for link in [Link::Machine, Link::Bridge, Link::Virtual] {
            assert_eq!(used(&[one(1, Link::Wifi, true, false), costs(25, one(2, link, true, true))], 2, 1, true), Some(2));
        }
        // no route, or one that is not in the list
        assert_eq!((in_use(&both, None, 1, true), used(&both, 9, 1, true)), (None, None));
    }

    #[test]
    fn below_a_vpn_the_real_network_is_the_main_one() {
        let vpn = costs(5, one(3, Link::Vpn, true, true));
        let mut all = [costs(50, one(1, Link::Wifi, true, true)), costs(25, one(2, Link::Ethernet, true, true)), vpn, one(4, Link::Machine, true, false)];
        assert_eq!(used(&all, 3, 1, true), Some(2), "the cheaper way");
        all[1].up = false;
        assert_eq!(used(&all, 3, 2, true), Some(1));
        all[0].cost = None;
        assert_eq!(used(&all, 3, 1, true), None, "a VPN that took the other ways away");
    }

    #[test]
    fn two_equal_networks_do_not_take_turns() {
        let mut both = [costs(25, one(1, Link::Wifi, true, true)), costs(25, one(2, Link::Ethernet, true, true)), costs(5, one(3, Link::Vpn, true, true))];
        assert_eq!((used(&both, 2, 1, false), used(&both, 1, 2, false)), (Some(1), Some(2)), "it stays while Windows moves");
        assert_eq!(used(&both, 2, 1, true), Some(2), "but not beside what Windows really does");
        assert_eq!((used(&both, 3, 1, true), used(&both, 3, 2, true)), (Some(1), Some(2)), "the same below a VPN");
        both[0].up = false;
        assert_eq!(used(&both, 2, 1, false), Some(2), "unplugged");
    }

    #[test]
    fn a_public_ip_is_asked_for_over_its_own_network() {
        let wifi = costs(50, one(1, Link::Wifi, true, true));
        let cable = costs(25, one(2, Link::Ethernet, true, true));
        let vpn = |link| costs(5, one(3, link, true, true));
        let all = [wifi, cable, one(4, Link::Machine, true, false), one(5, Link::Bridge, true, false), one(6, Link::Bluetooth, true, false)];
        let go = |all: &[Adapter], v4: u32, v6: Option<u32>, id: u128, main: bool| match road(all, over(v4, v6), "", id, main, 7) {
            Road::Closed => "nothing",
            Road::Usual(_) => "usual",
            Road::Own(_) => "own",
        };
        assert_eq!((go(&all, 2, None, 2, true), go(&all, 2, None, 1, false)), ("usual", "own"));
        // fixed to the Wi-Fi while the cable is in use: never the address of the cable
        assert_eq!((go(&all, 2, None, 1, true), go(&all, 2, None, 2, false)), ("own", "usual"));
        // a proxy may hide this PC too, and going over one adapter would go around it
        let behind = [(1, false), (2, false), (2, true)].map(|(id, main)| road(&all, over(2, None), "10.0.0.1:8080", id, main, 7));
        assert_eq!(behind, [Road::Closed, Road::Usual("7".into()), Road::Usual("7".into())]);
        // the usual way would go around this one as well
        assert_eq!([1, 2].map(|id| road(&all, over(2, None), "socks=127.0.0.1:1080", id, true, 7)), [Road::Closed, Road::Closed]);
        for (text, only) in [
            ("", false),
            ("a:1", false),
            ("http=a:1;https=a:1;socks=b:2", false),
            ("http=a:1;socks=b:2", true),
            ("SOCKS=b:2", true),
            ("socks5://b:2", true),
            ("https://x/a.pac\nsocks=b:2", true),
            ("socks=b:2\na:1", true),
            ("a:1\nhttps=c:3;socks=b:2", false),
        ] {
            assert_eq!(only_socks(text), only, "{text}");
        }
        // made-up ones have none, and neither has one without a way to the internet
        assert_eq!([4, 5, 6, 8].map(|id| go(&all, 2, None, id, false)), ["nothing"; 4]);
        assert_eq!(go(&all, 2, None, 4, true), "nothing", "a virtual one that was chosen shows no address of another");
        // while something hides this PC, nothing goes out beside it, over IPv6 neither
        for link in [Link::Vpn, Link::Virtual] {
            let hidden = [&all[..], &[vpn(link)]].concat();
            for (v4, v6) in [(3, None), (3, Some(2)), (3, Some(3))] {
                assert_eq!([1, 2, 3].map(|id| go(&hidden, v4, v6, id, false)), ["nothing", "nothing", "usual"], "{link:?} {v6:?}");
            }
            assert_eq!([1, 2, 3].map(|id| go(&hidden, 2, Some(3), id, false)), ["nothing", "usual", "nothing"], "{link:?}, only over IPv6");
        }
        // the main one shows what websites see
        let hidden = [&all[..], &[vpn(Link::Vpn)]].concat();
        assert_eq!([1, 2].map(|id| go(&hidden, 3, None, id, true)), ["usual"; 2]);
        // a VPN beside it that carries only its own network hides nothing
        assert_eq!((go(&hidden, 2, None, 1, false), go(&hidden, 2, None, 2, true)), ("own", "usual"));
        // an adapter that came a moment ago
        assert!(over(99, None).are_hidden(&all) && !over(2, None).are_hidden(&all) && !Routes::default().are_hidden(&all));
    }

    fn over(v4: u32, v6: Option<u32>) -> Routes {
        Routes([[Some(v4); 4], [v6; 4]])
    }

    #[test]
    fn only_a_vpn_that_carries_everything_has_a_public_ip() {
        let wifi = costs(50, one(1, Link::Wifi, true, true));
        let vpn = |id| costs(5, one(id, Link::Vpn, true, true));
        // Windscribe and Tailscale
        let all = [wifi, vpn(3), vpn(4)];
        let is = |routes: Routes, id: u128, below: bool| matches!(road(&all, routes, "", id, below, 0), Road::Usual(_));
        let closed = |routes: Routes| [1, 3, 4].map(|id| road(&all, routes, "", id, true, 0)) == [Road::Closed, Road::Closed, Road::Closed];
        // both on, everything over the first
        let full = over(3, None);
        assert!(is(full, 3, false) && !is(full, 4, false) && !is(full, 4, true), "a VPN never has that of another");
        assert!(is(full, 1, true) && !is(full, 1, false), "the main one only while the VPN is not shown");
        assert_eq!((full.vpn(&all), full.main()), (Some(3), Some(3)));
        // Tailscale alone, for its own network, and then through an exit node
        assert_eq!((over(1, None).vpn(&all), over(4, None).vpn(&all)), (None, Some(4)));
        assert!(is(over(1, None), 1, true) && !is(over(1, None), 4, false) && is(over(4, None), 4, false));
        // one that carries only some addresses, that of the question among them or not, and one with
        // only one of the two half routes: whose address it would be is not clear, so there is none
        for some in
            [[Some(3), Some(1), Some(1), Some(1)], [Some(1), Some(1), Some(3), Some(1)], [Some(3), Some(3), Some(1), Some(1)], [Some(3), None, None, None]]
        {
            let split = Routes([some, [None; 4]]);
            assert!(closed(split) && split.vpn(&all).is_none(), "{some:?}");
        }
        assert_eq!(Routes([[Some(3), Some(1), Some(1), Some(1)], [None; 4]]).main(), Some(1), "most of it");
        // the addresses that are looked at lie in both halves
        for all in [FAR, FAR6].map(|all| all.map(|a| a.parse::<std::net::IpAddr>().unwrap())) {
            assert!(all.iter().all(|a| a.is_ipv4()) || all.iter().all(|a| a.is_ipv6()));
        }
        let high = |a: &&&str| a.parse::<std::net::Ipv4Addr>().unwrap().octets()[0] >= 128;
        assert_eq!(FAR.iter().filter(high).count(), 2);
        // a VPN that went away between two looks
        assert!(over(1, None) != full && matches!(road(&all[..1], full, "", 1, true, 0), Road::Closed));
    }

    #[test]
    fn made_up_adapters_stay_out_of_the_way() {
        let (wifi, vm, vpn) = (one(1, Link::Wifi, false, false), one(2, Link::Virtual, true, false), one(3, Link::Vpn, true, true));
        assert_eq!(picked(&[vm.clone(), wifi.clone()]), (1, State::Disconnected));
        // a VPN that takes all traffic
        assert_eq!(picked(&[vpn, one(1, Link::Wifi, true, false)]), (1, State::Online));
        // a Hyper-V switch that sits on top of the real adapter
        assert_eq!(picked(&[one(2, Link::Virtual, true, true), wifi]), (2, State::Online));
        assert_eq!(state(&Adapter { up: true, ..Adapter::default() }, false, None), State::Online, "Windows does not say");
    }

    #[test]
    fn a_private_network_that_works_is_not_offline() {
        let wifi = Some(1);
        let tailscale = |up| one(3, Link::Vpn, up, false);
        assert_eq!(state(&tailscale(true), false, wifi), State::Online, "reaches its own network, which is its job");
        assert_eq!(state(&tailscale(false), false, wifi), State::Disconnected);
        assert_eq!(state(&one(2, Link::Virtual, true, false), false, wifi), State::Online, "VMware, only with this PC");
        // a VPN that takes all traffic
        assert_eq!(state(&one(3, Link::Vpn, true, true), true, Some(3)), State::Online);
        assert_eq!(state(&one(3, Link::Vpn, true, false), false, Some(3)), State::Online, "connected; nobody asks further");
        assert_eq!(state(&Adapter { ip: None, ..tailscale(true) }, false, wifi), State::Disconnected, "left behind without an address");
        assert_eq!(state(&one(2, Link::Virtual, true, false), false, Some(2)), State::Offline, "all traffic goes through it");
        assert_eq!(state(&one(1, Link::Wifi, true, false), false, wifi), State::Offline);
        // and it is never shown before a real one
        assert_eq!(picked(&[tailscale(true), one(1, Link::Wifi, true, true)]).0, 1);
    }

    #[test]
    fn another_network_with_the_same_address_counts() {
        let mut last = None;
        // found out, unknown for a moment, the same one again, another one
        let all = [None, Some(1), None, Some(1), None, Some(2), Some(2)].map(|n| another(&mut last, n));
        assert_eq!(all, [false, false, false, false, false, true, false]);
    }

    #[test]
    fn kinds_come_from_windows() {
        assert_eq!(kind(6, true, false, "Realtek PCIe GbE Family Controller"), Some(Link::Ethernet));
        assert_eq!(kind(6, false, false, "Something new"), Some(Link::Virtual), "not known for sure");
        assert_eq!(kind(6, false, true, "Bluetooth Device (Personal Area Network)"), Some(Link::Bluetooth));
        assert_eq!((kind(71, true, false, ""), kind(71, false, false, "")), (Some(Link::Wifi), None));
        assert_eq!(kind(53, false, false, "Something new"), Some(Link::Vpn));
        assert_eq!(kind(243, true, false, "Generic Mobile Broadband Adapter"), Some(Link::Mobile));
        assert_eq!(kind(24, false, false, "Software Loopback Interface 1"), None);
        for (link, driver) in [
            (Link::Machine, "VMware Virtual Ethernet Adapter for VMnet8"),
            (Link::Machine, "VirtualBox Host-Only Ethernet Adapter"),
            (Link::Machine, "Hyper-V Virtual Ethernet Adapter #2"),
            (Link::Ethernet, "Microsoft Hyper-V Network Adapter"),
            (Link::Bridge, "Microsoft MAC Bridge Miniport"),
            (Link::Vpn, "TAP-Windows Adapter V9"),
            (Link::Vpn, "Fortinet Virtual Ethernet Adapter (NDIS 6.30)"),
            (Link::Vpn, "Cisco AnyConnect Virtual Miniport Adapter for Windows x64"),
        ] {
            assert_eq!(kind(6, false, false, driver), Some(link), "{driver}");
            if link == Link::Vpn {
                assert_eq!(kind(6, true, false, driver), Some(link), "{driver} that says it is hardware");
            }
        }
        for real in [false, true] {
            assert_eq!(kind(6, real, false, "Apple Mobile Device Ethernet"), Some(Link::Phone));
        }
        assert_eq!(kind(6, true, false, "Remote NDIS based Internet Sharing Device"), Some(Link::Ethernet), "Windows does not say that it is a phone");
    }

    /// Run with: cargo test adapters_here -- --ignored --nocapture
    #[test]
    #[ignore = "prints the adapters of this PC, without names of networks or addresses"]
    fn adapters_here() {
        _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut n = Net::default();
        let start = Instant::now();
        n.update(true, true);
        println!("{:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
        for a in &n.adapters {
            println!(
                "{:32} {:15} up {:5} internet {:?} address {} cost {:?} metered {}",
                a.title,
                a.link.title(),
                a.up,
                a.internet,
                a.ip.is_some(),
                a.cost,
                a.metered
            );
        }
        let routes = Routes::now();
        let name = |i: Option<u32>| n.adapters.iter().find(|a| Some(a.index) == i).map(|a| &a.title);
        println!("IPv4 over {:?}, IPv6 over {:?}, hidden {}", routes.0[0].map(name), routes.0[1].map(name), is_hidden());
    }
}
