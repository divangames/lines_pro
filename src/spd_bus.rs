//! Signed Intel I801 transport, restricted to SPD addresses and MR11 page selection.
use std::{ffi::c_void,path::PathBuf,ptr::null_mut};
use windows_sys::Win32::{Foundation::FreeLibrary,System::LibraryLoader::{LoadLibraryExW,GetProcAddress,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,LOAD_LIBRARY_SEARCH_SYSTEM32}};
type Handle=*mut c_void;
type Execute=unsafe extern "system" fn(Handle,*const u8,*const u64,usize,*mut u64,usize,*mut usize)->i32;
type Close=unsafe extern "system" fn(Handle)->i32;
pub struct Reader{lib:Handle,handle:Handle,execute:Execute,close:Close}
impl Drop for Reader{fn drop(&mut self){unsafe{(self.close)(self.handle);FreeLibrary(self.lib);}}}
impl Reader{
 pub fn open()->Result<Self,String>{unsafe{
    let key=winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).open_subkey_with_flags("SOFTWARE\\Microsoft\\Windows\\CurrentVersion",winreg::enums::KEY_READ|winreg::enums::KEY_WOW64_64KEY).map_err(|e|e.to_string())?;
    let dir:String=key.get_value("ProgramFilesDir").map_err(|e|e.to_string())?;let path=PathBuf::from(dir).join("PawnIO/PawnIOLib.dll");let wide:Vec<_>=path.to_string_lossy().encode_utf16().chain(Some(0)).collect();
    let lib=LoadLibraryExW(wide.as_ptr(),null_mut(),LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);if lib.is_null(){return Err("Для чтения SPD нужен установленный PawnIO".into())}
    let symbols=(GetProcAddress(lib,b"pawnio_open\0".as_ptr()),GetProcAddress(lib,b"pawnio_load\0".as_ptr()),GetProcAddress(lib,b"pawnio_execute\0".as_ptr()),GetProcAddress(lib,b"pawnio_close\0".as_ptr()));
    let(Some(open),Some(load),Some(execute),Some(close))=symbols else{FreeLibrary(lib);return Err("Неполный API PawnIO".into())};
    let open:unsafe extern "system" fn(*mut Handle)->i32=std::mem::transmute(open);let load:unsafe extern "system" fn(Handle,*const u8,usize)->i32=std::mem::transmute(load);let mut h=null_mut();let code=open(&mut h);if code<0||h.is_null(){FreeLibrary(lib);return Err(format!("Доступ к SMBus / PawnIO: 0x{:08X}",code as u32))}
    let reader=Self{lib,handle:h,execute:std::mem::transmute(execute),close:std::mem::transmute(close)};
    let module=include_bytes!("../assets/pawnio/SmbusI801.bin");let code=load(h,module.as_ptr(),module.len());if code<0{return Err(format!("Модуль SMBus Intel I801: 0x{:08X}",code as u32))}Ok(reader)
 }}
 pub fn transfer(&self,address:u8,command:u8,write:Option<u8>)->Result<u8,String>{
    if !(0x50..=0x57).contains(&address)||write.is_some()&&command!=0x0B{return Err("Недопустимая операция SPD".into())}
    let input=[address as u64,if write.is_some(){0}else{1},command as u64,2,write.unwrap_or(0)as u64];
    unsafe{let mut result=0;let mut count=0;let code=(self.execute)(self.handle,b"ioctl_smbus_xfer\0".as_ptr(),input.as_ptr(),if write.is_some(){5}else{4},&mut result,1,&mut count);if code<0{return Err(format!("SMBus 0x{address:02X}/0x{command:02X}: 0x{:08X}",code as u32))}if write.is_none()&&count!=1{return Err("Неполный ответ SMBus".into())}Ok(result as u8)}
 }
}
