//! Cleanup rules adapted from Roomy (MIT), krezio, commit 46283e6.
//! Scanning is read-only. Plans are reviewed before any deletion.
use serde::{Serialize,Deserialize};
use std::{path::{Path,PathBuf},fs,time::{SystemTime,Duration},sync::{Arc,atomic::{AtomicBool,Ordering}},os::windows::{fs::MetadataExt,ffi::OsStrExt}};
use winreg::{RegKey,enums::*};
use windows_sys::Win32::{Foundation::*,Storage::FileSystem::*};

#[derive(Clone,Serialize,Deserialize)]
pub struct Candidate {pub category:String,pub name:String,pub path:PathBuf,pub bytes:u64,pub count:usize,pub review:bool,pub action:String,pub min_age:u64,#[serde(skip)]pub selected:bool}
#[derive(Clone,Default,Serialize,Deserialize)]
pub struct Scan {pub items:Vec<Candidate>,pub skipped:usize,pub cancelled:bool}
#[derive(Clone,Default,Serialize,Deserialize)]
pub struct CleanResult {pub freed:u64,pub files:usize,pub skipped:usize,pub recycled:u64}
#[derive(Clone)]
pub struct MapEntry {pub path:PathBuf,pub bytes:u64,pub directory:bool}
pub fn human(n:u64)->String {if n>=1<<30{format!("{:.2} ГБ",n as f64/(1u64<<30) as f64)}else if n>=1<<20{format!("{:.1} МБ",n as f64/(1u64<<20) as f64)}else{format!("{} КБ",n/1024)}}
fn env(k:&str)->PathBuf{std::env::var_os(k).map(PathBuf::from).unwrap_or_default()}
fn norm(p:&Path)->String {p.to_string_lossy().replace('/' , "\\").trim_start_matches(r"\?\").trim_end_matches('\\').to_lowercase()}
fn cancelled(c:&AtomicBool)->bool{c.load(Ordering::Relaxed)}
pub fn trusted(p:&Path)->bool {
    if !p.is_absolute() || p.components().any(|x|matches!(x,std::path::Component::ParentDir)){return false}
    for a in p.ancestors(){match fs::symlink_metadata(a){Ok(m) if m.file_attributes()&0x400==0=>{},_=>return false}}
    true
}
fn children(p:&Path)->Vec<PathBuf>{if !trusted(p){return vec![]}fs::read_dir(p).map(|i|i.filter_map(Result::ok).map(|e|e.path()).filter(|p|fs::symlink_metadata(p).is_ok_and(|m|m.file_attributes()&0x400==0)).collect()).unwrap_or_default()}
fn walk(p:&Path,c:&AtomicBool,visit:&mut impl FnMut(&Path,&fs::Metadata),skipped:&mut usize) {
    let mut stack=vec![p.to_path_buf()];
    while let Some(p)=stack.pop(){if cancelled(c){return}if !trusted(&p){*skipped+=1;continue}
        let Ok(m)=fs::symlink_metadata(&p)else{*skipped+=1;continue};
        if m.is_dir(){if p.file_name().is_some_and(|n|n.eq_ignore_ascii_case(".net")){continue}visit(&p,&m);match fs::read_dir(&p){Ok(es)=>{for e in es {match e{Ok(e)=>stack.push(e.path()),Err(_)=>*skipped+=1}}},Err(_)=>*skipped+=1}}
        else if m.is_file(){visit(&p,&m);}
    }
}
fn old(m:&fs::Metadata,days:u64)->bool {days==0 || m.modified().ok().and_then(|t|SystemTime::now().duration_since(t).ok()).is_some_and(|d|d>=Duration::from_secs(days*86400))}
fn measure(p:&Path,days:u64,c:&AtomicBool,skipped:&mut usize)->(u64,usize,SystemTime){let(mut size,mut count,mut newest)=(0,0,SystemTime::UNIX_EPOCH);walk(p,c,&mut|_,m|{if let Ok(t)=m.modified(){newest=newest.max(t)}if m.is_file()&&old(m,days){size+=m.len();count+=1}},skipped);(size,count,newest)}
fn add(s:&mut Scan,category:&str,name:&str,p:PathBuf,days:u64,review:bool,c:&AtomicBool){if !p.exists()||cancelled(c){return}let(b,n,_)=measure(&p,days,c,&mut s.skipped);if b>0{s.items.push(Candidate{category:category.into(),name:name.into(),path:p,bytes:b,count:n,review,action:"delete".into(),min_age:days,selected:!review})}}
fn bits(s:&mut Scan,name:&str,p:PathBuf,c:&AtomicBool){for b in["Cache","Code Cache","GPUCache"]{add(s,"Кэш приложений",name,p.join(b),0,false,c)}}
fn chromium_under(s:&mut Scan,name:&str,p:&Path,c:&AtomicBool,depth:usize){if depth>6||cancelled(c){return}for d in children(p){if !d.is_dir(){continue}let name_part=d.file_name().unwrap_or_default().to_string_lossy();if ["Cache","Code Cache","GPUCache"].contains(&name_part.as_ref())&&(p.join("Code Cache").is_dir()||p.join("GPUCache").is_dir()||p.join("Cache/Cache_Data").is_dir()){add(s,"Кэш приложений",name,d,0,false,c)}else{chromium_under(s,name,&d,c,depth+1)}}}
pub fn downloads()->PathBuf{RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\User Shell Folders").and_then(|k|k.get_value::<String,_>("{374DE290-123F-4565-9164-39C4925E467B}")).map(|s|PathBuf::from(s.replace("%USERPROFILE%",&env("USERPROFILE").to_string_lossy()))).unwrap_or_else(|_|env("USERPROFILE").join("Downloads"))}
pub fn steam_libraries()->Vec<PathBuf>{let root=RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").and_then(|k|k.get_value::<String,_>("SteamPath")).map(PathBuf::from).unwrap_or_else(|_|env("ProgramFiles(x86)").join("Steam"));let mut out=vec![];if trusted(&root){out.push(root.clone());if let Ok(t)=fs::read_to_string(root.join("steamapps/libraryfolders.vdf")){let re=regex::Regex::new(r#""path"\s+"([^"]+)""#).unwrap();for cap in re.captures_iter(&t){let p=PathBuf::from(cap[1].replace("\\\\","\\"));if trusted(&p)&&!out.iter().any(|x|norm(x)==norm(&p)){out.push(p)}}}}out}
fn steam_games(s:&mut Scan,c:&AtomicBool){for lib in steam_libraries(){for p in children(&lib.join("steamapps")){if cancelled(c){return}if p.extension().is_none_or(|x|x!="acf"){continue}let Ok(t)=fs::read_to_string(p)else{continue};let get=|key:&str|regex::Regex::new(&format!(r#"(?i)"{key}"\s+"([^"]*)""#)).ok().and_then(|r|r.captures(&t).map(|x|x[1].to_string()));let(Some(id),Some(name),Some(dir),Some(last))=(get("appid"),get("name"),get("installdir"),get("LastPlayed"))else{continue};if !id.chars().all(|x|x.is_ascii_digit())||id=="228980"{continue}let size=get("SizeOnDisk").and_then(|x|x.parse::<u64>().ok()).unwrap_or(0);let last=last.parse::<u64>().unwrap_or(u64::MAX);let now=SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs();if size<1<<30||now.saturating_sub(last)<60*86400{continue}s.items.push(Candidate{category:"Давно не запускались".into(),name,path:lib.join("steamapps/common").join(dir),bytes:size,count:0,review:true,action:format!("steam://uninstall/{id}"),min_age:0,selected:false});}}}
fn installed_names()->Vec<String>{let mut names=vec![];for h in[HKEY_CURRENT_USER,HKEY_LOCAL_MACHINE]{for flags in[KEY_READ|KEY_WOW64_64KEY,KEY_READ|KEY_WOW64_32KEY]{if let Ok(root)=RegKey::predef(h).open_subkey_with_flags("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",flags){for k in root.enum_keys().filter_map(Result::ok){if let Ok(k)=root.open_subkey(k){for field in["DisplayName","Publisher","InstallLocation"]{if let Ok(n)=k.get_value::<String,_>(field){names.push(n.to_lowercase().chars().filter(|c|c.is_alphanumeric()).collect());for w in n.split(|c:char|!c.is_alphanumeric()){if w.len()>=4{names.push(w.to_lowercase())}}}}}}}}}for root in[env("ProgramFiles"),env("ProgramFiles(x86)"),env("LOCALAPPDATA").join("Programs"),env("LOCALAPPDATA").join("Packages")]{for p in children(&root){if let Some(n)=p.file_name(){names.push(n.to_string_lossy().to_lowercase().chars().filter(|c|c.is_alphanumeric()).collect())}}}names}
fn leftovers(s:&mut Scan,c:&AtomicBool){let installed=installed_names();let never="microsoft|windows|packages|temp|programs|publishers|comms|connecteddevicesplatform|d3dscache|crashdumps|isolatedstorage|virtualstore|placeholdertilelogofolder|package cache|microsoft help|microsoft_corporation|microsoftedge|history|application data|nvidia|nvidia corporation|amd|ati|intel|realtek|npm|npm-cache|pip|yarn|nuget|pnpm|pnpm-cache|node-gyp|python|java|sun|oracle|adobe|google|mozilla|bravesoftware|opera software|vivaldi|chromium|steam|discord|spotify|slack|code|battle.net|epicgameslauncher|electronic arts|ubisoft game launcher|riot games|gog.com|roomy|framecalm|squirreltemp|downloaded installations|elevateddiagnostics|linea";for root in[env("LOCALAPPDATA"),env("APPDATA"),env("USERPROFILE").join("AppData/LocalLow")]{for p in children(&root){if cancelled(c){return}if !p.is_dir(){continue}let n=p.file_name().unwrap_or_default().to_string_lossy().to_string();let lower=n.to_lowercase();if lower.starts_with(['.','{'])||never.split('|').any(|x|x==lower){continue}let cleaned:String=lower.chars().filter(|c|c.is_alphanumeric()).collect();if cleaned.len()<4||installed.iter().any(|i|(i.len()>=4&&cleaned.contains(i))||i.contains(&cleaned)){continue}let(b,count,newest)=measure(&p,0,c,&mut s.skipped);if b>=50*1024*1024&&SystemTime::now().duration_since(newest).is_ok_and(|d|d.as_secs()>=90*86400){s.items.push(Candidate{category:"Возможные остатки приложений".into(),name:n,path:p,bytes:b,count,review:true,action:"delete".into(),min_age:0,selected:false})}}}}
pub fn scan(c:Arc<AtomicBool>,progress:impl Fn(&str),quick:bool)->Scan{
    let mut s=Scan::default();let local=env("LOCALAPPDATA");let roaming=env("APPDATA");let win=env("SystemRoot");let pd=env("ProgramData");
    progress("Временные файлы");add(&mut s,"Временные файлы","Файлы старше суток",std::env::temp_dir(),1,false,&c);
    progress("Кэш браузеров");
    for(name,sub)in[("Google Chrome","Google/Chrome/User Data"),("Microsoft Edge","Microsoft/Edge/User Data"),("Brave","BraveSoftware/Brave-Browser/User Data"),("Vivaldi","Vivaldi/User Data"),("Chromium","Chromium/User Data")]{let root=local.join(sub);for b in["ShaderCache","GrShaderCache","GraphiteDawnCache"]{add(&mut s,"Кэш браузеров",name,root.join(b),0,false,&c)}for p in children(&root){let n=p.file_name().unwrap_or_default().to_string_lossy();if n=="Default"||n=="Guest Profile"||n.starts_with("Profile "){for b in["Cache","Code Cache","GPUCache"]{add(&mut s,"Кэш браузеров",name,p.join(b),0,false,&c)}}}}
    for p in children(&local.join("Mozilla/Firefox/Profiles")){add(&mut s,"Кэш браузеров","Firefox",p.join("cache2"),0,false,&c)}for n in["Opera Stable","Opera GX Stable"]{add(&mut s,"Кэш браузеров",n,local.join("Opera Software").join(n).join("Cache"),0,false,&c)}
    progress("Кэш приложений");for(name,p)in[("Discord","discord"),("Discord PTB","discordptb"),("Discord Canary","discordcanary"),("Slack","Slack"),("Teams classic","Microsoft/Teams"),("VS Code","Code")]{bits(&mut s,name,roaming.join(p),&c)}
    for p in children(&local.join("Packages/MSTeams_8wekyb3d8bbwe/LocalCache/Microsoft/MSTeams/EBWebView")){let n=p.file_name().unwrap_or_default().to_string_lossy();if n=="Default"||n.starts_with("WV2Profile"){bits(&mut s,"Teams",p,&c)}}
    bits(&mut s,"Spotify",local.join("Spotify/Browser"),&c);
    for(name,p)in[("Spotify",local.join("Spotify/Data")),("Spotify Store",local.join("Packages/SpotifyAB.SpotifyMusic_zpdnekdrzrea0/LocalCache/Spotify/Data")),("VS Code",roaming.join("Code/CachedData")),("VS Code VSIX",roaming.join("Code/CachedExtensionVSIXs")),("Steam",local.join("Steam/htmlcache")),("npm",local.join("npm-cache/_cacache")),("pip",local.join("pip/Cache")),("Yarn",local.join("Yarn/Cache")),("NuGet",local.join("NuGet/v3-cache"))]{add(&mut s,"Кэш приложений",name,p,0,false,&c)}
    for p in children(&local.join("EpicGamesLauncher/Saved")){if p.file_name().is_some_and(|n|n.to_string_lossy().starts_with("webcache")){add(&mut s,"Кэш приложений","Epic Games",p,0,false,&c)}}
    for(name,p)in[("Battle.net","Battle.net"),("EA app","Electronic Arts/EA Desktop"),("Ubisoft Connect","Ubisoft Game Launcher"),("Riot Client","Riot Games/Riot Client"),("GOG Galaxy","GOG.com/Galaxy")]{chromium_under(&mut s,name,&local.join(p),&c,0)}
    progress("Отчёты об ошибках");for(name,p)in[("Дампы приложений",local.join("CrashDumps")),("Отчёты Windows",local.join("Microsoft/Windows/WER"))]{add(&mut s,"Отчёты об ошибках",name,p,0,false,&c)}
    if quick {s.cancelled=cancelled(&c);return s}
    progress("Шейдеры и Windows");
    for p in["D3DSCache","NVIDIA/DXCache","NVIDIA/GLCache","NVIDIA Corporation/NV_Cache","AMD/DxCache","AMD/DxcCache","AMD/GLCache","AMD/VkCache","Intel/ShaderCache"]{add(&mut s,"Кэш шейдеров",p,local.join(p),0,true,&c)}
    add(&mut s,"Кэш шейдеров","NVIDIA",pd.join("NVIDIA Corporation/NV_Cache"),0,true,&c);for lib in steam_libraries(){add(&mut s,"Кэш шейдеров","Steam",lib.join("steamapps/shadercache"),0,true,&c)}
    for(name,p,days)in[("Загрузки Windows Update",win.join("SoftwareDistribution/Download"),0),("Delivery Optimization",win.join("ServiceProfiles/NetworkService/AppData/Local/Microsoft/Windows/DeliveryOptimization/Cache"),0),("Windows Temp",win.join("Temp"),1),("Minidump",win.join("Minidump"),0),("MEMORY.DMP",win.join("MEMORY.DMP"),0),("WER Archive",pd.join("Microsoft/Windows/WER/ReportArchive"),0),("WER Queue",pd.join("Microsoft/Windows/WER/ReportQueue"),0)]{add(&mut s,"Системные остатки · нужны права",name,p,days,true,&c)}
    progress("Загрузки и установщики");let dl=downloads();let extensions=["exe","msi","msix","msixbundle","appx","appxbundle"];let mut candidates=vec![];walk(&dl,&c,&mut|p,m|{if !m.is_file(){return}let ext=p.extension().unwrap_or_default().to_string_lossy().to_lowercase();let touched=m.created().unwrap_or(SystemTime::now()).max(m.modified().unwrap_or(SystemTime::now()));let days=SystemTime::now().duration_since(touched).unwrap_or_default().as_secs()/86400;let installer=extensions.contains(&ext.as_str());if (installer&&p.parent()==Some(dl.as_path())&&days>=7)||(!installer&&m.len()>=250*1024*1024&&days>=30&&m.accessed().ok().and_then(|t|SystemTime::now().duration_since(t).ok()).is_some_and(|d|d.as_secs()>=30*86400)){candidates.push(Candidate{category:if installer{"Старые установщики"}else{"Большие загрузки"}.into(),name:p.file_name().unwrap_or_default().to_string_lossy().into(),path:p.to_path_buf(),bytes:m.len(),count:1,review:true,action:"delete".into(),min_age:if installer{7}else{30},selected:false})}},&mut s.skipped);s.items.extend(candidates);
    progress("Игры Steam");steam_games(&mut s,&c);
    progress("Возможные остатки приложений");leftovers(&mut s,&c);
    let system=win.parent().unwrap_or(Path::new("C:\\"));
    for(name,path,action)in[("Windows.old",system.join("Windows.old"),"ms-settings:storagesense"),("Гибернация",system.join("hiberfil.sys"),"hibernate")]{if path.exists(){let(b,count,_)=measure(&path,0,&c,&mut s.skipped);s.items.push(Candidate{category:"Системные действия".into(),name:name.into(),path,bytes:b,count,review:true,action:action.into(),min_age:0,selected:false})}}
    let mut bin=windows_sys::Win32::UI::Shell::SHQUERYRBINFO{cbSize:std::mem::size_of::<windows_sys::Win32::UI::Shell::SHQUERYRBINFO>() as u32,i64Size:0,i64NumItems:0};
    unsafe{if windows_sys::Win32::UI::Shell::SHQueryRecycleBinW(std::ptr::null(),&mut bin)==0&&bin.i64Size>0{s.items.push(Candidate{category:"Корзина".into(),name:"Корзина Windows".into(),path:PathBuf::new(),bytes:bin.i64Size as u64,count:bin.i64NumItems as usize,review:true,action:"recycle-bin".into(),min_age:0,selected:false})}}
    s.items.sort_by(|a,b|a.category.cmp(&b.category).then(b.bytes.cmp(&a.bytes)));s.cancelled=cancelled(&c);s
}
fn protected(p:&Path)->bool {let n=norm(p);if n.len()<=3{return true}let mut roots=vec![env("SystemRoot"),env("SystemRoot").join("System32"),env("USERPROFILE"),env("ProgramFiles"),env("ProgramFiles(x86)"),env("ProgramData"),env("APPDATA"),env("LOCALAPPDATA"),downloads()];for name in["Desktop","Documents","Pictures","Videos","Music"]{roots.push(env("USERPROFILE").join(name))}roots.iter().any(|r|!r.as_os_str().is_empty()&&norm(r)==n)}
fn wide(p:&Path)->Vec<u16>{p.as_os_str().encode_wide().chain(Some(0)).collect()}
/// One checked handle is used for both final-path verification and deletion.
fn delete_checked(p:&Path,root:&Path,size:u64,modified:u64)->bool{
    if protected(p)||protected(root)||!trusted(root)||!trusted(p){return false}
    unsafe{
        let h=CreateFileW(wide(p).as_ptr(),DELETE|FILE_READ_ATTRIBUTES,FILE_SHARE_READ|FILE_SHARE_WRITE,std::ptr::null(),OPEN_EXISTING,FILE_FLAG_OPEN_REPARSE_POINT|FILE_FLAG_BACKUP_SEMANTICS,std::ptr::null_mut());
        if h==INVALID_HANDLE_VALUE{return false}
        let result=(||{
            let mut info:BY_HANDLE_FILE_INFORMATION=std::mem::zeroed();if GetFileInformationByHandle(h,&mut info)==0||info.dwFileAttributes&(0x400|0x10)!=0{return false}
            let actual_size=((info.nFileSizeHigh as u64)<<32)|info.nFileSizeLow as u64;
            let actual_modified=((info.ftLastWriteTime.dwHighDateTime as u64)<<32)|info.ftLastWriteTime.dwLowDateTime as u64;
            if size!=actual_size||modified!=actual_modified{return false}
            let mut buf=vec![0u16;32768];let n=GetFinalPathNameByHandleW(h,buf.as_mut_ptr(),buf.len() as u32,0);if n==0||n as usize>=buf.len(){return false}
            let real=String::from_utf16_lossy(&buf[..n as usize]).to_lowercase();
            let lexical=|path:&Path|{let s=path.to_string_lossy().replace('/',"\\").to_lowercase();if s.starts_with("\\\\?\\"){s}else{format!("\\\\?\\{s}")}};
            let expected=lexical(p);let root_real=lexical(root);
            if real!=expected||!(real==root_real||real.starts_with(&(root_real.trim_end_matches('\\').to_string()+"\\"))){return false}
            let disposition=FILE_DISPOSITION_INFO{DeleteFile:1};SetFileInformationByHandle(h,FileDispositionInfo,&disposition as *const _ as *const _,std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32)!=0
        })();CloseHandle(h);result
    }
}
fn recycle_file(p:&Path)->bool{
    if protected(p)||!trusted(p)||!p.is_file(){return false}
    // Shell owns confirmation for oversized files; no silent permanent-delete fallback.
    let mut from=wide(p);from.push(0);
    unsafe{let mut op:windows_sys::Win32::UI::Shell::SHFILEOPSTRUCTW=std::mem::zeroed();op.wFunc=windows_sys::Win32::UI::Shell::FO_DELETE;op.pFrom=from.as_ptr();op.fFlags=(windows_sys::Win32::UI::Shell::FOF_ALLOWUNDO|windows_sys::Win32::UI::Shell::FOF_NOCONFIRMMKDIR) as u16;windows_sys::Win32::UI::Shell::SHFileOperationW(&mut op)==0&&op.fAnyOperationsAborted==0&&!p.exists()}
}

pub fn clean_progress(items:Vec<Candidate>,recycle_review:bool,c:Arc<AtomicBool>,progress:impl Fn(usize,usize,&CleanResult))->CleanResult {
    let total=items.len();let mut r=CleanResult::default();for (index,item) in items.into_iter().enumerate(){progress(index,total,&r);if cancelled(&c){break}if item.action!="delete"||!item.selected||protected(&item.path)||!trusted(&item.path){continue}
        let mut files=vec![];walk(&item.path,&c,&mut|p,m|{if m.is_file()&&old(m,item.min_age){files.push((p.to_path_buf(),m.len(),m.last_write_time()))}},&mut r.skipped);
        for(n,(p,bytes,modified))in files.into_iter().enumerate(){if n%64==0{progress(index,total,&r);}if cancelled(&c){break}let ok=if item.review&&recycle_review{recycle_file(&p)}else{delete_checked(&p,&item.path,bytes,modified)};if ok{r.files+=1;if item.review&&recycle_review{r.recycled+=bytes}else{r.freed+=bytes}}else{r.skipped+=1}}
    }if !cancelled(&c){progress(total,total,&r);}r
}
pub fn space_map(root:PathBuf,c:Arc<AtomicBool>)->(Vec<MapEntry>,usize){let mut skipped=0;let mut entries=vec![];for p in children(&root){if cancelled(&c){break}let directory=p.is_dir();let(b,_,_)=measure(&p,0,&c,&mut skipped);entries.push(MapEntry{path:p,bytes:b,directory})}entries.sort_by(|a,b|b.bytes.cmp(&a.bytes));(entries,skipped)}
pub fn drives()->Vec<(String,u64,u64)>{let mut result=vec![];for letter in b'C'..=b'Z'{let path=format!("{}:\\",letter as char);let(mut free,mut total,mut available)=(0,0,0);unsafe{let w=wide(Path::new(&path));if GetDriveTypeW(w.as_ptr())!=5&&GetDiskFreeSpaceExW(w.as_ptr(),&mut available,&mut total,&mut free)!=0{result.push((path,total,available))}}}result}

#[cfg(test)] mod tests {
use super::*;
#[test]fn normalizes_library_paths(){assert_eq!(norm(Path::new("C:/Games/Steam/")),norm(Path::new("c:\\games\\steam")));}
#[test]fn cleanup_progress_reports_selected_fixture_only(){
    let root=std::env::temp_dir().join(format!("linea-progress-test-{}",std::process::id()));fs::create_dir_all(&root).unwrap();let a=root.join("selected.tmp");let b=root.join("keep.tmp");fs::write(&a,b"1234").unwrap();fs::write(&b,b"keep").unwrap();
    let item=|path:PathBuf,selected:bool|Candidate{category:"test".into(),name:"fixture".into(),path,bytes:4,count:1,review:false,action:"delete".into(),min_age:0,selected};let events=std::cell::RefCell::new(Vec::new());
    let result=clean_progress(vec![item(a.clone(),true),item(b.clone(),false)],false,Arc::new(AtomicBool::new(false)),|d,t,r|events.borrow_mut().push((d,t,r.files)));
    assert_eq!(result.freed,4);assert_eq!(result.files,1);assert!(!a.exists());assert!(b.exists());assert_eq!(events.borrow().last(),Some(&(2,2,1)));fs::remove_file(b).unwrap();fs::remove_dir(root).unwrap();
}
#[test]fn cancelled_cleanup_preserves_fixture_and_does_not_complete(){
    let root=std::env::temp_dir().join(format!("linea-cancel-test-{}",std::process::id()));fs::create_dir_all(&root).unwrap();let path=root.join("fixture.tmp");fs::write(&path,b"test").unwrap();
    let item=Candidate{category:"test".into(),name:"fixture".into(),path:root.clone(),bytes:4,count:1,review:false,action:"delete".into(),min_age:0,selected:true};
    let events=std::cell::RefCell::new(Vec::new());let r=clean_progress(vec![item],false,Arc::new(AtomicBool::new(true)),|done,total,_|events.borrow_mut().push((done,total)));
    assert_eq!(r.files,0);assert!(path.exists());assert!(!events.borrow().iter().any(|(d,t)|d==t));fs::remove_file(path).unwrap();fs::remove_dir(root).unwrap();
}
#[test]fn protect_roots(){assert!(protected(Path::new("C:\\")));assert!(protected(&env("USERPROFILE")));assert!(protected(&downloads()));}
#[test]fn cleanup_only_selected_and_unchanged(){let root=std::env::temp_dir().join(format!("linea-test-{}",std::process::id()));fs::create_dir_all(&root).unwrap();let p=root.join("fixture.tmp");fs::write(&p,b"test").unwrap();let m=fs::metadata(&p).unwrap();assert!(!delete_checked(&p,&root,99,m.last_write_time()));assert!(p.exists());assert!(delete_checked(&p,&root,4,m.last_write_time()));assert!(!p.exists());fs::remove_dir(root).unwrap();}
#[test]fn refuses_parent_components(){assert!(!trusted(Path::new("C:\\Windows\\..\\Users")));}
}
