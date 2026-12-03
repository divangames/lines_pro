use crate::{disk,BLUE,MUTED,title};
use eframe::egui;
use serde::{Serialize,Deserialize};
use std::{path::PathBuf,time::{Duration,Instant,SystemTime,UNIX_EPOCH},sync::{Arc,atomic::{AtomicBool,Ordering},mpsc::{self,Receiver}}};
use tray_icon::{TrayIcon,TrayIconBuilder,Icon,menu::{Menu,MenuItem,MenuEvent,MenuId},TrayIconEvent};
use winreg::{RegKey,enums::*};
#[derive(Clone,Serialize,Deserialize)]
#[serde(default)]
struct Settings {monitor:bool,pause:bool,behavior_version:u32,tray:bool,low_space:bool,weekly:bool,threshold:u64,interval_minutes:u64,last_week:u64,last_notice:u64,snooze_until:u64}
impl Default for Settings{fn default()->Self{Self{monitor:false,pause:false,behavior_version:0,tray:true,low_space:false,weekly:false,threshold:10,interval_minutes:30,last_week:0,last_notice:0,snooze_until:0}}}
enum Wake{Menu(MenuId),Tray(TrayIconEvent)}
pub struct Background {wake:Option<Receiver<Wake>>,pub hidden:bool,pub protected:bool,settings:Settings,path:PathBuf,tray:Option<TrayIcon>,menu:Option<Menu>,pub menu_requested:bool,show_id:Option<MenuId>,scan_id:Option<MenuId>,pause_id:Option<MenuId>,quit_id:Option<MenuId>,last_check:Instant,pub notice:String,rx:Option<Receiver<u64>>,cancel:Arc<AtomicBool>,scan_start:Instant,pub startup:bool,pub quit:bool,save_error:String,notification:Option<Balloon>,pub opened:bool,action_rx:Option<Receiver<String>>}
fn now()->u64{SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()}
fn run_key()->std::io::Result<RegKey>{RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags("Software\\Microsoft\\Windows\\CurrentVersion\\Run",KEY_READ|KEY_WRITE)}
fn set_startup(enabled:bool)->Result<(),String>{let key=run_key().map_err(|e|e.to_string())?;if enabled{let exe=std::env::current_exe().map_err(|e|e.to_string())?;key.set_value("Linea",&format!("\"{}\" --background",exe.display())).map_err(|e|e.to_string())}else{match key.delete_value("Linea"){Ok(_)=>Ok(()),Err(e)if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.to_string())}}}
impl Background{
    pub fn new()->Self{let path=std::env::current_exe().unwrap_or_default().with_file_name("linea-settings.json");let mut settings:Settings=std::fs::read(&path).ok().and_then(|v|serde_json::from_slice(&v).ok()).unwrap_or_default();if settings.behavior_version<1{settings.tray=true;settings.behavior_version=1;}let startup=run_key().ok().and_then(|k|k.get_value::<String,_>("Linea").ok()).is_some();let mut b=Self{wake:None,hidden:false,protected:false,settings,path,tray:None,menu:None,menu_requested:false,show_id:None,scan_id:None,pause_id:None,quit_id:None,last_check:Instant::now(),notice:String::new(),rx:None,cancel:Arc::new(AtomicBool::new(false)),scan_start:Instant::now(),startup,quit:false,save_error:String::new(),notification:None,opened:false,action_rx:None};if b.settings.tray&&!cfg!(test){b.make_tray();}b}
    pub fn connect(&mut self,ctx:&egui::Context){let(tx,rx)=mpsc::channel();self.wake=Some(rx);let c=ctx.clone();let menu_tx=tx.clone();MenuEvent::set_event_handler(Some(move|e:MenuEvent|{let _=menu_tx.send(Wake::Menu(e.id));c.request_repaint();}));let c=ctx.clone();TrayIconEvent::set_event_handler(Some(move|e:TrayIconEvent|{let _=tx.send(Wake::Tray(e));c.request_repaint();}));}
    pub fn monitoring(&self)->bool{self.settings.monitor&&!self.settings.pause}
    pub fn paused(&self)->bool{self.settings.pause||self.protected}
    pub fn mark_hidden(&mut self,ctx:&egui::Context){self.hidden=true;ctx.data_mut(|d|d.insert_temp(egui::Id::new("linea-hidden"),true));}
    fn save(&mut self){match serde_json::to_vec_pretty(&self.settings).map_err(|e|e.to_string()).and_then(|v|std::fs::write(&self.path,v).map_err(|e|e.to_string())){Ok(_)=>self.save_error.clear(),Err(e)=>self.save_error=format!("Настройки не сохранены: {e}")}}
    fn make_tray(&mut self){if self.tray.is_some(){return}let menu=Menu::new();let show=MenuItem::new("Открыть // Линия",true,None);let scan=MenuItem::new("Проверить ПК",true,None);let pause=MenuItem::new("Приостановить / возобновить проверки",true,None);let quit=MenuItem::new("Выход",true,None);let _=menu.append_items(&[&show,&scan,&pause,&quit]);self.show_id=Some(show.id().clone());self.scan_id=Some(scan.id().clone());self.pause_id=Some(pause.id().clone());self.quit_id=Some(quit.id().clone());self.menu=Some(menu.clone());let rgba=crate::branding::pixels(32);if let Ok(icon)=Icon::from_rgba(rgba,32,32){match TrayIconBuilder::new().with_menu(Box::new(menu)).with_tooltip("// Линия — железо, драйверы и диски").with_icon(icon).build(){Ok(t)=>self.tray=Some(t),Err(e)=>self.notice=format!("Трей недоступен: {e}")}}}
    pub fn keep_in_tray(&self)->bool{self.settings.tray&&self.tray.is_some()}
    pub fn shutdown(&mut self){
        self.quit=true;self.cancel.store(true,Ordering::Relaxed);
        self.menu_requested=false;self.rx=None;
        self.notification=None;self.tray=None;self.menu=None;
    }
    pub fn prepare_monitor_probe(&mut self,paused:bool){self.settings.monitor=true;self.settings.pause=paused;self.settings.weekly=false;self.settings.low_space=false;self.settings.tray=true;self.make_tray();}
    pub fn prepare_exit_probe(&mut self){self.settings.tray=true;self.make_tray();}
    pub fn request_probe_exit(&mut self,ctx:&egui::Context){
        if let Some(id)=self.quit_id.clone(){self.menu_action(&id,ctx);}
    }
    fn menu_action(&mut self,id:&MenuId,ctx:&egui::Context)->bool{
        if Some(id)==self.quit_id.as_ref(){self.quit=true;self.cancel.store(true,Ordering::Relaxed);ctx.send_viewport_cmd(egui::ViewportCommand::Close);}
        else if Some(id)==self.show_id.as_ref()||Some(id)==self.scan_id.as_ref(){
            self.hidden=false;ctx.data_mut(|d|d.insert_temp(egui::Id::new("linea-hidden"),false));self.opened=true;ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            return Some(id)==self.scan_id.as_ref();
        }else if Some(id)==self.pause_id.as_ref(){self.settings.pause=!self.settings.pause;self.save();}
        false
    }
    pub fn show_menu(&mut self,frame:&eframe::Frame){
        if !std::mem::take(&mut self.menu_requested){return}
        use raw_window_handle::{HasWindowHandle,RawWindowHandle};
        use tray_icon::menu::ContextMenu;
        if let (Some(menu),Ok(handle))=(&self.menu,frame.window_handle()){
            if let RawWindowHandle::Win32(handle)=handle.as_raw(){unsafe{menu.show_context_menu_for_hwnd(handle.hwnd.get(),None);}}
        }
    }
    pub fn tick(&mut self,ctx:&egui::Context,busy:bool)->bool{
        if let Some(rx)=&self.action_rx{if let Ok(s)=rx.try_recv(){self.notice=s;self.action_rx=None;}} let mut rescan=false;while let Some(e)=self.wake.as_ref().and_then(|r|r.try_recv().ok()){match e{Wake::Menu(id)=>rescan|=self.menu_action(&id,ctx),Wake::Tray(e)=>{if matches!(e,TrayIconEvent::DoubleClick{..}){if let Some(id)=self.show_id.clone(){self.menu_action(&id,ctx);}}}}}self.hidden=ctx.data(|d|d.get_temp::<bool>(egui::Id::new("linea-hidden")).unwrap_or(self.hidden));if ctx.input(|i|i.viewport().minimized==Some(true))&&self.keep_in_tray(){self.mark_hidden(ctx);ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));}let busy=busy||self.paused();while let Ok(event)=MenuEvent::receiver().try_recv(){rescan|=self.menu_action(&event.id,ctx);if self.quit{break}}
        while let Ok(e)=TrayIconEvent::receiver().try_recv(){if matches!(e,TrayIconEvent::DoubleClick{..}){self.opened=true;ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));ctx.send_viewport_cmd(egui::ViewportCommand::Focus);}}
        if self.settings.tray||self.action_rx.is_some(){ctx.request_repaint_after(Duration::from_secs(5));}
        // Never start another scan or consume/save a late result after explicit Exit.
        if self.quit{return false}
        if ctx.input(|i|i.viewport().close_requested())&&self.keep_in_tray()&&!self.quit{self.mark_hidden(ctx);ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));}
        if let Some(rx)=&self.rx{if !idle_on_ac()||self.scan_start.elapsed()>Duration::from_secs(300)||busy{self.cancel.store(true,Ordering::Relaxed)}if let Ok(bytes)=rx.try_recv(){self.rx=None;if !self.cancel.load(Ordering::Relaxed){self.settings.last_week=now();if bytes>=1<<30{self.notify(format!("Кэши занимают {}. Откройте «Диски» для новой проверки.",disk::human(bytes)));}self.save();}}}
        if !busy&&self.settings.tray&&self.last_check.elapsed()>Duration::from_secs(self.settings.interval_minutes*60){self.last_check=Instant::now();if self.settings.low_space{let drive=std::env::var("SystemDrive").unwrap_or("C:".into());for(p,_,free)in disk::drives(){if p.starts_with(&drive)&&free<self.settings.threshold*(1<<30){self.notify(format!("На {} осталось {}. Проверьте раздел «Диски».",p,disk::human(free)));}}}}
        if !busy&&self.settings.tray&&self.settings.weekly&&self.rx.is_none()&&now().saturating_sub(self.settings.last_week)>=7*86400&&idle_on_ac(){let(tx,rx)=mpsc::channel();self.rx=Some(rx);self.cancel=Arc::new(AtomicBool::new(false));let c=self.cancel.clone();self.scan_start=Instant::now();std::thread::spawn(move||{crate::runtime_policy::background_priority();let s=disk::scan(c,|_|{},true);let _=tx.send(s.items.iter().map(|i|i.bytes).sum());});}
        rescan
    }
    fn notify(&mut self,text:String){if !notification_due(now(),self.settings.snooze_until,self.settings.last_notice){return}self.notice=text;if let Some(tray)=&self.tray{let _=tray.set_tooltip(Some(&format!("// Линия: {}",self.notice)));}self.notification=Balloon::show(&self.notice);if self.notification.is_some(){self.settings.last_notice=now();self.save();}else{self.notice="Windows не приняла уведомление. Проверьте настройки уведомлений.".into();}}
    pub fn preview_enabled(&mut self){self.settings.tray=true;self.settings.low_space=true;self.settings.weekly=false;}
    pub fn ui(&mut self,ui:&mut egui::Ui){
        use crate::widgets::{section,Icon};
        use egui::RichText; ui.spacing_mut().item_spacing.y=6.;
        ui.label(title("Настройки",26.0));
        ui.label(RichText::new("Запуск приложения, проверки и системные действия").color(MUTED));
        ui.add_space(14.);
        let mut changed=false;
        section(ui,Icon::Pc,"Запуск и трей",|ui|{
            if ui.add(crate::widgets::checkbox(&mut self.settings.tray,"Сворачивать и закрывать окно в трей")).changed(){changed=true;if self.settings.tray{self.make_tray()}else{if self.startup{match set_startup(false){Ok(_)=>{self.startup=false;self.notice="Автозапуск в трее тоже выключен.".into();},Err(e)=>{self.settings.tray=true;self.notice=format!("Не удалось отключить автозапуск: {e}");}}}if !self.settings.tray{self.tray=None;self.menu=None;self.cancel.store(true,Ordering::Relaxed);}}}
            if ui.add(crate::widgets::checkbox(&mut self.startup,"Запускать с Windows в трее")).changed(){match set_startup(self.startup){Ok(_)=>{if self.startup{self.settings.tray=true;self.make_tray();}changed=true},Err(e)=>{self.startup=!self.startup;self.notice=format!("Автозапуск не изменён: {e}")}}}
            crate::widgets::disclosure("Если перемещаете portable-папку").show(ui,|ui|{ui.label(RichText::new("Автозапуск привязан к текущему пути EXE. После перемещения папки выключите и включите его заново. Windows может отдельно запретить автозапуск.").small().color(MUTED));});
            if ui.add_enabled(self.keep_in_tray(),crate::widgets::button("Меню трея")).clicked(){self.menu_requested=true;}
            if self.settings.tray&&self.tray.is_none(){ui.label(egui::RichText::new("Меню трея недоступно: значок не создан.").small().color(MUTED));}
        });
        section(ui,Icon::Stress,"Сбор показателей",|ui|{
            changed|=ui.add(crate::widgets::checkbox(&mut self.settings.monitor,"Собирать показатели в фоне раз в 30 секунд")).changed();
            changed|=ui.add(crate::widgets::checkbox(&mut self.settings.pause,"Приостановить фоновые проверки")).changed();
            ui.label(RichText::new("Локальный журнал CPU и GPU — до 4 МБ. Автоматической отправки на сервер нет.").small().color(MUTED));
            ui.label(RichText::new("В игре на весь экран сбор приостанавливается. Для оконных игр используйте паузу в меню трея.").small().color(MUTED));
        });
        section(ui,Icon::Disk,"Фоновые проверки",|ui|{
            ui.label(RichText::new("Только анализ и напоминания — без автоматической очистки.").small().color(MUTED));
            if !self.settings.tray{ui.label(RichText::new("Для проверок включите «Сворачивать и закрывать окно в трей» выше.").small().color(MUTED));}

            ui.add_space(5.);
            ui.add_enabled_ui(self.settings.tray,|ui|{
                changed|=ui.add(crate::widgets::checkbox(&mut self.settings.low_space,"Предупреждать, когда на системном диске мало места")).changed();
                ui.add_enabled_ui(self.settings.low_space,|ui|{crate::widgets::control_row(ui,|ui|{
                    ui.add_space(24.);ui.label("Меньше");changed|=crate::widgets::field_scope(ui,|ui|ui.add(egui::DragValue::new(&mut self.settings.threshold).range(1..=500).suffix(" ГБ"))).inner.changed();
                    ui.add_space(12.);ui.label("Проверять раз в");
        crate::widgets::field_scope(ui,|ui|{crate::widgets::combo("background-interval").selected_text(format!("{} минут",self.settings.interval_minutes)).show_ui(ui,|ui|{changed|=ui.selectable_value(&mut self.settings.interval_minutes,30,"30 минут").changed();changed|=ui.selectable_value(&mut self.settings.interval_minutes,60,"60 минут").changed();});});
                });});
                if ui.add(crate::widgets::checkbox(&mut self.settings.weekly,"Проверять кэши раз в неделю, когда ПК простаивает")).changed(){changed=true;self.settings.last_week=now();}
            });
            ui.add_space(5.);
            ui.horizontal(|ui|{
                if ui.add(crate::widgets::button("Отложить напоминания на сутки")).clicked(){self.settings.snooze_until=now()+86400;changed=true;}
                if now()<self.settings.snooze_until{ui.label(RichText::new("Напоминания отложены").small().color(BLUE));}
            });
            crate::widgets::disclosure("Условия фоновой работы").show(ui,|ui|{ui.label(RichText::new("Еженедельная проверка начинается после 5 минут простоя, только при питании от сети. Длится не более 5 минут и прерывается при активности. Напоминания — не чаще раза в сутки, с учётом настроек Windows. Выход из приложения останавливает проверки.").small().color(MUTED));});
            if ui.add(crate::widgets::button("Проверить уведомление")).clicked(){self.notification=Balloon::show("Тестовое уведомление. Фоновые проверки только сообщают о результатах и ничего не удаляют.");self.notice=if self.notification.is_some(){"Тест передан Windows. Отображение зависит от настроек уведомлений."}else{"Windows не приняла тестовое уведомление."}.into();}
        });
        section(ui,Icon::Shield,"Системные действия",|ui|{
            ui.horizontal(|ui|{
                if ui.add_enabled(self.action_rx.is_none(),crate::widgets::button("Включить гибернацию…")).on_hover_text("Windows запросит права администратора (UAC)").clicked(){self.action_rx=Some(hibernate("on"));self.notice="Ожидаем подтверждения Windows…".into();}
                if !is_admin()&&ui.add_enabled(self.action_rx.is_none(),crate::widgets::button("Открыть от администратора…")).clicked(){self.action_rx=Some(elevate_app());self.notice="Ожидаем подтверждения Windows…".into();}
            });
            crate::widgets::disclosure("Когда это нужно").show(ui,|ui|{ui.label(RichText::new("Гибернацию можно вернуть здесь, а отключить с подтверждением — в разделе «Диски». Для очистки системных кэшей может понадобиться отдельная копия приложения с правами администратора. Windows запросит подтверждение UAC.").small().color(MUTED));});
        });
        if !self.notice.is_empty(){ui.colored_label(BLUE,&self.notice);}
        if let Some(n)=&self.notification{ui.label(egui::RichText::new(if n.shown(){"Windows подтвердила показ уведомления."}else{"Ожидаем подтверждения показа от Windows."}).small().color(MUTED));ui.ctx().request_repaint_after(Duration::from_millis(500));}
        if !self.save_error.is_empty(){ui.colored_label(crate::RED,&self.save_error);}
        if changed{self.save();}
    }
}
pub fn idle_on_ac()->bool{unsafe{let mut input=windows_sys::Win32::UI::Input::KeyboardAndMouse::LASTINPUTINFO{cbSize:std::mem::size_of::<windows_sys::Win32::UI::Input::KeyboardAndMouse::LASTINPUTINFO>() as u32,dwTime:0};if windows_sys::Win32::UI::Input::KeyboardAndMouse::GetLastInputInfo(&mut input)==0{return false}let idle=windows_sys::Win32::System::SystemInformation::GetTickCount().wrapping_sub(input.dwTime);let mut power:windows_sys::Win32::System::Power::SYSTEM_POWER_STATUS=std::mem::zeroed();windows_sys::Win32::System::Power::GetSystemPowerStatus(&mut power)!=0&&power.ACLineStatus==1&&idle>=300000}}
fn notification_due(time:u64,snooze:u64,last:u64)->bool{time>=snooze&&time.saturating_sub(last)>=86400}
fn elevate_app()->Receiver<String>{let(tx,rx)=mpsc::channel();std::thread::spawn(move||{
    let result=std::env::current_exe().map_err(|e|e.to_string()).and_then(|exe|elevated(&exe,"",false))
        .map(|_|"Копия с правами администратора запущена.".into()).unwrap_or_else(|e|e);
    let _=tx.send(result);
});rx}
pub fn hibernate(value:&str)->Receiver<String>{let(tx,rx)=mpsc::channel();let value=value.to_string();std::thread::spawn(move||{
    if !["on","off"].contains(&value.as_str()){let _=tx.send("Неизвестное действие".into());return}
    let result=std::env::var_os("SystemRoot").ok_or_else(||"SystemRoot отсутствует".to_string())
        .and_then(|root|elevated(&PathBuf::from(root).join("System32/powercfg.exe"),&format!("/hibernate {value}"),true))
        .map(|_|format!("Готово: гибернация {}",if value=="on"{"включена"}else{"отключена"})).unwrap_or_else(|e|e);
    let _=tx.send(result);
});rx}
pub(crate) fn elevated(exe:&std::path::Path,args:&str,wait:bool)->Result<(),String>{
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{Foundation::*,UI::{Shell::*,WindowsAndMessaging::{SW_HIDE,SW_SHOWNORMAL}},System::{Threading::*,Com::*}};
    let file:Vec<u16>=exe.as_os_str().encode_wide().chain(Some(0)).collect();
    let verb:Vec<u16>="runas\0".encode_utf16().collect();let args:Vec<u16>=args.encode_utf16().chain(Some(0)).collect();
    unsafe{
        let com=CoInitializeEx(std::ptr::null(),COINIT_APARTMENTTHREADED as u32);
        let result=(||{
            let mut info:SHELLEXECUTEINFOW=std::mem::zeroed();info.cbSize=std::mem::size_of_val(&info) as u32;
            info.fMask=SEE_MASK_NOCLOSEPROCESS|SEE_MASK_NOASYNC|SEE_MASK_FLAG_NO_UI;info.lpVerb=verb.as_ptr();info.lpFile=file.as_ptr();info.lpParameters=args.as_ptr();info.nShow=if wait{SW_HIDE}else{SW_SHOWNORMAL};
            if ShellExecuteExW(&mut info)==0{let code=GetLastError();return Err(if code==ERROR_CANCELLED{"Действие отменено в запросе Windows.".into()}else{format!("Не удалось выполнить действие: {}",std::io::Error::from_raw_os_error(code as i32))})}
            if info.hProcess.is_null(){return Err("Windows не вернула процесс; результат не подтверждён.".into())}
            let result=if wait{
                if WaitForSingleObject(info.hProcess,30000)!=WAIT_OBJECT_0{Err("Действие ещё выполняется; результат не подтверждён.".into())}
                else{let mut code=0;if GetExitCodeProcess(info.hProcess,&mut code)==0{Err("Не удалось прочитать результат действия.".into())}else if code!=0{Err(format!("Действие завершилось с кодом {code}."))}else{Ok(())}}
            }else{Ok(())};CloseHandle(info.hProcess);result
        })();if com>=0{CoUninitialize();}result
    }
}
pub fn is_admin()->bool{unsafe{windows_sys::Win32::UI::Shell::IsUserAnAdmin()!=0}}
struct Balloon(windows_sys::Win32::Foundation::HWND);
const BALLOON_MESSAGE:u32=windows_sys::Win32::UI::WindowsAndMessaging::WM_APP+177;
const SHOWN_PROPERTY:&[u16]=&[76,105,110,101,97,83,104,111,119,110,0];
unsafe extern "system" fn balloon_proc(hwnd:windows_sys::Win32::Foundation::HWND,msg:u32,w:usize,l:isize)->isize{
    use windows_sys::Win32::UI::{WindowsAndMessaging::*,Shell::NIN_BALLOONSHOW};
    if msg==BALLOON_MESSAGE && l as u32 & 0xffff==NIN_BALLOONSHOW{SetPropW(hwnd,SHOWN_PROPERTY.as_ptr(),1usize as _);}
    let previous=GetWindowLongPtrW(hwnd,GWLP_USERDATA);
    if previous!=0{CallWindowProcW(std::mem::transmute::<isize,WNDPROC>(previous),hwnd,msg,w,l)}else{DefWindowProcW(hwnd,msg,w,l)}
}
impl Balloon{fn shown(&self)->bool{unsafe{!windows_sys::Win32::UI::WindowsAndMessaging::GetPropW(self.0,SHOWN_PROPERTY.as_ptr()).is_null()}}}
impl Balloon{fn show(message:&str)->Option<Self>{use windows_sys::Win32::UI::{WindowsAndMessaging::*,Shell::*};unsafe{let class:Vec<u16>="STATIC\0".encode_utf16().collect();let hwnd=CreateWindowExW(0,class.as_ptr(),class.as_ptr(),0,0,0,0,0,std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null_mut(),std::ptr::null());if hwnd.is_null(){return None}let previous=GetWindowLongPtrW(hwnd,GWLP_WNDPROC);SetWindowLongPtrW(hwnd,GWLP_USERDATA,previous);SetWindowLongPtrW(hwnd,GWLP_WNDPROC,balloon_proc as *const () as isize);let mut n:NOTIFYICONDATAW=std::mem::zeroed();n.cbSize=std::mem::size_of::<NOTIFYICONDATAW>() as u32;n.hWnd=hwnd;n.uID=1;n.uFlags=NIF_ICON|NIF_INFO|NIF_TIP|NIF_MESSAGE;n.uCallbackMessage=BALLOON_MESSAGE;n.hIcon=LoadIconW(std::ptr::null_mut(),IDI_INFORMATION);for(dst,v)in n.szInfo.iter_mut().take(255).zip(message.encode_utf16()){*dst=v}for(dst,v)in n.szInfoTitle.iter_mut().zip("// Линия".encode_utf16()){*dst=v}for(dst,v)in n.szTip.iter_mut().zip("// Линия — напоминание".encode_utf16()){*dst=v}n.dwInfoFlags=NIIF_INFO;if Shell_NotifyIconW(NIM_ADD,&n)==0{DestroyWindow(hwnd);return None}Some(Self(hwnd))}}}
impl Drop for Balloon{fn drop(&mut self){unsafe{let mut n:windows_sys::Win32::UI::Shell::NOTIFYICONDATAW=std::mem::zeroed();n.cbSize=std::mem::size_of_val(&n) as u32;n.hWnd=self.0;n.uID=1;windows_sys::Win32::UI::Shell::Shell_NotifyIconW(windows_sys::Win32::UI::Shell::NIM_DELETE,&n);windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.0);}}}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn quit_does_not_process_late_background_result(){
        let ctx=egui::Context::default();let mut b=Background::new();
        b.path=std::env::temp_dir().join(format!("linea-quit-{}.json",std::process::id()));
        b.settings.last_week=123;b.quit=true;
        let(tx,rx)=mpsc::channel();b.rx=Some(rx);tx.send(5<<30).unwrap();
        let _=ctx.run(egui::RawInput::default(),|ctx|{assert!(!b.tick(ctx,false));});
        assert_eq!(b.settings.last_week,123);assert!(b.notification.is_none());assert!(!b.path.exists());
        b.shutdown();assert!(b.rx.is_none());assert!(b.cancel.load(Ordering::Relaxed));assert!(!b.keep_in_tray());
    }
    #[test]fn notification_pause_and_daily_limit(){
        assert!(!notification_due(100000,100001,0));
        assert!(!notification_due(100000,0,99999));
        assert!(notification_due(100000,100000,13600));
        assert!(!notification_due(100000,0,100001));
    }
    #[test]fn invalid_uac_action_never_runs_powercfg(){
        let result=hibernate("invalid").recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(result,"Неизвестное действие");
    }
    #[test]fn nonexistent_elevated_target_reports_failure(){
        let path=std::env::temp_dir().join(format!("linea-no-executable-{}.exe",std::process::id()));
        assert!(!path.exists());assert!(elevated(&path,"",false).is_err());
    }
    #[test]fn interrupted_weekly_result_never_sends_notification(){
        let ctx=egui::Context::default();let mut b=Background::new();
        b.settings.tray=false;b.settings.weekly=false;b.settings.last_week=123;
        b.path=std::env::temp_dir().join(format!("linea-no-save-{}.json",std::process::id()));
        assert!(!b.path.exists());let(tx,rx)=mpsc::channel();b.rx=Some(rx);b.cancel.store(true,Ordering::Relaxed);tx.send(5<<30).unwrap();
        let _=ctx.run(egui::RawInput::default(),|ctx|{b.tick(ctx,true);});
        assert!(b.rx.is_none());assert!(b.notification.is_none());assert_eq!(b.settings.last_week,123);assert!(!b.path.exists());
    }
    #[test]fn tray_open_scan_and_quit_commands(){
        let ctx=egui::Context::default();let mut b=Background::new();
        let show=MenuId::new("show-test");let scan=MenuId::new("scan-test");let quit=MenuId::new("quit-test");
        b.show_id=Some(show.clone());b.scan_id=Some(scan.clone());b.quit_id=Some(quit.clone());
        let output=ctx.run(egui::RawInput::default(),|ctx|{assert!(!b.menu_action(&show,ctx));});
        let commands=&output.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(b.opened);assert!(commands.iter().any(|c|matches!(c,egui::ViewportCommand::Minimized(false))));assert!(commands.iter().any(|c|matches!(c,egui::ViewportCommand::Visible(true))));
        let _=ctx.run(egui::RawInput::default(),|ctx|{assert!(b.menu_action(&scan,ctx));});
        let output=ctx.run(egui::RawInput::default(),|ctx|{assert!(!b.menu_action(&quit,ctx));});
        assert!(b.quit);assert!(b.cancel.load(Ordering::Relaxed));assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.iter().any(|c|matches!(c,egui::ViewportCommand::Close)));
    }
}

/// Explicit, bounded diagnostic: temporary settings, real low-space worker path,
/// native Shell delivery callback; never changes startup or deletes user data.
pub fn notification_probe(dir:&std::path::Path)->Result<(),String>{
    std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;
    let ctx=egui::Context::default();let mut b=Background::new();
    b.path=dir.join("probe-settings.json");b.settings=Settings{tray:true,low_space:true,threshold:500,interval_minutes:0,..Default::default()};b.make_tray();b.last_check=Instant::now()-Duration::from_secs(1);
    let _=ctx.run(egui::RawInput::default(),|ctx|{b.tick(ctx,false);});
    let queued=b.notification.is_some();let start=Instant::now();
    while start.elapsed()<Duration::from_secs(20)&&!b.notification.as_ref().is_some_and(Balloon::shown){
        unsafe{use windows_sys::Win32::UI::WindowsAndMessaging::*;let mut msg:MSG=std::mem::zeroed();while PeekMessageW(&mut msg,std::ptr::null_mut(),0,0,PM_REMOVE)!=0{TranslateMessage(&msg);DispatchMessageW(&msg);}}
        std::thread::sleep(Duration::from_millis(20));
    }
    let shown=b.notification.as_ref().is_some_and(Balloon::shown);let original=b.notice.clone();b.notify("Повторное уведомление".into());let daily_blocked=b.notice==original;
    b.settings.last_notice=0;b.settings.snooze_until=now()+86400;b.notify("Уведомление во время паузы".into());let pause_blocked=b.notice==original;
    let result=serde_json::json!({"admin":is_admin(),"nativeQueued":queued,"nativeShown":shown,"dailyBlocked":daily_blocked,"pauseBlocked":pause_blocked,"trayCreated":b.tray.is_some()});
    std::fs::write(dir.join("notification-result.json"),serde_json::to_vec_pretty(&result).unwrap()).map_err(|e|e.to_string())
}
