use crate::{App,device_kind,widgets,title,open,BLUE,GREEN,RED,MUTED};
use eframe::egui::{self,RichText,Color32};
pub fn show(app:&mut App,ui:&mut egui::Ui){ui.spacing_mut().item_spacing.y=6.;
    ui.label(title("Драйверы и обновления",26.));
    ui.label(RichText::new("Помогаем Windows правильно работать с вашими устройствами").color(MUTED));ui.add_space(8.);
    if app.checking||app.vendor_checking{ui.horizontal(|ui|{ui.spinner();ui.label("Ищем обновления для этого компьютера…");});}
    if !app.vendor_error.is_empty(){ui.colored_label(RED,"Сайт NVIDIA не ответил. Повторите проверку позже.");}
    if let Some(u)=&app.updates{if !u.complete(){ui.colored_label(RED,"Windows не завершила поиск. Проверьте интернет и нажмите «Проверить ПК».");}}
    let Some(inv)=&app.inv else{ui.label("Сначала определяем подключённые устройства…");return};
    let missing=inv.devices.iter().filter(|d|d.code==28).count();let pending=inv.devices.iter().filter(|d|app.vendors.iter().any(|v|v.name.eq_ignore_ascii_case(&d.name)&&v.newer())||app.updates.as_ref().is_some_and(|u|!u.for_device(d).is_empty())).count();
    widgets::control_row(ui,|ui|{ui.label(RichText::new(format!("Обновления: {pending} · без драйвера: {missing}")).strong());ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if ui.add(crate::widgets::button("Обновления Windows")).clicked(){open("ms-settings:windowsupdate");}});});
    ui.add_space(12.);
    let mut kinds:Vec<_>=inv.devices.iter().map(|d|device_kind::classify(d).name).collect();kinds.sort();kinds.dedup();
    ui.label(RichText::new("Поиск устройства").small().color(MUTED));
    widgets::control_row(ui,|ui|{
        widgets::text_input(ui,&mut app.filter,280.,"Звук, Wi-Fi, видеокарта");
        crate::widgets::field_scope(ui,|ui|{crate::widgets::combo("driver-kind").width(210.).selected_text(if app.driver_category.is_empty(){"Все типы устройств"}else{&app.driver_category}).show_ui(ui,|ui|{ui.selectable_value(&mut app.driver_category,String::new(),"Все типы устройств");for kind in kinds{ui.selectable_value(&mut app.driver_category,kind.to_owned(),kind);}});});
        ui.add(crate::widgets::checkbox(&mut app.only_issues,"Требуют внимания")).on_hover_text("Только обновления и устройства с проблемами");
    });
    ui.add(crate::widgets::checkbox(&mut app.only_updates,"Только доступные обновления"));ui.add_space(8.);
    if let Some(up)=&app.updates{let unmatched:Vec<_>=up.updates.iter().filter(|u|!inv.devices.iter().any(|d|d.hardware_ids.iter().chain(&d.compatible_ids).any(|h|!u.hardware_id.is_empty()&&h.eq_ignore_ascii_case(&u.hardware_id)))).collect();if !unmatched.is_empty(){
        ui.scope(|ui|{
            crate::widgets::disclosure(format!("Дополнительные пакеты Windows · {}",unmatched.len())).id_salt(("extra-packages-v2",app.only_updates)).default_open(app.only_updates).show(ui,|ui|{
                ui.label(RichText::new("Windows предлагает эти пакеты, но сопоставить их с устройствами не удалось.").small().color(MUTED));ui.add_space(6.);
                for u in unmatched{ui.add(egui::Label::new(&u.title).wrap());ui.add_space(6.);}
                if ui.add(crate::widgets::button("Выбрать пакеты в Windows")).clicked(){open("ms-settings:windowsupdate-optionalupdates");}
            });
        });
    }}
    crate::widgets::disclosure("Как проверяем обновления").show(ui,|ui|{ui.label(RichText::new("Windows проверяет разные марки устройств; GeForce дополнительно проверяем у NVIDIA. Intel/AMD и производитель ПК помогут подобрать то, чего нет в Windows Update.").small().color(MUTED));});ui.add_space(8.);
    let mut devices:Vec<_>=inv.devices.iter().collect();devices.sort_by_key(|d|{let newer=app.vendors.iter().any(|v|v.name.eq_ignore_ascii_case(&d.name)&&v.newer());let offered=app.updates.as_ref().is_some_and(|u|!u.for_device(d).is_empty());if newer{0}else if d.code!=0{1}else if offered{2}else if d.class.eq_ignore_ascii_case("Display"){3}else{4}});
    let q=app.filter.to_lowercase();let mut count=0;
    for d in devices{
        let kind=device_kind::classify(d);if !app.driver_category.is_empty()&&app.driver_category!=kind.name{continue}
        let offered=app.updates.as_ref().map(|u|u.for_device(d)).unwrap_or_default();let nv=app.vendors.iter().find(|v|v.name.eq_ignore_ascii_case(&d.name));let newer=nv.is_some_and(|v|v.newer());
        if app.only_updates&&offered.is_empty()&&!newer{continue}
        if app.only_issues&&d.code==0&&offered.is_empty()&&!newer{continue}
        if !format!("{} {} {} {} {} {}",d.name,d.class,d.version,d.provider,kind.name,kind.description).to_lowercase().contains(&q){continue}count+=1;
        let wu_done=app.updates.as_ref().is_some_and(|u|u.complete());
        let(status,color)=if d.code==28{("Нужен драйвер — устройство может не работать",RED)}else if d.code==22{("Устройство отключено в Windows",MUTED)}else if d.code<0{("Windows не сообщила состояние устройства",MUTED)}else if d.code!=0{("Windows сообщает о проблеме",RED)}else if newer{("Доступна новая версия NVIDIA",BLUE)}else if !offered.is_empty(){("Windows предлагает обновление",BLUE)}else if nv.is_some_and(|v|v.verified()){
            ("Новая версия Game Ready не требуется",GREEN)
        }else if d.version.is_empty(){("Устройством управляет Windows · версия не сообщена",MUTED)}else if wu_done{("Драйвер есть · Windows не предложила обновление",MUTED)}else{("Драйвер есть · проверка обновлений не завершена",MUTED)};
        egui::Frame::new().fill(Color32::WHITE).corner_radius(12.).inner_margin(16.).show(ui,|ui|{ui.set_width(ui.available_width());
            ui.horizontal(|ui|{widgets::icon(ui,kind.icon,BLUE);ui.label(RichText::new(kind.name).strong());});
            ui.add(egui::Label::new(RichText::new(&d.name).strong()).wrap());ui.label(RichText::new(kind.description).small().color(MUTED));ui.colored_label(color,status);
            ui.horizontal_wrapped(|ui|{ui.label(RichText::new(format!("У вас: {}",nv.filter(|v|!v.installed.is_empty()).map(|v|v.installed.as_str()).unwrap_or(if d.version.is_empty(){"версия не указана"}else{&d.version}))).color(MUTED));if let Some(v)=nv{if !v.latest.is_empty(){ui.label(RichText::new(format!("На сайте NVIDIA: {}",v.latest)).strong().color(BLUE));}}});
            if let Some(v)=nv{if !v.error.is_empty(){ui.label(RichText::new("Автопроверка NVIDIA не удалась. Можно воспользоваться официальным подбором ниже.").color(MUTED));}if newer&&ui.add(crate::widgets::primary("Обновить видеодрайвер")).clicked(){open(&v.url);}if newer{ui.label(RichText::new("1. Скачайте драйвер на открывшемся сайте NVIDIA.  2. Запустите установщик.  3. Вернитесь и нажмите «Проверить ПК».").small().color(MUTED));}}
            for u in &offered{ui.label(&u.title);}if !offered.is_empty(){if ui.add(crate::widgets::primary("Обновить через Windows")).clicked(){open("ms-settings:windowsupdate-optionalupdates");}ui.label(RichText::new("В открывшемся окне отметьте нужный драйвер и нажмите «Скачать и установить». Windows выбирает совместимый пакет, он не всегда новее по номеру.").small().color(MUTED));}
            if d.code==28{if ui.add(crate::widgets::button("Найти драйвер через Windows")).clicked(){open("ms-settings:windowsupdate");}}
            if d.code!=0&&d.code!=28{if ui.link("Открыть диспетчер устройств").clicked(){open("devmgmt.msc");}}
            if let Some((label,url))=device_kind::support(d,inv){if !newer&&offered.is_empty(){if ui.link(label).clicked(){open(url);}ui.label(RichText::new("Официальный сайт поможет подобрать драйвер. Это дополнительная проверка, наличие обновления ещё не подтверждено.").small().color(MUTED));}}
            crate::widgets::disclosure("Технические сведения").id_salt((&d.name,&d.hardware_ids)).show(ui,|ui|{ui.label(format!("Класс: {} · поставщик: {} · код Windows: {}",d.class,d.provider,d.code));ui.label(format!("Версия: {} · дата: {} · INF: {}",d.version,d.date,d.inf));for id in d.hardware_ids.iter().chain(&d.compatible_ids){ui.label(RichText::new(id).small());}if let Some(v)=nv{ui.label(format!("{} · {} · {}",v.channel,v.date,v.checked_at));if !v.error.is_empty(){ui.label(&v.error);}}ui.label("Отсутствие предложений Windows не доказывает, что на сайте производителя нет более новой версии.");});
        });ui.add_space(4.);
    }
    if count==0{ui.label("По этому фильтру ничего не найдено. Выберите все типы или очистите поиск.");}
}


