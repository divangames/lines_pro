use serde::{Deserialize,Serialize};

#[derive(Clone, Default, Deserialize,Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Health {
    pub physical: bool, pub number: Option<u32>, pub size: Option<u64>, pub interface: String,
    pub path: String, pub name: String, pub model: String,
    pub health: Option<u32>, pub hours: Option<u64>,
    pub temperature: Option<i64>, pub wear: Option<u64>,
    pub read_errors: Option<u64>, pub write_errors: Option<u64>, pub note: String,
    pub filesystem_health: Option<u32>, pub filesystem_status: String,
    pub smart_passed: Option<bool>, pub critical_warning: Option<u64>, pub media_errors: Option<u64>,
    pub smart_error: String,
    pub io_event_ids:Vec<u32>, pub crc_errors: Option<u64>, pub io_events: Option<u64>, pub checked_at: String, pub source: String,
    pub power_cycles: Option<u64>, pub unsafe_shutdowns: Option<u64>, pub read_bytes: Option<u64>, pub written_bytes: Option<u64>,
}
impl Health {
    pub fn smart_diagnostic(&self)->(String,&'static str,bool){
        let text=self.smart_error.to_lowercase();
        let code=regex::Regex::new(r"код\s+(\d+)").unwrap().captures(&text).map(|c|c[1].to_owned());
        let mut label=code.map(|c|format!("smartctl · код {c}")).unwrap_or_else(||"SMART · код не предоставлен".into());
        if text.contains("error=5"){label.push_str(" · Windows 5");}
        if ["error=5","access is denied","permission denied","admin rights","administrator","недостаточно прав"].iter().any(|v|text.contains(v)){
            return (format!("{label} · доступ ограничен"),"Windows или контроллер не разрешили чтение SMART. Повторите проверку с правами администратора. Если права уже есть, возможны ограничения драйвера или USB/SATA-контроллера.",true);
        }
        if text.contains("not supported")||text.contains("not implemented")||text.contains("не предоставил"){
            return (format!("{label} · часть команд не поддерживается"),"Накопитель или контроллер не поддерживает часть команд SMART. Это не доказывает неисправность. Автоматического исправления нет; можно проверить подключение и драйвер контроллера.",false);
        }
        if text.contains("ввода-вывода")||text.contains("input/output"){
            return (format!("{label} · ошибка обмена с диском"),"Возможны проблемы кабеля, питания, порта, контроллера или самого диска. Сохраните важные данные; проверьте соединение при выключенном ПК. Программное исправление не гарантируется.",false);
        }
        (label,"SMART не удалось прочитать полностью. Повторите проверку. Возможны ограничения подключения или драйвера; доступные показатели сохранены. Автоматическое исправление причины не определено.",false)
    }
    pub fn status(&self) -> &'static str {
        if self.physical {return if self.size.unwrap_or(0)==0{"Устройство не сообщает ёмкость"}else{"Нет доступного тома"};}
        if self.smart_passed==Some(false)||self.critical_warning.unwrap_or(0)>0||self.health==Some(2){return "Критическое состояние";}
        if self.filesystem_health.is_some_and(|v|v>0){return "Том требует проверки";}
        if self.io_events.unwrap_or(0)>0{return "Ошибки ввода-вывода";}
        if self.media_errors.unwrap_or(0)>0||self.crc_errors.unwrap_or(0)>0{return "Требует внимания";}
        if self.read_errors.unwrap_or(0)>0 || self.write_errors.unwrap_or(0)>0 || self.wear.unwrap_or(0)>=100 { return "Требует внимания"; }
        if !self.smart_error.is_empty(){return if self.smart_passed.is_some()||self.hours.is_some(){"Неполные данные SMART"}else{"SMART недоступен"};}
        if self.smart_passed==Some(true)&&self.health!=Some(1){return "SMART: без критических ошибок";}
        match self.health { Some(0)=>"Исправен по Windows", Some(1)=>"Требует внимания", Some(2)=>"Критическое состояние", _=>"Состояние недоступно" }
    }
}
pub fn collect() -> Result<Vec<Health>, String> {
    let exe=std::env::current_exe().map_err(|e|e.to_string())?;
    let portable=exe.parent().unwrap_or(std::path::Path::new(".")).join("tools/smartmontools/smartctl.exe");
    let development=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/smartmontools/smartctl.exe");
    let smart=if portable.is_file(){portable}else{development};
    let script=format!("$SmartctlPath='{}'\n{}",smart.to_string_lossy().replace('\'',"''"),include_str!("disk_health.ps1").trim_start_matches('\u{feff}'));
    let raw = crate::backend::run_script(&script, std::time::Duration::from_secs(60))
        .map_err(|_| "Windows не предоставила диагностику. Проверьте права доступа и повторите обновление.".to_string())?;
    serde_json::from_str(&raw).map_err(|_| "Не удалось прочитать диагностику Windows.".into())
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn physical_device_without_capacity_is_not_healthy(){
        let h:Health=serde_json::from_str(r#"{"physical":true,"number":0,"size":0,"health":0,"model":""}"#).unwrap();
        assert_eq!(h.status(),"Устройство не сообщает ёмкость");
        let unlettered=Health{physical:true,size:Some(4_000_000_000_000),..Default::default()};
        assert_eq!(unlettered.status(),"Нет доступного тома");
    }
    #[test] fn missing_values_are_not_healthy() { let h:Health=serde_json::from_str(r#"{"hours":null,"health":null}"#).unwrap(); assert_eq!(h.hours,None); assert_eq!(h.status(),"Состояние недоступно"); }
    #[test] fn errors_override_generic_health() { let h=Health{health:Some(0),read_errors:Some(1),..Default::default()}; assert_eq!(h.status(),"Требует внимания"); }
    #[test] fn hours_do_not_predict_health() { let h=Health{health:Some(0),hours:Some(90000),..Default::default()}; assert_eq!(h.status(),"Исправен по Windows"); }
    #[test] fn filesystem_errors_override_passed_smart() {let h=Health{health:Some(0),smart_passed:Some(true),filesystem_health:Some(1),..Default::default()};assert_eq!(h.status(),"Том требует проверки");}
    #[test] fn windows_io_errors_override_passed_smart(){let h=Health{smart_passed:Some(true),io_events:Some(12),..Default::default()};assert_eq!(h.status(),"Ошибки ввода-вывода");}
    #[test] fn command_failure_cannot_look_healthy(){let h=Health{health:Some(0),smart_error:"I/O error".into(),..Default::default()};assert_eq!(h.status(),"SMART недоступен");}
    #[test] fn partial_smart_keeps_hours_but_warns(){let h=Health{smart_passed:Some(true),hours:Some(5137),smart_error:"Command failed".into(),..Default::default()};assert_eq!(h.status(),"Неполные данные SMART");assert_eq!(h.hours,Some(5137));}
}
#[cfg(test)]mod diagnostic_tests{
 use super::*;
 #[test]fn win32_access_denied_is_not_media_failure(){let h=Health{smart_error:r"SMART: Smartctl open device failed: Error=5 (код 2)".into(),..Default::default()};let(code,_,admin)=h.smart_diagnostic();assert!(code.contains("код 2"));assert!(admin);}
 #[test]fn unsupported_commands_keep_available_hours(){let h=Health{hours:Some(5137),smart_error:"Read SMART failed: Function not implemented (код 4)".into(),..Default::default()};let(code,_,admin)=h.smart_diagnostic();assert!(code.contains("не поддерживается"));assert!(!admin);assert_eq!(h.hours,Some(5137));}
 #[test]fn admin_rights_in_long_output_take_priority(){let h=Health{smart_error:"Unavailable Write cache; Read SMART Log failed: Function requires admin rights (код 4)".into(),..Default::default()};assert!(h.smart_diagnostic().2);}
}

pub fn open_properties(path:&str)->Result<(),String>{
 use windows_sys::Win32::UI::{Shell::*,WindowsAndMessaging::SW_SHOWNORMAL};
 let bytes=path.as_bytes();if bytes.len()!=3||!bytes[0].is_ascii_alphabetic()||bytes[1]!=b':'||bytes[2]!=b'\\'{return Err("Неизвестный путь тома.".into())}
 let file:Vec<u16>=path.encode_utf16().chain(Some(0)).collect();let verb:Vec<u16>="properties\0".encode_utf16().collect();
 unsafe{let mut info:SHELLEXECUTEINFOW=std::mem::zeroed();info.cbSize=std::mem::size_of_val(&info)as u32;info.fMask=SEE_MASK_INVOKEIDLIST|SEE_MASK_NOASYNC;info.lpFile=file.as_ptr();info.lpVerb=verb.as_ptr();info.nShow=SW_SHOWNORMAL;if ShellExecuteExW(&mut info)==0{return Err("Windows не открыла свойства диска. Откройте их в Проводнике → Сервис.".into())}}Ok(())
}
