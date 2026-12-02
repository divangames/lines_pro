//! Intel DTS and RAPL via signed PawnIO module. No write IOCTLs are exposed.
use std::{ffi::c_void,path::PathBuf,ptr::null_mut,collections::BTreeMap,sync::{Mutex,OnceLock},time::Instant};
use serde_json::{Value,json};
use windows_sys::Win32::{Foundation::FreeLibrary,System::{LibraryLoader::{LoadLibraryExW,GetProcAddress,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,LOAD_LIBRARY_SEARCH_SYSTEM32},Threading::{GetCurrentThread,GetCurrentProcess,GetProcessAffinityMask,SetThreadAffinityMask,GetActiveProcessorGroupCount}}};
type Handle=*mut c_void;
type Execute=unsafe extern "system" fn(Handle,*const u8,*const u64,usize,*mut u64,usize,*mut usize)->i32;
type Close=unsafe extern "system" fn(Handle)->i32;
struct Reader{lib:Handle,handle:Handle,execute:Execute,close:Close}
impl Drop for Reader{fn drop(&mut self){unsafe{(self.close)(self.handle);FreeLibrary(self.lib);}}}
impl Reader{
 fn open()->Result<Self,String>{unsafe{
    let key=winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).open_subkey_with_flags("SOFTWARE\\Microsoft\\Windows\\CurrentVersion",winreg::enums::KEY_READ|winreg::enums::KEY_WOW64_64KEY).map_err(|e|e.to_string())?;
    let dir:String=key.get_value("ProgramFilesDir").map_err(|e|e.to_string())?;let path=PathBuf::from(dir).join("PawnIO/PawnIOLib.dll");let wide:Vec<_>=path.to_string_lossy().encode_utf16().chain(Some(0)).collect();
    let lib=LoadLibraryExW(wide.as_ptr(),null_mut(),LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);if lib.is_null(){return Err("Для датчиков Intel CPU нужен установленный PawnIO".into())}
    let symbols=(GetProcAddress(lib,b"pawnio_open\0".as_ptr()),GetProcAddress(lib,b"pawnio_load\0".as_ptr()),GetProcAddress(lib,b"pawnio_execute\0".as_ptr()),GetProcAddress(lib,b"pawnio_close\0".as_ptr()));
    let(Some(open),Some(load),Some(execute),Some(close))=symbols else{FreeLibrary(lib);return Err("Неполный API PawnIO".into())};
    let open:unsafe extern "system" fn(*mut Handle)->i32=std::mem::transmute(open);let load:unsafe extern "system" fn(Handle,*const u8,usize)->i32=std::mem::transmute(load);let mut h=null_mut();let code=open(&mut h);if code<0||h.is_null(){FreeLibrary(lib);return Err(format!("Доступ к Intel CPU / PawnIO: 0x{:08X}",code as u32))}
    let reader=Self{lib,handle:h,execute:std::mem::transmute(execute),close:std::mem::transmute(close)};
    let module=include_bytes!("../assets/pawnio/IntelMSR.bin");let code=load(h,module.as_ptr(),module.len());if code<0{return Err(format!("Модуль IntelMSR: 0x{:08X}",code as u32))}Ok(reader)
 }}
 fn read(&self,register:u64)->Result<u64,String>{if !matches!(register,0x1A2|0x19C|0x1B1|0x606|0x611){return Err("Регистр не входит в список чтения Линии".into())}unsafe{let mut result=0;let mut count=0;let code=(self.execute)(self.handle,b"ioctl_read_msr\0".as_ptr(),&register,1,&mut result,1,&mut count);if code<0||count!=1{Err(format!("MSR 0x{register:X}: 0x{:08X}",code as u32))}else{Ok(result)}}}
}
struct Affinity(usize);
impl Affinity{fn set(bit:usize)->Option<Self>{let old=unsafe{SetThreadAffinityMask(GetCurrentThread(),bit)};if old==0{None}else{Some(Self(old))}}}
impl Drop for Affinity{fn drop(&mut self){unsafe{SetThreadAffinityMask(GetCurrentThread(),self.0);}}}
fn temperature(target:u64,status:u64)->Option<f64>{if status&(1<<31)==0{return None}let tj=((target>>16)&255)as i32;if !(40..=125).contains(&tj){return None}let degrees=tj-((status>>16)&127)as i32;if !(0..=125).contains(&degrees){None}else{Some(degrees as f64)}}
fn package_id()->u32{let root=std::arch::x86_64::__cpuid(0).eax;if root<0xB{return 0}let mut shift=0;let mut apic=0;for i in 0..8{let r=std::arch::x86_64::__cpuid_count(0xB,i);if r.ebx==0{break}shift=r.eax&31;apic=r.edx;}apic>>shift}
fn power(previous:u32,current:u32,unit:u64,seconds:f64)->Option<f64>{if !(0.1..=15.).contains(&seconds){return None}let joules=2f64.powi(-(((unit>>8)&31)as i32));let watts=current.wrapping_sub(previous)as f64*joules/seconds;(watts.is_finite()&&(0.0..=2000.).contains(&watts)).then_some(watts)}
static ENERGY:OnceLock<Mutex<BTreeMap<u32,(Instant,u32)>>>=OnceLock::new();
pub fn collect()->Result<Vec<Value>,String>{
    let root=std::arch::x86_64::__cpuid(0);if root.ebx!=0x756e6547||root.edx!=0x49656e69||root.ecx!=0x6c65746e{return Ok(vec![])}
    if root.eax<6||std::arch::x86_64::__cpuid(6).eax&1==0{return Ok(vec![])}
    if !crate::background::is_admin(){return Err("Температура Intel CPU: запустите Линию от администратора".into())}
    if unsafe{GetActiveProcessorGroupCount()}>1{return Err("Прямые датчики Intel CPU: поддержка нескольких групп процессоров ещё не реализована".into())}
    let reader=Reader::open()?;let mut mask=0;let mut system=0;if unsafe{GetProcessAffinityMask(GetCurrentProcess(),&mut mask,&mut system)}==0{return Err("Не удалось определить доступные логические CPU".into())}
    let mut out=vec![];let mut packages=std::collections::BTreeSet::new();let mut errors=vec![];
    let mut add=|id:String,name:String,value:f64,kind:&str|out.push(json!({"id":id,"name":name,"device":"Intel CPU","kind":kind,"value":value,"source":"Intel DTS / RAPL · PawnIO · только чтение"}));
    for i in 0..usize::BITS{if mask&(1usize<<i)==0{continue}let Some(_affinity)=Affinity::set(1usize<<i)else{continue};let target=match reader.read(0x1A2){Ok(v)=>v,Err(e)=>{errors.push(e);continue}};
        match reader.read(0x19C){Ok(status)=>if let Some(t)=temperature(target,status){add(format!("intel/cpu/{i}/temperature"),format!("Логический CPU {i}"),t,"Temperature")},Err(e)=>errors.push(e)}
        let package=package_id();if packages.insert(package){if std::arch::x86_64::__cpuid(6).eax&(1<<6)!=0{if let Ok(status)=reader.read(0x1B1){if let Some(t)=temperature(target,status){add(format!("intel/package/{package}/temperature"),format!("CPU Package {package}"),t,"Temperature");}add(format!("intel/package/{package}/thermal"),format!("Package {package} · термолимит (0/1)"),(status&1)as f64,"State");}}
            if let(Ok(unit),Ok(energy))=(reader.read(0x606),reader.read(0x611)){let now=Instant::now();if let Ok(mut map)=ENERGY.get_or_init(||Mutex::new(BTreeMap::new())).lock(){if let Some((before,raw))=map.insert(package,(now,energy as u32)){if let Some(w)=power(raw,energy as u32,unit,now.duration_since(before).as_secs_f64()){add(format!("intel/package/{package}/power"),format!("CPU Package {package}"),w,"Power");}}}}
        }
    }
    if out.is_empty(){Err(errors.first().cloned().unwrap_or_else(||"Intel DTS не предоставил достоверную температуру".into()))}else{Ok(out)}
}
#[cfg(test)]mod tests{use super::*;
#[test]fn validates_temperature(){assert_eq!(temperature(100<<16,(1<<31)|(35<<16)),Some(65.));assert_eq!(temperature(100<<16,35<<16),None);assert_eq!(temperature(0,1<<31),None);assert_eq!(temperature(100<<16,(1<<31)|(127<<16)),None);}
#[test]fn energy_wrap_and_stale(){assert_eq!(power(u32::MAX-9,10,0,1.),Some(20.));assert_eq!(power(0,100,0,16.),None);assert_eq!(power(0,100,0,0.),None);}
}
