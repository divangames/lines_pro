use crate::{backend::Inventory,sensors::Sample,widgets::{self,Icon},title,val,MUTED};
use eframe::egui::{self,RichText};
use serde_json::Value;
#[derive(Default)]pub struct MemoryUi{pub selected:Option<usize>}
pub fn memory_type(code:u64)->String{match code{20=>"DDR",21=>"DDR2",24=>"DDR3",26=>"DDR4",27=>"LPDDR",28=>"LPDDR2",29=>"LPDDR3",30=>"LPDDR4",34=>"DDR5",35=>"LPDDR5",_=>return "Не сообщено BIOS".into()}.into()}
pub fn usage(v:&Value)->Option<(u64,u64,u64)>{let t=v["totalBytes"].as_u64()?;let a=v["availableBytes"].as_u64()?;if t==0||a>t{None}else{Some((t,t-a,a))}}
fn gb(n:u64)->String{format!("{:.1} ГБ",n as f64/(1u64<<30) as f64)}
fn numeric(v:&Value,key:&str,unit:&str)->String{v[key].as_u64().filter(|n|*n>0).map(|n|format!("{n} {unit}")).unwrap_or_else(||"Не сообщено BIOS".into())}
fn slot(v:&Value,i:usize)->String{let name=v["DeviceLocator"].as_str().unwrap_or("").trim();if name.is_empty(){format!("Модуль {}",i+1)}else if let Some((_,tail))=name.rsplit_once("DIMM"){let suffix=tail.trim_matches(['_','-',' ']);if !suffix.is_empty(){format!("Слот {suffix}")}else{name.to_owned()}}else{name.to_owned()}}
// Slot labels describe placement, never measured controller channel mode.
fn placement(memory:&[Value],slots:u64)->(&'static str,&'static str){
    if memory.is_empty(){return ("Расположение не определено","BIOS не сообщил установленные модули. Повторите проверку ПК.")}
    if slots==4&&memory.len()==2&&memory.iter().all(|m|m["FormFactor"].as_u64()==Some(8)){
        let mut labels:Vec<_>=memory.iter().map(|m|{let label=m["DeviceLocator"].as_str().unwrap_or("").to_uppercase().replace([' ','_','-'],"");label.rsplit_once("DIMM").map(|(_,tail)|tail.to_owned()).unwrap_or(label)}).collect();labels.sort();
        if labels==["DIMMA2","DIMMB2"]||labels==["A2","B2"]{
            return ("A2 + B2 · типичная схема для двух каналов","Приоритет: низкий. По обозначениям BIOS планки занимают типичную пару слотов на четырёхслотовой плате. Срочных изменений не требуется; точный порядок проверьте в инструкции вашей платы. Активный двухканальный режим этим не подтверждён.")
        }
        return ("Порядок установки стоит сверить с инструкцией","Приоритет: проверить при настройке ПК. На многих четырёхслотовых платах пару ставят в A2 и B2, но правило зависит от модели. Другие слоты не означают ошибку автоматически.")
    }
    if memory.len()==1{return ("Обнаружена одна планка","Приоритет: при необходимости повысить производительность. На платформах с несколькими каналами один модуль может ограничивать пропускную способность. Совместимость и порядок заполнения слотов определяет инструкция платы; это не признак неисправности.")}
    ("Схема каналов зависит от платформы","Приоритет: сверить схему в инструкции платы. Для 2, 8 и большего числа слотов, серверов и нескольких процессоров порядок заполнения различается. Число планок не равно числу каналов: одинаковое количество может работать в разных режимах.")
}
impl MemoryUi{
    pub fn show(&mut self,ui:&mut egui::Ui,inv:&Inventory,sample:&Sample){
        ui.label(title("Оперативная память",26.));ui.label(RichText::new("Общая память компьютера и каждая установленная планка").color(MUTED));ui.add_space(10.);
        let total:u64=inv.memory.iter().filter_map(|m|m["Capacity"].as_u64()).sum();let slots:u64=inv.memory_arrays.iter().filter_map(|m|m["MemoryDevices"].as_u64()).sum();
        widgets::section(ui,Icon::Memory,"Общая память",|ui|{
            ui.columns(2,|c|{widgets::row(&mut c[0],"Установлено",if inv.memory.is_empty(){"Нет данных".into()}else{gb(total)});widgets::row(&mut c[0],"Модулей / слотов",if slots>0{format!("{} / {}",inv.memory.len(),slots)}else{format!("{} / не сообщено",inv.memory.len())});let mut types:Vec<_>=inv.memory.iter().map(|v|memory_type(v["SMBIOSMemoryType"].as_u64().unwrap_or(0))).collect();types.sort();types.dedup();widgets::row(&mut c[1],"Тип",types.join(" · "));let mut speeds:Vec<_>=inv.memory.iter().map(|v|numeric(v,"ConfiguredClockSpeed","MT/s")).collect();speeds.sort();speeds.dedup();widgets::row(&mut c[1],"Текущая скорость",speeds.join(" · "));});
            ui.add_space(6.);let used=usage(&sample.memory);widgets::meter(ui,"ram-usage","Занято оперативной памяти",used.map(|(t,u,_)|u as f32/t as f32*100.),100.,"%");
            if let Some((t,u,a))=used{ui.horizontal_wrapped(|ui|{ui.label(format!("Занято {}",gb(u)));ui.label(format!("Доступно {}",gb(a)));ui.label(RichText::new(format!("Windows видит {} · замер {}",gb(t),sample.at)).small().color(MUTED));});}else{ui.label(RichText::new("Ожидаем данные о занятости памяти от Windows…").small().color(MUTED));}
        });
        let (placement_title,advice)=placement(&inv.memory,slots);
        ui.add_space(4.);
        ui.label(RichText::new(format!("Планок: {} · {}",inv.memory.len(),placement_title)).strong());
        ui.label(RichText::new("Активный режим каналов: не сообщён BIOS / Windows.").small().color(MUTED));
        crate::widgets::disclosure("Правильно ли установлены и на что это влияет?").show(ui,|ui|{
            ui.label(advice);
            ui.label("Несбалансированное заполнение каналов может снизить пропускную способность памяти. Влияние зависит от задачи: заметнее при работе встроенной графики и нагрузке на память. Это вопрос производительности, а не опасность для ПК.");
            ui.label("Одинаковый объём модулей сам по себе не подтверждает режим. Для проверки нужны сведения BIOS или утилита, читающая контроллер памяти. У DDR5 внутренние подканалы одного модуля не доказывают двухканальную установку планок.");
            ui.hyperlink_to("Рекомендации MSI по установке памяти","https://www.msi.com/support/technical_details/MB_Memory_Installation");
        });
        ui.add_space(6.);
        ui.horizontal_wrapped(|ui|{widgets::choice(ui,&mut self.selected,None,"Все планки");for(i,m)in inv.memory.iter().enumerate(){widgets::choice(ui,&mut self.selected,Some(i),slot(m,i));}});ui.add_space(8.);
        if self.selected.is_some_and(|i|i>=inv.memory.len()){self.selected=None;}
        if inv.memory.is_empty(){ui.label("Windows не сообщила сведения о планках. Повторите «Проверить ПК».");}
        for(i,v)in inv.memory.iter().enumerate().filter(|(i,_)|self.selected.is_none_or(|s|s==*i)){
            let detail=self.selected.is_some();widgets::section(ui,Icon::Memory,&format!("{} · {}",slot(v,i),gb(v["Capacity"].as_u64().unwrap_or(0))),|ui|{
                ui.columns(2,|c|{widgets::row(&mut c[0],"Производитель",val(v,"Manufacturer"));widgets::row(&mut c[0],"Артикул",val(v,"PartNumber"));widgets::row(&mut c[1],"Тип / формат",format!("{} · {}",memory_type(v["SMBIOSMemoryType"].as_u64().unwrap_or(0)),match v["FormFactor"].as_u64(){Some(8)=>"DIMM",Some(12)=>"SO-DIMM",_=>"формат не сообщён"}));widgets::row(&mut c[1],"Скорость сейчас",numeric(v,"ConfiguredClockSpeed","MT/s"));});
                if detail{ui.separator();ui.columns(2,|c|{widgets::row(&mut c[0],"Обозначение BIOS",val(v,"DeviceLocator"));widgets::row(&mut c[0],"Банк",val(v,"BankLabel"));widgets::row(&mut c[0],"Номинал SMBIOS",numeric(v,"Speed","MT/s"));widgets::row(&mut c[0],"Тактовая, расчёт",v["ConfiguredClockSpeed"].as_u64().filter(|n|*n>0).map(|n|format!("{:.0} МГц (MT/s ÷ 2)",n as f64/2.)).unwrap_or_else(||"Недоступно".into()));widgets::row(&mut c[1],"Напряжение",v["ConfiguredVoltage"].as_u64().filter(|n|*n>0).map(|n|format!("{:.2} В · SMBIOS",n as f64/1000.)).unwrap_or_else(||"Не сообщено BIOS".into()));widgets::row(&mut c[1],"Ранги",v["Attributes"].as_u64().map(|n|n&15).filter(|n|*n>0).map(|n|n.to_string()).unwrap_or_else(||"Не сообщено BIOS".into()));widgets::row(&mut c[1],"Ширина данных",numeric(v,"DataWidth","бит"));});}
            });
        }
        widgets::section(ui,Icon::Memory,"История использования памяти",|ui|{widgets::history_chart(ui,"memory-history",&sample.at,usage(&sample.memory).map(|(t,u,_)|u as f32/t as f32*100.),None);});
        widgets::section(ui,Icon::Settings,"Тайминги и профили",|ui|{widgets::row(ui,"XMP / EXPO / DOCP","Активный профиль не сообщается стандартным Windows SMBIOS.");widgets::row(ui,"CL · tRCD · tRP · tRAS","Текущие тайминги контроллера пока не считываются.");widgets::row(ui,"Каналы памяти","Не определены. Число планок не доказывает число активных каналов.");ui.label(RichText::new("Здесь показаны сведения BIOS и Windows. Базовый паспорт SPD DDR5 при доступном Intel I801 находится в подробном виде оборудования. SPD не подтверждает текущие тайминги или активный профиль. Цвет шкалы означает долю занятой памяти, а не неисправность.").small().color(MUTED));});
    }
}
#[cfg(test)]mod tests{use super::*;#[test]fn validates_memory_usage(){assert_eq!(usage(&serde_json::json!({"totalBytes":100,"availableBytes":40})),Some((100,60,40)));assert!(usage(&serde_json::json!({"totalBytes":100,"availableBytes":101})).is_none());assert!(usage(&Value::Null).is_none());}#[test]fn unknown_type_is_not_guessed(){assert_eq!(memory_type(34),"DDR5");assert_eq!(memory_type(0),"Не сообщено BIOS");}}
#[cfg(test)]mod placement_tests{
    use super::*;
    fn dimm(label:&str)->Value{serde_json::json!({"DeviceLocator":label,"FormFactor":8})}
    #[test]fn typical_pair_is_only_a_placement_hint(){let m=vec![dimm("Controller1-DIMMB2"),dimm("Controller0-DIMMA2")];let(t,a)=placement(&m,4);assert!(t.contains("типичная"));assert!(a.contains("не подтверждён"));}
    #[test]fn eight_slot_platform_never_uses_four_slot_rule(){let m=vec![dimm("DIMMA2"),dimm("DIMMB2")];assert!(placement(&m,8).0.contains("платформы"));let eight:Vec<_>=(1..=8).map(|n|dimm(&format!("DIMM{n}"))).collect();assert!(placement(&eight,8).0.contains("платформы"));}
    #[test]fn unknown_layout_and_laptop_do_not_get_a2_b2_approval(){let m=vec![dimm("Unknown1"),dimm("Unknown2")];assert!(!placement(&m,4).0.contains("типичная"));assert!(placement(&m,0).0.contains("платформы"));let m=vec![serde_json::json!({"DeviceLocator":"A2","FormFactor":12}),serde_json::json!({"DeviceLocator":"B2","FormFactor":12})];assert!(placement(&m,4).0.contains("платформы"));}
}

