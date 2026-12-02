use crate::{backend::Inventory, widgets, MUTED};
use eframe::egui::{self, RichText};
use serde_json::Value;

struct Entry { name:String, rows:Vec<(String,String)> }
struct Group { name:String, entries:Vec<Entry> }
fn value(v:&Value,key:&str)->String {
    match &v[key] {
        Value::Null=>"Не сообщено".into(),
        Value::String(s) if s.trim().is_empty()=>"Не сообщено".into(),
        Value::String(s)=>s.trim().into(),
        Value::Bool(b)=>if *b{"Да"}else{"Нет"}.into(),
        x=>x.to_string(),
    }
}
fn format_value(v:&Value,key:&str)->String {
    if matches!(key,"Size"|"FreeSpace"|"Capacity"|"TotalPhysicalMemory") {
        return v[key].as_u64().filter(|n|*n>0).map(|n|format!("{:.2} ГиБ",n as f64/1073741824.)).unwrap_or_else(||"Не сообщено".into())
    }
    if matches!(key,"TotalVisibleMemorySize"|"FreePhysicalMemory"|"MaxCapacityEx") {
        return v[key].as_u64().filter(|n|*n>0).map(|n|format!("{:.2} ГиБ",n as f64/1048576.)).unwrap_or_else(||"Не сообщено".into())
    }
    if key=="SMBIOSMemoryType" {return crate::memory_ui::memory_type(v[key].as_u64().unwrap_or(0))}
    value(v,key)
}
fn group(name:&'static str, data:&[Value], name_key:&str, fields:&[(&str,&str)])->Group {
    Group{name:name.into(),entries:data.iter().enumerate().map(|(i,v)|Entry{
        name:v[name_key].as_str().filter(|s|!s.trim().is_empty()).map(str::trim).map(str::to_owned).unwrap_or_else(||format!("{name} · {}",i+1)),
        rows:fields.iter().map(|(key,label)|(label.to_string(),format_value(v,key))).collect(),
    }).collect()}
}
fn groups(inv:&Inventory)->Vec<Group> {
    let mut groups=vec![
        group("Компьютер",&inv.computer,"Model",&[("Manufacturer","Производитель"),("Model","Модель"),("SystemType","Тип системы"),("TotalPhysicalMemory","Физическая память"),("NumberOfProcessors","Сокетов CPU"),("HypervisorPresent","Гипервизор запущен")]),
        group("Процессор",&inv.cpu,"Name",&[("Name","Модель"),("Manufacturer","Производитель"),("Description","Идентификация"),("SocketDesignation","Сокет"),("NumberOfCores","Ядра"),("NumberOfLogicalProcessors","Логические потоки"),("MaxClockSpeed","Частота SMBIOS, МГц"),("CurrentClockSpeed","Частота WMI, МГц"),("L2CacheSize","Кэш L2, КиБ"),("L3CacheSize","Кэш L3, КиБ"),("AddressWidth","Разрядность, бит"),("Family","Семейство, код SMBIOS"),("Stepping","Степпинг"),("Revision","Ревизия"),("VirtualizationFirmwareEnabled","Виртуализация в BIOS")]),
        group("Материнская плата",&inv.board,"Product",&[("Manufacturer","Производитель"),("Product","Модель"),("Version","Версия"),("Status","Состояние WMI")]),
        group("BIOS",&inv.bios,"SMBIOSBIOSVersion",&[("Manufacturer","Производитель"),("SMBIOSBIOSVersion","Версия BIOS"),("ReleaseDate","Дата выпуска"),("SMBIOSMajorVersion","SMBIOS: основная версия"),("SMBIOSMinorVersion","SMBIOS: младшая версия")]),
        group("Модули памяти",&inv.memory,"DeviceLocator",&[("DeviceLocator","Слот"),("BankLabel","Банк"),("Manufacturer","Производитель"),("PartNumber","Артикул"),("Capacity","Объём"),("SMBIOSMemoryType","Тип памяти"),("ConfiguredClockSpeed","Настроенная скорость, MT/s"),("Speed","Скорость SMBIOS, MT/s"),("ConfiguredVoltage","Напряжение SMBIOS, мВ"),("DataWidth","Ширина данных, бит"),("TotalWidth","Полная ширина, бит"),("FormFactor","Форм-фактор, код SMBIOS")]),
        group("Массивы памяти",&inv.memory_arrays,"Name",&[("MemoryDevices","Количество слотов"),("MaxCapacityEx","Максимальный объём SMBIOS"),("MemoryErrorCorrection","Коррекция ошибок, код SMBIOS")]),
        group("Видеокарты",&inv.gpu,"Name",&[("Name","Модель"),("VideoProcessor","Графический процессор"),("AdapterCompatibility","Производитель"),("DriverVersion","Версия драйвера"),("DriverDate","Дата драйвера"),("VideoModeDescription","Видеорежим"),("CurrentRefreshRate","Частота экрана, Гц"),("Status","Состояние WMI")]),
        group("Мониторы",&inv.monitors,"Name",&[("Name","Название WMI"),("MonitorManufacturer","Производитель"),("MonitorType","Тип"),("ScreenWidth","Ширина WMI, пикс."),("ScreenHeight","Высота WMI, пикс."),("Status","Состояние WMI")]),
        group("Накопители",&inv.disks,"Model",&[("Model","Модель"),("Size","Ёмкость"),("InterfaceType","Интерфейс WMI"),("FirmwareRevision","Прошивка"),("MediaType","Тип носителя"),("Partitions","Разделов"),("BytesPerSector","Байт в секторе"),("Status","Состояние WMI")]),
        group("Тома",&inv.volumes,"DeviceID",&[("DeviceID","Буква диска"),("FileSystem","Файловая система"),("Size","Объём"),("FreeSpace","Свободно"),("DriveType","Тип диска, код WMI")]),
        group("Сеть",&inv.network,"Name",&[("Name","Адаптер"),("Manufacturer","Производитель"),("AdapterType","Тип адаптера"),("Speed","Скорость соединения, бит/с"),("NetEnabled","Включён"),("NetConnectionStatus","Состояние подключения, код WMI")]),
        group("Звук",&inv.audio,"Name",&[("Name","Устройство"),("Manufacturer","Производитель"),("Status","Состояние WMI")]),
        group("Батареи",&inv.batteries,"Name",&[("Name","Модель"),("Description","Описание"),("BatteryStatus","Состояние, код WMI"),("EstimatedChargeRemaining","Заряд, %"),("DesignVoltage","Проектное напряжение, мВ")]),
        group("Windows",&inv.os,"Caption",&[("Caption","Система"),("Version","Версия"),("BuildNumber","Сборка"),("OSArchitecture","Архитектура"),("LastBootUpTime","Последняя загрузка"),("TotalVisibleMemorySize","Доступно системе"),("FreePhysicalMemory","Свободная память на момент сбора")]),
    ];
    let mut classes=std::collections::BTreeMap::<String,Vec<Entry>>::new();
    for d in &inv.devices {
        classes.entry(if d.class.is_empty(){"Без класса".into()}else{d.class.clone()}).or_default().push(Entry{name:d.name.clone(),rows:vec![
            ("Класс Windows".into(),d.class.clone()),("Производитель".into(),d.manufacturer.clone()),("Версия драйвера".into(),d.version.clone()),("Поставщик драйвера".into(),d.provider.clone()),("Дата драйвера".into(),d.date.clone()),("INF".into(),d.inf.clone()),("Код диспетчера устройств".into(),d.code.to_string()),("Hardware ID".into(),d.hardware_ids.join("\n")),("Compatible ID".into(),d.compatible_ids.join("\n"))]});
    }
    // One section preserves the full PnP inventory without hiding unknown device classes.
    let entries=classes.into_values().flatten().collect();
    groups.push(Group{name:"Устройства Windows".into(),entries});
    for section in &inv.details{let mut entries:Vec<Entry>=section.entries.iter().map(|e|{let mut rows=e.rows.clone();rows.push(("Источник".into(),section.source.clone()));Entry{name:e.name.clone(),rows}}).collect();if !section.error.is_empty(){entries.insert(0,Entry{name:"Состояние сбора".into(),rows:vec![("Источник".into(),section.source.clone()),("Ошибка".into(),section.error.clone())]});}groups.push(Group{name:section.name.clone(),entries});}
    groups
}
fn matches(entry:&Entry,query:&str)->bool {
    query.is_empty() || entry.name.to_lowercase().contains(query) || entry.rows.iter().any(|(k,v)|k.to_lowercase().contains(query)||v.to_lowercase().contains(query))
}
fn entry_text(entry:&Entry)->String {format!("{}\n{}",entry.name,entry.rows.iter().map(|(k,v)|format!("{k}: {}",if v.is_empty(){"Не сообщено"}else{v})).collect::<Vec<_>>().join("\n"))}
pub fn export_rows(inv:&Inventory)->Vec<(String,String,String,String)>{let mut rows=vec![];for g in groups(inv){if g.entries.is_empty(){rows.push((g.name.clone(),"—".into(),"Состояние".into(),"Нет устройств или источник не предоставил данные".into()));}for e in g.entries{for(k,v)in e.rows{rows.push((g.name.clone(),e.name.clone(),k,v));}}}rows}
pub fn export(inv:&Inventory)->String {
    let mut s=String::from("\r\nПОДРОБНЫЕ ХАРАКТЕРИСТИКИ\r\n");
    for g in groups(inv){s.push_str(&format!("\r\n{}\r\n",g.name));if g.entries.is_empty(){s.push_str("Нет устройств или источник не предоставил данные\r\n");}for e in g.entries{s.push_str(&entry_text(&e).replace('\n',"\r\n"));s.push_str("\r\n");}}
    s
}
fn tree_item(ui:&mut egui::Ui,name:&str,selected:bool)->egui::Response {
    let (rect,response)=ui.allocate_exact_size(egui::vec2(ui.available_width(),36.),egui::Sense::click());
    response.widget_info(||egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel,true,selected,name));
    if selected||response.hovered()||response.has_focus(){ui.painter().rect_filled(rect,8.,if selected{egui::Color32::from_rgb(227,235,250)}else{egui::Color32::from_rgb(235,238,243)});}
    let mut job=egui::text::LayoutJob::simple(name.into(),egui::FontId::proportional(14.),crate::INK,(rect.width()-24.).max(1.));
    job.wrap.max_rows=1;job.wrap.break_anywhere=true;
    let galley=ui.painter().layout_job(job);
    ui.painter().galley(rect.min+egui::vec2(12.,(36.-galley.size().y)/2.),galley,crate::INK);
    response.on_hover_text(name)
}
pub fn show(ui:&mut egui::Ui,inv:&Inventory){
    ui.spacing_mut().scroll=egui::style::ScrollStyle::solid();
    ui.spacing_mut().scroll.foreground_color=true;
    let state_id=egui::Id::new("hardware-detail-state");
    let (mut selected,mut query)=ui.ctx().data(|d|d.get_temp::<((usize,usize),String)>(state_id).unwrap_or_default());
    ui.horizontal_wrapped(|ui|{widgets::text_input(ui,&mut query,ui.available_width().min(360.),"Найти устройство или характеристику");ui.label(RichText::new("Все источники").small().color(MUTED));if !query.is_empty()&&ui.add(widgets::button("Сбросить")).clicked(){query.clear();}});
    let groups=groups(inv);let needle=query.trim().to_lowercase();
    let visible:Vec<Vec<usize>>=groups.iter().map(|g|g.entries.iter().enumerate().filter(|(_,e)|g.name.to_lowercase().contains(&needle)||matches(e,&needle)).map(|(i,_)|i).collect()).collect();
    if !needle.is_empty()&&!visible.get(selected.0).is_some_and(|v|v.contains(&selected.1)) {if let Some((g,entries))=visible.iter().enumerate().find(|(_,v)|!v.is_empty()){selected=(g,entries[0]);}}
    ui.add_space(6.);
    // The parent is a scroll area: its available height is unbounded.
    // Bound both panes to the visible viewport so each can scroll independently.
    let height=(ui.clip_rect().bottom()-ui.next_widget_position().y-12.).max(200.);
    let tree_width=310_f32.min(ui.available_width()*0.34);
    ui.horizontal_top(|ui|{
        ui.allocate_ui_with_layout(egui::vec2(tree_width,height),egui::Layout::top_down(egui::Align::Min),|ui|{
            ui.set_width(tree_width);
            ui.spacing_mut().item_spacing.y=8.;ui.spacing_mut().button_padding=egui::vec2(12.,8.);
            egui::ScrollArea::vertical().id_salt("detail-tree").scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).max_height(height).show(ui,|ui|{
                for (gi,g) in groups.iter().enumerate(){
                    if !needle.is_empty()&&visible[gi].is_empty(){continue}
                    egui::CollapsingHeader::new(RichText::new(format!("{} ({})",g.name,visible[gi].len())).size(13.).color(MUTED)).id_salt(("detail-group",gi)).default_open(gi==selected.0).open(if needle.is_empty(){None}else{Some(true)}).show(ui,|ui|{
                        if g.entries.is_empty(){if ui.selectable_label(selected.0==gi,"Нет сведений").clicked(){selected=(gi,0);}}
                        for &ei in &visible[gi]{let e=&g.entries[ei];if tree_item(ui,&e.name,selected==(gi,ei)).clicked(){selected=(gi,ei);}}
                    });
                }
            });
        });
        ui.separator();
        ui.vertical(|ui|{
            ui.set_width(ui.available_width());
            let count:usize=visible.iter().map(Vec::len).sum();
            if count==0&&!needle.is_empty(){ui.label("Ничего не найдено");ui.label(RichText::new("Измените запрос или сбросьте поиск.").color(MUTED));return}
            let g=&groups[selected.0.min(groups.len()-1)];
            ui.label(RichText::new(&g.name).size(13.).color(MUTED));
            if let Some(e)=g.entries.get(selected.1){
                ui.add(egui::Label::new(RichText::new(&e.name).size(17.)).wrap());
                if ui.add(widgets::button("Копировать характеристики")).clicked(){ui.ctx().copy_text(entry_text(e));}
                egui::ScrollArea::vertical().id_salt(("detail-properties",selected)).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).max_height((height-115.).max(150.)).show(ui,|ui|{
                    egui::Frame::new().fill(egui::Color32::WHITE).corner_radius(12.).inner_margin(16.).show(ui,|ui|{
                        ui.set_width(ui.available_width());ui.spacing_mut().item_spacing.y=5.;
                        ui.horizontal(|ui|{ui.label(RichText::new("Характеристика").color(MUTED));ui.label(RichText::new("/ Значение").color(MUTED));});ui.separator();
                        for(k,v)in &e.rows{widgets::row(ui,k,if v.is_empty(){"Не сообщено"}else{v});ui.separator();}
                    });
                    ui.label(RichText::new("Снимок на момент проверки ПК. Частоты WMI не заменяют мониторинг. SPD-тайминги и активный XMP/EXPO здесь не считываются.").small().color(MUTED));
                });
            }else{ui.label("Устройства не обнаружены или Windows не предоставила сведения.");}
        });
    });
    if !inv.errors.is_empty(){egui::CollapsingHeader::new(format!("Ошибки сбора: {}",inv.errors.len())).show(ui,|ui|{for error in &inv.errors{ui.colored_label(crate::RED,error);}});}
    ui.ctx().data_mut(|d|d.insert_temp(state_id,(selected,query)));
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn old_inventory_and_missing_values(){let inv:Inventory=serde_json::from_str(r#"{"cpu":[{"Name":"CPU"}]}"#).unwrap();assert_eq!(groups(&inv)[1].entries[0].rows[1].1,"Не сообщено");assert!(export(&inv).contains("CPU"));}
    #[test]fn search_and_units(){let v=serde_json::json!({"Capacity":17179869184_u64,"Name":"Тест"});assert_eq!(format_value(&v,"Capacity"),"16.00 ГиБ");let g=group("Память",&[v],"Name",&[("Capacity","Объём")]);assert!(matches(&g.entries[0],"объём"));assert!(matches(&g.entries[0],"тест"));assert!(!matches(&g.entries[0],"missing"));}
    #[test]fn all_device_classes_exported(){let mut inv=Inventory::default();inv.devices.push(crate::backend::Device{name:"Custom".into(),class:"UnknownVendor".into(),..Default::default()});assert!(export(&inv).contains("Класс Windows: UnknownVendor"));assert!(export(&inv).contains("Custom"));}
}
