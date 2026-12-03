use crate::backend::Inventory;
fn path()->std::path::PathBuf{std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Linea/inventory-cache.json")}
pub fn load()->Option<Inventory>{let p=path();if std::fs::metadata(&p).ok()?.modified().ok()?.elapsed().ok()?.as_secs()>86400{return None}serde_json::from_slice(&std::fs::read(p).ok()?).ok()}
pub fn save(inv:&Inventory){let p=path();let _=std::fs::create_dir_all(p.parent().unwrap());if let Ok(bytes)=serde_json::to_vec(inv){let tmp=p.with_extension("tmp");if std::fs::write(&tmp,bytes).is_ok(){let _=std::fs::rename(tmp,p);}}}
