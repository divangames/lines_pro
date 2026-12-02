use crate::{sensors::Sample,widgets,MUTED};
use eframe::egui::{self,RichText};
use std::collections::BTreeMap;
#[derive(Clone)]struct Reading{id:String,device:String,name:String,value:f64,unit:String,source:String}
#[derive(Clone,Default)]struct Stats{last:String,ranges:BTreeMap<String,(f64,f64)>,search:String,message:String}
fn readings(s:&Sample)->Vec<Reading>{
    let mut out=vec![];
    for g in &s.gpu{let device=crate::val(g,"name");for(key,name,unit)in [("temperature","Температура GPU","°C"),("hotspot","Горячая точка","°C"),("memoryTemperature","Температура памяти","°C"),("load","Загрузка GPU","%"),("coreClock","Частота GPU","МГц"),("memoryClock","Частота памяти","МГц"),("power","Мощность GPU","Вт"),("fanRpm","Вентилятор","об/мин"),("memoryUsed","Занято видеопамяти","МБ")]{if let Some(value)=crate::sensors::number(g,key){out.push(Reading{id:format!("gpu:{device}:{key}"),device:device.clone(),name:name.into(),value:value as f64,unit:unit.into(),source:crate::val(g,"source")});}}}
    for c in &s.cpu{if c["Name"].as_str()==Some("_Total"){if let Some(value)=crate::sensors::number(c,"PercentProcessorTime"){out.push(Reading{id:"cpu:load".into(),device:"CPU".into(),name:"Общая загрузка".into(),value:value as f64,unit:"%".into(),source:"Windows Performance Counters".into()});}}}
    for v in &s.monitoring{if let Some(value)=crate::sensors::number(v,"value"){let kind=crate::val(v,"kind");let unit=match kind.as_str(){"Temperature"=>"°C","Voltage"=>"В","Power"=>"Вт","Current"=>"А","Fan"=>"об/мин","Load"|"Control"|"Level"=>"%","Clock"=>"МГц","Data"=>"ГБ","SmallData"=>"МБ","Flow"=>"л/ч","Frequency"=>"Гц",_=>""};out.push(Reading{id:format!("{}:{}",crate::val(v,"source"),crate::val(v,"id")),device:crate::val(v,"device"),name:format!("{} · {kind}",crate::val(v,"name")),value:value as f64,unit:unit.into(),source:crate::val(v,"source")});}}
    out
}
fn csv_cell(s:&str)->String{let s=if s.starts_with(['=','+','-','@']){format!("'{s}")}else{s.into()};format!("\"{}\"",s.replace('"',"\"\""))}
fn csv(rows:&[Reading],stamp:&str)->String{let mut out=String::from("\u{feff}time,device,sensor,value,unit,source\r\n");for r in rows{out.push_str(&format!("{},{},{},{:.4},{},{}\r\n",csv_cell(stamp),csv_cell(&r.device),csv_cell(&r.name),r.value,csv_cell(&r.unit),csv_cell(&r.source)));}out}
pub fn show(ui:&mut egui::Ui,s:&Sample){
    ui.add_space(12.);ui.label(crate::title("Датчики",24.));ui.label(RichText::new("Текущие значения и минимум / максимум за сеанс просмотра").color(MUTED));
    let id=egui::Id::new("hardware-sensor-stats");let mut state=ui.ctx().data(|d|d.get_temp::<Stats>(id).unwrap_or_default());let rows=readings(s);
    if state.last!=s.at{for r in &rows{let range=state.ranges.entry(r.id.clone()).or_insert((r.value,r.value));range.0=range.0.min(r.value);range.1=range.1.max(r.value);}state.last=s.at.clone();}
    ui.horizontal_wrapped(|ui|{widgets::text_input(ui,&mut state.search,260.,"Найти датчик");if ui.add(widgets::button("Сбросить мин./макс.")).clicked(){state.ranges.clear();state.last.clear();}if ui.add_enabled(!rows.is_empty(),widgets::button("Сохранить CSV")).clicked(){let dir=crate::backend::reports_dir();let path=dir.join(format!("sensors-{}.csv",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));state.message=match std::fs::create_dir_all(&dir).and_then(|_|std::fs::write(&path,csv(&rows,&s.at))){Ok(_)=>format!("Сохранено: {}",path.display()),Err(e)=>format!("Ошибка: {e}")};}});
    ui.label(RichText::new(if s.at.is_empty(){"Ожидание первого измерения…".into()}else{format!("Последний снимок: {} · опрос примерно раз в 3 секунды",s.at)}).small().color(MUTED));
    if s.monitoring.is_empty(){ui.label(RichText::new("Дополнительные датчики платы доступны только при поддержке собственным модулем или уже запущенным провайдером мониторинга. Недоступные показания не заменяются нулями.").small().color(MUTED));}
    for e in &s.errors{ui.colored_label(crate::RED,e);}
    if !state.message.is_empty(){ui.label(&state.message);}
    let q=state.search.trim().to_lowercase();let visible:Vec<_>=rows.iter().filter(|r|format!("{} {}",r.device,r.name).to_lowercase().contains(&q)).collect();
    if visible.is_empty(){ui.label(if rows.is_empty(){"Доступных показаний пока нет."}else{"Датчики по запросу не найдены."});}
    for r in visible{egui::Frame::new().fill(egui::Color32::WHITE).corner_radius(10.).inner_margin(12.).show(ui,|ui|{ui.set_width(ui.available_width());ui.horizontal_wrapped(|ui|{ui.label(&r.name);ui.label(RichText::new(format!("{:.1} {}",r.value,r.unit)).color(crate::BLUE));if let Some((min,max))=state.ranges.get(&r.id){ui.label(RichText::new(format!("мин. {min:.1} · макс. {max:.1}")).small().color(MUTED));}});ui.label(RichText::new(format!("{} · {}",r.device,r.source)).small().color(MUTED));});}
    ui.ctx().data_mut(|d|d.insert_temp(id,state));
}
#[cfg(test)]mod tests{use super::*;
#[test]fn missing_sensor_is_not_zero(){let s=Sample{gpu:vec![serde_json::json!({"name":"GPU","temperature":null,"load":0})],..Default::default()};let r=readings(&s);assert_eq!(r.len(),1);assert_eq!(r[0].value,0.);}
#[test]fn csv_quotes_and_formula(){assert_eq!(csv_cell("=test"),"\"'=test\"");assert_eq!(csv_cell("a\"b"),"\"a\"\"b\"");}
}
