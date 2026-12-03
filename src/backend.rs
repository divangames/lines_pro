use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{io::Read, path::{Path, PathBuf}, process::{Command, Stdio}, time::{Duration, Instant}};
use std::os::windows::process::CommandExt;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all="camelCase")]
pub struct Device {
    pub name: String, pub class: String, pub manufacturer: String,
    pub hardware_ids: Vec<String>, pub compatible_ids:Vec<String>, pub code: i32, pub version: String,
    pub provider: String, pub date: String, pub inf: String,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all="camelCase")]
pub struct Inventory {
    pub schema: u32, pub collected_at: String,
    pub board: Vec<Value>, pub bios: Vec<Value>, pub cpu: Vec<Value>,
    pub gpu: Vec<Value>, pub memory: Vec<Value>, pub memory_arrays:Vec<Value>,pub computer:Vec<Value>,pub disks: Vec<Value>,
    pub os: Vec<Value>, pub network: Vec<Value>,
    pub audio:Vec<Value>, pub monitors:Vec<Value>, pub batteries:Vec<Value>, pub volumes:Vec<Value>,
    pub devices: Vec<Device>, pub errors: Vec<String>,
    pub details:Vec<crate::system_details::Section>,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all="camelCase")]
pub struct Update {
    pub title: String, pub hardware_id: String, pub manufacturer: String,
    pub model: String, pub date: String, pub optional: bool,
}
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all="camelCase")]
pub struct Updates {
    pub checked_at: String, pub source: String, pub result_code: u32,
    pub updates: Vec<Update>, pub warnings: Vec<String>, pub error: String,
}
impl Updates {
    pub fn complete(&self) -> bool { self.result_code == 2 && self.error.is_empty() }
    pub fn for_device(&self, d: &Device) -> Vec<&Update> {
        self.updates.iter().filter(|u| !u.hardware_id.is_empty() && d.hardware_ids.iter().chain(&d.compatible_ids).any(|id| id.eq_ignore_ascii_case(&u.hardware_id))).collect()
    }
}

pub fn run_script(script: &str, timeout: Duration) -> Result<String, String> {
    if crate::runtime_policy::cancelled(){return Err("Проверка приостановлена: игра или ручная пауза".into())}
    let bytes: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    let system_root = std::env::var_os("SystemRoot").ok_or("SystemRoot отсутствует")?;
    let exe = PathBuf::from(system_root).join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let mut child = Command::new(exe).args(["-NoLogo","-NoProfile","-NonInteractive","-EncodedCommand",&encoded])
        .creation_flags(0x08004000).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let mut stdout = child.stdout.take().ok_or("Нет stdout")?;
    let mut stderr = child.stderr.take().ok_or("Нет stderr")?;
    let out = std::thread::spawn(move || { let mut s=Vec::new(); stdout.read_to_end(&mut s).map(|_|s) });
    let err = std::thread::spawn(move || { let mut s=Vec::new(); stderr.read_to_end(&mut s).map(|_|s) });
    let start=Instant::now();
    let status=loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if start.elapsed() < timeout&&!crate::runtime_policy::cancelled() => std::thread::sleep(Duration::from_millis(120)),
            _ => { let _=child.kill(); let _=child.wait(); let _=out.join(); let _=err.join(); return Err("Проверка не завершилась вовремя. Повторите её; проверьте доступ к Windows Update.".into()); }
        }
    };
    let raw=out.join().map_err(|_|"Ошибка чтения")?.map_err(|e|e.to_string())?;
    let errors_raw=err.join().map_err(|_|"Ошибка чтения")?.map_err(|e|e.to_string())?;
    let text=String::from_utf8_lossy(&raw);
    let errors=String::from_utf8_lossy(&errors_raw);
    if !status.success() { return Err(errors.chars().take(1200).collect()); }
    Ok(text.trim_start_matches('\u{feff}').trim().to_string())
}
pub fn inventory_quick() -> Result<Inventory,String> {
    serde_json::from_str(&run_script(include_str!("inventory.ps1"),Duration::from_secs(90))?).map_err(|e|format!("Ошибка данных оборудования: {e}"))
}
pub fn inventory() -> Result<Inventory,String> {
    let mut inv:Inventory=serde_json::from_str(&run_script(include_str!("inventory.ps1"),Duration::from_secs(90))?).map_err(|e|format!("Ошибка данных оборудования: {e}"))?;
    inv.details=crate::system_details::collect();
    if inv.memory.iter().any(|m|m["SMBIOSMemoryType"].as_u64()==Some(34)){inv.details.push(crate::spd::collect());}
    Ok(inv)
}
pub fn updates() -> Result<Updates,String> {
    serde_json::from_str(&run_script(include_str!("updates.ps1"),Duration::from_secs(240))?).map_err(|e|format!("Ошибка данных обновлений: {e}"))
}
pub fn export(inv: &Inventory, up: Option<&Updates>, dir: &Path) -> Result<PathBuf,String> {
    std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;
    let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
    let path=dir.join(format!("linea-{stamp}.json"));
    let data=serde_json::json!({"app":"// Линия", "version":env!("CARGO_PKG_VERSION"), "inventory":inv, "driverCheck":up,
        "coverage":"Windows Update. Отсутствие предложений не подтверждает последнюю версию у производителя. Серийные номера, MAC, IP и имя пользователя не собираются."});
    std::fs::write(&path,serde_json::to_vec_pretty(&data).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
    Ok(path)
}
pub fn reports_dir() -> PathBuf { std::env::current_exe().ok().and_then(|p|p.parent().map(|p|p.join("reports"))).unwrap_or_else(||PathBuf::from("reports")) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn hardware_match_is_exact_and_case_insensitive() {
        let d=Device {hardware_ids:vec!["PCI\\VEN_10DE&DEV_1234".into()],..Default::default()};
        let u=Updates {updates:vec![Update{hardware_id:"pci\\ven_10de&dev_1234".into(),..Default::default()},Update{hardware_id:"PCI\\VEN_10DE".into(),..Default::default()},Update::default()],..Default::default()};
        assert_eq!(u.for_device(&d).len(),1);
    }
    #[test] fn partial_search_is_never_complete() {
        assert!(!Updates{result_code:3,..Default::default()}.complete());
        assert!(!Updates{result_code:2,error:"offline".into(),..Default::default()}.complete());
        assert!(Updates{result_code:2,..Default::default()}.complete());
    }
    #[test]fn matches_exact_compatible_id_without_guessing_by_name(){
        let d=Device{compatible_ids:vec!["PCI\\VEN_8086&DEV_1901".into()],..Default::default()};
        let u=Updates{updates:vec![Update{hardware_id:"pci\\ven_8086&dev_1901".into(),..Default::default()},Update{hardware_id:"PCI\\VEN_8086".into(),..Default::default()},Update{title:"Intel".into(),..Default::default()}],..Default::default()};assert_eq!(u.for_device(&d).len(),1);
    }
}
