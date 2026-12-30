// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The network adapters of this PC: kind, name, speed, address and whether they reach the internet.

use super::Want;
use crate::model::{Section, part, plain};
use crate::readings::{self, Link, Readings, State};
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Instant;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::NetworkManagement::Ndis::*;
use windows::Win32::Networking::NetworkListManager::*;
use windows::Win32::Networking::WinSock::*;
use windows::Win32::System::Com::*;
use windows::core::{GUID, Interface};

/// Windows tells when an adapter or an address changes, so this look is only for safety. Seconds.
const LOOK_EVERY: u32 = 120;
/// Seconds between two questions about which adapters reach the internet.
const ASK_EVERY: u32 = 15;

/// Set by Windows, from a thread of its own.
static CHANGED: AtomicBool = AtomicBool::new(true);

extern "system" fn interface_changed(_: *const c_void, _: *const MIB_IPINTERFACE_ROW, _: MIB_NOTIFICATION_TYPE) {
    CHANGED.store(true, Relaxed);
}

extern "system" fn address_changed(_: *const c_void, _: *const MIB_UNICASTIPADDRESS_ROW, _: MIB_NOTIFICATION_TYPE) {
    CHANGED.store(true, Relaxed);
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
}

#[derive(Default)]
pub struct Net {
    adapters: Vec<Adapter>,
    last: HashMap<u128, (u64, u64, Instant)>,
    route: Option<u32>,
    /// Windows' own network list, and what it said about this PC as a whole.
    list: Option<INetworkListManager>,
    reach: i32,
    metered: bool,
    tick: u32,
    /// Goes up each time another connection or address is used.
    pub changes: u32,
}

/// The connection Windows would use to reach the internet. Only looks it up, sends nothing.
fn best() -> Option<u32> {
    let mut index = 0;
    let v4 = SOCKADDR_IN { sin_family: AF_INET, sin_addr: std::net::Ipv4Addr::new(1, 1, 1, 1).into(), ..Default::default() };
    if unsafe { GetBestInterfaceEx(&v4 as *const _ as _, &mut index) } == 0 {
        return Some(index);
    }
    let v6 =
        SOCKADDR_IN6 { sin6_family: AF_INET6, sin6_addr: std::net::Ipv6Addr::new(0x2606, 0x4700, 0x4700, 0, 0, 0, 0, 0x1111).into(), ..Default::default() };
    (unsafe { GetBestInterfaceEx(&v6 as *const _ as _, &mut index) } == 0).then_some(index)
}

/// `real` means there is hardware behind it. Nothing for adapters that are only parts of others.
fn kind(what: u32, real: bool, bluetooth: bool) -> Option<Link> {
    match what {
        // loopback, and tunnels Windows makes for itself
        24 | 131 => None,
        71 if !real => None, // Wi-Fi Direct, a second face of the Wi-Fi adapter
        71 => Some(Link::Wifi),
        243 | 244 => Some(Link::Mobile),
        // made by software: WireGuard, OpenVPN, dial-up and other tunnels
        23 | 53 => Some(Link::Vpn),
        _ if real => Some(Link::Ethernet),
        _ if bluetooth => Some(Link::Bluetooth),
        _ => Some(Link::Virtual),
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
        let Some(link) = kind(row.Type, real, row.PhysicalMediumType == NdisPhysicalMediumBluetooth) else { continue };
        let up = row.OperStatus == IfOperStatusUp;
        all.push(Adapter {
            id: row.InterfaceGuid.to_u128(),
            index: row.InterfaceIndex,
            title: plain(&unsafe { a.FriendlyName.to_string() }.unwrap_or_default()),
            link,
            up,
            ip: if up { address(a) } else { None },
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
            a.network = c.GetNetwork().ok().and_then(|n| Some((n.GetNetworkId().ok()?.to_u128(), plain(&String::from_utf16_lossy(&n.GetName().ok()?)))));
        }
    }
}

/// Whether Windows knows of a limit or a price for what goes over the connection in use.
fn is_metered(list: &INetworkListManager) -> bool {
    let mut cost = 0;
    let known = list.cast::<INetworkCostManager>().and_then(|c| unsafe { c.GetCost(&mut cost, std::ptr::null()) });
    known.is_ok() && !matches!(NLM_CONNECTION_COST(cost as i32), NLM_CONNECTION_COST_UNKNOWN | NLM_CONNECTION_COST_UNRESTRICTED)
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

/// The adapter to show: with internet before without, connected before not, Wi-Fi before cable.
fn choose(all: &[Adapter], tunnel: bool) -> Option<&Adapter> {
    let order = |l: Link| match l {
        Link::Wifi => 5,
        Link::Ethernet => 4,
        Link::Mobile => 3,
        Link::Bluetooth => 2,
        _ => 1,
    };
    let rank = |a: &Adapter| (has_internet(a, tunnel), a.up && a.link.is_physical(), a.link.is_physical(), order(a.link));
    // the first of two equal ones, so it does not jump
    all.iter().filter(|a| a.link != Link::Vpn).rev().max_by_key(|a| rank(a)).or(all.first())
}

impl Net {
    pub fn read(&mut self, want: &Want, new: &mut Readings) {
        let route = best();
        let moved = route != self.route;
        self.route = route;
        if moved {
            self.changes += 1;
        }
        let shown = want.main(Section::Net) || new.adapters.iter().any(|a| want.main(Section::Adapter(a.id)));
        self.update(moved, shown);
        let tunnel = self.adapters.iter().any(|a| a.link == Link::Vpn && a.up && a.internet == Some(true));
        let chosen = want.settings.adapter.as_ref();
        let main = match chosen {
            Some((id, _)) => self.adapters.iter().find(|a| a.id == *id),
            None => choose(&self.adapters, tunnel),
        };
        let old_ip = new.net.private_ip.take();
        let id = main.map(|a| a.id);
        let before = |id: u128| [&new.net].into_iter().chain(&new.adapters).find(|n| n.id == id).cloned().unwrap_or_default();
        let missing = || readings::Net {
            id: chosen.map_or(0, |c| c.0),
            title: chosen.map_or(String::new(), |c| c.1.clone()),
            state: State::Disconnected,
            ..Default::default()
        };
        let mut now = main.map_or_else(missing, |a| fill(a, before(a.id), state(a, tunnel, route), &mut self.last, want.main(Section::Net)));
        now.metered = self.metered;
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
        if now.private_ip != old_ip && now.id == new.net.id {
            self.changes += 1;
        }
        // the public address belongs to the connection, not to the last second
        (new.net, new.adapters) = (now, others);
        if !want.part(Section::Net, part::FIRST) {
            new.net.name = None;
        }
    }

    /// Looks at the adapters again when something changed.
    fn update(&mut self, moved: bool, shown: bool) {
        if self.list.is_none() && self.tick.is_multiple_of(ASK_EVERY) {
            self.list = unsafe { CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL) }.ok();
        }
        if self.tick == 0 {
            // kept until the app ends
            let (mut a, mut b) = (HANDLE::default(), HANDLE::default());
            unsafe {
                _ = NotifyIpInterfaceChange(AF_UNSPEC, Some(interface_changed), None, 0, &mut a);
                _ = NotifyUnicastIpAddressChange(AF_UNSPEC, Some(address_changed), None, 0, &mut b);
            }
        }
        let mut ask = shown && self.tick.is_multiple_of(ASK_EVERY);
        if CHANGED.swap(false, Relaxed) || moved || self.tick.is_multiple_of(LOOK_EVERY) {
            self.look();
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
                self.metered = is_metered(list);
            }
        }
        self.tick = self.tick.wrapping_add(1);
    }

    fn look(&mut self) {
        let mut all = look();
        // until Windows is asked again, what it said before still holds
        for a in &mut all {
            if let Some(old) = self.adapters.iter().find(|o| o.id == a.id && o.up == a.up) {
                (a.internet, a.network) = (old.internet, old.network.clone());
            }
        }
        // real ones first, then what programs made
        let order = |a: &Adapter| (!a.link.is_physical(), a.link == Link::Virtual, !a.up);
        all.sort_by(|a, b| order(a).cmp(&order(b)).then_with(|| a.title.cmp(&b.title)));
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
    // filled in later, for the main one only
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
    fn kinds_come_from_windows() {
        assert_eq!(kind(6, true, false), Some(Link::Ethernet));
        assert_eq!(kind(6, false, false), Some(Link::Virtual));
        assert_eq!(kind(6, false, true), Some(Link::Bluetooth));
        assert_eq!(kind(71, false, false), None);
        assert_eq!(kind(53, false, false), Some(Link::Vpn));
        assert_eq!(kind(24, false, false), None);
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
            println!("{:32} {:9} up {:5} internet {:?} address {}", a.title, a.link.title(), a.up, a.internet, a.ip.is_some());
        }
    }
}
