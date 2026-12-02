//! Startup elevation and recoverable relaunch. The old window exits only after the elevated UI acknowledges readiness.
use eframe::egui::{self,Id,RichText};
use windows_sys::Win32::{Foundation::{CloseHandle,WAIT_OBJECT_0},System::{Com::CoCreateGuid,Threading::{CreateEventW,OpenEventW,SetEvent,WaitForSingleObject,EVENT_MODIFY_STATE}}};
#[derive(Clone,Default)]struct State{open:bool,asked:bool,busy:bool,ready:bool,error:String}
fn id()->Id{Id::new("admin-relaunch")}
pub fn request(ctx:&egui::Context){ctx.data_mut(|d|{let s=d.get_temp_mut_or_default::<State>(id());s.open=true;s.asked=true;});}
fn event_name(token:&str)->Option<Vec<u16>>{if token.len()!=32||!token.bytes().all(|c|c.is_ascii_hexdigit()){return None;}Some(format!("Local\\LineaAdminReady-{token}\0").encode_utf16().collect())}
struct Event(*mut std::ffi::c_void);
impl Drop for Event{fn drop(&mut self){unsafe{CloseHandle(self.0);}}}
fn signal(token:&str)->bool{let Some(name)=event_name(token)else{return false};unsafe{let h=OpenEventW(EVENT_MODIFY_STATE,0,name.as_ptr());if h.is_null(){return false;}let event=Event(h);SetEvent(event.0)!=0}}
pub fn acknowledge(ctx:&egui::Context){
 let key=id().with("ack");if !crate::background::is_admin()||ctx.data(|d|d.get_temp::<bool>(key)).unwrap_or(false){return;}
 ctx.data_mut(|d|d.insert_temp(key,true));let args:Vec<_>=std::env::args().collect();if let Some(pair)=args.windows(2).find(|a|a[0]=="--elevation-token"){signal(&pair[1]);}
}
pub fn launch(args:&str)->Result<(),String>{unsafe{
 let mut guid=std::mem::zeroed();if CoCreateGuid(&mut guid)<0{return Err("Не удалось подготовить перезапуск.".into());}
 let token=format!("{:08x}{:04x}{:04x}{}",guid.data1,guid.data2,guid.data3,guid.data4.iter().map(|b|format!("{b:02x}")).collect::<String>());
 let name=event_name(&token).unwrap();let h=CreateEventW(std::ptr::null(),1,0,name.as_ptr());if h.is_null(){return Err("Не удалось создать сигнал готовности.".into());}let event=Event(h);
 let exe=std::env::current_exe().map_err(|e|e.to_string())?;crate::background::elevated(&exe,&format!("{args} --elevation-token {token}"),false)?;
 if WaitForSingleObject(event.0,30000)!=WAIT_OBJECT_0{return Err("Новое окно не подтвердило готовность. Это окно оставлено открытым.".into());}Ok(())
}}
pub fn show(ctx:&egui::Context,needed:bool,args:&str,blocked:bool)->bool{
 let preview=std::env::args().any(|a|a=="--admin-modal-preview");
 let state=ctx.data_mut(|d|{let s=d.get_temp_mut_or_default::<State>(id());if (needed||preview)&&!s.asked&&!blocked&&(!crate::background::is_admin()||preview){s.open=true;s.asked=true;}s.clone()});
 if state.open{
  let modal=egui::Modal::new(id().with("dialog")).frame(egui::Frame::new().fill(egui::Color32::WHITE).corner_radius(16.).inner_margin(24.).stroke(egui::Stroke::new(1_f32,crate::LINE))).show(ctx,|ui|{
   ui.set_width(480.);ui.horizontal(|ui|{crate::widgets::icon(ui,crate::widgets::Icon::Shield,crate::BLUE);ui.label(crate::title("Права администратора",22.));});
   ui.add_space(8.);ui.label("Для чтения SMART, доступа к датчикам и системным настройкам Линии нужны права администратора.");
   ui.label(RichText::new("Нажмите «Да, перезапустить», затем подтвердите запрос Windows. Это окно закроется после готовности нового.").color(crate::MUTED));
   if blocked{ui.colored_label(crate::RED,"Сначала завершите текущую проверку или очистку. Результат теста сохранится.");}
   if state.busy{ui.horizontal(|ui|{ui.spinner();ui.label("Ожидаем подтверждения Windows и запуска…");});ctx.request_repaint_after(std::time::Duration::from_millis(100));}
   if !state.error.is_empty(){ui.add(egui::Label::new(RichText::new(&state.error).color(crate::RED)).wrap());}
   ui.add_space(10.);crate::widgets::control_row(ui,|ui|{
    if ui.add_enabled(!state.busy&&!blocked,crate::widgets::primary("Да, перезапустить")).clicked(){
     ctx.data_mut(|d|{let s=d.get_temp_mut_or_default::<State>(id());s.busy=true;s.error.clear();});let ctx=ctx.clone();let args=args.to_owned();
     std::thread::spawn(move||{let result=launch(&args);ctx.data_mut(|d|{let s=d.get_temp_mut_or_default::<State>(id());s.busy=false;match result{Ok(())=>{s.ready=true;s.open=false;},Err(e)=>s.error=e}});ctx.request_repaint();});
    }
    if ui.add_enabled(!state.busy,crate::widgets::button("Позже")).clicked(){ctx.data_mut(|d|d.get_temp_mut_or_default::<State>(id()).open=false);}
   });
  });
  if modal.should_close()&&!state.busy{ctx.data_mut(|d|d.get_temp_mut_or_default::<State>(id()).open=false);}
 }
 acknowledge(ctx);ctx.data(|d|d.get_temp::<State>(id()).is_some_and(|s|s.ready))
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn invalid_tokens_cannot_open_arbitrary_events(){assert!(event_name("../other").is_none());assert!(event_name(&"a".repeat(32)).is_some());assert!(event_name(&"g".repeat(32)).is_none());}
 #[test]fn readiness_event_requires_acknowledgement(){let token=format!("{:032x}",std::process::id());let name=event_name(&token).unwrap();unsafe{let event=Event(CreateEventW(std::ptr::null(),1,0,name.as_ptr()));assert!(!event.0.is_null());assert_ne!(WaitForSingleObject(event.0,0),WAIT_OBJECT_0);assert!(signal(&token));assert_eq!(WaitForSingleObject(event.0,0),WAIT_OBJECT_0);}}
}
