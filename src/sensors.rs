use crate::{backend::{Inventory,run_script},widgets::{self,Icon},val,title,MUTED,RED};
use eframe::egui::{self,RichText};
use serde::{Serialize,Deserialize};
use serde_json::Value;
use std::{sync::mpsc::{self,Receiver},time::{Instant,Duration}};
#[derive(Default,Clone,Serialize,Deserialize)]#[serde(default)]pub struct Sample{pub at:String,pub cpu:Vec<Value>,pub gpu:Vec<Value>,pub memory:Value,pub errors:Vec<String>,pub electrical:Vec<Value>,pub monitoring:Vec<Value>,pub power_plan:String,pub batteries:Vec<Value>,pub psus:Vec<String>}
pub fn collect()->Result<Sample,String>{let mut sample:Sample=serde_json::from_str(&run_script(include_str!("telemetry.ps1"),Duration::from_secs(20))?).map_err(|e|e.to_string())?;match crate::native_gpu::collect(){Ok(gpu)=>sample.gpu=gpu,Err(e)=>sample.errors.push(e)}match crate::cpu_msr::collect(){Ok(v)=>sample.monitoring.extend(v),Err(e)=>sample.errors.push(e)}Ok(sample)}
pub struct Sensors{pub gpu_live:crate::native_gpu::Sensors,pub cpu_live:crate::native_cpu::Cpu,pub sample:Sample,rx:Option<Receiver<Result<Sample,String>>>,last:Instant,error:String,pub gpu_index:usize}
impl Default for Sensors{fn default()->Self{Self{gpu_live:Default::default(),cpu_live:Default::default(),sample:Sample::default(),rx:None,last:Instant::now()-Duration::from_secs(30),error:String::new(),gpu_index:0}}}
pub fn number(v:&Value,key:&str)->Option<f32>{v[key].as_f64().map(|n|n as f32).or_else(||v[key].as_str()?.parse().ok()).filter(|n|n.is_finite())}
impl Sensors{
    pub fn tick(&mut self,ctx:&egui::Context,active:bool){
        if let Some(rx)=&self.rx{if let Ok(r)=rx.try_recv(){self.rx=None;self.last=Instant::now();match r{Ok(s)=>{self.sample=s;self.error.clear()},Err(e)=>self.error=e}}}
        if active&&self.rx.is_none()&&self.last.elapsed()>Duration::from_secs(10){let(tx,rx)=mpsc::channel();self.rx=Some(rx);let c=ctx.clone();std::thread::spawn(move||{let _=tx.send(collect());c.request_repaint();});}
        if active{ctx.request_repaint_after(Duration::from_millis(250));}
    }
    pub fn status(&self,ui:&mut egui::Ui){ui.horizontal(|ui|{if self.rx.is_some(){ui.spinner();}ui.label(RichText::new(if self.sample.at.is_empty(){"Считываем датчики…".into()}else{format!("Датчики · {} · обновление каждые 10 с",self.sample.at)}).small().color(MUTED));});if !self.error.is_empty(){ui.colored_label(RED,format!("Нет свежих данных: {}",self.error));}for e in &self.sample.errors{ui.colored_label(RED,e);}}
    pub fn cpu(&self,ui:&mut egui::Ui,inv:&Inventory){
        ui.label(title("Центральный процессор",26.));ui.label(RichText::new("Прямые счётчики Windows · обновление 500 мс").small().color(MUTED));ui.add_space(8.);
        for v in &inv.cpu{widgets::section(ui,Icon::Cpu,&val(v,"Name"),|ui|{
            ui.columns(2,|c|{widgets::row(&mut c[0],"Производитель",val(v,"Manufacturer"));widgets::row(&mut c[0],"Сокет",val(v,"SocketDesignation"));widgets::row(&mut c[0],"Ядра / потоки",format!("{} / {}",val(v,"NumberOfCores"),val(v,"NumberOfLogicalProcessors")));widgets::row(&mut c[0],"Разрядность",format!("{} бит",val(v,"AddressWidth")));widgets::row(&mut c[1],"L2 / L3",format!("{} / {} КБ",val(v,"L2CacheSize"),val(v,"L3CacheSize")));widgets::row(&mut c[1],"Revision",val(v,"Revision"));widgets::row(&mut c[1],"Виртуализация",val(v,"VirtualizationFirmwareEnabled"));widgets::row(&mut c[1],"Частота SMBIOS",format!("{} МГц",val(v,"MaxClockSpeed")));});
            ui.label(RichText::new(val(v,"Description")).small().color(MUTED));
        });}
        let native:Vec<_>=self.sample.monitoring.iter().filter(|v|v["id"].as_str().is_some_and(|id|id.starts_with("intel/"))).collect();
        if !native.is_empty(){ui.label(RichText::new("Температура и питание · Intel DTS / RAPL").color(MUTED));for v in native.iter().filter(|v|v["id"].as_str().unwrap_or("").contains("package")){widgets::row(ui,&val(v,"name"),format!("{} {}",val(v,"value"),match v["kind"].as_str(){Some("Temperature")=>"°C",Some("Power")=>"Вт",_=>""}));}egui::CollapsingHeader::new("Температуры логических ядер").show(ui,|ui|{for v in native.iter().filter(|v|v["id"].as_str().unwrap_or("").contains("/cpu/")){widgets::row(ui,&val(v,"name"),format!("{} °C",val(v,"value")));}});}
        self.status(ui);
        widgets::section(ui,Icon::Cpu,"Динамика загрузки",|ui|{self.cpu_live.overview(ui);ui.add_space(8.);widgets::row(ui,"Частота Windows",self.cpu_live.frequency.map(|v|format!("{v:.0} МГц")).unwrap_or_else(||"Недоступно".into()));ui.add_space(12.);self.cpu_live.thread_charts(ui);});
        widgets::section(ui,Icon::Board,"Возможности процессора",|ui|{widgets::row(ui,"Инструкции",features());widgets::row(ui,"Напряжение CPU","Стандартные счётчики Windows не предоставляют это значение");ui.label(RichText::new("SMBIOS и счётчики Windows. Частота здесь не заменяет измерение эффективной частоты каждого ядра. Параметры разгона не изменяются.").small().color(MUTED));});
    }
    pub fn gpu(&mut self,ui:&mut egui::Ui,inv:&Inventory){
        ui.label(title("Видеокарта",26.));self.gpu_live.status(ui);ui.add_space(8.);
        if inv.gpu.is_empty(){ui.label("Видеокарта не обнаружена.");return}
        self.gpu_index=self.gpu_index.min(inv.gpu.len()-1);
        ui.horizontal_wrapped(|ui|{for(i,g)in inv.gpu.iter().enumerate(){widgets::choice(ui,&mut self.gpu_index,i,val(g,"Name"));}});ui.add_space(8.);
        let v=&inv.gpu[self.gpu_index];let name=val(v,"Name");let fast=!self.gpu_live.sample.at.is_empty()||!self.gpu_live.error.is_empty();let gpu=if fast{&self.gpu_live.sample.gpu}else{&self.sample.gpu};let stamp=if fast{&self.gpu_live.sample.at}else{&self.sample.at};let live=gpu.iter().find(|g|val(g,"name")==name);
        widgets::section(ui,Icon::Gpu,&name,|ui|{ui.columns(2,|c|{widgets::row(&mut c[0],"Производитель",val(v,"AdapterCompatibility"));widgets::row(&mut c[0],"Процессор GPU",val(v,"VideoProcessor"));widgets::row(&mut c[0],"Драйвер Windows",val(v,"DriverVersion"));widgets::row(&mut c[0],"Видеорежим",val(v,"VideoModeDescription"));widgets::row(&mut c[1],"VBIOS",live.map(|g|val(g,"vbios")).unwrap_or_else(||"Недоступно".into()));widgets::row(&mut c[1],"Шина PCI",live.map(|g|val(g,"bus")).unwrap_or_else(||"Недоступно".into()));widgets::row(&mut c[1],"PCIe сейчас",live.map(|g|format!("Gen {} ×{}",val(g,"pcieGen"),val(g,"pcieWidth"))).unwrap_or_else(||"Недоступно".into()));widgets::row(&mut c[1],"Видеопамять",live.and_then(|g|number(g,"memoryTotal")).map(|n|format!("{:.2} ГБ",n/1024.)).unwrap_or_else(||"Недоступно".into()));});});
        widgets::section(ui,Icon::Gpu,"Датчики видеокарты",|ui|{
            let n=|key:&str|live.and_then(|v|number(v,key));
            ui.columns(2,|c|{widgets::meter(&mut c[0],("gpu-load",&name),"Загрузка GPU",n("load"),100.,"%");widgets::meter(&mut c[0],("gpu-memory",&name),"Занято видеопамяти",n("memoryUsed"),n("memoryTotal").unwrap_or(1.),"МБ");widgets::meter(&mut c[0],("gpu-fan",&name),"Вентилятор",n("fan"),100.,"%");widgets::meter(&mut c[1],("gpu-temp",&name),"Температура · шкала 0–110 °C",n("temperature"),110.,"°C");widgets::meter(&mut c[1],("gpu-power",&name),"Мощность / лимит",n("power"),n("powerLimit").unwrap_or(1.),"Вт");widgets::row(&mut c[1],"Лимит мощности",n("powerLimit").map(|n|format!("{n:.0} Вт")).unwrap_or_else(||"Недоступно".into()));});
            widgets::history_chart(ui,("gpu-history",&name),stamp,n("load"),n("temperature"));
            ui.separator();ui.columns(2,|c|{widgets::row(&mut c[0],"Частота ядра",n("coreClock").map(|n|format!("{n:.0} МГц")).unwrap_or_else(||"Недоступно".into()));widgets::row(&mut c[1],"Частота памяти",n("memoryClock").map(|n|format!("{n:.0} МГц")).unwrap_or_else(||"Недоступно".into()));});
            if let Some(g)=live{ui.label(RichText::new(format!("Источник: {}",crate::val(g,"source"))).small().color(MUTED));crate::intel_gt::sensor_ui(ui,g,"");}else{ui.label(RichText::new("Датчики этого адаптера пока недоступны.").small().color(MUTED));}
        });
    }
}
fn features()->String{let mut v=vec![];if std::is_x86_feature_detected!("sse2"){v.push("SSE2")}if std::is_x86_feature_detected!("sse4.2"){v.push("SSE4.2")}if std::is_x86_feature_detected!("avx"){v.push("AVX")}if std::is_x86_feature_detected!("avx2"){v.push("AVX2")}if std::is_x86_feature_detected!("fma"){v.push("FMA")}if std::is_x86_feature_detected!("aes"){v.push("AES")}v.join(" · ")}

