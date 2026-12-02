use crate::{backend::Inventory,sensors::{Sensors,number},widgets::{self,Icon},title,val,MUTED};
use eframe::egui::{self,RichText};

fn measured(v:&serde_json::Value,key:&str)->Option<f32>{number(v,key).filter(|v|*v>=0.)}
pub fn show(ui:&mut egui::Ui,sensors:&Sensors,inv:&Inventory,plan:&mut crate::power_plan::PowerPlan){
    ui.label(title("Питание",26.));sensors.status(ui);ui.add_space(8.);
    let sample=&sensors.sample;
    widgets::section(ui,Icon::Battery,"Питание системы",|ui|{
        unsafe {let mut p:windows_sys::Win32::System::Power::SYSTEM_POWER_STATUS=std::mem::zeroed();
            if windows_sys::Win32::System::Power::GetSystemPowerStatus(&mut p)!=0{
                if p.ACLineStatus<=1{widgets::row(ui,"Источник",if p.ACLineStatus==1{"Электросеть"}else{"Аккумулятор"});}
                if p.BatteryFlag!=255&&p.BatteryFlag&128==0{
                    if p.BatteryLifePercent<=100{widgets::meter(ui,"battery-charge","Заряд аккумулятора",Some(p.BatteryLifePercent as f32),100.,"%");}
                    widgets::row(ui,"Энергосбережение",if p.SystemStatusFlag==1{"Включено"}else{"Выключено"});
                }
            }
        }
        plan.ui(ui);
        if ui.add(widgets::button("Настройки питания Windows")).clicked(){crate::open("ms-settings:powersleep");}
    });
    for g in &sample.gpu{
        let power=measured(g,"power");let limit=measured(g,"powerLimit").filter(|v|*v>0.);
        if power.is_none()&&limit.is_none(){continue}
        widgets::section(ui,Icon::Gpu,&val(g,"name"),|ui|{
            ui.columns(2,|c|{
                if let Some(p)=power{widgets::row(&mut c[0],"Потребление",format!("{p:.1} Вт"));}
                if let Some(l)=limit{widgets::row(&mut c[1],"Лимит мощности",format!("{l:.0} Вт"));}
            });
            if let (Some(p),Some(l))=(power,limit){widgets::meter(ui,("power-budget",val(g,"bus")),"Доля лимита мощности",Some(p/l*100.),100.,"%");}
            ui.label(RichText::new("Датчик NVIDIA · потребление видеокарты, не всего компьютера").small().color(MUTED));
        });
    }
    let readings:Vec<_>=sample.electrical.iter().filter_map(|r|{
        let unit=match r["kind"].as_str()?{"Voltage"=>"В","Power"=>"Вт","Current"=>"А",_=>return None};
        // Negative voltage rails are valid measurements.
        Some((r,number(r,"value")?,unit))
    }).collect();
    if !readings.is_empty(){widgets::section(ui,Icon::Board,"Напряжения и мощность",|ui|{
        for (r,value,unit) in readings{widgets::row(ui,&format!("{} · {}",val(r,"device"),val(r,"name")),format!("{value:.3} {unit}"));}
        ui.label(RichText::new("Показания аппаратных датчиков установленного мониторинга").small().color(MUTED));
    });}
    let modules:Vec<_>=inv.memory.iter().filter_map(|m|measured(m,"ConfiguredVoltage").filter(|v|*v>0.).map(|v|(m,v/1000.))).collect();
    if !modules.is_empty(){widgets::section(ui,Icon::Memory,"Напряжение памяти",|ui|{
        for (m,v) in modules{widgets::row(ui,&val(m,"DeviceLocator"),format!("{v:.3} В"));}
        ui.label(RichText::new("Настройка, сообщённая BIOS · не текущее измерение датчика").small().color(MUTED));
    });}
    for b in &sample.batteries{widgets::section(ui,Icon::Battery,&val(b,"Name"),|ui|{
        if let Some(v)=measured(b,"DesignVoltage").filter(|v|*v>0.){widgets::row(ui,"Номинальное напряжение",format!("{:.2} В",v/1000.));}
        if let Some(v)=measured(b,"EstimatedChargeRemaining").filter(|v|*v<=100.){widgets::row(ui,"Заряд",format!("{v:.0}%"));}
    });}
    for name in &sample.psus{if !name.trim().is_empty(){widgets::section(ui,Icon::Battery,"Блок питания",|ui|{widgets::row(ui,"Модель",name);});}}
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn readings_never_turn_missing_values_into_zero(){
        assert_eq!(measured(&serde_json::json!({"power":"N/A"}),"power"),None);
        assert_eq!(measured(&serde_json::json!({"power":"NaN"}),"power"),None);
        assert_eq!(measured(&serde_json::json!({"power":-1}),"power"),None);
        assert_eq!(measured(&serde_json::json!({"power":"0.0"}),"power"),Some(0.));
    }
}

