//! Read-only vendor ABIs. Definitions checked against the official AMD ADL and Intel IGCL headers.
use std::{ffi::c_void,mem::{size_of,zeroed},path::PathBuf,ptr::null_mut,collections::HashSet};
use serde_json::{Value,json};
use windows_sys::Win32::{Foundation::{HMODULE,FreeLibrary},System::LibraryLoader::{LoadLibraryExW,GetProcAddress,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,LOAD_LIBRARY_SEARCH_SYSTEM32}};
type Handle=*mut c_void;
struct Library(HMODULE);
impl Library{
 fn load(paths:Vec<PathBuf>)->Result<Self,String>{for p in paths{let Some(root)=std::env::var_os("SystemRoot").map(PathBuf::from)else{continue};let Ok(c)=p.canonicalize()else{continue};let Ok(r)=root.join("System32").canonicalize()else{continue};if !c.to_string_lossy().to_lowercase().starts_with(&(r.to_string_lossy().to_lowercase()+"\\")){continue;}let wide:Vec<_>=c.to_string_lossy().encode_utf16().chain(Some(0)).collect();let h=unsafe{LoadLibraryExW(wide.as_ptr(),null_mut(),LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32)};if !h.is_null(){return Ok(Self(h));}}Err("Библиотека API драйвера недоступна".into())}
 unsafe fn symbol<T:Copy>(&self,name:&[u8])->Option<T>{GetProcAddress(self.0,name.as_ptr()).map(|p|std::mem::transmute_copy(&p))}
 unsafe fn required<T:Copy>(&self,name:&[u8])->Result<T,String>{self.symbol(name).ok_or_else(||format!("API {} отсутствует",String::from_utf8_lossy(&name[..name.len()-1])))}
}
impl Drop for Library{fn drop(&mut self){unsafe{FreeLibrary(self.0);}}}
fn system(name:&str)->PathBuf{PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("System32").join(name)}
pub fn registered(vendor:&str)->Vec<(String,PathBuf)>{let mut out=vec![];let root=winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE);if let Ok(class)=root.open_subkey("SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}"){for key in class.enum_keys().filter_map(Result::ok){if key.len()!=4||!key.chars().all(|c|c.is_ascii_digit()){continue;}if let Ok(k)=class.open_subkey(key){let name=k.get_value::<String,_>("DriverDesc").unwrap_or_default();if !name.to_lowercase().contains(vendor){continue;}let paths=k.get_value::<Vec<String>,_>("OpenGLDriverName").unwrap_or_default();out.push((name,paths.first().map(PathBuf::from).and_then(|p|p.parent().map(PathBuf::from)).unwrap_or_default()));}}}out}
fn text(bytes:&[u8])->String{String::from_utf8_lossy(bytes.split(|b|*b==0).next().unwrap_or_default()).trim().to_owned()}
pub fn temperature(value:f64)->Option<f64>{(value.is_finite()&&(0.0..=150.0).contains(&value)).then_some(value)}
#[repr(C)]struct Adapter{size:i32,index:i32,udid:[u8;256],bus:i32,device:i32,function:i32,vendor:i32,name:[u8;256],display:[u8;256],present:i32,exist:i32,driver:[u8;256],driver_ext:[u8;256],pnp:[u8;256],os_index:i32}
#[repr(C)]struct PmLog{size:i32,sensors:[[i32;2];256]}
#[repr(C)]struct AdlTemp{size:i32,value:i32}
extern "C"{fn malloc(size:usize)->*mut c_void;}
unsafe extern "C" fn allocate(bytes:i32)->*mut c_void{if bytes>0{malloc(bytes as usize)}else{null_mut()}}
struct Adl{lib:Library,ctx:Handle}
impl Drop for Adl{fn drop(&mut self){unsafe{if let Some(f)=self.lib.symbol::<unsafe extern "C" fn(Handle)->i32>(b"ADL2_Main_Control_Destroy\0"){f(self.ctx);}}}}
pub fn amd()->Result<Vec<Value>,String>{unsafe{
 let lib=Library::load(vec![system("atiadlxx.dll")])?;let create=lib.required::<unsafe extern "C" fn(unsafe extern "C" fn(i32)->Handle,i32,*mut Handle)->i32>(b"ADL2_Main_Control_Create\0")?;let mut ctx=null_mut();let code=create(allocate,1,&mut ctx);if code!=0||ctx.is_null(){return Err(format!("ADL init: {code}"));}let api=Adl{lib,ctx};
 let count=api.lib.required::<unsafe extern "C" fn(Handle,*mut i32)->i32>(b"ADL2_Adapter_NumberOfAdapters_Get\0")?;let info=api.lib.required::<unsafe extern "C" fn(Handle,*mut Adapter,i32)->i32>(b"ADL2_Adapter_AdapterInfo_Get\0")?;let mut n=0;if count(ctx,&mut n)!=0||!(1..=64).contains(&n){return Err("ADL: нет адаптеров".into());}let mut adapters:Vec<Adapter>=(0..n).map(|_|{let mut a:Adapter=zeroed();a.size=size_of::<Adapter>()as i32;a}).collect();if info(ctx,adapters.as_mut_ptr(),(adapters.len()*size_of::<Adapter>())as i32)!=0{return Err("ADL: недоступны сведения GPU".into());}
 let mut seen=HashSet::new();let mut out=vec![];for a in adapters{if ![1002,0x1002].contains(&a.vendor)||a.present==0||!seen.insert((a.bus,a.device,a.function)){continue;}
 let mut pm:PmLog=zeroed();pm.size=size_of::<PmLog>()as i32;let ok=api.lib.symbol::<unsafe extern "C" fn(Handle,i32,*mut PmLog)->i32>(b"ADL2_New_QueryPMLogData_Get\0").is_some_and(|f|f(ctx,a.index,&mut pm)==0);let val=|i:usize|if ok&&pm.sensors[i][0]!=0&&pm.sensors[i][1]>=0{Some(pm.sensors[i][1]as f64)}else{None};
 let mut temp=val(8).and_then(temperature);if temp.is_none(){let mut t=AdlTemp{size:size_of::<AdlTemp>()as i32,value:0};if api.lib.symbol::<unsafe extern "C" fn(Handle,i32,i32,*mut AdlTemp)->i32>(b"ADL2_Overdrive5_Temperature_Get\0").is_some_and(|f|f(ctx,a.index,0,&mut t)==0){temp=temperature(t.value as f64/1000.);}}
 let mut g=json!({"name":text(&a.name),"source":"AMD ADL","temperature":temp,"hotspot":val(27).and_then(temperature),"memoryTemperature":val(9).and_then(temperature),"coreClock":val(1),"memoryClock":val(2),"load":val(19),"memoryLoad":val(20),"power":val(23),"fan":val(15),"fanRpm":val(14)});if temp.is_none(){g["sensorWarning"]=json!("Драйвер AMD не предоставил температуру GPU; температурная защита недоступна.");}out.push(g);
 }Ok(out)
}}
#[repr(C)]struct Init{size:u32,version:u8,app_version:u32,flags:u32,supported:u32,uid:[u32;4]}
#[repr(C)]struct Properties{size:u32,version:u8,id:Handle,id_size:u32,device_type:u32,functions:u32,driver:u64,firmware:[u64;3],vendor:u32,device:u32,revision:u32,eus:u32,subslices:u32,slices:u32,name:[u8;100],flags:u32,frequency:u32,subsystem:u16,subvendor:u16,bdf:[u8;3],xe_cores:u32,reserved:[u8;108]}
#[repr(C)]struct Temp{size:u32,version:u8,kind:u32,maximum:f64}
#[repr(C)]struct FreqProps{size:u32,version:u8,kind:u32,control:u8,min:f64,max:f64}
#[repr(C)]struct FreqState{size:u32,version:u8,voltage:f64,request:f64,tdp:f64,efficient:f64,actual:f64,reasons:u32}
#[repr(C)]struct MemState{size:u32,version:u8,free:u64,total:u64}
#[repr(C)]struct Item{supported:u8,units:u32,kind:u32,bits:u64}
impl Item{fn number(&self,unit:u32)->Option<f64>{if self.supported==0||self.units!=unit{return None;}let b=self.bits;let v=match self.kind{0=>(b as i8)as f64,1=>(b as u8)as f64,2=>(b as i16)as f64,3=>(b as u16)as f64,4=>(b as i32)as f64,5=>(b as u32)as f64,6=>(b as i64)as f64,7=>b as f64,8=>f32::from_bits(b as u32)as f64,9=>f64::from_bits(b),_=>return None};(v.is_finite()&&v>=0.).then_some(v)}}
#[repr(C)]struct Psu{supported:u8,kind:u32,energy:Item,voltage:Item}
#[repr(C)]struct Telemetry{size:u32,version:u8,gpu:[Item;8],limits:[u8;5],vram:[Item;7],vram_limits:[u8;5],card:Item,psu:[Psu;5],fans:[Item;5],extra:[Item;9]}
fn telemetry_values(g:&mut Value,t:&Telemetry,key:String){
 if let Some(temp)=t.gpu[4].number(5).and_then(temperature){g["temperature"]=json!(temp);g.as_object_mut().unwrap().remove("sensorWarning");}
 for(field,item,unit)in[("coreClock",&t.gpu[3],0),("memoryClock",&t.vram[2],0),("memoryTemperature",&t.vram[6],5),("fanRpm",&t.fans[0],9)]{if let Some(v)=item.number(unit){g[field]=json!(v);}}
 type Counter=(f64,Option<f64>,Option<f64>);static LAST:std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String,Counter>>>=std::sync::OnceLock::new();
 if let Some(now)=t.gpu[0].number(7){let energy=t.gpu[1].number(6);let activity=t.gpu[5].number(7);if let Ok(mut last)=LAST.get_or_init(Default::default).lock(){if let Some((before,old_energy,old_activity))=last.insert(key,(now,energy,activity)){let dt=now-before;if dt>0.&&dt<30.{if let(Some(a),Some(b))=(energy,old_energy){let watts=(a-b)/dt;if (0.0..=2000.0).contains(&watts){g["power"]=json!(watts);}}if let(Some(a),Some(b))=(activity,old_activity){let load=(a-b)/dt*100.;if (0.0..=100.0).contains(&load){g["load"]=json!(load);}}}}}}
}
struct Intel{lib:Library,ctx:Handle}
impl Drop for Intel{fn drop(&mut self){unsafe{if let Some(f)=self.lib.symbol::<unsafe extern "C" fn(Handle)->u32>(b"ctlClose\0"){f(self.ctx);}}}}
unsafe fn handles(lib:&Library,name:&[u8],parent:Handle)->Vec<Handle>{let Some(f)=lib.symbol::<unsafe extern "C" fn(Handle,*mut u32,*mut Handle)->u32>(name)else{return vec![]};let mut n=0;if f(parent,&mut n,null_mut())!=0||n==0||n>64{return vec![];}let mut out=vec![null_mut();n as usize];let capacity=n;if f(parent,&mut n,out.as_mut_ptr())!=0||n>capacity{return vec![];}out.truncate(n as usize);out.retain(|p|!p.is_null());out}
pub fn intel()->Result<Vec<Value>,String>{unsafe{
 let mut paths=vec![system("ControlLib.dll")];for(_,dir)in registered("intel"){paths.push(dir.join("ControlLib.dll"));}let lib=Library::load(paths)?;let init=lib.required::<unsafe extern "C" fn(*mut Init,*mut Handle)->u32>(b"ctlInit\0")?;let mut args:Init=zeroed();args.size=size_of::<Init>()as u32;args.app_version=1<<16;args.flags=1;let mut ctx=null_mut();let code=init(&mut args,&mut ctx);if code!=0||ctx.is_null(){return Err(format!("IGCL init: 0x{code:X}"));}let api=Intel{lib,ctx};let get=api.lib.required::<unsafe extern "C" fn(Handle,*mut Properties)->u32>(b"ctlGetDeviceProperties\0")?;let mut out=vec![];
 for dev in handles(&api.lib,b"ctlEnumerateDevices\0",ctx){let mut id=[0u8;8];let mut p:Properties=zeroed();p.size=size_of::<Properties>()as u32;p.id=id.as_mut_ptr().cast();p.id_size=8;if get(dev,&mut p)!=0||p.vendor!=0x8086{continue;}let mut g=json!({"name":text(&p.name),"source":"Intel IGCL","temperature":Value::Null,"pciVendor":p.vendor,"pciDevice":p.device,"integrated":p.flags&1!=0});let mut gpu_t:Option<f64>=None;let mut global_t:Option<f64>=None;
 for sensor in handles(&api.lib,b"ctlEnumTemperatureSensors\0",dev){let mut prop:Temp=zeroed();prop.size=size_of::<Temp>()as u32;let mut t=0.;let prop_ok=api.lib.symbol::<unsafe extern "C" fn(Handle,*mut Temp)->u32>(b"ctlTemperatureGetProperties\0").is_some_and(|f|f(sensor,&mut prop)==0);let state_ok=api.lib.symbol::<unsafe extern "C" fn(Handle,*mut f64)->u32>(b"ctlTemperatureGetState\0").is_some_and(|f|f(sensor,&mut t)==0);if prop_ok&&state_ok{if let Some(t)=temperature(t){match prop.kind{0=>global_t=Some(global_t.unwrap_or(t).max(t)),1=>gpu_t=Some(gpu_t.unwrap_or(t).max(t)),2=>g["memoryTemperature"]=json!(t),_=>{}}}}}
 let t=gpu_t.or(global_t);g["temperature"]=json!(t);if t.is_none(){g["sensorWarning"]=json!("Драйвер Intel не предоставил температуру GPU; температурная защита недоступна.");}
 for h in handles(&api.lib,b"ctlEnumFrequencyDomains\0",dev){let mut prop:FreqProps=zeroed();prop.size=size_of::<FreqProps>()as u32;let mut state:FreqState=zeroed();state.size=size_of::<FreqState>()as u32;if api.lib.symbol::<unsafe extern "C" fn(Handle,*mut FreqProps)->u32>(b"ctlFrequencyGetProperties\0").is_some_and(|f|f(h,&mut prop)==0)&&api.lib.symbol::<unsafe extern "C" fn(Handle,*mut FreqState)->u32>(b"ctlFrequencyGetState\0").is_some_and(|f|f(h,&mut state)==0)&&state.actual.is_finite()&&state.actual>=0.{if prop.kind==0{g["coreClock"]=json!(state.actual);g["thermalThrottle"]=json!(state.reasons&8!=0);g["thermalProtectionSource"]=json!("Intel IGCL · аппаратный термолимит");}else if prop.kind==1{g["memoryClock"]=json!(state.actual);}}}
 for h in handles(&api.lib,b"ctlEnumMemoryModules\0",dev){let mut state:MemState=zeroed();state.size=size_of::<MemState>()as u32;if api.lib.symbol::<unsafe extern "C" fn(Handle,*mut MemState)->u32>(b"ctlMemoryGetState\0").is_some_and(|f|f(h,&mut state)==0)&&state.total>=state.free{g["memoryTotal"]=json!(state.total/1048576);g["memoryUsed"]=json!((state.total-state.free)/1048576);break;}}
 if let Some(read)=api.lib.symbol::<unsafe extern "C" fn(Handle,*mut Telemetry)->u32>(b"ctlPowerTelemetryGet\0"){
 let mut attempts=vec![];
 for version in [1,0]{let mut telemetry:Telemetry=zeroed();telemetry.size=size_of::<Telemetry>()as u32;telemetry.version=version;let status=read(dev,&mut telemetry);attempts.push(json!({"version":version,"status":format!("0x{status:08X}"),"temperatureSupported":telemetry.gpu[4].supported!=0,"temperatureUnits":telemetry.gpu[4].units,"temperatureType":telemetry.gpu[4].kind}));if status==0{telemetry_values(&mut g,&telemetry,format!("{}:{id:?}",text(&p.name)));if g["temperature"].is_number(){g["temperatureSource"]=json!(format!("Intel IGCL · telemetry v{version}"));}break;}}
 g["telemetryAttempts"]=json!(attempts);
}
 if g["temperature"].is_null()&&g["thermalThrottle"].is_boolean(){g["sensorWarning"]=json!("Градусы недоступны. Работает остановка по аппаратному термолимиту Intel; заданный порог °C не применяется.");}
 out.push(g);
 }Ok(out)
}}
#[cfg(test)]mod tests{use super::*;#[test]fn vendor_abi_sizes(){assert_eq!(size_of::<Telemetry>(),1024);assert_eq!(size_of::<Item>(),24);assert_eq!(size_of::<Psu>(),56);assert_eq!(size_of::<Adapter>(),1572);assert_eq!(size_of::<PmLog>(),2052);assert_eq!(size_of::<Init>(),36);assert_eq!(size_of::<Properties>(),320);assert_eq!(std::mem::offset_of!(Properties,name),88);assert_eq!(size_of::<Temp>(),24);assert_eq!(size_of::<FreqState>(),56);assert_eq!(size_of::<MemState>(),24);}#[test]fn rejects_invalid_temperature(){assert_eq!(temperature(82.),Some(82.));assert!(temperature(f64::NAN).is_none());assert!(temperature(-1.).is_none());assert!(temperature(999.).is_none());}}
