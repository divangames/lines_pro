#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod loading_ui;
mod runtime_policy;
mod runtime_probe;
mod background_monitor;
mod startup_cache;
mod app_update;
mod app_update_job;
mod native_gpu;
mod intel_gt;
mod elevation;
mod chart;
mod stress_instance;
mod native_cpu;
mod cpu_times;
mod wddm_gpu;
mod gpu_vendors;
mod stress_report;
mod stress_features;
mod knowledge_ui;
mod stress;
mod stress_renderer;
mod cpu_stress;
mod backend;
mod disk;
mod disk_ui;
mod disk_health;
mod background;
mod branding;
mod widgets;
mod hardware_ui;
mod hardware_details;
mod system_details;
mod diagnostics;
mod monitoring_ui;
mod cpu_msr;
mod spd;
mod spd_bus;
mod reports;
mod sensors;
mod power_ui;
mod power_plan;
mod shutdown;
mod vendor;
mod drivers_ui;
mod window_bar;
mod window_shape;
mod memory_ui;
mod device_kind;
use backend::*;
use eframe::egui::{self, Color32, FontFamily, FontId, RichText, Vec2};
use std::{sync::mpsc::{self,Receiver,Sender}, time::Duration};
const INK:Color32=Color32::from_rgb(24,32,46);
const MUTED:Color32=Color32::from_rgb(98,107,124);
const BLUE:Color32=Color32::from_rgb(23,89,232);
const BG:Color32=Color32::from_rgb(245,246,248);
const LINE:Color32=Color32::from_rgb(220,224,232);
const GREEN:Color32=Color32::from_rgb(23,121,80);
const RED:Color32=Color32::from_rgb(191,51,69);
enum Event { Details(u64,Result<Vec<system_details::Section>,String>), Inventory(Result<Inventory,String>), Updates(Result<Updates,String>), Vendor(Result<Vec<vendor::Driver>,String>) }
struct App {
    runtime_probe:Option<runtime_probe::Probe>,guard:runtime_policy::Guard,monitor:background_monitor::Monitor,startup:bool,initial_scan_started:bool,details_pending:bool,details_loading:bool,inventory_epoch:u64,
    updater:app_update::Updater,
    stress_child:Option<std::process::Child>,
    exit_probe:Option<std::path::PathBuf>,power_plan:power_plan::PowerPlan, shape:window_shape::RoundedWindow, memory_ui:memory_ui::MemoryUi,driver_category:String,
    tx:Sender<Event>, rx:Receiver<Event>, inv:Option<Inventory>, updates:Option<Updates>,
    scanning:bool, checking:bool, error:String, message:String, tab:usize, filter:String, only_issues:bool, only_updates:bool,
    disk:disk_ui::DiskUi, background:background::Background,
    vendors:Vec<vendor::Driver>, vendor_checking:bool, vendor_error:String, sensors:sensors::Sensors,
    smoke:Option<std::path::PathBuf>, smoke_since:std::time::Instant,smoke_frames:usize, smoke_pending:bool,
}
fn title(text:impl Into<String>,size:f32)->RichText { RichText::new(text).font(FontId::new(size,FontFamily::Name("heading".into()))).color(INK) }
fn val(v:&serde_json::Value,key:&str)->String { match &v[key] { serde_json::Value::String(s)=>s.clone(),serde_json::Value::Null=>"—".into(),x=>x.to_string() } }
fn configure(ctx:&egui::Context) {
    let mut fonts=egui::FontDefinitions::default();
    fonts.font_data.insert("Onest".into(),egui::FontData::from_static(include_bytes!("../assets/Onest.ttf")).into());
    fonts.font_data.insert("Unbounded".into(),egui::FontData::from_static(include_bytes!("../assets/Unbounded.ttf")).into());
    fonts.font_data.insert("Brand".into(),egui::FontData::from_static(include_bytes!("../assets/Unbounded-650.ttf")).into());
    fonts.families.insert(FontFamily::Name("brand".into()),vec!["Brand".into()]);
    fonts.families.get_mut(&FontFamily::Proportional).unwrap().insert(0,"Onest".into());
    fonts.families.insert(FontFamily::Name("heading".into()),vec!["Unbounded".into(),"Onest".into()]);
    ctx.set_fonts(fonts);
    let mut s=(*ctx.style()).clone();
    s.visuals=egui::Visuals::light();
    s.visuals.override_text_color=Some(INK); s.visuals.panel_fill=BG;
    s.visuals.selection.bg_fill=Color32::from_rgb(222,233,255);
    s.visuals.selection.stroke=egui::Stroke::new(1.0_f32,BLUE);
    s.visuals.widgets.inactive.bg_fill=Color32::WHITE;
    s.visuals.widgets.inactive.weak_bg_fill=Color32::WHITE;
    s.visuals.widgets.inactive.bg_stroke=egui::Stroke::new(1.0_f32,LINE);
    s.visuals.widgets.hovered.bg_fill=Color32::from_rgb(233,239,253);
    s.visuals.widgets.hovered.weak_bg_fill=Color32::from_rgb(233,239,253);
    s.visuals.widgets.hovered.bg_stroke=egui::Stroke::new(1.0_f32,BLUE);
    s.visuals.widgets.active.bg_fill=Color32::from_rgb(222,233,255);
    for w in [&mut s.visuals.widgets.noninteractive,&mut s.visuals.widgets.inactive,&mut s.visuals.widgets.hovered,&mut s.visuals.widgets.active,&mut s.visuals.widgets.open] { w.corner_radius=12.into(); } s.spacing.icon_width=18.; s.spacing.icon_spacing=8.; s.spacing.item_spacing=Vec2::new(12.0,10.0); s.spacing.button_padding=Vec2::new(16.0,10.0);
    s.text_styles.insert(egui::TextStyle::Body,FontId::proportional(15.0));
    s.text_styles.insert(egui::TextStyle::Button,FontId::proportional(14.0));
    s.text_styles.insert(egui::TextStyle::Small,FontId::proportional(12.0));
    ctx.set_style(s);
}
impl App {
    fn new(ctx:&egui::Context)->Self {
        configure(ctx); let(tx,rx)=mpsc::channel();
        let mut a=Self{runtime_probe:None,guard:Default::default(),monitor:Default::default(),startup:true,initial_scan_started:false,details_pending:false,details_loading:false,inventory_epoch:0,updater:app_update::Updater::new(ctx),stress_child:None,exit_probe:None,power_plan:Default::default(),shape:Default::default(),memory_ui:Default::default(),driver_category:String::new(),tx,rx,inv:None,updates:None,scanning:false,checking:false,error:String::new(),message:String::new(),tab:0,filter:String::new(),only_issues:false,only_updates:false,disk:Default::default(),background:background::Background::new(),vendors:vec![],vendor_checking:false,vendor_error:String::new(),sensors:Default::default(),smoke:None,smoke_since:std::time::Instant::now(),smoke_frames:0,smoke_pending:false};
        a.background.connect(ctx);let args:Vec<String>=std::env::args().collect();
        if a.updater.is_probe(){a.startup=false;a.initial_scan_started=true;a.tab=6;a.inv=startup_cache::load();ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1060.,720.)));return a;}
        if let Some(pair)=args.windows(2).find(|a|a[0]=="--runtime-probe"){a.startup=false;a.initial_scan_started=true;a.background.prepare_monitor_probe(args.iter().any(|a|a=="--probe-paused"));a.background.mark_hidden(ctx);a.runtime_probe=Some(runtime_probe::Probe::new(pair[1].clone().into()));return a;}
        if let Some(pair)=args.windows(2).find(|a|a[0]=="--exit-probe"){a.exit_probe=Some(std::path::PathBuf::from(&pair[1]));a.background.prepare_exit_probe();return a;}
        if let Some(pair)=args.windows(2).find(|a|a[0]=="--ui-smoke"){
            a.startup=false;a.initial_scan_started=true;a.smoke=Some(std::path::PathBuf::from(&pair[1])); if args.iter().any(|a|a=="--smoke-details"){ctx.data_mut(|d|d.insert_temp(egui::Id::new("hardware-detailed"),true));} if args.iter().any(|a|a=="--smoke-topic"){ctx.data_mut(|d|d.insert_temp(egui::Id::new("knowledge-selected"),"games-crash-xmp".to_owned()));} if let Some(q)=args.windows(2).find(|a|a[0]=="--smoke-search"){ctx.data_mut(|d|d.insert_temp(egui::Id::new("knowledge-search"),q[1].clone()));}
            if let Some(input)=args.windows(2).find(|a|a[0]=="--snapshot"){if let Ok(bytes)=std::fs::read(&input[1]){if let Ok(v)=serde_json::from_slice::<serde_json::Value>(&bytes){a.inv=serde_json::from_value(v["inventory"].clone()).ok();a.updates=serde_json::from_value(v["driverCheck"].clone()).ok();}}}
            if let Some(input)=args.windows(2).find(|a|a[0]=="--disk-snapshot"){if let Ok(bytes)=std::fs::read(&input[1]){a.disk.scan=serde_json::from_slice(&bytes).ok();}}
            if let Some(input)=args.windows(2).find(|a|a[0]=="--sensor-snapshot"){if let Ok(bytes)=std::fs::read(&input[1]){a.sensors.sample=serde_json::from_slice(&bytes).unwrap_or_default();}}
            if let Some(input)=args.windows(2).find(|a|a[0]=="--vendor-snapshot"){if let Ok(bytes)=std::fs::read(&input[1]){a.vendors=serde_json::from_slice(&bytes).unwrap_or_default();}}
            if args.iter().any(|a|a=="--smoke-monitoring"){ctx.data_mut(|d|d.insert_temp(egui::Id::new("hardware-sensors"),true));}
            if args.iter().any(|a|a=="--smoke-updates"){a.show_driver_updates(ctx);}
            a.tab=args.windows(2).find(|a|a[0]=="--smoke-tab").and_then(|a|a[1].parse().ok()).unwrap_or(if a.only_updates{1}else{0});
            if let Some(group)=args.windows(2).find(|a|a[0]=="--detail-group"){let index=group[1].parse::<usize>().unwrap_or(0);let search=args.windows(2).find(|a|a[0]=="--detail-search").map(|a|a[1].clone()).unwrap_or_default();ctx.data_mut(|d|d.insert_temp(egui::Id::new("hardware-detail-state"),((index,0usize),search)));}
            if let Some(class)=args.windows(2).find(|a|a[0]=="--driver-class"){if let Some(inv)=&a.inv{if let Some(d)=inv.devices.iter().find(|d|d.class.eq_ignore_ascii_case(&class[1])){a.driver_category=device_kind::classify(d).name.to_owned();}}}
            a.memory_ui.selected=args.windows(2).find(|a|a[0]=="--memory-module").and_then(|a|a[1].parse().ok());
            a.disk.prepare_snapshot(args.windows(2).find(|a|a[0]=="--ui-disk-state").map(|a|a[1].as_str()).unwrap_or(""));
            if let Some(input)=args.windows(2).find(|a|a[0]=="--health-snapshot"){a.disk.load_health_snapshot(std::path::Path::new(&input[1]));}
            if let Some(input)=args.windows(2).find(|a|a[0]=="--ui-disk-drive"){a.disk.select_snapshot_drive(&input[1]);}
            if let Some(inv)=&a.inv{a.sensors.gpu_index=inv.gpu.iter().position(|g|val(g,"Name").contains("NVIDIA")).unwrap_or(0);}
            if args.iter().any(|a|a=="--smoke-settings-enabled"){a.background.preview_enabled();}
            if args.iter().any(|a|a=="--smoke-splash"){a.startup=true;a.inv=None;a.scanning=true;}
            if args.iter().any(|a|a=="--smoke-loading"){a.inv=None;a.scanning=true;a.checking=true;a.vendor_checking=true;}
            return a;
        }
        a.inv=startup_cache::load();a.startup=a.inv.is_none();if !a.startup{ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1060.,720.)));a.message="Показан сохранённый снимок; обновляем сведения в фоне".into();}
        if std::env::args().any(|s|s=="--background")&&a.background.keep_in_tray(){a.background.mark_hidden(ctx);return a}
        if args.iter().any(|s|s=="--intel-page"){a.tab=3;}
        if args.iter().any(|s|s=="--power"){a.tab=7;} if args.iter().any(|s|s=="--disks"){a.tab=5;return a;} a
    }
    fn show_driver_updates(&mut self,ctx:&egui::Context){
        self.tab=1;self.filter.clear();self.driver_category.clear();self.only_issues=false;self.only_updates=true;
        ctx.data_mut(|d|d.insert_temp(egui::Id::new(("scroll",1usize)),0_f32));
    }
    fn initial_scan(&mut self,ctx:&egui::Context){self.initial_scan_started=true;self.scanning=true;self.inventory_epoch+=1;let tx=self.tx.clone();let c=ctx.clone();std::thread::spawn(move||{runtime_policy::background_priority();let _=tx.send(Event::Inventory(inventory_quick()));c.request_repaint();});}
    fn scan(&mut self,ctx:&egui::Context) {
        if self.background.paused(){self.message="Проверки приостановлены: игра или ручная пауза".into();return}self.initial_scan_started=true;self.inventory_epoch+=1;self.details_pending=false;
        if self.scanning || self.checking || self.vendor_checking {return}
        self.vendor_checking=true;self.vendors.clear();self.vendor_error.clear();
        let tx=self.tx.clone();let c=ctx.clone();std::thread::spawn(move||{runtime_policy::background_priority();let _=tx.send(Event::Vendor(vendor::check()));c.request_repaint();});
        self.scanning=true; self.checking=true; self.inv=None; self.updates=None; self.error.clear(); self.message.clear();
        let tx=self.tx.clone();let c=ctx.clone();
        std::thread::spawn(move||{let _=tx.send(Event::Inventory(inventory()));c.request_repaint();});
        let tx=self.tx.clone();let c=ctx.clone();
        std::thread::spawn(move||{let _=tx.send(Event::Updates(updates()));c.request_repaint();});
    }
    fn hardware(&self,ui:&mut egui::Ui) {
        if let Some(inv)=&self.inv {hardware_ui::hardware(ui,inv,&self.sensors)}else{ui.label(if self.background.paused(){"Сбор сведений приостановлен. Снимите паузу в настройках."}else{"Собираем сведения об оборудовании…"});}
    }}
fn open(url:&str){use std::os::windows::process::CommandExt;let _=std::process::Command::new("explorer.exe").arg(url).creation_flags(0x08000000).spawn();}
impl eframe::App for App {
    fn on_exit(&mut self,_gl:Option<&eframe::glow::Context>){shutdown::arm();self.disk.cancel_for_exit();self.background.shutdown();}
    fn update(&mut self,ctx:&egui::Context,frame:&mut eframe::Frame) {
        elevation::acknowledge(ctx);app_update_job::acknowledge(ctx);
        if let Some(shape)=self.shape.update(frame){if let Some(dir)=&self.smoke{let _=std::fs::create_dir_all(dir);let _=std::fs::write(dir.join("window-region.json"),shape.to_string());}}
        if let Some(dir)=self.smoke.clone(){
            let images=ctx.input(|i|i.events.iter().filter_map(|e|if let egui::Event::Screenshot{image,..}=e{Some(image.clone())}else{None}).collect::<Vec<_>>());
            for image in images{let _=std::fs::create_dir_all(&dir);if let Ok(file)=std::fs::File::create(dir.join(format!("screen-{}.png",self.tab))){let mut encoder=png::Encoder::new(file,image.width() as u32,image.height() as u32);encoder.set_color(png::ColorType::Rgba);encoder.set_depth(png::BitDepth::Eight);if let Ok(mut writer)=encoder.write_header(){let data:Vec<u8>=image.pixels.iter().flat_map(|p|p.to_array()).collect();let _=writer.write_image_data(&data);}}
                self.tab+=1;self.smoke_since=std::time::Instant::now();self.smoke_pending=false;self.smoke_frames=0;if self.tab>=9||std::env::args().any(|a|a=="--smoke-tab"){self.background.quit=true;ctx.send_viewport_cmd(egui::ViewportCommand::Close);return}
            }
            self.smoke_frames+=1;if self.smoke_since.elapsed()>Duration::from_millis(std::env::args().collect::<Vec<_>>().windows(2).find(|a|a[0]=="--smoke-delay-ms").and_then(|a|a[1].parse().ok()).unwrap_or(if std::env::args().any(|a|a=="--smoke-live-sensors"){15000}else{650}))&&!self.smoke_pending{ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));self.smoke_pending=true;}ctx.request_repaint();
        }
        if self.exit_probe.is_some(){
            ctx.request_repaint_after(Duration::from_millis(100));
            if self.smoke_since.elapsed()>Duration::from_secs(2){
                let path=self.exit_probe.take().unwrap();
                let _=std::fs::create_dir_all(&path);
                let _=std::fs::write(path.join("started.json"),serde_json::json!({"pid":std::process::id(),"admin":background::is_admin(),"tray":self.background.keep_in_tray()}).to_string());
                self.background.request_probe_exit(ctx);
                shutdown::arm();
                if std::env::args().any(|a|a=="--exit-probe-stall"){std::thread::sleep(Duration::from_secs(60));}
            }
        }
        if self.runtime_probe.as_mut().is_some_and(|p|p.tick(ctx)){self.background.quit=true;}
        self.guard.refresh();self.background.protected=self.guard.protected;
        self.background.show_menu(frame);self.disk.poll();
        if self.background.tick(ctx,self.disk.busy||self.scanning||self.checking){self.scan(ctx);}
        runtime_policy::set_paused(self.background.paused());
        if self.background.quit||(ctx.input(|i|i.viewport().close_requested())&&!self.background.keep_in_tray()){shutdown::arm();self.disk.cancel_for_exit();self.background.shutdown();ctx.send_viewport_cmd(egui::ViewportCommand::Close);return;}
        if self.background.opened{self.background.opened=false;}
        let hidden=self.background.hidden||ctx.input(|i|i.viewport().minimized==Some(true));
        let active=runtime_policy::mode(hidden||ctx.input(|i|i.viewport().focused==Some(false)),self.background.monitoring(),self.background.paused())==runtime_policy::Mode::Active;
        self.monitor.tick(ctx,self.background.monitoring()&&(hidden||!ctx.input(|i|i.viewport().focused==Some(true))));
        if self.tab==2&&active{self.sensors.cpu_live.tick(ctx);}
        self.sensors.gpu_live.interval_ms=500;
        self.sensors.gpu_live.tick(ctx,active&&self.tab==3&&(self.smoke.is_none()||std::env::args().any(|a|a=="--smoke-live-sensors")));
        self.sensors.tick(ctx,active&&(self.smoke.is_none()||std::env::args().any(|a|a=="--smoke-live-sensors"))&&(self.tab==2||self.tab==4||self.tab==7||(self.tab==0&&ctx.data(|d|d.get_temp::<bool>(egui::Id::new("hardware-sensors")).unwrap_or(false)))));
        if self.exit_probe.is_none()&&self.smoke.is_none()&&!self.initial_scan_started&&active{self.initial_scan(ctx);}
        while let Ok(event)=self.rx.try_recv(){match event {
            Event::Inventory(r)=>{self.scanning=false;if self.startup{self.startup=false;ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1060.,720.)));}match r{Ok(v)=>{self.details_pending=v.details.is_empty();startup_cache::save(&v);self.sensors.gpu_index=v.gpu.iter().position(|g|val(g,"Name").contains(if std::env::args().any(|a|a=="--intel-page"){"Intel"}else{"NVIDIA"})).unwrap_or(0);self.inv=Some(v)},Err(e)=>{if self.background.paused(){self.initial_scan_started=false;}else{self.error=e;}}}},
            Event::Details(epoch,result)=>{self.details_loading=false;if epoch==self.inventory_epoch{match result{Ok(details)=>{if let Some(inv)=&mut self.inv{inv.details=details;startup_cache::save(inv);}},Err(_)=>self.details_pending=true}}},
            Event::Vendor(r)=>{self.vendor_checking=false;match r{Ok(v)=>self.vendors=v,Err(e)=>self.vendor_error=e}},
            Event::Updates(r)=>{self.checking=false;self.updates=Some(r.unwrap_or_else(|e|Updates{error:e,result_code:4,..Default::default()}));}
        }}
        if self.details_pending&&!self.details_loading&&!self.scanning&&!self.background.paused()&&(!hidden||background::idle_on_ac()){
            self.details_pending=false;self.details_loading=true;let tx=self.tx.clone();let c=ctx.clone();let epoch=self.inventory_epoch;let ddr5=self.inv.as_ref().is_some_and(|v|v.memory.iter().any(|m|m["SMBIOSMemoryType"].as_u64()==Some(34)));
            std::thread::spawn(move||{runtime_policy::background_priority();let mut details=system_details::collect();if ddr5&&!runtime_policy::cancelled(){details.push(spd::collect());}let result=if runtime_policy::cancelled(){Err("Пауза".into())}else{Ok(details)};let _=tx.send(Event::Details(epoch,result));c.request_repaint();});
        }
        if self.startup&&self.background.paused(){self.startup=false;self.message="Проверки приостановлены. Продолжить можно в настройках или меню трея.".into();ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(1060.,720.)));}
        let update_idle=(!self.startup||hidden)&&!self.scanning&&!self.checking&&!self.disk.busy&&!self.stress_child.as_mut().is_some_and(|c|matches!(c.try_wait(),Ok(None)));
        self.updater.background_tick(ctx,!self.background.paused()&&update_idle,update_idle);
        if self.updater.probe_tick(ctx){self.background.quit=true;shutdown::arm();ctx.send_viewport_cmd(egui::ViewportCommand::Close);return}
        if self.updater.show(ctx){shutdown::arm();self.background.quit=true;ctx.send_viewport_cmd(egui::ViewportCommand::Close);return}
        if hidden{if self.background.hidden&&!ctx.data(|d|d.get_temp::<bool>(egui::Id::new("hidden-applied")).unwrap_or(false)){ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));ctx.data_mut(|d|d.insert_temp(egui::Id::new("hidden-applied"),true));}ctx.request_repaint_after(Duration::from_secs(5));return}
        ctx.data_mut(|d|d.insert_temp(egui::Id::new("hidden-applied"),false));
        if self.startup{loading_ui::splash(ctx,if self.scanning{"Определяем процессор, память и устройства"}else{"Подготавливаем приложение"},self.background.keep_in_tray());return}
        if self.scanning||self.checking||self.vendor_checking{ctx.request_repaint_after(Duration::from_millis(250));}
        egui::TopBottomPanel::top("header").frame(egui::Frame::new().fill(BG).inner_margin(24.0)).show(ctx,|ui|{
            ui.horizontal(|ui|{
                let brand=ui.horizontal(|ui|{ui.scope(|ui|{ui.spacing_mut().item_spacing.x=8.0;ui.horizontal(|ui|{branding::mark(ui);ui.label(RichText::new("Линия").font(FontId::new(29.0,FontFamily::Name("brand".into()))).extra_letter_spacing(-1.305).color(INK));});});ui.add_space(14.0);ui.label(RichText::new("Железо и драйверы").color(MUTED));});
                let mut action_left=ui.max_rect().right();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    window_bar::controls(ui,self.background.keep_in_tray());
                    if widgets::settings_button(ui,self.tab==6).clicked(){self.tab=6;} if widgets::library_button(ui,self.tab==8).clicked(){self.tab=8;}
                    ui.add_enabled_ui(self.inv.is_some(),|ui|{ui.spacing_mut().interact_size.y=38.;egui::menu::menu_custom_button(ui,widgets::button("Сохранить отчёт"),|ui|{for label in ["TXT","HTML","CSV","XML","JSON"]{if ui.button(label).clicked(){if let Some(inv)=&self.inv{let result=match label{"TXT"=>hardware_ui::export_txt(inv,&self.vendors,&reports_dir()),"HTML"=>reports::save(inv,reports::Format::Html,&reports_dir()),"CSV"=>reports::save(inv,reports::Format::Csv,&reports_dir()),"XML"=>reports::save(inv,reports::Format::Xml,&reports_dir()),_=>export(inv,self.updates.as_ref(),&reports_dir())};match result{Ok(p)=>self.message=format!("Сохранено: {}",p.display()),Err(e)=>self.message=format!("Не удалось сохранить: {e}")}}ui.close_menu();}}});});
                    let check=ui.add_enabled(!self.scanning && !self.checking && !self.vendor_checking,crate::widgets::button(RichText::new("Проверить ПК").color(Color32::WHITE)).fill(BLUE));action_left=check.rect.left();if check.clicked(){self.scan(ctx);}
                });
                window_bar::drag_area(ui,egui::Rect::from_min_max(egui::pos2(brand.response.rect.right()+6.,brand.response.rect.top()),egui::pos2(action_left-6.,brand.response.rect.bottom())));
            });
            let top=ui.min_rect().top()-24.;window_bar::drag_area(ui,egui::Rect::from_min_max(egui::pos2(0.,top),egui::pos2(ui.max_rect().right()+24.,top+20.)));
            ui.add_space(18.0);
            ui.horizontal_wrapped(|ui|{for(i,(label,icon))in[("Оборудование",widgets::Icon::Pc),("Драйверы",widgets::Icon::Driver),("ЦПУ",widgets::Icon::Cpu),("Видеокарта",widgets::Icon::Gpu),("Память",widgets::Icon::Memory),("Диски",widgets::Icon::Disk),("Настройки",widgets::Icon::Settings),("Питание",widgets::Icon::Battery),("Библиотека",widgets::Icon::Folder)].iter().enumerate(){if i==6||i==8{continue}if widgets::tab(ui,*icon,label,self.tab==i).clicked(){self.tab=i;}} ui.add_enabled_ui(true,|ui|{if widgets::tab(ui,widgets::Icon::Stress,"Стресс-тест",false).on_hover_text("Открыть или показать окно тестов оборудования").clicked(){match std::env::current_exe().and_then(|exe|std::process::Command::new(exe).arg("--stress-window").spawn()){Ok(child)=>{self.stress_child=Some(child);self.message.clear();},Err(e)=>self.message=format!("Не удалось открыть стресс-тест: {e}")}}});});
        });
        egui::TopBottomPanel::bottom("footer").frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(24,12))).show(ctx,|ui|{
            if self.tab==5{self.disk.footer(ui);}
            if !self.message.is_empty(){ui.add(egui::Label::new(RichText::new(&self.message).small()).wrap());}
            ui.horizontal_wrapped(|ui|{
                self.updater.status_ui(ui);if self.background.paused(){ui.label(RichText::new("Пауза проверок · игра / тихий режим").small().color(MUTED));}if self.details_loading{ui.label(RichText::new("Подробные сведения в фоне…").small().color(MUTED));}
                if self.scanning || self.checking || self.vendor_checking {ui.add(egui::Spinner::new().size(16.));ui.label(RichText::new(if self.scanning{"Сбор оборудования…"}else if self.vendor_checking{"Проверка NVIDIA…"}else{"Проверка Windows Update…"}).size(13.));}
                else {ui.label(RichText::new(if self.inv.is_none(){"Сведения о ПК ещё не собраны"}else{"Оборудование собрано"}).size(13.).color(if self.inv.is_some(){GREEN}else{MUTED}));}
                if let Some(inv)=&self.inv{let missing=inv.devices.iter().filter(|d|d.code==28).count();ui.label(RichText::new(format!("{} устройств · {} без драйвера",inv.devices.len(),missing)).size(13.).color(MUTED));}
                if let Some(up)=&self.updates{if ui.link(RichText::new(format!("{} предложений обновления",up.updates.len())).size(13.)).on_hover_text("Показать все доступные обновления драйверов").clicked(){self.show_driver_updates(ctx);}}
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(24.0)).show(ctx,|ui|{
            if !self.error.is_empty(){ui.colored_label(RED,&self.error);}
            if self.inv.is_none()&&(self.tab<=4||self.tab==7){
                if self.scanning{loading_ui::show(ui,if self.checking{"Ищем обновления"}else if self.updates.as_ref().is_some_and(|u|u.complete()){"Проверено"}else{"Проверка не завершена"},if self.vendor_checking{"Сверяем версии"}else if self.vendor_error.is_empty(){"Проверено"}else{"Сервис недоступен"});}
                else if self.background.paused(){ui.label(title("Сбор сведений приостановлен",23.));ui.label("Снимите паузу в настройках или меню трея. После игры проверка продолжится автоматически.");}else{ui.label(title("Не удалось собрать сведения",23.));ui.label("Нажмите «Проверить ПК», чтобы повторить сбор оборудования.");}
                return;
            }
            let scroll=egui::ScrollArea::vertical().id_salt(self.tab).auto_shrink([false,false]).vertical_scroll_offset(if self.smoke.is_some(){std::env::args().collect::<Vec<_>>().windows(2).find(|a|a[0]=="--smoke-scroll").and_then(|a|a[1].parse().ok()).unwrap_or(0.)}else{ctx.data(|d|d.get_temp::<f32>(egui::Id::new(("scroll",self.tab))).unwrap_or(0.))}).show(ui,|ui|{match self.tab{0=>self.hardware(ui),1=>drivers_ui::show(self,ui),2=>{if let Some(inv)=&self.inv{self.sensors.cpu(ui,inv);}},3=>{if let Some(inv)=&self.inv{self.sensors.gpu(ui,inv);}},4=>{if let Some(inv)=&self.inv{self.memory_ui.show(ui,inv,&self.sensors.sample);}},5=>self.disk.ui(ui,ctx),8=>knowledge_ui::show(ui),7=>{if let Some(inv)=&self.inv{power_ui::show(ui,&self.sensors,inv,&mut self.power_plan);}},_=>{self.background.ui(ui);if !self.monitor.status.is_empty(){ui.label(&self.monitor.status);}self.updater.settings_ui(ui)}}});ctx.data_mut(|d|d.insert_temp(egui::Id::new(("scroll",self.tab)),scroll.state.offset.y));
        });
        let wants_intel=self.tab==3&&self.sensors.sample.gpu.iter().any(|g|g["temperatureAccess"]=="administrator");
        let child_running=self.stress_child.as_mut().is_some_and(|c|matches!(c.try_wait(),Ok(None)));
        if elevation::show(ctx,(wants_intel||!background::is_admin())&&self.smoke.is_none()&&!self.updater.is_probe(),if self.tab==5{"--disks"}else if self.tab==3{"--intel-page"}else{""},self.disk.busy||child_running){self.background.quit=true;ctx.send_viewport_cmd(egui::ViewportCommand::Close);}
    }
}
fn main()->eframe::Result<()> {
    let startup_args:Vec<String>=std::env::args().skip(1).collect();
    if let Some(pair)=startup_args.windows(2).find(|a|a[0]=="--update-policy-probe"){app_update::policy_probe(std::path::Path::new(&pair[1]));return Ok(())}
    let normal_start=startup_args.is_empty()||startup_args.iter().all(|a|["--disks","--power","--intel-page","--background","--stress-window"].contains(&a.as_str()));
    if normal_start&&!background::is_admin(){
        if elevation::launch(&startup_args.join(" ")).is_ok(){return Ok(())}
    }
    if let Some(file)=std::env::args().collect::<Vec<_>>().windows(2).find(|a|a[0]=="--disk-health").map(|a|a[1].clone()){
        match disk_health::collect(){Ok(data)=>{if std::fs::write(file,serde_json::to_vec_pretty(&data).unwrap()).is_err(){std::process::exit(1)}},Err(_)=>std::process::exit(1)}return Ok(());
    }
    if let Some(mode)=std::env::args().collect::<Vec<_>>().windows(2).find(|a|a[0]=="--apply-power-plan").map(|a|a[1].clone()){std::process::exit(if power_plan::apply(&mode).is_ok(){0}else{1});}
    let args:Vec<String>=std::env::args().collect(); if args.iter().any(|a|a=="--chart-preview"){return chart::preview();}
    if let Some(pair)=args.windows(2).find(|a|a[0]=="--intel-thermal-probe"){intel_gt::probe(std::path::Path::new(&pair[1]));return Ok(());}
    if let Some(pair)=args.windows(2).find(|a|a[0]=="--stress-export-txt"){let result=(||->Result<(),Box<dyn std::error::Error>>{let p=std::path::Path::new(&pair[1]);let v:serde_json::Value=serde_json::from_slice(&std::fs::read(p)?)?;std::fs::write(p.with_extension("txt"),stress_report::render(&v))?;Ok(())})();if result.is_err(){std::process::exit(1)}return Ok(());}
    if let Some(pair)=args.windows(2).find(|a|a[0]=="--cpu-counter-probe"){native_cpu::probe(std::path::Path::new(&pair[1]));return Ok(());}
    if let Some(pair)=args.windows(2).find(|a|a[0]=="--wddm-gpu-snapshot"){let data=match wddm_gpu::collect(){Ok(v)=>serde_json::json!({"gpu":v}),Err(e)=>serde_json::json!({"error":e})};let _=std::fs::write(&pair[1],data.to_string());return Ok(());}
    if let Some(pair)=args.windows(2).find(|a|a[0]=="--native-gpu-snapshot"){let data=match native_gpu::collect(){Ok(v)=>serde_json::json!({"gpu":v}),Err(e)=>serde_json::json!({"error":e})};let _=std::fs::write(&pair[1],data.to_string());return Ok(());}
    if let Some(pair)=args.windows(2).find(|a|a[0]=="--report-probe"){let result=(||->Result<(),String>{let data:serde_json::Value=serde_json::from_slice(&std::fs::read(&pair[1]).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;let inv:Inventory=serde_json::from_value(data["inventory"].clone()).map_err(|e|e.to_string())?;let dir=args.windows(2).find(|a|a[0]=="--output").map(|a|std::path::PathBuf::from(&a[1])).unwrap_or_else(reports_dir);for format in [reports::Format::Html,reports::Format::Csv,reports::Format::Xml]{reports::save(&inv,format,&dir)?;}Ok(())})();if result.is_err(){std::process::exit(1)}return Ok(());}
    if let Some(pair)=args.windows(2).find(|a|a[0]=="--cpu-msr-probe"){let mut samples=vec![];for _ in 0..3{samples.push(match cpu_msr::collect(){Ok(v)=>serde_json::json!({"readings":v}),Err(e)=>serde_json::json!({"error":e})});std::thread::sleep(Duration::from_millis(1100));}let _=std::fs::write(&pair[1],serde_json::to_vec_pretty(&samples).unwrap());return Ok(());}
    if let Some(pair)=args.windows(2).find(|a|a[0]=="--spd-probe"){let _=std::fs::write(&pair[1],serde_json::to_vec_pretty(&spd::collect()).unwrap());return Ok(());}
    if let Some(pair)=args.windows(2).find(|a|a[0]=="--benchmark-probe"){let result=diagnostics::benchmark(128,Duration::from_secs(1),&std::sync::atomic::AtomicBool::new(false));match result{Ok(v)=>{if std::fs::write(&pair[1],serde_json::to_vec_pretty(&v).unwrap()).is_err(){std::process::exit(1)}},Err(_)=>std::process::exit(1)}return Ok(());}
    if args.iter().any(|a|a=="--diagnostics-window"||a=="--diagnostics-smoke"){return diagnostics::run();}
    if args.iter().any(|a|a=="--stress-window"||a=="--stress-ui-smoke"||a=="--stress-preview"||a=="--gpu-benchmark"||a=="--gpu-burn-in"){return stress::run();}
    if let Some(pair)=args.windows(2).find(|a|a[0]=="--notification-probe"){if background::notification_probe(std::path::Path::new(&pair[1])).is_err(){std::process::exit(1)}return Ok(())}
    if args.iter().any(|a|a=="--sensors"||a=="--vendor-check"){
        let dir=args.windows(2).find(|a|a[0]=="--output").map(|a|std::path::PathBuf::from(&a[1])).unwrap_or_else(reports_dir);let _=std::fs::create_dir_all(&dir);
        let result=if args.iter().any(|a|a=="--sensors"){sensors::collect().map(|s|(dir.join("sensors.json"),serde_json::to_vec_pretty(&s).unwrap()))}else{vendor::check().map(|s|(dir.join("vendor.json"),serde_json::to_vec_pretty(&s).unwrap()))};
        match result{Ok((p,v))=>{let _=std::fs::write(p,v);},Err(e)=>{let _=std::fs::write(dir.join("error.txt"),e);std::process::exit(1);}}return Ok(());
    }
    if args.iter().any(|a|a=="--disk-scan"){
        let dir=args.windows(2).find(|a|a[0]=="--output").map(|a|std::path::PathBuf::from(&a[1])).unwrap_or_else(reports_dir);
        let cancel=std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));let timer=cancel.clone();std::thread::spawn(move||{std::thread::sleep(Duration::from_secs(300));timer.store(true,std::sync::atomic::Ordering::Relaxed);});
        let scan=disk::scan(cancel,|_|{},false);let _=std::fs::create_dir_all(&dir);if std::fs::write(dir.join("disk-scan.json"),serde_json::to_vec_pretty(&scan).unwrap_or_default()).is_err(){std::process::exit(1)}return Ok(());
    }
    if args.iter().any(|a|a=="--collect" || a=="--check") {
        let dir=args.windows(2).find(|a|a[0]=="--output").map(|a|std::path::PathBuf::from(&a[1])).unwrap_or_else(reports_dir);
        match inventory().and_then(|inv|{let up=if args.iter().any(|a|a=="--check"){Some(updates()?)}else{None};{hardware_ui::export_txt(&inv,&[],&dir)?;export(&inv,up.as_ref(),&dir)}}){Ok(_)=>{},Err(e)=>{let _=std::fs::create_dir_all(&dir);let _=std::fs::write(dir.join("linea-error.txt"),e);std::process::exit(1);}}
        return Ok(());
    }
    let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size(if args.iter().any(|a|a=="--ui-smoke")&&!args.iter().any(|a|a=="--smoke-splash"){[1060.0,720.0]}else{[680.,500.]}).with_decorations(false).with_resizable(false).with_maximize_button(false).with_icon(egui::IconData{rgba:branding::pixels(64),width:64,height:64}),..Default::default()};
    let result=eframe::run_native("// Линия — железо и драйверы",options,Box::new(|cc|Ok(Box::new(App::new(&cc.egui_ctx)))));
    shutdown::finish(if result.is_ok(){0}else{1})
}











