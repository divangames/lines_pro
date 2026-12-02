use serde::{Serialize,Deserialize};
#[derive(Default,Clone,Serialize,Deserialize)]
#[serde(default,rename_all="camelCase")]
pub struct Driver {pub name:String,pub installed:String,pub latest:String,pub date:String,pub url:String,pub error:String,pub channel:String,pub checked_at:String}
pub fn check()->Result<Vec<Driver>,String>{serde_json::from_str(&crate::backend::run_script(include_str!("vendor.ps1"),std::time::Duration::from_secs(150))?).map_err(|e|e.to_string())}
pub fn version(v:&str)->Option<Vec<u32>>{if v.is_empty(){return None}v.split('.').map(|p|p.parse().ok()).collect()}
impl Driver{pub fn newer(&self)->bool{match(version(&self.latest),version(&self.installed)){(Some(a),Some(b))=>a>b,_=>false}}pub fn verified(&self)->bool{self.error.is_empty()&&version(&self.latest).is_some()&&version(&self.installed).is_some()}}
#[cfg(test)]mod tests{use super::*;#[test]fn compares_numeric_versions(){assert!(Driver{installed:"621.14".into(),latest:"621.40".into(),..Default::default()}.newer());assert!(!Driver{installed:"621.40".into(),latest:"621.14".into(),..Default::default()}.newer());assert!(version("N/A").is_none());assert!(!Driver::default().verified());}}
