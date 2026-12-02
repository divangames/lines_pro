use std::{sync::mpsc::{self,Receiver},time::Duration,process::Command,os::windows::process::CommandExt};
use eframe::egui;
const TEMPLATE:&str="e9a42b02-d5df-448d-aa00-03f14749eb61";
const OWN:&str="42f65217-17b9-46de-a678-820cbb9fce70";
const BALANCED:&str="381b4222-f694-41f0-9685-ff5bb260df2e";
#[derive(Clone,serde::Deserialize)]
struct Plan {id:String,name:String,active:bool}
fn guid(g:&windows_sys::core::GUID)->String{format!("{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",g.data1,g.data2,g.data3,g.data4[0],g.data4[1],g.data4[2],g.data4[3],g.data4[4],g.data4[5],g.data4[6],g.data4[7])}
fn plans()->Result<Vec<Plan>,String>{
    use windows_sys::Win32::{System::Power::*,Foundation::LocalFree};
    unsafe {
        let mut active=std::ptr::null_mut();
        if PowerGetActiveScheme(std::ptr::null_mut(),&mut active)!=0||active.is_null(){return Err("Не удалось прочитать активную схему Windows.".into())}
        let active_id=guid(&*active);LocalFree(active as _);
        let mut result=Vec::new();
        for index in 0..1024 {
            let mut g:windows_sys::core::GUID=std::mem::zeroed();let mut size=std::mem::size_of_val(&g) as u32;
            let code=PowerEnumerate(std::ptr::null_mut(),std::ptr::null(),std::ptr::null(),ACCESS_SCHEME,index,&mut g as *mut _ as *mut u8,&mut size);
            if code==259{break}if code!=0{return Err(format!("Не удалось прочитать схемы Windows: {code}"))}
            let mut len=0;
            PowerReadFriendlyName(std::ptr::null_mut(),&g,std::ptr::null(),std::ptr::null(),std::ptr::null_mut(),&mut len);
            if len==0||len>65536{return Err("Не удалось прочитать название схемы.".into())}
            let mut name=vec![0u16;(len as usize+1)/2];
            if PowerReadFriendlyName(std::ptr::null_mut(),&g,std::ptr::null(),std::ptr::null(),name.as_mut_ptr() as *mut u8,&mut len)!=0{return Err("Не удалось прочитать название схемы.".into())}
            let id=guid(&g);let name=String::from_utf16_lossy(&name).trim_end_matches('\0').to_string();
            result.push(Plan{active:id==active_id,id,name});
        }
        if result.is_empty(){return Err("Windows не вернула доступные схемы питания.".into())}Ok(result)
    }
}
fn ultimate(p:&Plan)->bool{p.id==OWN||p.id==TEMPLATE||matches!(p.name.to_lowercase().as_str(),"максимальная производительность"|"ultimate performance")}
fn target(plans:&[Plan],mode:&str)->Result<(String,bool),String>{
    match mode {
        "ultimate"=>Ok(plans.iter().find(|p|p.active&&ultimate(p)).or_else(||plans.iter().find(|p|ultimate(p))).map(|p|(p.id.clone(),false)).unwrap_or((OWN.into(),true))),
        "balanced"=>if plans.iter().any(|p|p.id==BALANCED){Ok((BALANCED.into(),false))}else{Err("Сбалансированная схема отсутствует в Windows.".into())},
        _=>Err("Неизвестная схема питания.".into())
    }
}
fn powercfg(args:&[&str])->Result<(),String>{
    let root=std::env::var_os("SystemRoot").ok_or("SystemRoot отсутствует")?;
    let out=Command::new(std::path::PathBuf::from(root).join("System32/powercfg.exe")).args(args).creation_flags(0x08000000).output().map_err(|e|e.to_string())?;
    if out.status.success(){Ok(())}else{Err("Windows не разрешила применить схему питания.".into())}
}
// Runs only in the explicit, elevated helper mode; no caller-supplied command is executed.
pub fn apply(mode:&str)->Result<(),String>{
    let before=plans()?;let(id,create)=target(&before,mode)?;
    if before.iter().any(|p|p.id==id&&p.active){return Ok(())}
    if create{powercfg(&["/duplicatescheme",TEMPLATE,OWN])?;}
    powercfg(&["/setactive",&id])?;
    if plans()?.iter().any(|p|p.id==id&&p.active){Ok(())}else{Err("Windows не подтвердила переключение схемы.".into())}
}
#[derive(Default)]pub struct PowerPlan{rx:Option<Receiver<Result<Vec<Plan>,String>>>,data:Vec<Plan>,started:bool,notice:String}
impl PowerPlan{
    fn request(&mut self,mode:Option<&'static str>){
        let(tx,rx)=mpsc::channel();self.rx=Some(rx);self.started=true;
        self.notice=if mode.is_some(){"Ожидаем подтверждения Windows…"}else{"Читаем схемы питания…"}.into();
        std::thread::spawn(move||{let result=(||{
            if let Some(mode)=mode{
                if !matches!(mode,"ultimate"|"balanced"){return Err("Неизвестная схема питания.".into())}
                let exe=std::env::current_exe().map_err(|e|e.to_string())?;
                crate::background::elevated(&exe,&format!("--apply-power-plan {mode}"),true)?;
            }
            let p=plans()?;
            if let Some(mode)=mode{let(id,_)=target(&p,mode)?;if !p.iter().any(|p|p.id==id&&p.active){return Err("Windows не подтвердила переключение схемы.".into())}}
            Ok(p)
        })();let _=tx.send(result);});
    }
    pub fn ui(&mut self,ui:&mut egui::Ui){
        if !self.started{self.request(None)}
        if let Some(rx)=&self.rx{match rx.try_recv(){Ok(result)=>{self.rx=None;match result{Ok(p)=>{self.data=p;self.notice.clear()},Err(e)=>self.notice=e}},Err(mpsc::TryRecvError::Disconnected)=>{self.rx=None;self.notice="Проверка прервана. Повторите обновление.".into()},_=>{}}}
        if self.rx.is_some(){ui.ctx().request_repaint_after(Duration::from_millis(100));}
        if let Some(p)=self.data.iter().find(|p|p.active){crate::widgets::row(ui,"Активная схема",&p.name);}
        ui.label(egui::RichText::new("Максимальная производительность").strong());
        ui.label(egui::RichText::new("При включении добавим схему, если её нет в Windows. Расход энергии и нагрев могут увеличиться.").small().color(crate::MUTED));
        let active=self.data.iter().any(|p|p.active&&ultimate(p));let balanced=self.data.iter().any(|p|p.active&&p.id==BALANCED);
        crate::widgets::control_row(ui,|ui|{
            if ui.add_enabled(self.rx.is_none()&&!self.data.is_empty()&&!active,crate::widgets::button(if active{"Уже включена"}else{"Включить максимальную…"})).clicked(){self.request(Some("ultimate"));}
            if ui.add_enabled(self.rx.is_none()&&!self.data.is_empty()&&!balanced,crate::widgets::button("Сбалансированная…")).clicked(){self.request(Some("balanced"));}
            if ui.add_enabled(self.rx.is_none(),crate::widgets::button("Обновить статус")).clicked(){self.request(None);}
        });
        if !self.notice.is_empty(){ui.label(&self.notice);}
    }
}
#[cfg(test)]mod tests{
    use super::*;
    fn p(id:&str,name:&str,active:bool)->Plan{Plan{id:id.into(),name:name.into(),active}}
    #[test]fn reuses_existing_localized_scheme(){let ps=vec![p("custom","Максимальная производительность",true)];assert_eq!(target(&ps,"ultimate").unwrap(),("custom".into(),false));}
    #[test]fn creates_once_and_recognizes_renamed_owned_scheme(){assert_eq!(target(&[],"ultimate").unwrap(),(OWN.into(),true));assert_eq!(target(&[p(OWN,"Renamed",false)],"ultimate").unwrap(),(OWN.into(),false));}
    #[test]fn rejects_unknown_and_missing_balanced(){assert!(target(&[],"invalid").is_err());assert!(target(&[],"balanced").is_err());}
    #[test]fn high_performance_is_not_ultimate(){assert!(!ultimate(&p("other","Высокая производительность",true)));}
}

