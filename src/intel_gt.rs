//! Read-only Intel GT temperature through an already-installed PawnIO driver.
//! Limited to the Raptor Lake/UHD 770 combination verified on this machine.
use std::{ffi::c_void, path::PathBuf, ptr::null_mut};
use serde_json::{Value,json};
use windows_sys::Win32::{Foundation::FreeLibrary,System::LibraryLoader::{LoadLibraryExW,GetProcAddress,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,LOAD_LIBRARY_SEARCH_SYSTEM32}};
const SOURCE:&str="Intel GT · MCHBAR / PawnIO";
type Handle=*mut c_void;
type Close=unsafe extern "system" fn(Handle)->i32;
struct Reader{lib:Handle,handle:Handle,close:Close}
impl Drop for Reader{fn drop(&mut self){unsafe{(self.close)(self.handle);FreeLibrary(self.lib);}}}
fn supported_signature(signature:u32)->bool{let family=((signature>>8)&15)+((signature>>20)&255);let model=((signature>>4)&15)|((signature>>12)&240);family==6&&model==0xB7}
fn supported_cpu()->bool{let vendor=std::arch::x86_64::__cpuid(0);vendor.ebx==0x756e6547&&vendor.edx==0x49656e69&&vendor.ecx==0x6c65746e&&supported_signature(std::arch::x86_64::__cpuid(1).eax)}
fn decode(raw:u64)->Option<f64>{// Upper bits are reserved; zero is the reset/unavailable value.
 if raw>0&&raw<=125{Some(raw as f64)}else{None}
}
fn read()->Result<f64,String>{unsafe{
 let key=winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).open_subkey_with_flags("SOFTWARE\\Microsoft\\Windows\\CurrentVersion",winreg::enums::KEY_READ|winreg::enums::KEY_WOW64_64KEY).map_err(|e|e.to_string())?;
 let program_files:String=key.get_value("ProgramFilesDir").map_err(|e|e.to_string())?;
 let path=PathBuf::from(program_files).join("PawnIO/PawnIOLib.dll");let wide:Vec<_>=path.to_string_lossy().encode_utf16().chain(Some(0)).collect();
 let lib=LoadLibraryExW(wide.as_ptr(),null_mut(),LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);if lib.is_null(){return Err("Установленная библиотека PawnIO недоступна".into());}
 let symbols=(GetProcAddress(lib,b"pawnio_open\0".as_ptr()),GetProcAddress(lib,b"pawnio_load\0".as_ptr()),GetProcAddress(lib,b"pawnio_execute\0".as_ptr()),GetProcAddress(lib,b"pawnio_close\0".as_ptr()));
 let(Some(open),Some(load),Some(execute),Some(close))=symbols else{FreeLibrary(lib);return Err("Неполный API PawnIO".into());};
 let open:unsafe extern "system" fn(*mut Handle)->i32=std::mem::transmute(open);
 let load:unsafe extern "system" fn(Handle,*const u8,usize)->i32=std::mem::transmute(load);
 let execute:unsafe extern "system" fn(Handle,*const u8,*const u64,usize,*mut u64,usize,*mut usize)->i32=std::mem::transmute(execute);
 let close:Close=std::mem::transmute(close);let mut h=null_mut();let code=open(&mut h);
 if code<0||h.is_null(){FreeLibrary(lib);return Err(format!("Открытие PawnIO: 0x{:08X}",code as u32));}
 let _reader=Reader{lib,handle:h,close};
 let portable=std::env::current_exe().map_err(|e|e.to_string())?.parent().ok_or("Нет каталога приложения")?.join("tools/pawnio/IntelMCHBAR.bin");
 let module=if portable.is_file(){portable}else{PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/pawnio/IntelMCHBAR.bin")};
 let blob=std::fs::read(module).map_err(|e|format!("Модуль IntelMCHBAR: {e}"))?;
 if blob.is_empty()||blob.len()>1_048_576{return Err("Некорректный модуль IntelMCHBAR".into());}
 // The driver validates the module signature. This module has no write entry points.
 let code=load(h,blob.as_ptr(),blob.len());if code<0{return Err(format!("Загрузка IntelMCHBAR: 0x{:08X}",code as u32));}
 let offset=0x5980u64;let mut raw=0u64;let mut count=0usize;
 let code=execute(h,b"ioctl_read_dword\0".as_ptr(),&offset,1,&mut raw,1,&mut count);
 if code<0||count!=1{return Err(format!("Чтение Intel GT: 0x{:08X}",code as u32));}
 decode(raw).ok_or_else(||format!("Intel GT: недоступное значение регистра 0x{raw:X}"))
}}
fn eligible(g:&Value)->bool{g["pciVendor"]==0x8086&&g["pciDevice"]==0xA780&&g["integrated"]==true}
pub fn sensor_ui(ui:&mut eframe::egui::Ui,g:&Value,_args:&str){
 use eframe::egui::RichText;
 if let Some(source)=g["temperatureSource"].as_str(){ui.label(RichText::new(format!("Температура: {source}")).small().color(crate::MUTED));}
 if let Some(warning)=g["sensorWarning"].as_str(){ui.add(eframe::egui::Label::new(RichText::new(warning).color(crate::RED)).wrap());}
 if g["temperatureAccess"]=="administrator"&&ui.add(crate::widgets::button("Включить датчик Intel")).clicked(){crate::elevation::request(ui.ctx());}
}

pub fn probe(path:&std::path::Path){
 let mut samples=vec![];
 for _ in 0..3{match crate::native_gpu::collect(){Ok(gpu)=>{if let Some(g)=gpu.iter().find(|g|eligible(g)){let name=g["name"].as_str().unwrap_or("");let t=g["temperature"].as_f64();samples.push(json!({"gpu":g,"thresholdBelowTriggered":t.map(|t|crate::native_gpu::thermal_stop(&gpu,name,true,t as f32-1.)),"thresholdAboveTriggered":t.map(|t|crate::native_gpu::thermal_stop(&gpu,name,true,t as f32+1.)),"staleTriggered":crate::native_gpu::thermal_stop(&gpu,name,false,1.)}));}else{samples.push(json!({"error":"Совместимый Intel GPU не обнаружен","gpu":gpu}));}},Err(e)=>samples.push(json!({"error":e}))}std::thread::sleep(std::time::Duration::from_millis(500));}
 let _=std::fs::write(path,serde_json::to_vec_pretty(&json!({"admin":crate::background::is_admin(),"cpuSupported":supported_cpu(),"samples":samples})).unwrap());
}
pub fn apply(gpu:&mut [Value]){
 if !supported_cpu()||gpu.iter().filter(|g|eligible(g)).count()!=1{return;}
 let g=gpu.iter_mut().find(|g|eligible(g)).unwrap();
 if g["temperature"].as_f64().and_then(crate::gpu_vendors::temperature).is_some(){return;}
 g["temperatureSourceAvailable"]=json!(SOURCE);
 if !crate::background::is_admin(){g["temperatureAccess"]=json!("administrator");g["sensorWarning"]=json!("Для температуры Intel GT и остановки по заданному °C откройте Линию от администратора. Пока доступен только аппаратный термосигнал.");return;}
 match read(){Ok(t)=>{g["temperature"]=json!(t);g["temperatureSource"]=json!(SOURCE);g["thermalProtectionSource"]=json!("Intel GT · заданный порог °C");g.as_object_mut().unwrap().remove("sensorWarning");},Err(e)=>{g["temperatureAccess"]=json!("unavailable");g["sensorWarning"]=json!(format!("{e}. Заданный порог °C недоступен; аппаратный термосигнал сохранён."));}}
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn validates_temperature_and_platform(){assert_eq!(decode(34),Some(34.));for raw in [0,126,255,0x10022,u64::MAX]{assert_eq!(decode(raw),None);}assert!(supported_signature(0xB0671));assert!(!supported_signature(0xA0671));assert!(!supported_signature(0x906E9));}
 #[test]fn only_the_verified_integrated_gpu_is_eligible(){assert!(eligible(&json!({"pciVendor":0x8086,"pciDevice":0xA780,"integrated":true})));assert!(!eligible(&json!({"pciVendor":0x8086,"pciDevice":0xA780,"integrated":false})));assert!(!eligible(&json!({"name":"Intel UHD 770"})));}
}
