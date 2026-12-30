//! One small question to a web service, always over HTTPS, through Windows' own web functions.

use std::ffi::c_void;
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

struct Handle(*mut c_void);

impl Handle {
    fn new(h: *mut c_void) -> Option<Self> {
        (!h.is_null()).then_some(Handle(h))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { _ = WinHttpCloseHandle(self.0) };
    }
}

/// Answers here are a few KB. Anything bigger is not what was asked for.
const MOST: usize = 256 * 1024;

/// Waits for the answer, so never call it from the thread of the windows.
pub fn get(host: &str, path: &str) -> Option<String> {
    unsafe {
        let session = Handle::new(WinHttpOpen(w!("CyberDash"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(session.0, 10_000, 10_000, 10_000, 10_000).ok()?;
        let server = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let request = Handle::new(WinHttpOpenRequest(server.0, w!("GET"), &HSTRING::from(path), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        // no cookies, no sign-in and no way to be sent somewhere else
        let off = (WINHTTP_DISABLE_COOKIES | WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION).to_ne_bytes();
        WinHttpSetOption(Some(request.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off)).ok()?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let mut status = 0u32;
        let mut size = 4;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut _ as _),
            &mut size,
            std::ptr::null_mut(),
        )
        .ok()?;
        if status != 200 {
            return None;
        }
        let mut all = Vec::new();
        let mut part = [0u8; 8192];
        loop {
            let mut n = 0;
            WinHttpReadData(request.0, part.as_mut_ptr() as _, part.len() as u32, &mut n).ok()?;
            if n == 0 {
                return String::from_utf8(all).ok();
            }
            all.extend_from_slice(&part[..n as usize]);
            if all.len() > MOST {
                return None;
            }
        }
    }
}
