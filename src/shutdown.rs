//! An explicit exit is bounded even if a native window/COM destructor stalls.
use std::{sync::atomic::{AtomicBool,Ordering},time::Duration};
static ARMED:AtomicBool=AtomicBool::new(false);
pub fn arm(){
    if !ARMED.swap(true,Ordering::SeqCst){
        // This thread lives in this process and has the same token, including elevation.
        std::thread::spawn(||{std::thread::sleep(Duration::from_secs(5));finish(0)});
    }
}
pub fn finish(code:u32)->!{
    // Called after eframe has returned (normal teardown), or by the bounded fallback.
    // Only this process is targeted. No taskkill, PID lookup or extra UAC is involved.
    unsafe{windows_sys::Win32::System::Threading::TerminateProcess(windows_sys::Win32::System::Threading::GetCurrentProcess(),code);}
    std::process::exit(code as i32)
}
