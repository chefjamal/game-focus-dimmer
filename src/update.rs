use std::{
    ffi::c_void,
    ptr::{null, null_mut},
};
use windows_sys::{Win32::Networking::WinHttp::*, core::w};

#[cfg(feature = "gui")]
pub const RELEASES: &str = "https://github.com/chefjamal/game-focus-dimmer/releases/latest";

struct Internet(*mut c_void);
impl Internet {
    fn open(ptr: *mut c_void) -> Option<Self> {
        if ptr.is_null() { None } else { Some(Self(ptr)) }
    }
}
impl Drop for Internet {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

// Runs on a short-lived worker, never on a window or animation thread.
pub fn latest() -> Option<String> {
    let mut body = Vec::new();
    unsafe {
        let session = Internet::open(WinHttpOpen(
            w!("GameFocusDimmer"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 5000);
        let conn = Internet::open(WinHttpConnect(session.0, w!("api.github.com"), 443, 0))?;
        let req = Internet::open(WinHttpOpenRequest(
            conn.0,
            w!("GET"),
            w!("/repos/chefjamal/game-focus-dimmer/releases/latest"),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        if WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(req.0, null_mut()) == 0
        {
            return None;
        }
        let mut buf = [0u8; 8192];
        loop {
            let mut n = 0;
            if WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0 {
                return None;
            }
            if n == 0 {
                break;
            }
            body.extend_from_slice(&buf[..n as usize]);
            if body.len() > 1_048_576 {
                return None;
            }
        }
    }
    let release: serde_json::Value = serde_json::from_slice(&body).ok()?;
    let tag = release["tag_name"].as_str()?;
    version(tag)?;
    Some(tag.to_owned())
}

fn version(tag: &str) -> Option<[u32; 3]> {
    let mut parts = tag.trim_start_matches(['v', 'V']).split('.');
    let result = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(result)
}

pub fn newer(tag: &str) -> bool {
    version(tag) > version(env!("CARGO_PKG_VERSION"))
}

#[test]
fn compares_numeric_release_versions() {
    assert!(version("v0.10.1") > version("0.9.9"));
    assert!(!newer(env!("CARGO_PKG_VERSION")));
    assert_eq!(version("0.3.0-beta"), None);
}
