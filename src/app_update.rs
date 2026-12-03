use eframe::egui::{self,RichText};
use serde::{Deserialize,Serialize};
use std::{path::PathBuf,sync::mpsc::{self,Receiver},time::Duration};
#[derive(Serialize,Deserialize)]
#[serde(default)]
struct Settings{repository:String,skip:String,pending:String}
impl Default for Settings{fn default()->Self{Self{repository:"divangames/lines_pro".into(),skip:String::new(),pending:String::new()}}}
#[derive(Clone,Debug)]
struct Release{version:String,url:String,digest:String}
enum Event{Checked(Result<Option<Release>,String>),Downloaded(Result<PathBuf,String>)}
const SERVER:&str="https://updates.xn----otbakligi6k.xn--p1ai";
pub struct Updater{applying:Option<crate::app_update_job::ApplyJob>,manual_install:bool,idle:bool,probe:Option<(u8,std::time::Instant)>,auto_due:Option<std::time::Instant>,apply_allowed:bool,ready:Option<PathBuf>,settings:Settings,path:PathBuf,rx:Option<Receiver<Event>>,release:Option<Release>,pub blocked:bool,error:String,status:String,downloading:bool,preview:bool}
fn version(s:&str)->Option<[u64;3]>{let parts=s.strip_prefix('v').unwrap_or(s).split('.').map(str::parse::<u64>).collect::<Result<Vec<_>,_>>().ok()?;parts.try_into().ok()}
fn valid_repo(s:&str)->bool{let v:Vec<_>=s.split('/').collect();v.len()==2&&v.iter().all(|p|!p.is_empty()&&*p!="."&&*p!=".."&&p.bytes().all(|c|c.is_ascii_alphanumeric()||b"-_.".contains(&c)))}
fn select_release(repo:&str,value:serde_json::Value)->Result<Option<Release>,String>{
 if value["draft"]==true||value["prerelease"]==true{return Ok(None)}
 let tag=value["tag_name"].as_str().ok_or("Релиз не содержит номер версии.")?;
 let v=version(tag).ok_or("Номер релиза должен иметь вид v1.2.3.")?;
 if v<=version(env!("CARGO_PKG_VERSION")).unwrap(){return Ok(None)}
 let number=format!("{}.{}.{}",v[0],v[1],v[2]);let name=format!("Linea-{number}-x64.zip");
 let asset=value["assets"].as_array().and_then(|a|a.iter().find(|a|a["name"]==name)).ok_or_else(||format!("В релизе отсутствует portable-пакет {name}."))?;
 let url=asset["browser_download_url"].as_str().ok_or("Нет адреса пакета.")?;
 if !url.starts_with(&format!("https://github.com/{repo}/releases/download/")){return Err("Адрес пакета не принадлежит выбранному репозиторию.".into())}
 let digest=asset["digest"].as_str().and_then(|d|d.strip_prefix("sha256:")).filter(|d|d.len()==64&&d.bytes().all(|c|c.is_ascii_hexdigit())).ok_or("GitHub не предоставил SHA-256 пакета. Загрузка заблокирована.")?;
 Ok(Some(Release{version:number,url:url.into(),digest:digest.into()}))
}
fn run_update_script(script:&str,timeout:Duration)->Result<String,String>{
 // A GUI launched from PowerShell 7 can inherit its incompatible module path.
 // Restrict only this child to the built-in Windows PowerShell modules.
 let wrapped=format!("$env:PSModulePath=Join-Path $PSHOME 'Modules';$ProgressPreference='SilentlyContinue';[Console]::OutputEncoding=[Text.UTF8Encoding]::new();try{{{script}}}catch{{[Console]::Error.WriteLine($_.Exception.Message);exit 1}}");
 crate::backend::run_script(&wrapped,timeout)
}
fn check_github(repo:&str)->Result<Option<Release>,String>{
 if !valid_repo(repo){return Err("Укажите GitHub-репозиторий в формате владелец/имя.".into())}
 let script=format!("$ErrorActionPreference='Stop';[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12;$releases=Invoke-RestMethod -Uri 'https://api.github.com/repos/{repo}/releases?per_page=20' -Headers @{{'User-Agent'='Linea-Updater';'Accept'='application/vnd.github+json'}} -TimeoutSec 12;ConvertTo-Json -InputObject @($releases) -Depth 12 -Compress");
 let text=run_update_script(&script,Duration::from_secs(18)).map_err(|_|"Не удалось проверить релиз. Проверьте адрес репозитория и интернет; программа может продолжить работу.".to_owned())?;
 let values:Vec<serde_json::Value>=serde_json::from_str(&text).map_err(|_|"Сервис вернул некорректный ответ.")?;
 let latest=values.into_iter().filter(|v|v["draft"]!=true&&v["prerelease"]!=true).filter_map(|v|version(v["tag_name"].as_str().unwrap_or("")).map(|n|(n,v))).max_by_key(|(n,_)|*n);
 match latest{Some((_,value))=>select_release(repo,value),None=>Ok(None)}
}
fn select_server(value:serde_json::Value)->Result<Option<Release>,String>{
 let number=value["version"].as_str().ok_or("Нет версии сервера")?;let parsed=version(number).ok_or("Некорректная версия сервера")?;
 if parsed<=version(env!("CARGO_PKG_VERSION")).unwrap(){return Ok(None)}
 let canonical=format!("{}.{}.{}",parsed[0],parsed[1],parsed[2]);let expected=format!("{SERVER}/{canonical}/Linea-{canonical}-x64.zip");
 if value["url"].as_str()!=Some(expected.as_str()){return Err("Адрес пакета не принадлежит серверу обновлений".into())}
 let hash=value["sha256"].as_str().filter(|h|h.len()==64&&h.bytes().all(|c|c.is_ascii_hexdigit())).ok_or("Некорректный SHA-256")?;
 if !value["size"].as_u64().is_some_and(|s|s>0&&s<=200*1024*1024){return Err("Некорректный размер пакета".into())}
 Ok(Some(Release{version:canonical,url:expected,digest:hash.into()}))
}
fn manifest_url()->String{format!("{SERVER}/{}",if probe_requested(){"e2e.json"}else{"stable.json"})}
fn check(repo:&str)->Result<Option<Release>,String>{
 let manifest=manifest_url();
 let script=format!("$ErrorActionPreference='Stop';[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12;Invoke-RestMethod -Uri '{manifest}' -Headers @{{'User-Agent'='Linea-Updater'}} -TimeoutSec 10 | ConvertTo-Json -Depth 5 -Compress");
 match run_update_script(&script,Duration::from_secs(14)){
  Ok(body)=>select_server(serde_json::from_str(&body).map_err(|_|"Некорректный манифест сервера")?),
  Err(e)=>{crate::app_update_job::trace("server_check_failed",&e);if repo.is_empty(){Err(format!("Сервер обновлений недоступен: {e}"))}else{crate::app_update_job::trace("github_fallback",repo);check_github(repo)}}
 }
}
fn download(release:&Release)->Result<PathBuf,String>{
 crate::app_update_job::trace("download_started",&release.url);
 let dir=std::env::temp_dir().join(format!("linea-update-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));
 std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;let file=dir.join(format!("Linea-{}-x64.zip",release.version));
 let quote=|s:&str|s.replace('\'',"''");
 let script=format!("$ErrorActionPreference='Stop';[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12;Invoke-WebRequest -UseBasicParsing -Uri '{}' -OutFile '{}' -TimeoutSec 180;if((Get-FileHash -LiteralPath '{}' -Algorithm SHA256).Hash -ne '{}'){{throw 'SHA-256 mismatch'}}",quote(&release.url),quote(&file.to_string_lossy()),quote(&file.to_string_lossy()),release.digest);
 run_update_script(&script,Duration::from_secs(190)).map_err(|e|format!("Загрузка или SHA-256: {e}"))?;crate::app_update_job::trace("download_verified",&release.digest);Ok(file)
}
impl Updater{
 pub fn new(_ctx:&egui::Context)->Self{
  let path=std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Linea/update-settings.json");
  let settings=std::fs::read(&path).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default();
  let mut s=Self{applying:None,manual_install:false,idle:true,probe:None,auto_due:None,apply_allowed:false,ready:None,settings,path,rx:None,release:None,blocked:false,error:String::new(),status:String::new(),downloading:false,preview:false};
  let args:Vec<_>=std::env::args().collect();
  if probe_requested(){s.probe=Some((0,std::time::Instant::now()));return s;}
  if args.iter().any(|a|a=="--update-recovery"){
   s.blocked=true;s.error="Не удалось применить обновление. Проверьте права на папку и закройте другие окна Линии. Резервная копия сохранена рядом с загруженным пакетом.".into();return s;
  }
  if args.iter().any(|a|a=="--update-modal-preview"){s.preview=true;s.blocked=true;s.release=Some(Release{version:"0.2.0".into(),url:String::new(),digest:String::new()});}
  else if !args.iter().any(|a|a=="--ui-smoke"||a=="--exit-probe"||a=="--runtime-probe"){s.auto_due=Some(std::time::Instant::now()+Duration::from_secs(10));}
  s
 }
 fn save(&mut self)->bool{let r=(||{std::fs::create_dir_all(self.path.parent().unwrap())?;std::fs::write(&self.path,serde_json::to_vec_pretty(&self.settings).unwrap())})();if let Err(e)=r{self.error=format!("Не удалось сохранить выбор: {e}");false}else{true}}
 fn start(&mut self,ctx:&egui::Context){if self.rx.is_some()||self.applying.is_some()||self.ready.is_some(){return}crate::app_update_job::trace("check_requested",&manifest_url());let(tx,rx)=mpsc::channel();self.rx=Some(rx);self.error.clear();self.release=None;self.status="Проверяем новую версию Линии…".into();let repo=self.settings.repository.trim().to_owned();let ctx=ctx.clone();std::thread::spawn(move||{crate::runtime_policy::low_priority();let _=tx.send(Event::Checked(check(&repo)));ctx.request_repaint();});}
 fn install(&mut self,ctx:&egui::Context,manual:bool){if self.preview||self.downloading||self.applying.is_some(){return}self.manual_install=manual;crate::app_update_job::trace("install_requested",if manual{"explicit"}else{"scheduled"});let Some(release)=self.release.clone()else{return};let(tx,rx)=mpsc::channel();self.rx=Some(rx);self.downloading=true;self.error.clear();self.status="Скачиваем и проверяем обновление…".into();let ctx=ctx.clone();std::thread::spawn(move||{crate::runtime_policy::low_priority();let _=tx.send(Event::Downloaded(download(&release)));ctx.request_repaint();});}
 pub fn show(&mut self,ctx:&egui::Context)->bool{
  if let Some(event)=self.rx.as_ref().and_then(|r|r.try_recv().ok()){
   self.rx=None;
   match event{
    Event::Checked(Ok(Some(r)))=>{let pending=self.settings.pending==r.version;if self.settings.skip==r.version&&!pending{self.blocked=false;self.status="Версия пропущена.".into()}else{self.status=format!("Доступна Линия {}",r.version);self.release=Some(r);if pending&&self.apply_allowed{self.blocked=true;self.install(ctx,false)}}},
    Event::Checked(Ok(None))=>{self.blocked=false;self.status="Новых опубликованных версий не найдено.".into();self.settings.pending.clear();self.save();},
    Event::Checked(Err(e))=>{crate::app_update_job::trace("check_failed",&e);self.error=e;},
    Event::Downloaded(result)=>{self.downloading=false;match result{Err(e)=>{crate::app_update_job::trace("download_failed",&e);self.error=e;},Ok(file)=>{
     self.ready=Some(file);self.status="Обновление загружено; ожидаем завершения текущих проверок".into();
    }}}
   }
  }
  if can_apply(self.idle,self.apply_allowed,self.manual_install){if let Some(file)=self.ready.take(){let r=self.release.as_ref().unwrap();match crate::app_update_job::ApplyJob::spawn(&file,&r.digest,&r.version){Ok(job)=>{self.applying=Some(job);self.status="Подготавливаем установку…".into();},Err(e)=>{crate::app_update_job::trace("prepare_failed",&e);self.error=e}}}}
  if let Some(job)=&mut self.applying{match job.poll(){Ok(true)=>{self.settings.pending.clear();self.save();return true},Err(e)=>{crate::app_update_job::trace("prepare_failed",&e);self.error=e;self.applying=None;},Ok(false)=>{ctx.request_repaint_after(Duration::from_millis(100));}}}
  if self.blocked{
   egui::Modal::new(egui::Id::new("app-update")).frame(egui::Frame::new().fill(egui::Color32::WHITE).corner_radius(16.).inner_margin(24.)).show(ctx,|ui|{
    ui.set_width(620.);ui.horizontal(|ui|{crate::widgets::icon(ui,crate::widgets::Icon::Download,crate::BLUE);ui.label(crate::title("Обновление Линии",22.));ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{crate::window_bar::controls(ui,false);});});ui.add_space(12.);
    if let Some(r)=&self.release{ui.label(RichText::new(format!("Доступна версия {} · у вас {}",r.version,env!("CARGO_PKG_VERSION"))).strong());ui.label("Линия сохранит резервную копию, обновит файлы программы и перезапустится. Ваши настройки и отчёты сохранятся.");ui.add_space(8.);}
    if self.rx.is_some()||self.applying.is_some()||self.ready.is_some(){ui.horizontal(|ui|{ui.spinner();ui.label(&self.status);});ctx.request_repaint_after(Duration::from_millis(100));}
    if !self.error.is_empty(){ui.add(egui::Label::new(RichText::new(&self.error).color(crate::RED)).wrap());}
    ui.add_space(12.);
    if self.release.is_some(){
     ui.add_enabled_ui(!self.downloading&&self.applying.is_none()&&self.ready.is_none(),|ui|{crate::widgets::control_row(ui,|ui|{
      if ui.add(crate::widgets::primary(if self.error.is_empty(){"Обновить"}else{"Повторить обновление"})).clicked()&&!self.preview{self.install(ctx,true)}
      if ui.add(crate::widgets::button("Обновить со следующим запуском")).clicked()&&!self.preview{self.settings.pending=self.release.as_ref().unwrap().version.clone();self.settings.skip.clear();if self.save(){self.blocked=false}}
      if ui.add(crate::widgets::button("Пропустить эту версию")).clicked()&&!self.preview{self.settings.skip=self.release.as_ref().unwrap().version.clone();self.settings.pending.clear();if self.save(){self.blocked=false}}
     });});
    }else if !self.error.is_empty(){ui.horizontal(|ui|{if ui.add(crate::widgets::button("Повторить")).clicked(){self.start(ctx)}if ui.add(crate::widgets::button("Продолжить запуск")).clicked(){self.blocked=false;}});}
   });
  }false
 }
 pub fn background_tick(&mut self,ctx:&egui::Context,allowed:bool,idle:bool){self.apply_allowed=allowed;self.idle=idle;
  if let Some(due)=self.auto_due{if allowed&&std::time::Instant::now()>=due{self.auto_due=None;self.start(ctx)}else{ctx.request_repaint_after(Duration::from_secs(5));}}
  if allowed&&self.applying.is_none()&&!self.downloading&&self.rx.is_none()&&self.ready.is_none()&&self.error.is_empty()&&self.release.as_ref().is_some_and(|r|self.settings.pending==r.version){self.blocked=true;self.install(ctx,false);}
 }
 pub fn is_probe(&self)->bool{self.probe.is_some()}
 pub fn probe_tick(&mut self,ctx:&egui::Context)->bool{
  let Some((stage,start))=self.probe else{return false};ctx.request_repaint_after(Duration::from_millis(100));
  if !self.error.is_empty()||start.elapsed()>Duration::from_secs(150){crate::app_update_job::trace("probe_failed",&self.error);return true}
  if stage==0&&start.elapsed()>Duration::from_secs(2){self.probe=Some((1,start));self.start(ctx);}
  else if stage==1&&self.release.is_some()&&self.rx.is_none(){self.blocked=true;self.probe=Some((2,std::time::Instant::now()));}
  else if stage==2&&start.elapsed()>Duration::from_secs(5){self.probe=Some((3,std::time::Instant::now()));self.install(ctx,true);}
  false
 }
 pub fn status_ui(&mut self,ui:&mut egui::Ui){if self.rx.is_some(){ui.label(RichText::new(&self.status).small().color(crate::MUTED));}else if let Some(r)=&self.release{if ui.link(format!("Линия {} — обновить",r.version)).clicked(){self.blocked=true;}}else if !self.error.is_empty(){if ui.link("Обновления: повторить проверку").clicked(){self.start(ui.ctx());}}else if !self.status.is_empty(){ui.label(RichText::new(&self.status).small().color(crate::MUTED));}}
 pub fn settings_ui(&mut self,ui:&mut egui::Ui){crate::widgets::section(ui,crate::widgets::Icon::Download,"Обновление программы",|ui|{
  ui.label(format!("Линия {}",env!("CARGO_PKG_VERSION")));ui.label("Обновления с сервера Линии");ui.label(RichText::new("https://updates.линия-про.рф").small().color(crate::MUTED));
  ui.hyperlink_to("Резервные релизы на GitHub","https://github.com/divangames/lines_pro/releases");
  ui.label(RichText::new(&self.status).color(crate::MUTED));
  if ui.add_enabled(self.rx.is_none()&&self.applying.is_none()&&self.ready.is_none(),crate::widgets::button("Проверить обновления")).clicked(){self.settings.skip.clear();self.settings.pending.clear();if self.save(){self.start(ui.ctx());}}
  if self.release.is_some()&&ui.add(crate::widgets::button("Открыть обновление")).clicked(){self.blocked=true;}
  if !self.error.is_empty(){ui.colored_label(crate::RED,&self.error);}
 });}

}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn server_manifest_rejects_foreign_paths_hashes_and_sizes(){let valid=serde_json::json!({"version":"99.0.0","url":format!("{SERVER}/99.0.0/Linea-99.0.0-x64.zip"),"sha256":"a".repeat(64),"size":100});assert!(select_server(valid.clone()).unwrap().is_some());for (field,value) in [("url",serde_json::json!("https://other.invalid/app.zip")),("sha256",serde_json::json!("bad")),("size",serde_json::json!(0)),("size",serde_json::json!(201*1024*1024))]{let mut bad=valid.clone();bad[field]=value;assert!(select_server(bad).is_err());}assert!(select_server(serde_json::json!({"version":env!("CARGO_PKG_VERSION")})).unwrap().is_none());}
 #[test]fn compares_numeric_versions(){assert!(version("v0.10.0")>version("0.2.0"));assert_eq!(version("1.2.3-beta"),None);assert_eq!(version("1.2"),None);}
 #[test]fn rejects_script_and_path_in_repository(){for s in ["../repo","a/b/c","a/b'","https://github.com/a/b"]{assert!(!valid_repo(s));}assert!(valid_repo("owner/linea"));}
 #[test]fn release_requires_matching_asset_and_hash(){let current=version(env!("CARGO_PKG_VERSION")).unwrap();let next=format!("{}.{}.{}",current[0],current[1],current[2]+1);let mut v=serde_json::json!({"tag_name":format!("v{next}"),"assets":[{"name":format!("Linea-{next}-x64.zip"),"browser_download_url":format!("https://github.com/owner/linea/releases/download/v{next}/Linea-{next}-x64.zip"),"digest":format!("sha256:{}","a".repeat(64))}]});assert!(select_release("owner/linea",v.clone()).unwrap().is_some());v["assets"][0]["digest"]=serde_json::Value::Null;assert!(select_release("owner/linea",v).is_err());}
}

#[cfg(test)]mod interaction_tests{
 use super::*;
 fn frame(ctx:&egui::Context,u:&mut Updater,events:Vec<egui::Event>)->egui::FullOutput{ctx.run(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1060.,720.))),events,..Default::default()},|ctx|{u.show(ctx);})}
 fn click(ctx:&egui::Context,u:&mut Updater,label:&str){frame(ctx,u,vec![]);let out=frame(ctx,u,vec![]);let p=out.shapes.iter().find_map(|s|if let egui::Shape::Text(t)=&s.shape{(t.galley.text()==label).then(||t.pos+t.galley.rect.center().to_vec2())}else{None}).expect("button present");for pressed in [true,false]{frame(ctx,u,vec![egui::Event::PointerMoved(p),egui::Event::PointerButton{pos:p,button:egui::PointerButton::Primary,pressed,modifiers:Default::default()}]);}}
 #[test]fn postpone_and_skip_persist_selected_version_without_downloading(){
  for(label,pending)in[("Обновить со следующим запуском",true),("Пропустить эту версию",false)]{
   let path=std::env::temp_dir().join(format!("linea-updater-test-{}-{pending}.json",std::process::id()));let ctx=egui::Context::default();crate::configure(&ctx);
   let mut u=Updater{applying:None,manual_install:false,idle:true,probe:None,auto_due:None,apply_allowed:true,ready:None,settings:Settings::default(),path:path.clone(),rx:None,release:Some(Release{version:"0.2.0".into(),url:String::new(),digest:String::new()}),blocked:true,error:String::new(),status:String::new(),downloading:false,preview:false};
   click(&ctx,&mut u,label);assert!(!u.blocked);assert!(u.rx.is_none());let saved:Settings=serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();assert_eq!(if pending{saved.pending}else{saved.skip},"0.2.0");std::fs::remove_file(path).unwrap();
  }
 }
}

fn can_apply(idle:bool,automatic_allowed:bool,manual:bool)->bool{idle&&(automatic_allowed||manual)}
fn probe_requested()->bool{
 if !std::env::args().any(|a|a=="--update-e2e"){return false}
 let Some(root)=std::env::current_exe().ok().and_then(|p|p.parent()?.parent().map(std::path::Path::to_path_buf))else{return false};
 root.join("allow-update-e2e").is_file()&&std::env::var_os("LOCALAPPDATA").map(PathBuf::from)==Some(root.join("local"))&&std::env::temp_dir()==root.join("temp")
}
#[cfg(test)]mod explicit_update_tests{use super::*;
 #[test]fn manual_update_survives_background_pause_but_waits_for_active_work(){assert!(can_apply(true,false,true));assert!(!can_apply(true,false,false));assert!(!can_apply(false,true,true));}
}
pub fn policy_probe(path:&std::path::Path){
 crate::runtime_policy::set_paused(true);
 let old=std::thread::spawn(||{crate::runtime_policy::background_priority();crate::backend::run_script("Write-Output 'ok'",Duration::from_secs(10))}).join().unwrap();
 let fixed=std::thread::spawn(||{crate::runtime_policy::low_priority();crate::backend::run_script("Write-Output 'ok'",Duration::from_secs(10))}).join().unwrap();
 crate::runtime_policy::set_paused(false);let _=std::fs::write(path,serde_json::json!({"old_policy":old,"fixed_policy":fixed}).to_string());
}

#[cfg(test)]mod powershell_tests{
 use super::*;
 #[test]fn updater_resolves_windows_hash_command_and_parses_installer(){
  let path=std::env::temp_dir().join(format!("linea-installer-parse-{}.ps1",std::process::id()));
  std::fs::write(&path,format!("\u{feff}{}",include_str!("app_update_apply.ps1"))).unwrap();
  let quoted=path.to_string_lossy().replace('\'',"''");
  let script=format!("$ErrorActionPreference='Stop';$command=Get-Command Get-FileHash -ErrorAction Stop;$errors=$null;[void][System.Management.Automation.Language.Parser]::ParseFile('{quoted}',[ref]$null,[ref]$errors);if($errors.Count){{throw ($errors|Out-String)}};$command.ModuleName");
  let result=run_update_script(&script,Duration::from_secs(15));
  let _=std::fs::remove_file(path);
  assert_eq!(result.unwrap(),"Microsoft.PowerShell.Utility");
 }
}