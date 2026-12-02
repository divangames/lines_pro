use crate::{disk,widgets::{self,Icon},BLUE,MUTED,RED,GREEN,title,open};
use eframe::egui::{self,RichText};
use std::{path::PathBuf,sync::{mpsc::{self,Receiver,Sender},Arc,atomic::{AtomicBool,Ordering}}};
enum Message {Health(Result<Vec<crate::disk_health::Health>,String>),Progress(String),Cleaning(usize,usize,disk::CleanResult),Scan(disk::Scan),Clean(disk::CleanResult),Map(Vec<disk::MapEntry>,usize)}
pub struct DiskUi {health:Vec<crate::disk_health::Health>,health_loading:bool,health_finished:Option<std::time::Instant>,health_started:bool,health_error:String,selected_drive:Option<String>,tx:Sender<Message>,rx:Receiver<Message>,pub busy:bool,cancel:Arc<AtomicBool>,pub scan:Option<disk::Scan>,status:String,progress:f32,cleaned:Option<disk::CleanResult>,confirm:bool,recycle:bool,map:Vec<disk::MapEntry>,map_path:String,map_scanned:String,page:usize,action:Option<(String,String)>,drives:Vec<(String,u64,u64)>,action_rx:Option<Receiver<String>>}
impl Default for DiskUi{fn default()->Self{let(tx,rx)=mpsc::channel();Self{health:vec![],health_loading:false,health_finished:None,health_started:false,health_error:String::new(),selected_drive:None,tx,rx,busy:false,cancel:Arc::new(AtomicBool::new(false)),scan:None,status:"Сканирование ничего не удаляет.".into(),progress:0.,cleaned:None,confirm:false,recycle:true,map:vec![],map_path:"C:\\".into(),map_scanned:String::new(),page:0,action:None,drives:disk::drives(),action_rx:None}}}
impl DiskUi{
    pub fn select_snapshot_drive(&mut self,path:&str){if self.drives.iter().any(|d|d.0.eq_ignore_ascii_case(path)){self.selected_drive=Some(path.into());self.map_path=path.into();self.page=1;}}
    pub fn load_health_snapshot(&mut self,path:&std::path::Path){
        self.health_started=true;
        match std::fs::read(path).ok().and_then(|b|serde_json::from_slice(&b).ok()){Some(data)=>self.health=data,None=>self.health_error="Не удалось прочитать снимок диагностики.".into()}
    }
    fn refresh_health(&mut self,ctx:&egui::Context){
        if self.health_loading{return}self.health_loading=true;self.health_started=true;
        let(tx,ctx)=(self.tx.clone(),ctx.clone());
        std::thread::spawn(move||{let _=tx.send(Message::Health(crate::disk_health::collect()));ctx.request_repaint();});
    }
    fn drive_cards(&mut self,ui:&mut egui::Ui,ctx:&egui::Context){
        let loading=self.health_loading;
        if loading{ctx.request_repaint_after(std::time::Duration::from_millis(200));}
        if self.drives.is_empty(){ui.label("Доступные тома не найдены.");}
        ui.horizontal_wrapped(|ui|{for(path,total,free)in &self.drives{
            let h=self.health.iter().find(|h|h.path.eq_ignore_ascii_case(path));
            let selected=self.selected_drive.as_ref()==Some(path);
            let (rect,response)=ui.allocate_exact_size(egui::vec2(316.,210.),if self.busy{egui::Sense::hover()}else{egui::Sense::click()});
            response.widget_info(||egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel,!self.busy,selected,format!("Диск {path}: состояние и карта места")));
            let painter=ui.painter();
            painter.rect_filled(rect,12.,if selected{egui::Color32::from_rgb(222,233,255)}else if response.hovered()&&!self.busy{egui::Color32::from_rgb(233,239,253)}else{egui::Color32::WHITE});
            if selected||response.has_focus(){painter.rect_stroke(rect,12.,egui::Stroke::new(1_f32,BLUE),egui::StrokeKind::Inside);}
            let origin=rect.min+egui::vec2(16.,16.);
            let ratio=if *total>0{total.saturating_sub(*free) as f32/ *total as f32}else{0.};
            let center=origin+egui::vec2(38.,38.);
            painter.circle_stroke(center,32.,egui::Stroke::new(6_f32,crate::LINE));
            if ratio>0.{let points=(0..=80).map(|i|{let angle=-std::f32::consts::FRAC_PI_2+std::f32::consts::TAU*ratio*i as f32/80.;center+egui::vec2(angle.cos(),angle.sin())*32.}).collect();painter.add(egui::Shape::line(points,egui::Stroke::new(6_f32,widgets::load_color(ratio))));}
            painter.text(center-egui::vec2(0.,6.),egui::Align2::CENTER_CENTER,if *total>0{format!("{:.0}%",ratio*100.)}else{"—".into()},egui::FontId::proportional(19.),crate::INK);
            painter.text(center+egui::vec2(0.,15.),egui::Align2::CENTER_CENTER,"занято",egui::FontId::proportional(11.),MUTED);
            let text=|offset:egui::Vec2,value:String,size:f32,color:egui::Color32,width:f32|{
                let mut job=egui::text::LayoutJob::simple(value,egui::FontId::proportional(size),color,width);
                job.wrap.max_rows=1;job.wrap.break_anywhere=true;
                let galley=painter.layout_job(job);painter.galley(origin+offset,galley,color);
            };
            text(egui::vec2(92.,0.),path.clone(),19.,BLUE,190.);
            text(egui::vec2(92.,30.),h.map(|h|if h.name.is_empty(){"Без метки".into()}else{h.name.clone()}).unwrap_or_else(||"Локальный том".into()),14.,crate::INK,190.);
            text(egui::vec2(92.,55.),format!("Свободно {}",disk::human(*free)),13.,crate::INK,190.);
            text(egui::vec2(0.,88.),h.map(|h|if h.model.is_empty(){"Модель недоступна".into()}else{h.model.clone()}).unwrap_or_else(||if loading{"Читаем модель…".into()}else{"Модель недоступна".into()}),14.,crate::INK,284.);
            text(egui::vec2(0.,115.),format!("{} из {} занято",disk::human(total.saturating_sub(*free)),disk::human(*total)),12.,MUTED,284.);
            let status=h.map(|h|h.status()).unwrap_or(if loading{"Проверяем состояние…"}else{"Состояние недоступно"});
            let color=if status=="Исправен по Windows"||status=="SMART: без критических ошибок"{GREEN}else if status=="Состояние недоступно"||loading{MUTED}else{RED};
            text(egui::vec2(0.,145.),status.into(),13.,color,284.);
            text(egui::vec2(0.,168.),h.and_then(|h|h.hours).map(|v|format!("Наработка: {v} ч")).unwrap_or_else(||"Наработка: нет данных".into()),12.,MUTED,284.);
            if response.clicked()&&!self.busy{self.selected_drive=Some(path.clone());self.map_path=path.clone();self.page=1;}
            response.on_hover_cursor(if self.busy{egui::CursorIcon::Default}else{egui::CursorIcon::PointingHand}).on_hover_text(h.map(|h|format!("{}\n{}\nОткрыть состояние и карту места",h.name,h.model)).unwrap_or_else(||"Открыть состояние и карту места".into()));
        }});
        for h in self.health.iter().filter(|h|h.physical){
            let model=if h.model.trim().is_empty(){"Модель не определена"}else{&h.model};
            widgets::section(ui,Icon::Disk,&format!("Диск {} · {model}",h.number.map(|n|n.to_string()).unwrap_or_else(||"?".into())),|ui|{
                ui.horizontal_wrapped(|ui|{ui.colored_label(if h.size.unwrap_or(0)==0{RED}else{MUTED},h.status());ui.label(RichText::new(format!("{} · {}",h.interface,h.size.filter(|v|*v>0).map(disk::human).unwrap_or_else(||"Ёмкость недоступна".into()))).small().color(MUTED));});
                ui.add(egui::Label::new(&h.note).wrap());
            });
        }
        ui.horizontal(|ui|{if ui.add_enabled(!loading,widgets::button("Обновить состояние")).clicked(){self.drives=disk::drives();self.refresh_health(ctx);}if loading{ui.spinner();ui.label(RichText::new("Читаем диагностику Windows…").small().color(MUTED));}});
        if !crate::background::is_admin(){if ui.add(widgets::button("Открыть мониторинг от администратора")).clicked(){if let Ok(exe)=std::env::current_exe(){if let Err(e)=crate::background::elevated(&exe,"--disks",false){self.health_error=e;}}}}
        if let Some(h)=self.health.first(){ui.label(RichText::new(format!("Последняя проверка: {} · автообновление раз в минуту{}",h.checked_at,if loading{" · обновляется"}else{""})).small().color(MUTED));}
        if !self.health_error.is_empty(){ui.colored_label(MUTED,&self.health_error);}
        if let Some(path)=&self.selected_drive{
            let h=self.health.iter().find(|h|h.path.eq_ignore_ascii_case(path));
            widgets::section(ui,Icon::Disk,&format!("Состояние {path}"),|ui|{
                if let Some(h)=h{
                    ui.add(egui::Label::new(RichText::new(format!("{} · {}",if h.name.is_empty(){"Без метки"}else{&h.name},if h.model.is_empty(){"Модель недоступна"}else{&h.model})).strong()).wrap());
                    ui.label(h.status());
                    if !h.smart_error.is_empty(){
                        let (code,cause,access)=h.smart_diagnostic();
                        ui.colored_label(RED,code);ui.add(egui::Label::new(cause).wrap());
                        if access&&!crate::background::is_admin()&&ui.add(widgets::primary("Перезапустить от администратора")).clicked(){crate::elevation::request(ctx);}
                        widgets::disclosure("Технический ответ SMART").id_salt((path,"smart-error")).show(ui,|ui|{egui::ScrollArea::vertical().max_height(160.).show(ui,|ui|{ui.add(egui::Label::new(RichText::new(&h.smart_error).small().color(MUTED)).wrap());});});
                    }
                    if h.filesystem_health.is_some_and(|v|v>0){ui.colored_label(RED,format!("Windows Storage · код состояния {}",h.filesystem_health.unwrap()));ui.add(egui::Label::new("Windows сообщает о проблеме тома. Причина может быть в файловой системе или доступности устройства. Откройте свойства диска → Сервис → Проверка на наличие ошибок; Windows предложит исправление, если оно доступно. Сначала сохраните важные данные.").wrap());if ui.add(widgets::button("Проверить / исправить в Windows")).clicked(){if let Err(e)=crate::disk_health::open_properties(path){self.health_error=e;}}}
                    if h.io_events.unwrap_or(0)>0{ui.colored_label(RED,format!("Disk · коды {} · {} событий за 24 часа",if h.io_event_ids.is_empty(){"не сохранены".into()}else{h.io_event_ids.iter().map(|n|n.to_string()).collect::<Vec<_>>().join(", ")},h.io_events.unwrap()));ui.add(egui::Label::new("Возможны ошибки носителя, обмена, повторные операции или отключение диска. События не доказывают текущую поломку. Проверьте подробности журнала, кабель и питание; автоматическое исправление не определено.").wrap());if ui.add(widgets::button("Открыть журнал событий")).clicked(){open("eventvwr.msc");}}
                    let value=|v:Option<u64>,unit:&str|v.map(|v|format!("{v}{unit}")).unwrap_or_else(||"Нет данных".into());
                    ui.horizontal_wrapped(|ui|{ui.label(format!("Наработка: {}",value(h.hours," ч")));ui.label(format!("Температура: {}",h.temperature.filter(|v|*v>0).map(|v|format!("{v} °C")).unwrap_or_else(||"Нет данных".into())));ui.label(format!("Израсходовано ресурса: {}",value(h.wear.filter(|v|*v<=100),"%")));});
                    ui.horizontal_wrapped(|ui|{ui.label(format!("Неисправимые ошибки чтения: {}",value(h.read_errors,"")));ui.label(format!("записи: {}",value(h.write_errors,"")));});
                    ui.horizontal_wrapped(|ui|{ui.label(format!("CRC: {}",value(h.crc_errors,"")));ui.label(format!("Ошибки носителя: {}",value(h.media_errors,"")));ui.label(format!("События Disk / 24 ч: {}",value(h.io_events,"")));});
                    ui.horizontal_wrapped(|ui|{ui.label(format!("Включений: {}",value(h.power_cycles,"")));ui.label(format!("Аварийных отключений: {}",value(h.unsafe_shutdowns,"")));});
                    ui.horizontal_wrapped(|ui|{ui.label(format!("Прочитано: {}",h.read_bytes.map(disk::human).unwrap_or_else(||"Нет данных".into())));ui.label(format!("Записано: {}",h.written_bytes.map(disk::human).unwrap_or_else(||"Нет данных".into())));});
                    ui.label(format!("Файловая система: {} · Источник: {}",if h.filesystem_status.is_empty(){"Нет данных"}else{&h.filesystem_status},h.source));
                    ui.label(RichText::new(&h.note).small().color(MUTED));
                }else{ui.label(if loading{"Диагностика загружается…"}else{"Диагностика этого тома недоступна. Попробуйте обновить состояние с правами администратора."});}
                ui.label(RichText::new("Наработка и заполненность не определяют здоровье диска. Недоступные показатели не считаются нулевыми ошибками.").small().color(MUTED));
            });
        }
        if self.selected_drive.is_some(){Self::connection_help(ui);}
        ui.add_space(6.);
    }
    fn connection_help(ui:&mut egui::Ui){
        crate::widgets::disclosure("Как безопасно перенести SATA-диск с ASMedia на Intel")
            .id_salt("sata-connection-help")
            .default_open(std::env::args().any(|a|a=="--smoke-disk-guide"))
            .show(ui,|ui|{
                ui.label(RichText::new("Для MSI MPG Z790 CARBON WIFI (MS-7D89)").strong());
                ui.add(egui::Label::new("Сверьте модель и маркировку платы перед работой. Это справка для SATA-накопителя; к USB-дискам эти порты не относятся.").wrap());
                ui.add_space(6.);
                egui::Grid::new("sata-port-guide").num_columns(2).spacing([24.,8.]).show(ui,|ui|{
                    ui.label(RichText::new("SATA5 · SATA6 · SATA7 · SATA8").color(BLUE).strong());ui.label("Intel Z790 — выберите свободный порт");ui.end_row();
                    ui.label("SATA_A1 · SATA_A2");ui.label("ASMedia ASM1061");ui.end_row();
                });
                ui.add_space(8.);
                ui.label(RichText::new("Перед подключением").strong());
                for step in [
                    "1. Сохраните работу. Для незаменимых файлов заранее обеспечьте резервную копию. Закройте приложения.",
                    "2. Удерживая Shift, выберите «Завершение работы». Дождитесь выключения ПК. Переведите выключатель БП в 0, выньте сетевой кабель питания и нажмите кнопку включения корпуса на несколько секунд.",
                    "3. Откройте корпус, коснитесь неокрашенного металла шасси и сфотографируйте подключение. Проследите узкий SATA-кабель от нужного SSD до платы; не перепутайте его с широким кабелем питания.",
                    "4. Нажмите защёлку, если она есть. Переставьте только конец кабеля со стороны платы из SATA_A1/A2 в свободный SATA5–8. Совместите L-образный ключ; не тяните за провод, не применяйте силу и не перегибайте кабель.",
                    "5. Для первого сравнения сохраните прежние кабель и питание SSD. Закройте корпус, подключите питание и включите ПК. Если маркировка не видна или доступ перекрыт, остановитесь: не выбирайте порт наугад.",
                ]{ui.add(egui::Label::new(step).wrap());ui.add_space(4.);}
                ui.label(RichText::new("После включения").strong());
                for step in [
                    "6. Не соглашайтесь на инициализацию, форматирование или исправление диска. Для этой проверки не меняйте BIOS, AHCI/RAID/VMD и драйверы.",
                    "7. Откройте CrystalDiskInfo от администратора и найдите SSD по модели и объёму. Затем в «Линии» нажмите «Обновить состояние» и откройте его карточку. Сверьте наработку и новые ошибки ввода-вывода; тесты записи не нужны.",
                    "8. Номер физического диска и буква тома могут измениться. Перед прямым запросом SMART заново сопоставьте устройство; не используйте прежний /dev/pd0 вслепую.",
                ]{ui.add(egui::Label::new(step).wrap());ui.add_space(4.);}
                ui.add(egui::Label::new(RichText::new("Если SMART появился, подозрение на прежний путь ASMedia усиливается. Это ещё не доказывает поломку контроллера: отключение питания также могло снять зависание SSD. Одна лишь наработка не определяет здоровье диска.").color(MUTED)).wrap());
                ui.hyperlink_to("Руководство MSI · SATA-разъёмы, стр. 38", "https://download.msi.com/archive/mnu_exe/mb/MPGZ790CARBONWIFI.pdf");
                ui.label(RichText::new("Справка не выполняет переподключение и не изменяет настройки накопителей.").small().color(MUTED));
            });
    }
    pub fn cancel_for_exit(&self){self.cancel.store(true,Ordering::Relaxed);}
    pub fn prepare_snapshot(&mut self,mode:&str){
        if let Some(s)=&mut self.scan{for i in &mut s.items{i.selected=!i.review&&i.action=="delete";}self.status=format!("Результат сохранённого сканирования · {} пунктов · {} путей пропущено",s.items.len(),s.skipped);}
        if mode=="health"{self.selected_drive=self.drives.first().map(|d|d.0.clone());self.page=1;} if mode=="confirm"{self.confirm=true;} if mode=="map"{self.page=1;}
        if mode=="cleaning"{self.busy=true;self.progress=0.45;self.status="Тест интерфейса: обработано 45% пунктов · данные не удаляются".into();}
    }
    fn begin(&mut self){self.progress=0.;self.cleaned=None;self.busy=true;self.confirm=false;self.cancel=Arc::new(AtomicBool::new(false));}
    pub fn scan(&mut self,ctx:&egui::Context){if self.busy{return}self.begin();self.scan=None;let(tx,c,ctx)=(self.tx.clone(),self.cancel.clone(),ctx.clone());std::thread::spawn(move||{let scan=disk::scan(c,|s|{let _=tx.send(Message::Progress(s.into()));ctx.request_repaint();},false);let _=tx.send(Message::Scan(scan));ctx.request_repaint();});}
    fn map_scan(&mut self,ctx:&egui::Context){let p=PathBuf::from(self.map_path.trim());if !disk::trusted(&p)||!p.is_dir(){self.status="Укажите существующую абсолютную папку без ссылок и junction.".into();return}self.begin();self.map_scanned=p.to_string_lossy().into();self.map.clear();self.status="Считаем размеры папок…".into();let(tx,c,ctx)=(self.tx.clone(),self.cancel.clone(),ctx.clone());std::thread::spawn(move||{let(e,n)=disk::space_map(p,c);let _=tx.send(Message::Map(e,n));ctx.request_repaint();});}
    pub fn poll(&mut self){if let Some(rx)=&self.action_rx{if let Ok(s)=rx.try_recv(){self.status=s;self.action_rx=None;}}while let Ok(m)=self.rx.try_recv(){match m{Message::Health(result)=>{self.health_loading=false;self.health_finished=Some(std::time::Instant::now());match result{Ok(data)=>{self.health=data;self.health_error.clear();},Err(error)=>{self.health.clear();self.health_error=error;}}},Message::Progress(s)=>{self.progress=(self.progress+0.09).min(0.95);self.status=s},Message::Cleaning(done,total,r)=>{self.progress=if total>0{done as f32/total as f32}else{0.};self.status=format!("Очистка: {} / {} пунктов · обработано {} файлов · удалено {}",done,total,r.files,disk::human(r.freed));},Message::Scan(s)=>{self.busy=false;self.status=format!("{} · найдено {} пунктов · пропущено {} недоступных путей",if s.cancelled{"Остановлено, результаты частичные"}else{"Проверка завершена"},s.items.len(),s.skipped);self.scan=Some(s);},Message::Clean(r)=>{self.cleaned=Some(r.clone());self.progress=1.;self.busy=false;self.status=format!("Удалено: {} ({} файлов) · в корзину: {} · пропущено: {}. Пересканируйте для актуальных размеров.",disk::human(r.freed),r.files,disk::human(r.recycled),r.skipped);if self.cancel.load(Ordering::Relaxed){self.status=format!("Остановлено, очистка частичная. {}",self.status);}self.scan=None;self.drives=disk::drives();},Message::Map(e,n)=>{self.busy=false;self.status=format!("{} объектов · {} пропущено{}",e.len(),n,if self.cancel.load(Ordering::Relaxed){" · частичный результат"}else{""});self.map=e;}}}}
    pub fn ui(&mut self,ui:&mut egui::Ui,ctx:&egui::Context){
        self.poll();if self.action_rx.is_some(){ctx.request_repaint_after(std::time::Duration::from_millis(250));}ui.label(title("Место на дисках",26.0));
                ui.add_space(8.);
        if !self.health_started || self.health_finished.is_some_and(|t|t.elapsed().as_secs()>=60) {self.refresh_health(ctx);} ctx.request_repaint_after(std::time::Duration::from_secs(1));
        self.drive_cards(ui,ctx);
        ui.horizontal(|ui|{widgets::choice(ui,&mut self.page,0,"Очистка");widgets::choice(ui,&mut self.page,1,"Карта места");});
        if self.busy{ui.horizontal(|ui|{ui.spinner();ui.add(egui::Label::new(&self.status).wrap());if ui.add(crate::widgets::button("Остановить")).clicked(){self.cancel.store(true,Ordering::Relaxed);}});let progress=ctx.animate_value_with_time(egui::Id::new("disk-work"),self.progress,0.25);ui.add(egui::ProgressBar::new(progress).desired_height(8.).fill(BLUE));ui.label(RichText::new("Ход по этапам и пунктам; время оставшейся работы не прогнозируется.").small().color(MUTED));ctx.request_repaint_after(std::time::Duration::from_millis(150));}else{ui.label(RichText::new(&self.status).small().color(MUTED));}
        ui.add_space(8.0);
        if self.page==1{self.map_ui(ui,ctx);return}
        ui.horizontal(|ui|{if ui.add_enabled(!self.busy,crate::widgets::primary("Найти, что можно очистить")).clicked(){self.scan(ctx);}if ui.add(crate::widgets::button("Параметры хранилища Windows")).clicked(){open("ms-settings:storagesense");}});
        ui.label(RichText::new("Логика категорий Roomy (MIT). Закройте браузеры и приложения перед очисткой их кэшей. Кэш шейдеров будет создан заново; первый запуск игр может стать медленнее.").small().color(MUTED));
        if let Some(r)=&self.cleaned{widgets::section(ui,Icon::Trash,if self.cancel.load(Ordering::Relaxed){"Очистка остановлена"}else{"Очистка завершена"},|ui|{ui.horizontal_wrapped(|ui|{ui.colored_label(GREEN,format!("Удалено {}",disk::human(r.freed)));ui.label(format!("В корзине {} · файлов {} · пропущено {}",disk::human(r.recycled),r.files,r.skipped));});ui.label(RichText::new("Объём удалённых файлов; свободное место на томах обновлено выше. Для нового списка запустите сканирование.").small().color(MUTED));});}
        let mut do_clean=false;
        if let Some(s)=&mut self.scan{
            let safe:u64=s.items.iter().filter(|i|!i.review&&i.action=="delete").map(|i|i.bytes).sum();let review:u64=s.items.iter().filter(|i|i.review).map(|i|i.bytes).sum();
            ui.horizontal_wrapped(|ui|{ui.label(title(disk::human(safe),24.));ui.label("кэшей и временных файлов");ui.label(RichText::new(format!("Ещё {} — на ваше усмотрение",disk::human(review))).color(MUTED));});
            ui.add(crate::widgets::checkbox(&mut self.recycle,"Файлы из категорий «на ваше усмотрение» отправлять в корзину"));
            if self.confirm{
                let modal=egui::Modal::new(egui::Id::new("confirm-cleanup")).frame(egui::Frame::new().fill(egui::Color32::WHITE).corner_radius(16.).inner_margin(24.).stroke(egui::Stroke::new(1_f32,crate::LINE))).show(ctx,|ui|{ui.set_width(640.);
                    ui.label(title("Подтверждение очистки",20.));ui.add_space(8.);
                    ui.label("Выбранные кэши и временные файлы будут удалены безвозвратно. Для личных файлов действует выбранная настройка корзины. Отмена не возвращает уже удалённые файлы.");
                    ui.add_space(8.);egui::ScrollArea::vertical().id_salt("review-cleanup").max_height(210.).show(ui,|ui|{for item in s.items.iter().filter(|i|i.selected&&i.action=="delete"){ui.label(RichText::new(format!("{} · {}",item.name,disk::human(item.bytes))).strong());ui.add(egui::Label::new(RichText::new(item.path.to_string_lossy()).small().color(MUTED)).wrap());ui.separator();}});
                    ui.horizontal(|ui|{if ui.add(crate::widgets::button("Отмена")).clicked(){self.confirm=false;}if ui.add(crate::widgets::button(RichText::new("Подтверждаю выбранную очистку").color(RED))).clicked(){do_clean=true;}});
                }); if modal.should_close(){self.confirm=false;}
            }            let mut categories:Vec<String>=s.items.iter().map(|i|i.category.clone()).collect();categories.sort();categories.dedup();
            let grand:u64=s.items.iter().map(|i|i.bytes).sum();
            for category in categories{
                let indices:Vec<usize>=s.items.iter().enumerate().filter(|(_,i)|i.category==category).map(|(n,_)|n).collect();let bytes:u64=indices.iter().map(|i|s.items[*i].bytes).sum();let review=indices.iter().any(|i|s.items[*i].review);
                egui::Frame::new().fill(egui::Color32::WHITE).corner_radius(12.).inner_margin(14.).show(ui,|ui|{ui.set_width(ui.available_width());
                    let icon=if category.contains("браузер"){Icon::Network}else if category.contains("установ")||category.contains("загруз"){Icon::Download}else if category.contains("Steam"){Icon::Gpu}else if category.contains("Корзина"){Icon::Trash}else{Icon::Folder};
                    ui.horizontal(|ui|{widgets::icon(ui,icon,if review{BLUE}else{GREEN});let mut all=indices.iter().any(|i|s.items[*i].action=="delete")&&indices.iter().filter(|i|s.items[**i].action=="delete").all(|i|s.items[*i].selected);let selectable=indices.iter().any(|i|s.items[*i].action=="delete");if ui.add_enabled(selectable&&!self.busy&&!self.confirm,crate::widgets::checkbox(&mut all,RichText::new(&category).strong())).changed(){for i in &indices{if s.items[*i].action=="delete"{s.items[*i].selected=all;}}}ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label(RichText::new(disk::human(bytes)).strong().size(17.));});});
                    ui.label(RichText::new(if review{"Проверьте содержимое перед удалением"}else{"Кэш и временные данные · закройте связанные приложения"}).small().color(MUTED));
                    ui.add(egui::ProgressBar::new(if grand>0{bytes as f32/grand as f32}else{0.}).desired_height(4.).fill(if review{BLUE}else{GREEN}));
                    crate::widgets::disclosure(format!("Состав категории · {} пунктов",indices.len())).id_salt(&category).default_open(self.confirm).show(ui,|ui|{for i in &indices{let item=&mut s.items[*i];ui.push_id(i,|ui|{ui.horizontal_wrapped(|ui|{if item.action=="delete"{ui.add_enabled(!self.busy&&!self.confirm,crate::widgets::checkbox(&mut item.selected,&item.name));}else{ui.label(&item.name);if ui.add_enabled(!self.busy,crate::widgets::button(if item.action.starts_with("steam:"){"Удалить через Steam"}else if item.action=="hibernate"{"Гибернация"}else if item.action=="recycle-bin"{"Открыть корзину"}else{"Очистка Windows"})).clicked(){if item.action=="hibernate"{self.action=Some(("hibernate".into(),"Отключение гибернации уберёт hiberfil.sys, гибернацию и быстрый запуск. Windows запросит права администратора.".into()));}else{open(if item.action=="recycle-bin"{"shell:RecycleBinFolder"}else{&item.action});}}}ui.label(RichText::new(disk::human(item.bytes)).strong());});if !item.path.as_os_str().is_empty(){ui.add(egui::Label::new(RichText::new(item.path.to_string_lossy()).small().color(MUTED)).wrap());}});}});
                });ui.add_space(3.);
            }            if s.items.is_empty(){ui.label("Кандидатов для очистки не найдено. Недоступные области отражены в статусе сканирования.");}
        }
        if do_clean{let items=self.scan.as_ref().map(|s|s.items.iter().filter(|x|x.selected).cloned().collect()).unwrap_or_default();self.begin();self.status="Очистка выбранных файлов…".into();let(tx,c,ctx,recycle)=(self.tx.clone(),self.cancel.clone(),ctx.clone(),self.recycle);std::thread::spawn(move||{let r=disk::clean_progress(items,recycle,c,|done,total,r|{let _=tx.send(Message::Cleaning(done,total,r.clone()));ctx.request_repaint();});let _=tx.send(Message::Clean(r));ctx.request_repaint();});}
        if let Some((_,description))=&self.action{ui.separator();ui.colored_label(RED,description);let mut command=None;ui.horizontal(|ui|{if ui.add(crate::widgets::button("Отключить гибернацию")).clicked(){command=Some("off")}if ui.add(crate::widgets::button("Включить гибернацию")).clicked(){command=Some("on")}if ui.add(crate::widgets::button("Закрыть")).clicked(){command=Some("")}});if let Some(command)=command{if !command.is_empty(){self.action_rx=Some(crate::background::hibernate(command));self.status="Ожидаем подтверждения Windows…".into();}self.action=None;}}
    }
    pub fn footer(&mut self,ui:&mut egui::Ui){
        if self.page!=0{return}
        let (count,total)=self.scan.as_ref().map(|s|{let items:Vec<_>=s.items.iter().filter(|i|i.selected&&i.action=="delete").collect();(items.len(),items.iter().map(|i|i.bytes).sum::<u64>())}).unwrap_or((0,0));
        ui.horizontal(|ui|{widgets::icon(ui,Icon::Trash,BLUE);ui.label(RichText::new(format!("Выбрано {} · {}",count,disk::human(total))).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if self.busy{if ui.add(crate::widgets::button("Остановить")).clicked(){self.cancel.store(true,Ordering::Relaxed);}ui.spinner();}else{if ui.add_enabled(count>0,crate::widgets::button(RichText::new("Просмотреть и очистить").color(egui::Color32::WHITE)).fill(BLUE)).clicked(){self.confirm=true;}if ui.add_enabled(count>0&&!self.confirm,crate::widgets::button("Снять выбор")).clicked(){if let Some(s)=&mut self.scan{for i in &mut s.items{i.selected=false;}}}}});
        });if self.busy{ui.add(egui::Label::new(RichText::new(&self.status).small().color(MUTED)).wrap());}ui.separator();
    }
    fn map_ui(&mut self,ui:&mut egui::Ui,ctx:&egui::Context){ui.label(RichText::new("Папка для анализа").small().color(MUTED));crate::widgets::control_row(ui,|ui|{crate::widgets::text_input(ui,&mut self.map_path,520.,"Путь к папке");if ui.add_enabled(!self.busy,crate::widgets::primary("Анализировать")).clicked(){self.map_scan(ctx);}if ui.add_enabled(!self.busy&&PathBuf::from(self.map_path.trim()).parent().is_some(),crate::widgets::button("Выше")).clicked(){if let Some(p)=PathBuf::from(&self.map_path).parent(){self.map_path=p.to_string_lossy().into();self.map_scan(ctx);}}});
        ui.label(RichText::new("Логические размеры файлов. Ссылки не обходятся; недоступные пути пропускаются. Сжатие и жёсткие ссылки могут отличать сумму от занятого места на томе.").small().color(MUTED));
        if !self.map_scanned.is_empty(){ui.label(format!("Результаты для: {}",self.map_scanned));if self.map_path!=self.map_scanned{ui.colored_label(BLUE,"Путь изменён. Нажмите «Анализировать» для обновления карты.");}}
        let total:u64=self.map.iter().map(|e|e.bytes).sum();let mut navigate=None;
        for e in &self.map{ui.horizontal(|ui|{let name=e.path.file_name().unwrap_or_default().to_string_lossy();if e.directory{if ui.link(format!("{} /",name)).clicked(){navigate=Some(e.path.clone());}}else{ui.label(name.as_ref());}ui.label(RichText::new(disk::human(e.bytes)).strong());if ui.add(crate::widgets::button("В проводнике")).clicked(){open(&e.path.parent().unwrap_or(&e.path).to_string_lossy());}});ui.add(egui::ProgressBar::new(if total>0{e.bytes as f32/total as f32}else{0.0}).desired_height(5.0).fill(BLUE));}
        if let Some(p)=navigate{if !self.busy{self.map_path=p.to_string_lossy().into();self.map_scan(ctx)}}
    }
}
#[cfg(test)]mod interaction_tests{
    use super::*;
    use eframe::egui::{Pos2,Vec2,Rect,Event,PointerButton};
    fn frame(ctx:&egui::Context,d:&mut DiskUi,events:Vec<Event>)->egui::FullOutput{ctx.run(egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(1060.,720.))),events,..Default::default()},|ctx|{egui::TopBottomPanel::bottom("test-footer").show(ctx,|ui|d.footer(ui));egui::CentralPanel::default().show(ctx,|ui|d.ui(ui,ctx));})}
    fn click(ctx:&egui::Context,d:&mut DiskUi,label:&str){let _=frame(ctx,d,vec![]);let out=frame(ctx,d,vec![]);let p=out.shapes.iter().find_map(|s|if let egui::Shape::Text(t)=&s.shape{(t.galley.text()==label).then(||t.pos+t.galley.rect.center().to_vec2())}else{None}).unwrap_or_else(||panic!("Missing UI label {label}"));let event=|pressed|Event::PointerButton{pos:p,button:PointerButton::Primary,pressed,modifiers:Default::default()};frame(ctx,d,vec![Event::PointerMoved(p),event(true)]);frame(ctx,d,vec![event(false)]);}
    fn ready(d:&mut DiskUi){let start=std::time::Instant::now();while d.busy&&start.elapsed()<std::time::Duration::from_secs(10){d.poll();std::thread::sleep(std::time::Duration::from_millis(10));}assert!(!d.busy,"worker timed out");}
    fn fixture(tag:&str)->(egui::Context,DiskUi,PathBuf){let ctx=egui::Context::default();crate::configure(&ctx);let root=std::env::temp_dir().join(format!("linea-ui-{tag}-{}",std::process::id()));std::fs::create_dir_all(&root).unwrap();let mut d=DiskUi::default();d.drives.clear();d.health_started=true;(ctx,d,root)}
    #[test]fn ui_selection_cancel_modal_and_real_fixture_cleanup(){
        let(ctx,mut d,root)=fixture("cleanup");let a=root.join("selected.txt");let b=root.join("keep.txt");std::fs::write(&a,b"1234").unwrap();std::fs::write(&b,b"keep").unwrap();
        let candidate=|path:PathBuf,name:&str,selected|disk::Candidate{category:"Тестовая категория".into(),name:name.into(),path,bytes:4,count:1,review:false,action:"delete".into(),min_age:0,selected};
        d.scan=Some(disk::Scan{items:vec![candidate(a.clone(),"Удаляемый тест",true),candidate(b.clone(),"Сохранить тест",false)],..Default::default()});
        click(&ctx,&mut d,"Тестовая категория");assert!(d.scan.as_ref().unwrap().items.iter().all(|i|i.selected));
        click(&ctx,&mut d,"Снять выбор");assert!(d.scan.as_ref().unwrap().items.iter().all(|i|!i.selected));
        click(&ctx,&mut d,"Просмотреть и очистить");assert!(!d.confirm);
        d.scan.as_mut().unwrap().items[0].selected=true;
        click(&ctx,&mut d,"Просмотреть и очистить");assert!(d.confirm);
        click(&ctx,&mut d,"Снять выбор");assert!(d.scan.as_ref().unwrap().items[0].selected,"backdrop must block action");assert!(a.exists());
        click(&ctx,&mut d,"Просмотреть и очистить");assert!(d.confirm);
        frame(&ctx,&mut d,vec![Event::Key{key:egui::Key::Escape,physical_key:None,pressed:true,repeat:false,modifiers:Default::default()}]);assert!(!d.confirm);assert!(a.exists());
        click(&ctx,&mut d,"Просмотреть и очистить");click(&ctx,&mut d,"Отмена");assert!(!d.confirm);assert!(a.exists());
        click(&ctx,&mut d,"Просмотреть и очистить");click(&ctx,&mut d,"Подтверждаю выбранную очистку");ready(&mut d);
        assert!(!a.exists());assert!(b.exists());assert_eq!(d.cleaned.as_ref().unwrap().freed,4);assert!(d.scan.is_none());std::fs::remove_file(b).unwrap();std::fs::remove_dir(root).unwrap();
    }
    #[test]fn ui_map_analyze_navigate_up_invalid_and_stop(){
        let(ctx,mut d,root)=fixture("map");let sub=root.join("sub");std::fs::create_dir_all(&sub).unwrap();let file=sub.join("fixture.txt");std::fs::write(&file,b"123456").unwrap();d.page=1;d.map_path=root.to_string_lossy().into();
        click(&ctx,&mut d,"Анализировать");ready(&mut d);assert_eq!(d.map.len(),1);assert_eq!(d.map[0].bytes,6);
        click(&ctx,&mut d,"sub /");ready(&mut d);assert_eq!(PathBuf::from(&d.map_scanned),sub);assert_eq!(d.map[0].path,file);
        click(&ctx,&mut d,"Выше");ready(&mut d);assert_eq!(PathBuf::from(&d.map_scanned),root);
        d.map_path="relative/not-a-folder".into();click(&ctx,&mut d,"Анализировать");assert!(!d.busy);assert!(d.status.contains("абсолютную"));
        d.busy=true;click(&ctx,&mut d,"Остановить");assert!(d.cancel.load(Ordering::Relaxed));
        std::fs::remove_file(file).unwrap();std::fs::remove_dir(sub).unwrap();std::fs::remove_dir(root).unwrap();
    }
    #[test]fn entire_drive_card_selects_and_busy_blocks_clicks(){
        let ctx=egui::Context::default();crate::configure(&ctx);
        for offset in [egui::vec2(3.,3.),egui::vec2(155.,100.),egui::vec2(310.,204.)]{
            let mut d=DiskUi::default();d.health_started=true;d.drives=vec![("X:\\".into(),100,25)];
            frame(&ctx,&mut d,vec![]);let out=frame(&ctx,&mut d,vec![]);
            let rect=out.shapes.iter().find_map(|s|if let egui::Shape::Rect(r)=&s.shape{((r.rect.width()-316.).abs()<0.1&&(r.rect.height()-210.).abs()<0.1).then_some(r.rect)}else{None}).unwrap();
            let p=rect.min+offset;
            let event=|pressed|Event::PointerButton{pos:p,button:PointerButton::Primary,pressed,modifiers:Default::default()};
            d.busy=true;frame(&ctx,&mut d,vec![Event::PointerMoved(p),event(true)]);frame(&ctx,&mut d,vec![event(false)]);assert!(d.selected_drive.is_none());
            d.busy=false;frame(&ctx,&mut d,vec![]);frame(&ctx,&mut d,vec![Event::PointerMoved(p),event(true)]);frame(&ctx,&mut d,vec![event(false)]);
            assert_eq!(d.selected_drive.as_deref(),Some("X:\\"));assert_eq!(d.map_path,"X:\\");assert_eq!(d.page,1);
        }
    }
}



