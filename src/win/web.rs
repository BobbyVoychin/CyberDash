//! One small question to a web service, always over HTTPS, through Windows' own web functions.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{E_ACCESSDENIED, E_FAIL};
use windows::Win32::Networking::WinHttp::*;
use windows::core::{Error, HSTRING, PCWSTR, Result, w};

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

/// Asked before every step, so a request under way ends at the next one.
fn gate() -> Result<()> {
    if ALLOWED.load(SeqCst) { Ok(()) } else { Err(Error::from_hresult(E_ACCESSDENIED)) }
}

/// Waits for the answer, so never call it from the thread of the windows.
pub fn get(host: &str, path: &str) -> Option<String> {
    ask(host, path).ok()
}

fn ask(host: &str, path: &str) -> Result<String> {
    let refused = || Error::from_hresult(E_FAIL);
    let start = Instant::now();
    gate()?;
    unsafe {
        let session = Handle::new(WinHttpOpen(w!("CyberDash"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 10_000)?;
        let server = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request = Handle::new(WinHttpOpenRequest(server.0, w!("GET"), &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        // no cookies, no sign-in and no way to be sent somewhere else
        let off = (WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION).to_ne_bytes();
        WinHttpSetOption(Some(request.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off))?;
        gate()?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        gate()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;
        let mut status = 0u32;
        let mut size = 4;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut _ as _),
            &mut size,
            std::ptr::null_mut(),
        )?;
        if status != 200 {
            return Err(refused());
        }
        let mut all = Vec::new();
        let mut part = [0u8; 8192];
        loop {
            gate()?;
            let mut n = 0;
            WinHttpReadData(request.0, part.as_mut_ptr() as _, part.len() as u32, &mut n)?;
            if n == 0 {
                return String::from_utf8(all).map_err(|_| refused());
            }
            all.extend_from_slice(&part[..n as usize]);
            if all.len() > MOST || start.elapsed() > LONGEST {
                return Err(refused());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_closed_gate_lets_nothing_through() {
        use crate::weather::{TOWN_HOST, WEATHER_HOST};
        // closed from the start: nothing in a test opens it, except the one that goes online
        for host in [WEATHER_HOST, TOWN_HOST, "1.1.1.1", "localhost", "example.com"] {
            let from = Instant::now();
            assert_eq!(ask(host, "/").unwrap_err().code(), E_ACCESSDENIED, "{host}");
            assert!(get(host, "/").is_none() && from.elapsed() < Duration::from_millis(50), "{host} was looked up");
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
