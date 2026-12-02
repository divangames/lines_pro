use raw_window_handle::{HasWindowHandle,RawWindowHandle};
use windows_sys::Win32::{Foundation::RECT,Graphics::Gdi::{CreateRoundRectRgn,CreateRectRgn,DeleteObject,SetWindowRgn,GetWindowRgn,PtInRegion},UI::{WindowsAndMessaging::GetWindowRect,HiDpi::GetDpiForWindow}};

#[derive(Default)]
pub struct RoundedWindow {last:Option<(i32,i32,u32)>}
impl RoundedWindow {
    /// Apply a 12 logical-pixel radius, including on Windows 10. Windows owns
    /// a successfully assigned region; only failed/unassigned regions are freed.
    pub fn update(&mut self,frame:&eframe::Frame)->Option<serde_json::Value>{
        let RawWindowHandle::Win32(handle)=frame.window_handle().ok()?.as_raw() else{return None};
        let hwnd=handle.hwnd.get() as windows_sys::Win32::Foundation::HWND;
        unsafe {
            let mut rect:RECT=std::mem::zeroed();if GetWindowRect(hwnd,&mut rect)==0{return None}
            let (w,h)=(rect.right-rect.left,rect.bottom-rect.top);let dpi=GetDpiForWindow(hwnd).max(96);
            if w<100||h<100||self.last==Some((w,h,dpi)){return None}
            let diameter=((24.*dpi as f32/96.).round() as i32).max(2);
            let region=CreateRoundRectRgn(0,0,w+1,h+1,diameter,diameter);if region.is_null(){return None}
            if SetWindowRgn(hwnd,region,1)==0{DeleteObject(region);return None}
            self.last=Some((w,h,dpi));
            let check=CreateRectRgn(0,0,0,0);if check.is_null(){return None}
            let kind=GetWindowRgn(hwnd,check);let corner=PtInRegion(check,0,0)!=0;let center=PtInRegion(check,w/2,h/2)!=0;DeleteObject(check);
            Some(serde_json::json!({"width":w,"height":h,"dpi":dpi,"radiusLogical":12,"regionType":kind,"cornerInside":corner,"centerInside":center}))
        }
    }
}
