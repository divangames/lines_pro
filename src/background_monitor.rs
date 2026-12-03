use std::{sync::mpsc::{self,Receiver,Sender},time::{Instant,Duration}};
pub struct Monitor{control:Option<Sender<bool>>,rx:Option<Receiver<Result<(),String>>>,allowed:bool,pub status:String}
impl Default for Monitor{fn default()->Self{Self{control:None,rx:None,allowed:false,status:String::new()}}}
fn append(dir:&std::path::Path,data:&serde_json::Value)->Result<(),String>{use std::io::Write;std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;let file=dir.join("current.jsonl");if std::fs::metadata(&file).is_ok_and(|m|m.len()>2*1024*1024){let old=dir.join("previous.jsonl");if old.exists(){std::fs::remove_file(&old).map_err(|e|e.to_string())?}std::fs::rename(&file,old).map_err(|e|e.to_string())?}let mut f=std::fs::OpenOptions::new().create(true).append(true).open(file).map_err(|e|e.to_string())?;writeln!(f,"{data}").map_err(|e|e.to_string())}
impl Monitor{pub fn tick(&mut self,ctx:&eframe::egui::Context,allowed:bool){
 if self.control.is_none(){let(tx,commands)=mpsc::channel();let(results,rx)=mpsc::channel();self.control=Some(tx);self.rx=Some(rx);let ctx=ctx.clone();
  std::thread::spawn(move||{crate::runtime_policy::background_priority();let mut enabled=false;let mut last=Instant::now();let mut cpu=crate::cpu_times::CpuTimes::default();loop{
   match commands.recv_timeout(Duration::from_secs(5)){Ok(value)=>{if value&&!enabled{cpu=crate::cpu_times::CpuTimes::default();let _=cpu.read();last=Instant::now();}enabled=value},Err(mpsc::RecvTimeoutError::Disconnected)=>break,Err(mpsc::RecvTimeoutError::Timeout)=>{}}
   if !enabled{continue}let protected=crate::runtime_policy::protected_activity();crate::runtime_policy::set_game(protected);if protected||last.elapsed()<Duration::from_secs(30){continue}last=Instant::now();
   let result=(||{let total=cpu.read().and_then(|v|v.0);let gpu=crate::native_gpu::collect()?.into_iter().map(|g|serde_json::json!({"name":g["name"],"load":g["load"],"temperature":g["temperature"],"power":g["power"]})).collect::<Vec<_>>();let data=serde_json::json!({"time":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs(),"cpu_load":total,"gpu":gpu});let args:Vec<_>=std::env::args().collect();let dir=if let Some(p)=args.windows(2).find(|a|a[0]=="--runtime-probe"){std::path::PathBuf::from(&p[1]).join("monitoring")}else{std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).ok_or("Нет LOCALAPPDATA")?.join("Linea/monitoring")};append(&dir,&data)})();let _=results.send(result);ctx.request_repaint();
  }});
 }
 if self.allowed!=allowed{self.allowed=allowed;if let Some(tx)=&self.control{let _=tx.send(allowed);}}
 if let Some(result)=self.rx.as_ref().and_then(|r|r.try_recv().ok()){self.status=match result{Ok(())=>"Фоновый замер сохранён локально".into(),Err(e)=>format!("Фоновый замер: {e}")};}
}}

#[cfg(test)]mod tests{use super::*;
#[test]fn journal_rotation_keeps_only_two_bounded_files(){let dir=std::env::temp_dir().join(format!("linea-monitor-{}",std::process::id()));std::fs::create_dir_all(&dir).unwrap();for _ in 0..3{std::fs::write(dir.join("current.jsonl"),vec![b'x';2*1024*1024+1]).unwrap();append(&dir,&serde_json::json!({"cpu_load":12})).unwrap();}assert_eq!(std::fs::read_dir(&dir).unwrap().count(),2);assert!(std::fs::metadata(dir.join("current.jsonl")).unwrap().len()<100);assert!(std::fs::metadata(dir.join("previous.jsonl")).unwrap().len()<=2*1024*1024+1);std::fs::remove_file(dir.join("current.jsonl")).unwrap();std::fs::remove_file(dir.join("previous.jsonl")).unwrap();std::fs::remove_dir(dir).unwrap();}
}
