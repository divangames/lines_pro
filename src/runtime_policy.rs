//! Small, cached checks; no process enumeration, WMI or network traffic.
use std::time::{Duration,Instant};
use std::sync::atomic::{AtomicBool,Ordering};
static GAME:AtomicBool=AtomicBool::new(false);
pub fn set_game(value:bool){GAME.store(value,Ordering::Relaxed);}
static PAUSED:AtomicBool=AtomicBool::new(false);
thread_local!{static AUTOMATIC:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};}
pub fn set_paused(paused:bool){PAUSED.store(paused,Ordering::Relaxed);}
pub fn cancelled()->bool{AUTOMATIC.with(|v|v.get())&&(PAUSED.load(Ordering::Relaxed)||GAME.load(Ordering::Relaxed))}
use windows_sys::Win32::{Foundation::RECT,Graphics::Gdi::{MonitorFromWindow,GetMonitorInfoW,MONITORINFO,MONITOR_DEFAULTTONEAREST},System::Threading::{GetCurrentProcessId,GetCurrentThread,SetThreadPriority,THREAD_MODE_BACKGROUND_BEGIN},UI::{Shell::*,WindowsAndMessaging::*}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]pub enum Mode{Active,Background,Paused}
pub fn mode(hidden:bool,enabled:bool,protected:bool)->Mode{if protected{Mode::Paused}else if hidden{if enabled{Mode::Background}else{Mode::Paused}}else{Mode::Active}}
pub fn low_priority(){AUTOMATIC.with(|v|v.set(false));unsafe{SetThreadPriority(GetCurrentThread(),THREAD_MODE_BACKGROUND_BEGIN);}}
pub fn background_priority(){low_priority();AUTOMATIC.with(|v|v.set(true));}
pub fn protected_activity()->bool{unsafe{
    let mut state=0;if SHQueryUserNotificationState(&mut state)>=0&&matches!(state,QUNS_RUNNING_D3D_FULL_SCREEN|QUNS_PRESENTATION_MODE|QUNS_BUSY){return true}
    let hwnd=GetForegroundWindow();if hwnd.is_null(){return false}let mut pid=0;GetWindowThreadProcessId(hwnd,&mut pid);if pid==GetCurrentProcessId(){return false}
    if hwnd==GetShellWindow()||hwnd==GetDesktopWindow(){return false}
    let mut window:RECT=std::mem::zeroed();let mut monitor:MONITORINFO=std::mem::zeroed();monitor.cbSize=std::mem::size_of::<MONITORINFO>()as u32;
    if GetWindowRect(hwnd,&mut window)==0||GetMonitorInfoW(MonitorFromWindow(hwnd,MONITOR_DEFAULTTONEAREST),&mut monitor)==0{return false}
    window.left<=monitor.rcMonitor.left&&window.top<=monitor.rcMonitor.top&&window.right>=monitor.rcMonitor.right&&window.bottom>=monitor.rcMonitor.bottom
}}
pub struct Guard{last:Instant,pub protected:bool}
impl Default for Guard{fn default()->Self{Self{last:Instant::now()-Duration::from_secs(10),protected:false}}}
impl Guard{pub fn refresh(&mut self){if self.last.elapsed()>=Duration::from_secs(5){self.last=Instant::now();self.protected=protected_activity();set_game(self.protected);}}}
#[cfg(test)]mod tests{use super::*;#[test]fn games_override_background_collection(){assert_eq!(mode(true,true,true),Mode::Paused);assert_eq!(mode(false,true,true),Mode::Paused);assert_eq!(mode(true,false,false),Mode::Paused);assert_eq!(mode(true,true,false),Mode::Background);assert_eq!(mode(false,false,false),Mode::Active);}}
