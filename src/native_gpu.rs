//! Read-only NVML ABI. Loads the installed driver DLL by absolute trusted path.
//! No executables, scripts, services, downloads, or driver settings are used.
use eframe::egui;
use serde_json::{json,Value};
use std::{ffi::{c_void,CStr},sync::mpsc::{self,Receiver},time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
use windows_sys::Win32::{Foundation::{HMODULE,FreeLibrary},System::LibraryLoader::{LoadLibraryExW,GetProcAddress,LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,LOAD_LIBRARY_SEARCH_SYSTEM32}};
type Device=*mut c_void;
type Status=u32;
#[repr(C)]#[derive(Default)]struct Memory{total:u64,free:u64,used:u64}
#[repr(C)]#[derive(Default)]struct Utilization{gpu:u32,memory:u32}
struct Api(HMODULE);
impl Drop for Api{fn drop(&mut self){unsafe{if let Some(shutdown)=self.symbol::<unsafe extern "C" fn()->Status>(b"nvmlShutdown\0"){shutdown();}FreeLibrary(self.0);}}}
impl Api{
 unsafe fn symbol<T:Copy>(&self,name:&[u8])->Option<T>{let address=GetProcAddress(self.0,name.as_ptr())?;Some(std::mem::transmute_copy(&address))}
 unsafe fn number(&self,device:Device,name:&[u8])->Option<u32>{let f=self.symbol::<unsafe extern "C" fn(Device,*mut u32)->Status>(name)?;let mut v=0;(f(device,&mut v)==0).then_some(v)}
 unsafe fn option(&self,device:Device,name:&[u8],kind:u32)->Option<u32>{let f=self.symbol::<unsafe extern "C" fn(Device,u32,*mut u32)->Status>(name)?;let mut v=0;(f(device,kind,&mut v)==0).then_some(v)}
 unsafe fn text(&self,device:Device,name:&[u8])->Option<String>{let f=self.symbol::<unsafe extern "C" fn(Device,*mut i8,u32)->Status>(name)?;let mut buf=[0i8;128];if f(device,buf.as_mut_ptr(),128)!=0{return None};buf[127]=0;Some(CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned())}
}
fn nvidia()->Result<Vec<Value>,String>{unsafe{
 let system=std::env::var_os("SystemRoot").ok_or("Не найден каталог Windows")?;
 let paths=[std::path::PathBuf::from(system).join("System32/nvml.dll"),std::path::PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default()).join("NVIDIA Corporation/NVSMI/nvml.dll")];
 let mut module=std::ptr::null_mut();
 for path in paths{if path.is_absolute()&&path.is_file(){let wide:Vec<_>=path.to_string_lossy().encode_utf16().chain(Some(0)).collect();module=LoadLibraryExW(wide.as_ptr(),std::ptr::null_mut(),LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR|LOAD_LIBRARY_SEARCH_SYSTEM32);if !module.is_null(){break;}}}
 if module.is_null(){return Err("Датчики NVIDIA недоступны: библиотека NVML не установлена с драйвером. Нагрузка OpenGL доступна отдельно.".into());}
 let api=Api(module);
 let init=api.symbol::<unsafe extern "C" fn()->Status>(b"nvmlInit_v2\0").ok_or("NVML: отсутствует инициализация")?;
 let status=init();if status!=0{return Err(format!("NVML: ошибка инициализации {status}"));}
 let count_fn=api.symbol::<unsafe extern "C" fn(*mut u32)->Status>(b"nvmlDeviceGetCount_v2\0").ok_or("NVML: нет списка устройств")?;
 let handle_fn=api.symbol::<unsafe extern "C" fn(u32,*mut Device)->Status>(b"nvmlDeviceGetHandleByIndex_v2\0").ok_or("NVML: нет доступа к устройству")?;
 let mut count=0;if count_fn(&mut count)!=0{return Err("NVML: не удалось перечислить GPU".into());}
 let mut driver=[0i8;128];let driver=api.symbol::<unsafe extern "C" fn(*mut i8,u32)->Status>(b"nvmlSystemGetDriverVersion\0").and_then(|f|{if f(driver.as_mut_ptr(),128)==0{Some(CStr::from_ptr(driver.as_ptr()).to_string_lossy().into_owned())}else{None}});
 let mut devices=vec![];
 for index in 0..count.min(32){let mut device=std::ptr::null_mut();if handle_fn(index,&mut device)!=0{continue;}
  let mut memory=Memory::default();let memory_ok=api.symbol::<unsafe extern "C" fn(Device,*mut Memory)->Status>(b"nvmlDeviceGetMemoryInfo\0").is_some_and(|f|f(device,&mut memory)==0);
  let mut usage=Utilization::default();let usage_ok=api.symbol::<unsafe extern "C" fn(Device,*mut Utilization)->Status>(b"nvmlDeviceGetUtilizationRates\0").is_some_and(|f|f(device,&mut usage)==0);
  let temp=api.option(device,b"nvmlDeviceGetTemperature\0",0);
  devices.push(json!({"index":index,"source":"NVML · напрямую из драйвера","name":api.text(device,b"nvmlDeviceGetName\0"),"uuid":api.text(device,b"nvmlDeviceGetUUID\0"),"driver":driver,"vbios":api.text(device,b"nvmlDeviceGetVbiosVersion\0"),"temperature":temp,"load":usage_ok.then_some(usage.gpu),"memoryLoad":usage_ok.then_some(usage.memory),"memoryTotal":memory_ok.then_some(memory.total/1048576),"memoryUsed":memory_ok.then_some(memory.used/1048576),"power":api.number(device,b"nvmlDeviceGetPowerUsage\0").map(|v|v as f64/1000.),"powerLimit":api.number(device,b"nvmlDeviceGetPowerManagementLimit\0").map(|v|v as f64/1000.),"fan":api.number(device,b"nvmlDeviceGetFanSpeed\0"),"coreClock":api.option(device,b"nvmlDeviceGetClockInfo\0",0),"memoryClock":api.option(device,b"nvmlDeviceGetClockInfo\0",2),"pcieGen":api.number(device,b"nvmlDeviceGetCurrPcieLinkGeneration\0"),"pcieWidth":api.number(device,b"nvmlDeviceGetCurrPcieLinkWidth\0"),"pstate":api.number(device,b"nvmlDeviceGetPerformanceState\0")}));
 }
 Ok(devices)
}}
#[derive(Default)]pub struct Sample{pub gpu:Vec<Value>,pub at:String}
pub struct Sensors{pub sample:Sample,rx:Option<Receiver<Result<Vec<Value>,String>>>,last:Instant,pub error:String,pub interval_ms:u64}
impl Default for Sensors{fn default()->Self{Self{sample:Sample::default(),rx:None,last:Instant::now()-Duration::from_secs(30),error:String::new(),interval_ms:1000}}}
impl Sensors{
 pub fn tick(&mut self,ctx:&egui::Context,active:bool){
  if let Some(rx)=&self.rx{if let Ok(result)=rx.try_recv(){self.rx=None;self.last=Instant::now();match result{Ok(gpu)=>{self.sample=Sample{gpu,at:SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis().to_string()};self.error.clear();},Err(e)=>{self.error=e;self.sample.gpu.clear();}}}}
  if active&&self.rx.is_none()&&self.last.elapsed()>Duration::from_millis(self.interval_ms.clamp(250,5000)){let(tx,rx)=mpsc::channel();self.rx=Some(rx);let ctx=ctx.clone();std::thread::spawn(move||{let _=tx.send(collect());ctx.request_repaint();});}
  if active{ctx.request_repaint_after(Duration::from_millis(100));}
 }
 pub fn status(&self,ui:&mut egui::Ui){ui.label(format!("NVIDIA / AMD / Intel · опрос {} мс",self.interval_ms));if !self.error.is_empty(){ui.colored_label(crate::RED,&self.error);}else if self.sample.gpu.is_empty(){ui.label("Считываем доступные датчики…");}}
}

// Sampling and CSV are independent of window repaint scheduling during a run.
#[derive(Default)]pub struct RunState{pub gpu:Vec<Value>,pub samples:Vec<Value>,pub seen:Option<Instant>,pub error:String}
pub struct RunMonitor{pub state:std::sync::Arc<std::sync::Mutex<RunState>>,cancel:std::sync::Arc<std::sync::atomic::AtomicBool>}
impl RunMonitor{
 pub fn start(name:String,interval:u64,csv:std::path::PathBuf,started:Instant)->Self{
  let state=std::sync::Arc::new(std::sync::Mutex::new(RunState::default()));let cancel=std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));let shared=state.clone();let stopped=cancel.clone();
  std::thread::spawn(move||{use std::sync::atomic::Ordering;while !stopped.load(Ordering::Acquire){
   let result=collect();if let Ok(mut s)=shared.lock(){if stopped.load(Ordering::Acquire){break;}match result{Ok(gpu)=>{s.error.clear();s.seen=Some(Instant::now());let matches:Vec<_>=gpu.iter().filter(|g|g["name"].as_str().is_some_and(|n|matches_renderer(&name,n))).collect();if matches.len()==1{let elapsed=started.elapsed().as_secs_f64();let g=matches[0];if !csv.as_os_str().is_empty(){if let Err(e)=crate::stress_features::log_csv(&csv,elapsed,g){s.error=format!("Ошибка записи CSV: {e}");}}s.samples.push(json!({"elapsed":elapsed,"gpu":g}));if s.samples.len()>3600{s.samples.remove(0);}}s.gpu=gpu;},Err(e)=>{s.error=e;s.gpu.clear();}}}
   let next=Instant::now()+Duration::from_millis(interval.clamp(250,5000));while !stopped.load(Ordering::Acquire)&&Instant::now()<next{std::thread::sleep(Duration::from_millis(25));}
  }});Self{state,cancel}
 }
 pub fn finish(&self)->(Vec<Value>,String){let s=self.state.lock();self.cancel.store(true,std::sync::atomic::Ordering::Release);s.map(|s|(s.samples.clone(),s.error.clone())).unwrap_or_default()}
}
impl Drop for RunMonitor{fn drop(&mut self){self.cancel.store(true,std::sync::atomic::Ordering::Release);}}

pub fn collect()->Result<Vec<Value>,String>{
 static LOCK:std::sync::Mutex<()>=std::sync::Mutex::new(());let _guard=LOCK.lock().map_err(|_|"Ошибка состояния датчиков")?;let mut all=vec![];
 for(vendor,result,source)in[("nvidia",nvidia(),"NVIDIA NVML"),("amd",crate::gpu_vendors::amd(),"AMD ADL"),("intel",crate::gpu_vendors::intel(),"Intel IGCL")]{match result{Ok(mut gpu) if !gpu.is_empty()=>all.append(&mut gpu),other=>{let reason=other.err().unwrap_or_else(||"API не перечислил адаптеры".into());for(name,_)in crate::gpu_vendors::registered(vendor){all.push(json!({"name":name,"source":source,"temperature":Value::Null,"sensorWarning":format!("{reason}. Температурная защита для этого GPU недоступна.")}));}}}}
 if all.iter().any(|g|g["temperature"].is_null()){if let Ok(samples)=crate::wddm_gpu::collect(){crate::wddm_gpu::merge(&mut all,&samples);}}
 crate::intel_gt::apply(&mut all);
 if all.is_empty(){Err("API драйверов NVIDIA, AMD и Intel не предоставили датчики GPU".into())}else{Ok(all)}
}
fn normalized(name:&str)->String{name.to_lowercase().replace("(r)","").replace("(tm)","").chars().filter(|c|c.is_ascii_alphanumeric()).collect()}
pub fn matches_renderer(renderer:&str,name:&str)->bool{let r=normalized(renderer);let n=normalized(name);!n.is_empty()&&r.contains(&n)}
pub fn selected_gpu<'a>(gpu:&'a [Value],renderer:&str)->Option<&'a Value>{let mut matches=gpu.iter().filter(|g|g["name"].as_str().is_some_and(|n|matches_renderer(renderer,n)));let first=matches.next()?;if matches.next().is_some(){None}else{Some(first)}}
pub fn thermal_stop(gpu:&[Value],renderer:&str,fresh:bool,limit:f32)->bool{fresh&&selected_gpu(gpu,renderer).is_some_and(|g|g["thermalThrottle"]==true||g["temperature"].as_f64().and_then(crate::gpu_vendors::temperature).is_some_and(|t|t>=limit as f64))}
#[cfg(test)]mod tests{use super::*;#[test]fn stress_thermal_guard_all_vendors(){for name in["AMD Radeon RX 7900 XTX","Intel(R) Arc(TM) A770 Graphics","NVIDIA GeForce RTX 5070 Ti"]{let samples=vec![json!({"name":name,"temperature":88})];assert!(thermal_stop(&samples,&format!("{name}/PCIe"),true,85.));assert!(!thermal_stop(&samples,name,false,85.));assert!(!thermal_stop(&samples,name,true,95.));let mut duplicates=samples.clone();duplicates.extend(samples);assert!(!thermal_stop(&duplicates,name,true,85.));}assert!(matches_renderer("Intel Arc A770 Graphics","Intel(R) Arc(TM) A770 Graphics"));assert!(!thermal_stop(&[json!({"name":"AMD Radeon","temperature":null})],"AMD Radeon",true,85.));assert!(!thermal_stop(&[json!({"name":"AMD Radeon","temperature":900})],"AMD Radeon",true,85.));}}

pub fn display(g:&Value,key:&str)->String{let v=&g[key];if v.is_f64(){v.as_f64().filter(|n|n.is_finite()).map(|n|format!("{n:.1}")).unwrap_or_else(||"—".into())}else{crate::val(g,key)}}

#[cfg(test)]mod thermal_signal_tests{use super::*;#[test]fn intel_hardware_thermal_signal(){let samples=vec![json!({"name":"Intel UHD 770","temperature":null,"thermalThrottle":true})];assert!(thermal_stop(&samples,"Intel UHD 770",true,85.));assert!(!thermal_stop(&samples,"Intel UHD 770",false,85.));assert!(!thermal_stop(&[json!({"name":"Intel UHD 770","temperature":null,"thermalThrottle":false})],"Intel UHD 770",true,85.));}}
