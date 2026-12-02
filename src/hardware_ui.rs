use crate::{backend::Inventory,widgets::{self,Icon},val,title,MUTED,RED};
use eframe::egui::{self,RichText};
pub fn hardware(ui:&mut egui::Ui,inv:&Inventory,sensors_state:&crate::sensors::Sensors){
    let id=egui::Id::new("hardware-detailed");
    let mut detailed=ui.ctx().data(|d|d.get_temp::<bool>(id).unwrap_or(false));
    let sensor_id=egui::Id::new("hardware-sensors");let mut sensors=ui.ctx().data(|d|d.get_temp::<bool>(sensor_id).unwrap_or(false));
    ui.horizontal_wrapped(|ui|{if ui.add(widgets::choice_button(!sensors&&!detailed,"Обзор")).clicked(){detailed=false;sensors=false;}if ui.add(widgets::choice_button(!sensors&&detailed,"Подробный вид")).clicked(){detailed=true;sensors=false;}if ui.add(widgets::choice_button(sensors,"Датчики")).clicked(){sensors=true;}if ui.add(widgets::button("Измерения и экран")).clicked(){use std::os::windows::process::CommandExt;if let Ok(exe)=std::env::current_exe(){let _=std::process::Command::new(exe).arg("--diagnostics-window").creation_flags(0x08000000).spawn();}}});
    ui.ctx().data_mut(|d|{d.insert_temp(id,detailed);d.insert_temp(sensor_id,sensors);});
    if sensors{sensors_state.status(ui);crate::monitoring_ui::show(ui,&sensors_state.sample);return}
    ui.add_space(8.);
    if detailed{crate::hardware_details::show(ui,inv);return}
    ui.label(title("Ваш компьютер",26.));ui.label(RichText::new("Компоненты, конфигурация и система").color(MUTED));ui.add_space(10.);
    widgets::section(ui,Icon::Cpu,"Процессор",|ui|{for v in &inv.cpu{widgets::row(ui,"Модель",val(v,"Name"));widgets::row(ui,"Ядра / потоки",format!("{} / {}",val(v,"NumberOfCores"),val(v,"NumberOfLogicalProcessors")));}});
    widgets::section(ui,Icon::Gpu,"Графика",|ui|{for v in &inv.gpu{widgets::row(ui,"Видеокарта",val(v,"Name"));widgets::row(ui,"Драйвер",val(v,"DriverVersion"));}});
    widgets::section(ui,Icon::Board,"Плата и BIOS",|ui|{for v in &inv.board{widgets::row(ui,"Материнская плата",val(v,"Product"));}for v in &inv.bios{widgets::row(ui,"BIOS",format!("{} · {}",val(v,"SMBIOSBIOSVersion"),val(v,"ReleaseDate")));}});
    widgets::section(ui,Icon::Memory,"Оперативная память",|ui|{let total:u64=inv.memory.iter().filter_map(|v|v["Capacity"].as_u64()).sum();widgets::row(ui,"Объём",format!("{} ГБ · модулей: {}",total/(1<<30),inv.memory.len()));for v in &inv.memory{widgets::row(ui,"Модуль",format!("{} · {} ГБ · {} MT/s",val(v,"PartNumber"),v["Capacity"].as_u64().unwrap_or(0)/(1<<30),val(v,"ConfiguredClockSpeed")));}widgets::row(ui,"XMP / EXPO / DOCP","Активный профиль не определяется стандартным SMBIOS. Проверяется в BIOS.");});
    widgets::section(ui,Icon::Disk,"Накопители",|ui|{for v in &inv.disks{widgets::row(ui,&val(v,"InterfaceType"),format!("{} · {}",disk_model(v),disk_capacity(v)));}});
    widgets::section(ui,Icon::Network,"Сеть и Windows",|ui|{for v in &inv.network{widgets::row(ui,"Адаптер",val(v,"Name"));}for v in &inv.os{widgets::row(ui,"Система",format!("{} · {} · {}",val(v,"Caption"),val(v,"OSArchitecture"),val(v,"BuildNumber")));}});
    for e in &inv.errors{ui.colored_label(RED,e);}
}
pub fn export_txt(inv:&Inventory,drivers:&[crate::vendor::Driver],dir:&std::path::Path)->Result<std::path::PathBuf,String>{
    let mut t=format!("// ЛИНИЯ — ПАСПОРТ КОМПЬЮТЕРА\r\n{}\r\nСобрано: {}\r\nВерсия утилиты: {}\r\n", "═".repeat(68),inv.collected_at,env!("CARGO_PKG_VERSION"));
    let mut section=|name:&str,rows:Vec<(&str,String)>|{t.push_str(&format!("\r\n{name}\r\n{}\r\n","─".repeat(68)));for(k,v)in rows{t.push_str(&format!("  {k:<23} {v}\r\n"));}};
    for v in &inv.cpu{section("ПРОЦЕССОР",vec![("Модель",val(v,"Name")),("Ядра / потоки",format!("{} / {}",val(v,"NumberOfCores"),val(v,"NumberOfLogicalProcessors"))),("Сокет",val(v,"SocketDesignation")),("Частота SMBIOS, МГц",val(v,"MaxClockSpeed")),("L2 / L3, КБ",format!("{} / {}",val(v,"L2CacheSize"),val(v,"L3CacheSize")))]);}
    for v in &inv.board{section("МАТЕРИНСКАЯ ПЛАТА",vec![("Производитель",val(v,"Manufacturer")),("Модель",val(v,"Product"))]);}for v in &inv.bios{section("BIOS",vec![("Версия",val(v,"SMBIOSBIOSVersion")),("Дата",val(v,"ReleaseDate"))]);}
    for v in &inv.gpu{section("ВИДЕОКАРТА",vec![("Модель",val(v,"Name")),("Драйвер Windows",val(v,"DriverVersion")),("Видеорежим",val(v,"VideoModeDescription"))]);}
    for (i,v) in inv.memory.iter().enumerate(){section(&format!("ПАМЯТЬ · МОДУЛЬ {}",i+1),vec![("Слот BIOS",val(v,"DeviceLocator")),("Производитель",val(v,"Manufacturer")),("Артикул",val(v,"PartNumber")),("Тип",crate::memory_ui::memory_type(v["SMBIOSMemoryType"].as_u64().unwrap_or(0))),("Объём",format!("{} ГБ",v["Capacity"].as_u64().unwrap_or(0)/(1<<30))),("Текущая скорость",format!("{} MT/s",val(v,"ConfiguredClockSpeed"))),("Напряжение SMBIOS",v["ConfiguredVoltage"].as_u64().filter(|n|*n>0).map(|n|format!("{:.2} В",n as f64/1000.)).unwrap_or_else(||"Не сообщено".into())),("Ранги",v["Attributes"].as_u64().map(|n|n&15).filter(|n|*n>0).map(|n|n.to_string()).unwrap_or_else(||"Не сообщено".into())),("XMP / EXPO / DOCP","Статус не определён; проверьте BIOS".into()),("Тайминги SPD","Базовые значения DDR5 — в разделе SPD отчёта, если источник доступен".into())]);}
    for v in &inv.disks{section("НАКОПИТЕЛЬ",vec![("Модель",disk_model(v)),("Ёмкость",disk_capacity(v)),("Интерфейс",val(v,"InterfaceType"))]);}
    for v in &inv.network{section("СЕТЬ",vec![("Адаптер",val(v,"Name"))]);}for v in &inv.os{section("ОПЕРАЦИОННАЯ СИСТЕМА",vec![("Название",val(v,"Caption")),("Версия",val(v,"Version")),("Сборка",val(v,"BuildNumber")),("Архитектура",val(v,"OSArchitecture"))]);}
    for d in drivers{section("ДРАЙВЕР NVIDIA",vec![("Модель",d.name.clone()),("Установлен",d.installed.clone()),("В каталоге",d.latest.clone()),("Канал",d.channel.clone()),("Проверено",d.checked_at.clone()),("Источник",d.url.clone()),("Ошибка проверки",if d.error.is_empty(){"Нет".into()}else{d.error.clone()})]);}
    section("ПРИМЕЧАНИЯ",vec![("Устройств",inv.devices.len().to_string()),("Без драйвера",inv.devices.iter().filter(|d|d.code==28).count().to_string()),("Ошибки сбора",if inv.errors.is_empty(){"Нет".into()}else{inv.errors.join("; ")})]);
    t.push_str(&crate::hardware_details::export(inv));
    t.push_str("\r\nСерийные номера, имя пользователя, IP и MAC не включены.\r\n");std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();let path=dir.join(format!("Мой ПК-{stamp}.txt"));std::fs::write(&path,format!("\u{feff}{t}")).map_err(|e|e.to_string())?;Ok(path)
}

fn disk_model(v:&serde_json::Value)->String{v["Model"].as_str().filter(|s|!s.trim().is_empty()).unwrap_or("Модель не определена").into()}
fn disk_capacity(v:&serde_json::Value)->String{v["Size"].as_u64().filter(|n|*n>0).map(|n|format!("{:.0} ГБ",n as f64/1e9)).unwrap_or_else(||"Ёмкость недоступна".into())}
