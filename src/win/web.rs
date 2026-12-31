// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! Everything that goes online: one small question to a web service, or the traffic of the speed
//! test. Always over HTTPS, through Windows' own web functions.

use crate::speedtest::{Trouble, turned_away, wait as seconds};
use std::cell::Cell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use windows::Networking::Connectivity::{NetworkAdapter, NetworkInformation};
use windows::Networking::HostName;
use windows::Networking::Sockets::{SocketProtectionLevel, StreamSocket};
use windows::Storage::Streams::{DataReader, DataWriter, InputStreamOptions};
use windows::Win32::Foundation::{E_ACCESSDENIED, E_FAIL};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Networking::WinSock::TCP_INFO_v0;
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

/// Asked before every step and while waiting for it, so a request under way ends at once.
fn gate() -> Result<()> {
    if is_open() { Ok(()) } else { Err(Error::from_hresult(E_ACCESSDENIED)) }
}

/// Waits for the answer, so never call it from the thread of the windows.
pub fn get(host: &str, path: &str) -> Option<String> {
    ask(host, path).ok()
}

/// How long Windows may take to let go of a request that was given up.
const LET_GO: Duration = Duration::from_secs(5);

/// One question under way. Windows works on it by itself and says when a step is done, so the
/// wait for it can end at any moment, also while Windows still looks for the other side.
struct Question {
    request: Option<Handle>,
    _server: Handle,
    _session: Handle,
    /// Where Windows says that a step is done, as the number it passes on to `heard`.
    tell: usize,
    done: Receiver<Result<usize>>,
    /// What Windows reads into and writes from.
    part: Vec<u8>,
    until: Instant,
    may: fn() -> Result<()>,
}

const HEARD: u32 = WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING
    | WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE
    | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE
    | WINHTTP_CALLBACK_STATUS_WRITE_COMPLETE
    | WINHTTP_CALLBACK_STATUS_READ_COMPLETE
    | WINHTTP_CALLBACK_STATUS_REQUEST_ERROR;

/// Windows says here how a step went. `to` is where to pass it on, and is let go with the request.
unsafe extern "system" fn heard(_: *mut c_void, to: usize, what: u32, info: *mut c_void, size: u32) {
    if to == 0 {
        return; // not about a request
    }
    let to = to as *mut Sender<Result<usize>>;
    unsafe {
        let step = match what {
            // the last word about it
            WINHTTP_CALLBACK_STATUS_HANDLE_CLOSING => return drop(Box::from_raw(to)),
            WINHTTP_CALLBACK_STATUS_SENDREQUEST_COMPLETE | WINHTTP_CALLBACK_STATUS_HEADERS_AVAILABLE | WINHTTP_CALLBACK_STATUS_WRITE_COMPLETE => Ok(0),
            WINHTTP_CALLBACK_STATUS_READ_COMPLETE => Ok(size as usize),
            WINHTTP_CALLBACK_STATUS_REQUEST_ERROR => {
                let error = (info as *const WINHTTP_ASYNC_RESULT).as_ref().map_or(0, |e| e.dwError);
                Err(Error::from_hresult(windows::Win32::Foundation::WIN32_ERROR(error).to_hresult()))
            }
            _ => return,
        };
        _ = (*to).send(step);
    }
}

impl Drop for Question {
    /// Ends what is under way. Until Windows has let go, it may still write into `part`.
    fn drop(&mut self) {
        drop(self.request.take());
        let until = Instant::now() + LET_GO;
        loop {
            match self.done.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(_) => {}
                Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => return std::mem::forget(std::mem::take(&mut self.part)),
            }
        }
    }
}

impl Question {
    fn new(verb: PCWSTR, host: &str, path: &str, room: usize) -> Result<Self> {
        Self::to(verb, host, INTERNET_DEFAULT_HTTPS_PORT, path, room, gate)
    }

    fn to(verb: PCWSTR, host: &str, port: u16, path: &str, room: usize, may: fn() -> Result<()>) -> Result<Self> {
        may()?;
        unsafe {
            let session = Handle::new(WinHttpOpen(w!("CyberDash"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, WINHTTP_FLAG_ASYNC))?;
            if WinHttpSetStatusCallback(session.0, Some(heard), HEARD, 0).is_some_and(|f| f as usize == usize::MAX) {
                return Err(Error::from_thread());
            }
            WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 10_000)?;
            let server = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), port, 0))?;
            let request = Handle::new(WinHttpOpenRequest(server.0, verb, &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
            // no cookies, no sign-in and no way to be sent somewhere else; and the connection ends
            // with the answer, or Windows keeps it open for another minute
            let off = (WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_KEEP_ALIVE).to_ne_bytes();
            WinHttpSetOption(Some(request.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off))?;
            let (tell, done) = channel();
            let tell = Box::into_raw(Box::new(tell)) as usize;
            if let Err(e) = WinHttpSetOption(Some(request.0), WINHTTP_OPTION_CONTEXT_VALUE, Some(&tell.to_ne_bytes())) {
                drop(Box::from_raw(tell as *mut Sender<Result<usize>>));
                return Err(e);
            }
            // from here on the request holds `tell`
            let until = Instant::now() + LONGEST;
            Ok(Question { request: Some(request), _server: server, _session: session, tell, done, part: vec![0; room], until, may })
        }
    }

    /// Starts one step and waits until it is done.
    fn step(&mut self, start: impl FnOnce(*mut c_void, &mut [u8]) -> Result<()>) -> Result<usize> {
        (self.may)()?;
        start(self.request.as_ref().map_or(std::ptr::null_mut(), |r| r.0), &mut self.part)?;
        wait(&self.done, self.until, &self.may)
    }

    /// `body` is how much will be written after this.
    fn send(&mut self, body: u32) -> Result<()> {
        let tell = self.tell;
        self.step(|r, _| unsafe { WinHttpSendRequest(r, None, None, 0, body, tell) })?;
        Ok(())
    }

    /// Waits for the start of the answer. Anything but "200, here it is" is refused.
    fn answered(&mut self) -> Result<()> {
        self.answered_while(&|_| true)
    }

    /// `meanwhile` as in `write`.
    fn answered_while(&mut self, meanwhile: &dyn Fn(Option<u64>) -> bool) -> Result<()> {
        (self.may)()?;
        let request = self.request.as_ref().ok_or_else(refused)?.0;
        unsafe { WinHttpReceiveResponse(request, std::ptr::null_mut())? };
        self.wait_while(meanwhile)?;
        if self.header(WINHTTP_QUERY_STATUS_CODE).as_deref() == Some("200") { Ok(()) } else { Err(refused()) }
    }

    /// One short line from the head of the answer.
    fn header(&self, what: u32) -> Option<String> {
        let mut text = [0u16; 64];
        let mut size = size_of_val(&text) as u32;
        let request = self.request.as_ref()?.0;
        unsafe { WinHttpQueryHeaders(request, what, PCWSTR::null(), Some(text.as_mut_ptr() as _), &mut size, std::ptr::null_mut()) }.ok()?;
        Some(String::from_utf16_lossy(text.get(..size as usize / 2)?))
    }

    /// Why `answered` was not good.
    fn trouble(&self, e: Error) -> Trouble {
        match self.header(WINHTTP_QUERY_STATUS_CODE).as_deref() {
            _ if e.code() == E_ACCESSDENIED => Trouble::Stopped,
            Some("429") => Trouble::Busy(self.header(WINHTTP_QUERY_RETRY_AFTER).and_then(|t| seconds(&t, now()))),
            Some(_) => Trouble::NoAnswer,
            None => Trouble::NotReached,
        }
    }

    /// The next part of the answer; nothing when it is over.
    fn read(&mut self) -> Result<&[u8]> {
        let n = self.step(|r, part| unsafe { WinHttpReadData(r, part.as_mut_ptr() as _, part.len() as u32, std::ptr::null_mut()) })?;
        Ok(&self.part[..n.min(self.part.len())])
    }

    /// `meanwhile` hears how much the other side has confirmed, and says whether to go on.
    fn wait_while(&self, meanwhile: &dyn Fn(Option<u64>) -> bool) -> Result<()> {
        wait(&self.done, self.until, &|| if meanwhile(self.confirmed()) { (self.may)() } else { Err(refused()) })?;
        Ok(())
    }

    /// Sends the first `n` bytes of `part`. `meanwhile` is called while Windows takes them.
    fn write(&mut self, n: usize, meanwhile: &dyn Fn(Option<u64>) -> bool) -> Result<()> {
        (self.may)()?;
        let request = self.request.as_ref().ok_or_else(refused)?.0;
        unsafe { WinHttpWriteData(request, Some(self.part[..n].as_ptr() as _), n as u32, std::ptr::null_mut())? };
        self.wait_while(meanwhile)
    }

    /// Bytes the other side has confirmed over this connection, from Windows' own statistics;
    /// nothing before Windows 10 1903. What only waits on this PC or is on its way is not in it.
    fn confirmed(&self) -> Option<u64> {
        let (mut info, mut size) = (TCP_INFO_v0::default(), size_of::<TCP_INFO_v0>() as u32);
        let request = self.request.as_ref()?.0;
        unsafe { WinHttpQueryOption(request, WINHTTP_OPTION_CONNECTION_STATS_V0, Some(&mut info as *mut _ as _), &mut size) }.ok()?;
        Some(info.BytesOut.saturating_sub(info.BytesInFlight as u64 + info.BytesRetrans as u64))
    }
}

fn refused() -> Error {
    Error::from_hresult(E_FAIL)
}

/// Seconds since 1970.
fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

/// Before there was any answer.
fn lost(e: Error) -> Trouble {
    if e.code() == E_ACCESSDENIED { Trouble::Stopped } else { Trouble::NotReached }
}

/// After it had begun.
fn broke(e: Error) -> Trouble {
    if e.code() == E_ACCESSDENIED { Trouble::Stopped } else { Trouble::NoAnswer }
}

type Tested<T = ()> = std::result::Result<T, Trouble>;

fn ask(host: &str, path: &str) -> Result<String> {
    let mut question = Question::new(w!("GET"), host, path, 8192)?;
    question.send(0)?;
    question.answered()?;
    let mut all = Vec::new();
    loop {
        let part = question.read()?;
        if part.is_empty() {
            return String::from_utf8(all).map_err(|_| refused());
        }
        all.extend_from_slice(part);
        if all.len() > MOST {
            return Err(refused());
        }
    }
}

/// A connection over one adapter. Windows' own function for secure connections, which checks the
/// certificate as always, but no proxy is used.
struct Line<'a> {
    socket: StreamSocket,
    until: Instant,
    /// Asked before each step.
    may: &'a dyn Fn() -> bool,
    looked: Cell<Instant>,
}

impl Drop for Line<'_> {
    /// Also ends what is still under way.
    fn drop(&mut self) {
        _ = self.socket.Close();
    }
}

impl<'a> Line<'a> {
    /// Over this adapter or not at all. `waits` is how much may wait on this PC to be sent, or as
    /// much as Windows likes.
    fn over(id: GUID, host: &str, waits: Option<u32>, may: &'a dyn Fn() -> bool) -> Result<Self> {
        may_go(may)?;
        let adapter = adapter(id).ok_or_else(refused)?;
        let line = Line { socket: StreamSocket::new()?, until: Instant::now() + LONGEST, may, looked: Cell::new(Instant::now()) };
        if let Some(most) = waits {
            line.socket.Control()?.SetOutboundBufferSizeInBytes(most)?;
        }
        let name = HostName::CreateHostName(&HSTRING::from(host))?;
        let (tell, done) = channel();
        line.socket.ConnectWithProtectionLevelAndAdapterAsync(&name, h!("443"), SocketProtectionLevel::Tls12, &adapter)?.when(move |r| _ = tell.send(r))?;
        line.wait(&done)?;
        // Windows promises to try this adapter, so it is checked before anything is asked
        if line.socket.Information()?.LocalAddress()?.IPInformation()?.NetworkAdapter()?.NetworkAdapterId()? != id {
            return Err(refused());
        }
        may_go(may)?;
        Ok(line)
    }

    /// The gate all the time, and the longer look at the network a few times a second.
    fn wait<T>(&self, done: &Receiver<Result<T>>) -> Result<T> {
        wait(done, self.until, &|| {
            if self.looked.get().elapsed() < Duration::from_millis(250) {
                return gate();
            }
            self.looked.set(Instant::now());
            may_go(self.may)
        })
    }

    fn writer(&self) -> Result<DataWriter> {
        DataWriter::CreateDataWriter(&self.socket.OutputStream()?)
    }

    fn write(&self, to: &DataWriter, bytes: &[u8]) -> Result<()> {
        to.WriteBytes(bytes)?;
        let (tell, done) = channel();
        to.StoreAsync()?.when(move |r| _ = tell.send(r))?;
        self.wait(&done)?;
        Ok(())
    }

    fn reader(&self) -> Result<DataReader> {
        let from = DataReader::CreateDataReader(&self.socket.InputStream()?)?;
        from.SetInputStreamOptions(InputStreamOptions::Partial)?;
        Ok(from)
    }

    /// The next part of the answer, no longer than `part`; nothing when it is over.
    fn read<'p>(&self, from: &DataReader, part: &'p mut [u8]) -> Result<&'p [u8]> {
        let (tell, done) = channel();
        from.LoadAsync(part.len() as u32)?.when(move |r| _ = tell.send(r))?;
        let n = (self.wait(&done)? as usize).min(part.len());
        from.ReadBytes(&mut part[..n])?;
        Ok(&part[..n])
    }
}

fn may_go(may: &dyn Fn() -> bool) -> Result<()> {
    gate()?;
    if may() { Ok(()) } else { Err(Error::from_hresult(E_ACCESSDENIED)) }
}

/// Waits for Windows, but no longer than that, and only while it may.
fn wait<T>(answer: &Receiver<Result<T>>, until: Instant, may: &dyn Fn() -> Result<()>) -> Result<T> {
    loop {
        may()?;
        match answer.recv_timeout(Duration::from_millis(50)) {
            // an answer in small drops does not go on for ever either
            Ok(v) if Instant::now() < until => return v,
            Err(RecvTimeoutError::Timeout) if Instant::now() < until => {}
            _ => return Err(refused()),
        }
    }
}

/// The adapter by its number, while it has an address.
fn adapter(id: GUID) -> Option<NetworkAdapter> {
    let all = NetworkInformation::GetHostNames().ok()?;
    all.into_iter().filter_map(|h| h.IPInformation().ok()?.NetworkAdapter().ok()).find(|a| a.NetworkAdapterId().is_ok_and(|i| i == id))
}

/// The adapter Windows takes for the internet, for a test.
#[cfg(test)]
pub fn first_adapter() -> Option<u128> {
    let used = NetworkInformation::GetInternetConnectionProfile().ok()?;
    Some(used.NetworkAdapter().ok()?.NetworkAdapterId().ok()?.to_u128())
}

/// One question that goes out over this adapter or not at all. `may` is asked before each step, and
/// before the answer is given back. Waits, so never call it from the thread of the windows.
pub fn get_over(id: u128, host: &str, path: &str, may: impl Fn() -> bool) -> Option<String> {
    ask_over(GUID::from_u128(id), host, path, &may).ok()
}

fn ask_over(id: GUID, host: &str, path: &str, may: &dyn Fn() -> bool) -> Result<String> {
    let line = Line::over(id, host, None, may)?;
    line.write(&line.writer()?, head("GET", host, path, "").as_bytes())?;
    let (from, mut part, mut all) = (line.reader()?, vec![0; 8192], Vec::new());
    loop {
        let part = line.read(&from, &mut part)?;
        if part.is_empty() {
            break;
        }
        all.extend_from_slice(part);
        if all.len() > MOST {
            return Err(refused());
        }
    }
    may_go(may)?;
    let all = String::from_utf8(all).map_err(|_| refused())?;
    body(&all).map(String::from).ok_or_else(refused)
}

fn head(verb: &str, host: &str, path: &str, more: &str) -> String {
    format!("{verb} {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: CyberDash\r\n{more}Connection: close\r\n\r\n")
}

/// What stands below the head of an answer. Anything but "200, here it is" is refused.
fn body(answer: &str) -> Option<&str> {
    let (head, body) = answer.split_once("\r\n\r\n")?;
    let mut first = head.lines().next()?.split(' ');
    (first.next()?.starts_with("HTTP/1.") && first.next()? == "200").then_some(body)
}

/// For the speed test only: takes an answer and throws it away. `count` hears how much came and
/// says whether to go on.
pub fn receive(host: &str, path: &str, count: &mut dyn FnMut(usize) -> bool) -> Tested {
    let mut question = Question::new(w!("GET"), host, path, 64 * 1024).map_err(lost)?;
    question.send(0).map_err(lost)?;
    question.answered().map_err(|e| question.trouble(e))?;
    loop {
        let n = question.read().map_err(broke)?.len();
        if n == 0 || !count(n) {
            return Ok(());
        }
    }
}

/// For the speed test only: sends that many zeros. `count` hears how much was given to Windows,
/// `arrived` how many of all these bytes are on the other side; both say whether to go on.
pub fn send(host: &str, path: &str, bytes: u32, count: &mut dyn FnMut(usize) -> bool, arrived: &dyn Fn(u64) -> bool) -> Tested {
    let mut question = Question::new(w!("POST"), host, path, 64 * 1024).map_err(lost)?;
    question.send(bytes).map_err(lost)?;
    // the first words of the connection do not count
    let before = question.confirmed();
    let mut left = bytes as usize;
    while left > 0 {
        let n = left.min(64 * 1024);
        let given = (bytes as usize - left) as u64;
        let sent = question.write(n, &|now| arrived(now.zip(before).map_or(given, |(all, b)| all.saturating_sub(b).min(given + n as u64))));
        if let Err(e) = sent {
            // the test is over, or it may have said why before it hung up
            let answer = question.answered_while(&|_| arrived(0));
            return Err(match answer.map_err(|e| question.trouble(e)) {
                Err(Trouble::Busy(wait)) => Trouble::Busy(wait),
                _ => broke(e),
            });
        }
        left -= n;
        if !count(n) {
            return Ok(());
        }
    }
    // Windows may have taken all of it at once, so it is still on its way
    let all = |now: Option<u64>| now.zip(before).is_none_or(|(all, b)| arrived(all.saturating_sub(b).min(bytes as u64)));
    question.answered_while(&all).map_err(|e| question.trouble(e))?;
    arrived(bytes as u64);
    Ok(())
}

/// The first part of an answer, up to where its content starts, must say "200, here it is".
fn begun(line: &Line, from: &DataReader, part: &mut [u8]) -> Tested<usize> {
    let mut all = Vec::new();
    loop {
        let more = line.read(from, part).map_err(lost)?;
        all.extend_from_slice(more);
        if let Some(at) = all.windows(4).position(|w| w == b"\r\n\r\n") {
            let head = std::str::from_utf8(&all[..at + 4]).unwrap_or_default();
            return if body(head).is_some() { Ok(all.len() - at - 4) } else { Err(turned_away(head, now())) };
        }
        if more.is_empty() || all.len() > MOST {
            return Err(Trouble::NoAnswer);
        }
    }
}

/// As `receive`, over this adapter and no other.
pub fn receive_over(id: u128, host: &str, path: &str, count: &mut dyn FnMut(usize) -> bool, may: &dyn Fn() -> bool) -> Tested {
    let line = Line::over(GUID::from_u128(id), host, None, may).map_err(lost)?;
    let ask = head("GET", host, path, "");
    line.writer().and_then(|to| line.write(&to, ask.as_bytes())).map_err(lost)?;
    let (from, mut part) = (line.reader().map_err(lost)?, vec![0; 64 * 1024]);
    let mut n = begun(&line, &from, &mut part)?;
    while count(n) {
        n = line.read(&from, &mut part).map_err(broke)?.len();
        if n == 0 {
            break;
        }
    }
    Ok(())
}

/// How much may wait on this PC to be sent. Windows tells nothing about what the other side has
/// confirmed here, and by itself lets this grow during the test, which would count as sent.
const WAITS: u32 = 1024 * 1024;

/// As `send`, over this adapter and no other.
pub fn send_over(
    id: u128,
    host: &str,
    path: &str,
    bytes: u32,
    count: &mut dyn FnMut(usize) -> bool,
    arrived: &dyn Fn(u64) -> bool,
    may: &dyn Fn() -> bool,
) -> Tested {
    let line = Line::over(GUID::from_u128(id), host, Some(WAITS), may).map_err(lost)?;
    let to = line.writer().map_err(lost)?;
    line.write(&to, head("POST", host, path, &format!("Content-Length: {bytes}\r\n")).as_bytes()).map_err(lost)?;
    let answer = || begun(&line, &line.reader().map_err(broke)?, &mut [0; 8192]);
    let (zeros, mut given) = (vec![0; 64 * 1024], 0);
    while given < bytes {
        let n = (bytes - given).min(zeros.len() as u32);
        if let Err(e) = line.write(&to, &zeros[..n as usize]) {
            // it may have said why before it hung up
            return Err(match answer() {
                Err(Trouble::Busy(wait)) => Trouble::Busy(wait),
                _ => broke(e),
            });
        }
        given += n;
        arrived(given.saturating_sub(WAITS) as u64);
        if !count(n as usize) {
            return Ok(());
        }
    }
    answer()?;
    arrived(bytes as u64);
    Ok(())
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
            assert_eq!(receive(host, "/", &mut none), Err(Trouble::Stopped));
            assert_eq!(send(host, "/", 9, &mut none, &|_| true), Err(Trouble::Stopped));
            let never = || -> bool { panic!("the gate comes first") };
            assert_eq!(receive_over(1, host, "/", &mut none, &never), Err(Trouble::Stopped));
            assert_eq!(send_over(1, host, "/", 9, &mut none, &|_| true, &never), Err(Trouble::Stopped));
            assert_eq!(ask_over(GUID::zeroed(), host, "/", &|| panic!("the gate comes first")).unwrap_err().code(), E_ACCESSDENIED);
            assert!(get(host, "/").is_none() && from.elapsed() < Duration::from_millis(50), "{host} was looked up");
        }
    }

    /// The other side takes the call and then says nothing: the hat must not have to wait for it.
    #[test]
    fn a_gate_that_closes_ends_what_is_under_way() {
        static OPEN: AtomicBool = AtomicBool::new(true);
        let may = || if OPEN.load(SeqCst) { Ok(()) } else { Err(Error::from_hresult(E_ACCESSDENIED)) };
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = silent.local_addr().unwrap().port();
        let taken = std::thread::spawn(move || {
            use std::io::Read;
            let (mut line, _) = silent.accept().unwrap();
            // it is under way: the first words of a secure connection are here
            let heard = line.read(&mut [0; 999]).unwrap();
            OPEN.store(false, SeqCst);
            let closed = Instant::now();
            line.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
            // what comes after that is only the end
            let rest = line.read(&mut [0; 999]).unwrap_or(0);
            (heard, closed, rest)
        });
        let mut question = Question::to(w!("GET"), "127.0.0.1", port, "/", 99, may).unwrap();
        assert_eq!(question.send(0).unwrap_err().code(), E_ACCESSDENIED);
        drop(question);
        let ended = Instant::now();
        let (heard, closed, rest) = taken.join().unwrap();
        assert!(heard > 0 && rest == 0, "{heard} {rest}");
        assert!(ended - closed < Duration::from_secs(1), "{:?}", ended - closed);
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
