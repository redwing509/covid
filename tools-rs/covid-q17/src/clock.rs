//! `datetime.now(timezone.utc).astimezone().strftime("%Y-%m-%d %I:%M %p %Z")` via the C library's
//! localtime_r/strftime (the same calls CPython makes), so the zone name follows TZ like the Python runner.

use std::os::raw::{c_char, c_long};

#[repr(C, align(8))]
struct Tm([u8; 128]);

extern "C" {
    fn tzset();
    fn time(t: *mut c_long) -> c_long;
    fn localtime_r(t: *const c_long, out: *mut Tm) -> *mut Tm;
    fn strftime(s: *mut c_char, max: usize, fmt: *const c_char, tm: *const Tm) -> usize;
}

/// Local time formatted like the Python runner's `_now()`.
pub fn now() -> String {
    let mut buf = [0u8; 128];
    let mut tm = Tm([0; 128]);
    // SAFETY: plain libc calls with valid pointers; `Tm` is larger than and aligned like `struct tm`.
    let n = unsafe {
        tzset();
        let t = time(std::ptr::null_mut());
        if localtime_r(&t, &mut tm).is_null() {
            return String::new();
        }
        strftime(
            buf.as_mut_ptr() as *mut c_char,
            buf.len(),
            c"%Y-%m-%d %I:%M %p %Z".as_ptr(),
            &tm,
        )
    };
    String::from_utf8_lossy(&buf[..n]).into_owned()
}
