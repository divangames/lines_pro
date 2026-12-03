use std::{path::{Path,PathBuf},process::Child,time::{Duration,Instant}};
pub fn data_dir()->PathBuf{std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Linea")}
pub fn trace(stage:&str,detail:&str){
    use std::io::Write;
    let dir=data_dir();let _=std::fs::create_dir_all(&dir);let file=dir.join("update-events.jsonl");
    if std::fs::metadata(&file).is_ok_and(|m|m.len()>256*1024){let _=std::fs::remove_file(dir.join("update-events.previous.jsonl"));let _=std::fs::rename(&file,dir.join("update-events.previous.jsonl"));}
    if let Ok(mut f)=std::fs::OpenOptions::new().create(true).append(true).open(file){let _=writeln!(f,"{}",serde_json::json!({"time":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs(),"pid":std::process::id(),"version":env!("CARGO_PKG_VERSION"),"stage":stage,"detail":detail}));}
}
pub struct ApplyJob{child:Child,prepared:PathBuf,result:PathBuf,started:Instant}
impl ApplyJob{
    pub fn spawn(file:&Path,digest:&str,version:&str)->Result<Self,String>{
        use std::os::windows::process::CommandExt;
        let script=file.with_file_name("apply.ps1");
        std::fs::write(&script,format!("\u{feff}{}",include_str!("app_update_apply.ps1").trim_start_matches('\u{feff}'))).map_err(|e|e.to_string())?;
        let prepared=file.with_file_name("prepared.json");let result=file.with_file_name("result.json");
        let token=format!("{:x}{:x}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
        let shell=PathBuf::from(std::env::var_os("SystemRoot").ok_or("SystemRoot отсутствует")?).join("System32/WindowsPowerShell/v1.0/powershell.exe");
        let target=std::env::current_exe().map_err(|e|e.to_string())?;
        let child=std::process::Command::new(shell).args(["-NoProfile","-NonInteractive","-ExecutionPolicy","Bypass","-File"]).arg(script).arg("-Archive").arg(file).arg("-TargetExe").arg(target).arg("-ExpectedHash").arg(digest).arg("-ParentId").arg(std::process::id().to_string()).arg("-Version").arg(version).arg("-Token").arg(token).creation_flags(0x08000200).spawn().map_err(|e|format!("Не удалось запустить установщик: {e}"))?;
        trace("installer_started",version);Ok(Self{child,prepared,result,started:Instant::now()})
    }
    pub fn poll(&mut self)->Result<bool,String>{
        // A dead installer is never treated as ready, even if it wrote the marker first.
        if let Some(code)=self.child.try_wait().map_err(|e|e.to_string())?{
            let detail=std::fs::read(&self.result).ok().and_then(|b|serde_json::from_slice::<serde_json::Value>(&b).ok()).and_then(|v|v["message"].as_str().map(str::to_owned)).unwrap_or_else(||format!("Установщик завершился до подготовки: {code}"));
            return Err(detail)
        }
        if self.prepared.is_file(){trace("installer_prepared","Можно закрыть старое приложение");return Ok(true)}
        if self.started.elapsed()>Duration::from_secs(30){let _=self.child.kill();let _=self.child.wait();return Err("Установщик не подтвердил готовность. Программа оставлена открытой.".into())}
        Ok(false)
    }
}
pub fn acknowledge(ctx:&eframe::egui::Context){
    let key=eframe::egui::Id::new("update-started-ack");if ctx.data(|d|d.get_temp::<bool>(key)).unwrap_or(false){return}
    let args:Vec<_>=std::env::args().collect();let Some(pair)=args.windows(2).find(|a|a[0]=="--updated")else{return};let token=&pair[1];
    if token.is_empty()||token.len()>64||!token.bytes().all(|c|c.is_ascii_hexdigit()){return}
    let dir=data_dir();let _=std::fs::create_dir_all(&dir);
    let value=serde_json::json!({"pid":std::process::id(),"version":env!("CARGO_PKG_VERSION"),"exe":std::env::current_exe().ok()});
    if std::fs::write(dir.join(format!("update-started-{token}.json")),value.to_string()).is_ok(){ctx.data_mut(|d|d.insert_temp(key,true));trace("restarted",env!("CARGO_PKG_VERSION"));}
}
