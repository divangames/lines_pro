//! One controller per Windows session, including elevated replacements.
use windows_sys::Win32::{Foundation::{CloseHandle,WAIT_OBJECT_0,WAIT_ABANDONED},System::Threading::{CreateMutexW,ReleaseMutex,WaitForSingleObject},UI::WindowsAndMessaging::{FindWindowW,ShowWindow,SetForegroundWindow,SW_RESTORE}};
pub struct Guard{handle:*mut std::ffi::c_void,owned:bool}
impl Guard{
 pub fn new()->Option<Self>{Self::named("Local\\LineaStressController-v1")}
 fn named(name:&str)->Option<Self>{let name:Vec<u16>=name.encode_utf16().chain(Some(0)).collect();let handle=unsafe{CreateMutexW(std::ptr::null(),0,name.as_ptr())};if handle.is_null(){None}else{Some(Self{handle,owned:false})}}
 pub fn acquire(&mut self)->bool{if self.owned{return true;}self.owned=matches!(unsafe{WaitForSingleObject(self.handle,0)},WAIT_OBJECT_0|WAIT_ABANDONED);self.owned}
}
impl Drop for Guard{fn drop(&mut self){unsafe{if self.owned{ReleaseMutex(self.handle);}CloseHandle(self.handle);}}}
pub fn focus(){unsafe{let title:Vec<u16>="Линия — Стресс-тест".encode_utf16().chain(Some(0)).collect();let hwnd=FindWindowW(std::ptr::null(),title.as_ptr());if !hwnd.is_null(){ShowWindow(hwnd,SW_RESTORE);SetForegroundWindow(hwnd);}}}
#[cfg(test)]mod tests{use super::*;
 #[test]fn competing_thread_waits_until_owner_releases(){let name=format!("Local\\LineaStressTest-{}",std::process::id());let mut first=Guard::named(&name).unwrap();assert!(first.acquire());let (tx,rx)=std::sync::mpsc::channel();let (go,wait)=std::sync::mpsc::channel();let child=std::thread::spawn(move||{let mut second=Guard::named(&name).unwrap();tx.send(second.acquire()).unwrap();wait.recv().unwrap();assert!(second.acquire());});assert!(!rx.recv().unwrap());drop(first);go.send(()).unwrap();child.join().unwrap();}
}
