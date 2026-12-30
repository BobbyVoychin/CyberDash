//! The connection that is used for the internet: kind, name, speed and address.

use super::Want;
use crate::model::{Section, part};
use crate::readings::{self, Link};
use std::time::Instant;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Networking::NetworkListManager::*;
use windows::Win32::Networking::WinSock::*;
use windows::Win32::System::Com::*;
use windows::core::GUID;

#[derive(Default)]
pub struct Net {
    index: u32,
    last: Option<(u64, u64, Instant)>,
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

fn kind(row: &MIB_IF_ROW2) -> Link {
    match row.Type {
        71 => Link::Wifi,
        243 | 244 => Link::Mobile,
        // made by software: WireGuard, OpenVPN, dial-up and other tunnels
        23 | 53 | 131 => Link::Vpn,
        _ => Link::Ethernet,
    }
}

fn address(index: u32) -> Option<String> {
    unsafe {
        let mut table = std::ptr::null_mut();
        if GetUnicastIpAddressTable(AF_UNSPEC, &mut table).is_err() {
            return None;
        }
        let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize);
        let mine = |family| rows.iter().find(|r| r.InterfaceIndex == index && r.Address.si_family == family);
        let ip = match (mine(AF_INET), mine(AF_INET6)) {
            (Some(r), _) => Some(std::net::Ipv4Addr::from(r.Address.Ipv4.sin_addr).to_string()),
            (_, Some(r)) => Some(std::net::Ipv6Addr::from(r.Address.Ipv6.sin6_addr).to_string()),
            _ => None,
        };
        FreeMibTable(table as _);
        ip
    }
}

/// The name in Windows' own network list. For Wi-Fi this is the name of the Wi-Fi network,
/// and unlike the Wi-Fi functions it needs no permission for the location.
fn name(adapter: GUID) -> Option<String> {
    unsafe {
        let list: INetworkListManager = CoCreateInstance(&NetworkListManager, None, CLSCTX_ALL).ok()?;
        let all = list.GetNetworkConnections().ok()?;
        loop {
            let mut one = [None];
            let mut n = 0;
            all.Next(&mut one, Some(&mut n)).ok()?;
            let c: INetworkConnection = one[0].take().filter(|_| n == 1)?;
            if c.GetAdapterId() == Ok(adapter) {
                return c.GetNetwork().ok()?.GetName().ok().map(|n| String::from_utf16_lossy(&n)).filter(|n| !n.is_empty());
            }
        }
    }
}

impl Net {
    pub fn read(&mut self, want: &Want, out: &mut readings::Net) {
        let mut row = MIB_IF_ROW2 { InterfaceIndex: best().unwrap_or(0), ..Default::default() };
        if row.InterfaceIndex == 0 || unsafe { GetIfEntry2(&mut row) }.is_err() {
            *out = readings::Net::default();
            (self.index, self.last) = (0, None);
            return;
        }
        let new = row.InterfaceIndex != self.index;
        if new {
            self.index = row.InterfaceIndex;
            (self.last, self.tick) = (None, 0);
            self.changes += 1;
            *out = readings::Net::default();
        }
        out.link = kind(&row);
        let now = Instant::now();
        if let Some((down, up, when)) = self.last {
            let seconds = (now - when).as_secs_f64().max(0.01);
            let speed = |from: u64, to: u64| (to.saturating_sub(from) as f64 / seconds / 1e6) as f32;
            (out.down, out.up) = (Some(speed(down, row.InOctets)), Some(speed(up, row.OutOctets)));
        }
        self.last = Some((row.InOctets, row.OutOctets, now));
        // the speed a tunnel claims to have is made up
        let speed = row.ReceiveLinkSpeed.max(row.TransmitLinkSpeed);
        out.speed = (out.link != Link::Vpn && speed > 0 && speed != u64::MAX).then_some(speed);
        if self.tick.is_multiple_of(10) {
            if want.part(Section::Net, part::FIRST) {
                out.name = name(row.InterfaceGuid);
            }
            let ip = address(self.index);
            if ip != out.private_ip && !new {
                self.changes += 1;
            }
            out.private_ip = ip;
        }
        self.tick = self.tick.wrapping_add(1);
    }
}
