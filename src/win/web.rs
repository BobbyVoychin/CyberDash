// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Everything that goes online: one small question to a web service, or the traffic of the speed
//! test. Always over HTTPS, through Windows' own web functions.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::{Duration, Instant};
use windows::Networking::Connectivity::{NetworkAdapter, NetworkInformation};
use windows::Networking::HostName;
use windows::Networking::Sockets::{SocketProtectionLevel, StreamSocket};
use windows::Storage::Streams::{DataReader, DataWriter, InputStreamOptions};
use windows::Win32::Foundation::{E_ACCESSDENIED, E_FAIL};
use windows::Win32::Networking::WinHttp::*;
use windows::core::{Error, GUID, HSTRING, PCWSTR, Result, h, w};

struct Handle(*mut c_void);

impl Handle {
    fn new(h: *mut c_void) -> Result<Self> {
        if h.is_null() { Err(Error::from_thread()) } else { Ok(Handle(h)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { _ = WinHttpCloseHandle(self.0) };
    }
}

/// Answers here are a few KB. Anything bigger is not what was asked for.
const MOST: usize = 256 * 1024;
/// An answer that drips in for longer than this is given up.
const LONGEST: Duration = Duration::from_secs(30);

/// The one gate for everything that goes online. Closed until the settings are read, and while the
/// tinfoil hat is on.
static ALLOWED: AtomicBool = AtomicBool::new(false);

pub fn allow(on: bool) {
    ALLOWED.store(on, SeqCst);
}

pub fn is_open() -> bool {
    ALLOWED.load(SeqCst)
}

/// Asked before every step, so a request under way ends at the next one.
fn gate() -> Result<()> {
    if is_open() { Ok(()) } else { Err(Error::from_hresult(E_ACCESSDENIED)) }
}

/// Waits for the answer, so never call it from the thread of the windows.
pub fn get(host: &str, path: &str) -> Option<String> {
    ask(host, path).ok()
}

/// One question under way. The parts are let go in this order.
struct Question {
    request: Handle,
    _server: Handle,
    _session: Handle,
}

impl Question {
    fn new(verb: PCWSTR, host: &str, path: &str) -> Result<Self> {
        gate()?;
        unsafe {
            let session = Handle::new(WinHttpOpen(w!("CyberDash"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
            WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 10_000)?;
            let server = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
            let request = Handle::new(WinHttpOpenRequest(server.0, verb, &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
            // no cookies, no sign-in and no way to be sent somewhere else; and the connection ends
            // with the answer, or Windows keeps it open for another minute
            let off = (WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_KEEP_ALIVE).to_ne_bytes();
            WinHttpSetOption(Some(request.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off))?;
            Ok(Question { request, _server: server, _session: session })
        }
    }

    /// `body` is how much will be written after this.
    fn send(&self, body: u32) -> Result<()> {
        gate()?;
        unsafe { WinHttpSendRequest(self.request.0, None, None, 0, body, 0) }
    }

    /// Waits for the start of the answer. Anything but "200, here it is" is refused.
    fn answered(&self) -> Result<()> {
        gate()?;
        let (mut status, mut size) = (0u32, 4);
        unsafe {
            WinHttpReceiveResponse(self.request.0, std::ptr::null_mut())?;
            let what = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
            WinHttpQueryHeaders(self.request.0, what, PCWSTR::null(), Some(&mut status as *mut _ as _), &mut size, std::ptr::null_mut())?;
        }
        if status == 200 { Ok(()) } else { Err(refused()) }
    }

    /// The next part of the answer; nothing when it is over.
    fn read(&self, part: &mut [u8]) -> Result<usize> {
        gate()?;
        let mut n = 0;
        unsafe { WinHttpReadData(self.request.0, part.as_mut_ptr() as _, part.len() as u32, &mut n)? };
        Ok(n as usize)
    }

    fn write(&self, part: &[u8]) -> Result<()> {
        gate()?;
        let mut n = 0;
        unsafe { WinHttpWriteData(self.request.0, Some(part.as_ptr() as _), part.len() as u32, &mut n) }
    }
}

fn refused() -> Error {
    Error::from_hresult(E_FAIL)
}

fn ask(host: &str, path: &str) -> Result<String> {
    let start = Instant::now();
    let question = Question::new(w!("GET"), host, path)?;
    question.send(0)?;
    question.answered()?;
    let mut all = Vec::new();
    let mut part = [0u8; 8192];
    loop {
        let n = question.read(&mut part)?;
        if n == 0 {
            return String::from_utf8(all).map_err(|_| refused());
        }
        all.extend_from_slice(&part[..n]);
        if all.len() > MOST || start.elapsed() > LONGEST {
            return Err(refused());
        }
    }
}

/// A connection over one adapter. Windows' own function for secure connections, which checks the
/// certificate as always, but no proxy is used.
struct Line(StreamSocket);

impl Drop for Line {
    /// Also ends what is still under way.
    fn drop(&mut self) {
        _ = self.0.Close();
    }
}

/// Waits for Windows, but no longer than that, and not after the gate has closed.
fn wait<T>(answer: &Receiver<Result<T>>, until: Instant) -> Result<T> {
    loop {
        gate()?;
        match answer.recv_timeout(Duration::from_millis(50)) {
            Ok(v) => return v,
            Err(RecvTimeoutError::Timeout) if Instant::now() < until => {}
            Err(_) => return Err(refused()),
        }
    }
}

/// The adapter by its number, while it has an address.
fn adapter(id: GUID) -> Option<NetworkAdapter> {
    let all = NetworkInformation::GetHostNames().ok()?;
    all.into_iter().filter_map(|h| h.IPInformation().ok()?.NetworkAdapter().ok()).find(|a| a.NetworkAdapterId().is_ok_and(|i| i == id))
}

/// One question that goes out over this adapter or not at all. `may` is asked before each step, and
/// before the answer is given back. Waits, so never call it from the thread of the windows.
pub fn get_over(id: u128, host: &str, path: &str, may: impl Fn() -> bool) -> Option<String> {
    ask_over(GUID::from_u128(id), host, path, &may).ok()
}

fn ask_over(id: GUID, host: &str, path: &str, may: &dyn Fn() -> bool) -> Result<String> {
    let may = || gate().and_then(|_| if may() { Ok(()) } else { Err(Error::from_hresult(E_ACCESSDENIED)) });
    may()?;
    let until = Instant::now() + LONGEST;
    let over = adapter(id).ok_or_else(refused)?;
    let line = Line(StreamSocket::new()?);
    let name = HostName::CreateHostName(&HSTRING::from(host))?;
    let (tell, done) = channel();
    line.0.ConnectWithProtectionLevelAndAdapterAsync(&name, h!("443"), SocketProtectionLevel::Tls12, &over)?.when(move |r| _ = tell.send(r))?;
    wait(&done, until)?;
    // Windows promises to try this adapter, so it is checked before anything is asked
    if line.0.Information()?.LocalAddress()?.IPInformation()?.NetworkAdapter()?.NetworkAdapterId()? != id {
        return Err(refused());
    }
    may()?;
    let to = DataWriter::CreateDataWriter(&line.0.OutputStream()?)?;
    to.WriteBytes(format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: CyberDash\r\nConnection: close\r\n\r\n").as_bytes())?;
    let (tell, done) = channel();
    to.StoreAsync()?.when(move |r| _ = tell.send(r))?;
    wait(&done, until)?;
    let from = DataReader::CreateDataReader(&line.0.InputStream()?)?;
    from.SetInputStreamOptions(InputStreamOptions::Partial)?;
    let mut all = Vec::new();
    loop {
        let (tell, done) = channel();
        from.LoadAsync(8192)?.when(move |r| _ = tell.send(r))?;
        let n = wait(&done, until)? as usize;
        if n == 0 {
            break;
        }
        let mut part = vec![0; n];
        from.ReadBytes(&mut part)?;
        all.extend(part);
        if all.len() > MOST {
            return Err(refused());
        }
    }
    may()?;
    let all = String::from_utf8(all).map_err(|_| refused())?;
    body(&all).map(String::from).ok_or_else(refused)
}

/// What stands below the head of an answer. Anything but "200, here it is" is refused.
fn body(answer: &str) -> Option<&str> {
    let (head, body) = answer.split_once("\r\n\r\n")?;
    let mut first = head.lines().next()?.split(' ');
    (first.next()?.starts_with("HTTP/1.") && first.next()? == "200").then_some(body)
}

/// For the speed test only: takes an answer and throws it away. `count` hears how much came and
/// says whether to go on.
pub fn receive(host: &str, path: &str, count: &mut dyn FnMut(usize) -> bool) -> Result<()> {
    let question = Question::new(w!("GET"), host, path)?;
    question.send(0)?;
    question.answered()?;
    let mut part = vec![0u8; 64 * 1024];
    loop {
        let n = question.read(&mut part)?;
        if n == 0 || !count(n) {
            return Ok(());
        }
    }
}

/// For the speed test only: sends that many zeros.
pub fn send(host: &str, path: &str, bytes: u32, count: &mut dyn FnMut(usize) -> bool) -> Result<()> {
    let question = Question::new(w!("POST"), host, path)?;
    question.send(bytes)?;
    let part = vec![0u8; 64 * 1024];
    let mut left = bytes as usize;
    while left > 0 {
        let n = left.min(part.len());
        question.write(&part[..n])?;
        left -= n;
        if !count(n) {
            return Ok(());
        }
    }
    question.answered()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closed_gate_lets_nothing_through() {
        use crate::weather::{TOWN_HOST, WEATHER_HOST};
        // closed from the start: nothing in a test opens it, except the one that goes online
        for host in [WEATHER_HOST, TOWN_HOST, "1.1.1.1", "localhost", "example.com", crate::speedtest::HOST, crate::update::HOST] {
            let from = Instant::now();
            assert_eq!(ask(host, "/").unwrap_err().code(), E_ACCESSDENIED, "{host}");
            let mut none = |_| panic!("{host} got something through");
            assert_eq!(receive(host, "/", &mut none).unwrap_err().code(), E_ACCESSDENIED);
            assert_eq!(send(host, "/", 9, &mut none).unwrap_err().code(), E_ACCESSDENIED);
            assert_eq!(ask_over(GUID::zeroed(), host, "/", &|| panic!("the gate comes first")).unwrap_err().code(), E_ACCESSDENIED);
            assert!(get(host, "/").is_none() && from.elapsed() < Duration::from_millis(50), "{host} was looked up");
        }
    }

    #[test]
    fn only_a_good_answer_is_read() {
        assert_eq!(body("HTTP/1.1 200 OK\r\nA: b\r\n\r\nip=192.0.2.1\r\n\r\n"), Some("ip=192.0.2.1\r\n\r\n"));
        for bad in ["", "HTTP/1.1 200 OK", "HTTP/1.1 301 Moved\r\n\r\nip=1", "HTTP/1.1\r\n\r\nip=1", "x 200\r\n\r\nip=1", "\r\n\r\n"] {
            assert_eq!(body(bad), None, "{bad:?}");
        }
    }

    /// Run with: cargo test over_each_adapter -- --ignored --nocapture
    /// Prints no addresses. An adapter without a way to the internet must get no answer.
    #[test]
    #[ignore = "goes online"]
    fn over_each_adapter() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        allow(true);
        const TRACE: &str = "/cdn-cgi/trace";
        let usual = get("1.1.1.1", TRACE).and_then(|t| crate::weather::read_public_ip(&t)).expect("no internet, so this test says nothing");
        let mut ids: Vec<GUID> = NetworkInformation::GetHostNames()
            .unwrap()
            .into_iter()
            .filter_map(|h| h.IPInformation().ok()?.NetworkAdapter().ok()?.NetworkAdapterId().ok())
            .collect();
        ids.sort_by_key(|i| i.to_u128());
        ids.dedup();
        let mut good = None;
        for id in ids {
            let from = Instant::now();
            let ip = ask_over(id, "1.1.1.1", TRACE, &|| true).map(|t| crate::weather::read_public_ip(&t));
            println!("answer {:?}, {} ms", ip.as_ref().map(|i| i.as_ref() == Some(&usual)).map_err(|e| e.code()), from.elapsed().as_millis());
            good = good.or(ip.is_ok().then_some(id));
            // something that starts to hide this PC on the way ends it
            let asked = std::cell::Cell::new(0);
            assert!(ask_over(id, "1.1.1.1", TRACE, &|| asked.replace(asked.get() + 1) == 0).is_err());
            assert!(ask_over(id, "1.1.1.1", TRACE, &|| false).is_err());
        }
        let good = good.expect("no adapter got through");
        for host in ["expired", "wrong.host", "self-signed", "untrusted-root"] {
            let answer = ask_over(good, &format!("{host}.badssl.com"), "/", &|| true).map(|_| "accepted");
            assert!(answer.is_err(), "{host} was accepted");
            // 0x800B....: Windows did not trust the certificate; anything else is no answer
            println!("{host}: {:?}", answer.map_err(|e| e.code()));
        }
        assert!(ask_over(GUID::from_u128(7), "1.1.1.1", TRACE, &|| true).is_err(), "no such adapter");
    }

    /// Run with: cargo test answers_are_quick -- --ignored --nocapture
    #[test]
    #[ignore = "goes online"]
    fn answers_are_quick() {
        use crate::weather::*;
        allow(true);
        for (host, path) in
            [(WEATHER_HOST, weather_path(&[(42.7, 23.3), (51.5, -0.1)])), (TOWN_HOST, town_path("Sofia", "en")), ("1.1.1.1", "/cdn-cgi/trace".into())]
        {
            for _ in 0..2 {
                let from = Instant::now();
                let answer = ask(host, &path);
                println!("{host}: {:?}, {} ms", answer.as_ref().map(String::len).map_err(|e| e.code()), from.elapsed().as_millis());
            }
        }
    }

    /// Run with: cargo test cities_are_found -- --ignored --nocapture
    #[test]
    #[ignore = "goes online"]
    fn cities_are_found() {
        use crate::weather::*;
        use crate::{model::Spot, win::system::is_same_zone};
        allow(true);
        let path = |city: &str| town_path(city, language(city, &[]));
        let find = |city: &str, id: &str| read_spot(&get(TOWN_HOST, &path(city)).unwrap(), city, |z| is_same_zone(z, id)).unwrap();
        for (city, id) in [
            ("Sofia", "FLE Standard Time"),
            ("La Paz", "SA Western Standard Time"),
            ("New York", "Eastern Standard Time"),
            ("München", "W. Europe Standard Time"),
            ("Москва", "Russian Standard Time"),
        ] {
            let spot = find(city, id);
            println!("{city}: {spot:?}");
            assert!(matches!(spot, Spot::At(..)), "{city}");
        }
        assert_eq!(find("Alaska", "Alaskan Standard Time"), Spot::Nowhere);
        assert_eq!(find("Hawaii", "Hawaiian Standard Time"), Spot::Nowhere);
        // the same place twice is still two answers
        for places in [[(51.5, -0.1), (42.7, 23.3)], [(42.7, 23.3); 2]] {
            let both = read_weather(&get(WEATHER_HOST, &weather_path(&places)).unwrap());
            assert!(both.len() == 2 && both.iter().all(Option::is_some));
        }
    }

    /// Run with: cargo test towns_have_the_right_time -- --ignored --nocapture
    #[test]
    #[ignore = "goes online"]
    fn towns_have_the_right_time() {
        use crate::weather::*;
        use crate::win::{reader::towns, system::*};
        use crate::{model::Spot, model::Town};
        allow(true);
        let bulgarian = ["en".to_string(), "bg".to_string()];
        // dozens of questions in a row, so now and then one gets no answer
        let search = |typed: &str| (0..4).find_map(|_| towns(typed, language(typed, &bulgarian))).unwrap();
        for (typed, id) in [
            ("Plovdiv", "FLE Standard Time"),
            ("Richmond, UK", "GMT Standard Time"),
            ("Springfield, Ohio", "Eastern Standard Time"),
            ("Astana", "Qyzylorda Standard Time"),
            ("Buenos Aires", "Argentina Standard Time"),
            ("Vancouver", "British Columbia Standard Time"),
            ("Yangon", "Myanmar Standard Time"),
            ("Kathmandu", "Nepal Standard Time"),
            ("Urumqi", "China Standard Time"),
            ("Лещен", "FLE Standard Time"),
            ("София", "FLE Standard Time"),
            ("Търговище", "FLE Standard Time"),
            ("Харьков", "FLE Standard Time"),
            ("Αθήνα", "GTB Standard Time"),
            ("القاهرة", "Egypt Standard Time"),
            ("北京", "China Standard Time"),
        ] {
            let found = search(typed);
            println!("{typed}: {:?}", found.iter().map(|(t, hours)| (&t.name, hours)).collect::<Vec<_>>());
            assert_eq!(found[0].0.zone, id, "{typed}");
            let mut names: Vec<_> = found.iter().map(|(t, _)| &t.name).collect();
            names.sort_unstable();
            names.dedup();
            assert_eq!(names.len(), found.len(), "all different");
        }
        assert_eq!(search("Qqzzxxy"), []);
        // those that Windows' own library has wrong
        let all: Vec<_> = MOVED
            .iter()
            .map(|(world, id)| Found { town: Town { name: String::new(), zone: id.to_string(), spot: Spot::At(10.0, 10.0) }, world: world.to_string() })
            .collect();
        for (f, hours) in all.iter().zip(read_hours(&get(WEATHER_HOST, &hours_path(&all)).unwrap())) {
            assert_eq!(ahead_of_utc(&f.town.zone), hours, "{}", f.world);
        }
    }

    /// Run with: cargo test certificates -- --ignored --nocapture
    /// Asks badssl.com, a public site made for this. It is often slow, so a host that did not
    /// answer is said to be unknown, not refused.
    #[test]
    #[ignore = "goes online"]
    fn bad_certificates_are_refused() {
        allow(true);
        assert!(get("1.1.1.1", "/cdn-cgi/trace").is_some(), "no internet, so this test says nothing");
        let secure = windows::Win32::Foundation::WIN32_ERROR(ERROR_WINHTTP_SECURE_FAILURE).to_hresult();
        for host in ["expired", "wrong.host", "self-signed", "untrusted-root"] {
            let mut last = None;
            for _ in 0..4 {
                match ask(&format!("{host}.badssl.com"), "/") {
                    Ok(_) => panic!("{host} was accepted"),
                    Err(e) => last = Some(e.code()),
                }
                if last == Some(secure) {
                    break;
                }
            }
            println!("{host}: {}", if last == Some(secure) { "refused for its certificate".into() } else { format!("unknown, {last:?}") });
        }
        // it answers by sending the visitor to another address, which is not followed
        println!("sent elsewhere: {:?}", ask("cloudflare.com", "/").map(|t| t.len()).map_err(|e| e.code()));
        assert!(get("cloudflare.com", "/").is_none());
    }
}
