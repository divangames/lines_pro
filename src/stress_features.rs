use eframe::egui::{self,Color32,Stroke,Vec2};
use serde::{Serialize,Deserialize};
use serde_json::Value;
use std::{io::Write,path::{Path,PathBuf}};
#[derive(Clone,Serialize,Deserialize)]#[serde(default)]pub struct Options{
 pub spike_filter:bool,pub spike_threshold:f32,pub background:bool,pub post_fx:bool,pub verify_pixels:bool,pub overlay:bool,pub graph:bool,pub logging:bool,pub alarm:bool,pub polling_ms:u64,
}
impl Default for Options{fn default()->Self{Self{spike_filter:false,spike_threshold:40.,background:true,post_fx:false,verify_pixels:false,overlay:true,graph:true,logging:true,alarm:true,polling_ms:1000}}}
pub fn chart(ui:&mut egui::Ui,title:&str,values:&[f32],color:Color32){
 ui.label(egui::RichText::new(title).color(Color32::WHITE).size(12.));
 let(rect,_)=ui.allocate_exact_size(Vec2::new(ui.available_width(),62.),egui::Sense::hover());
 if values.len()<2{ui.painter().text(rect.center(),egui::Align2::CENTER_CENTER,"Ожидаем измерения",egui::FontId::proportional(12.),Color32::GRAY);return;}
 let min=values.iter().copied().fold(f32::INFINITY,f32::min);let max=values.iter().copied().fold(f32::NEG_INFINITY,f32::max);let span=(max-min).max(5.);
 let points=values.iter().enumerate().map(|(i,v)|egui::pos2(rect.left()+rect.width()*i as f32/(values.len()-1)as f32,rect.bottom()-5.-(v-min)/span*(rect.height()-10.))).collect();
 ui.painter().add(egui::Shape::line(points,Stroke::new(1.5_f32,color)));
 ui.painter().text(rect.left_top(),egui::Align2::LEFT_TOP,format!("{min:.1} — {max:.1}"),egui::FontId::proportional(11.),Color32::LIGHT_GRAY);
}
fn cell(v:&Value)->String{let s=if let Some(s)=v.as_str(){s.to_owned()}else if v.is_null(){String::new()}else{v.to_string()};let prefix=if s.starts_with(['=','+','-','@']){"'"}else{""};format!("\"{prefix}{}\"",s.replace('"',"\"\""))}
pub fn start_csv(path:&Path)->std::io::Result<()>{if let Some(p)=path.parent(){std::fs::create_dir_all(p)?;}std::fs::write(path,"elapsed_s,gpu,temperature_c,load_pct,power_w,core_mhz,memory_mhz,memory_mib,fan_pct\n")}
pub fn log_csv(path:&Path,elapsed:f64,gpu:&Value)->std::io::Result<()>{let mut f=std::fs::OpenOptions::new().append(true).open(path)?;let mut values=vec![format!("{elapsed:.3}")];for key in["name","temperature","load","power","coreClock","memoryClock","memoryUsed","fan"]{values.push(cell(&gpu[key]));}writeln!(f,"{}",values.join(","))}
pub fn history(dir:&Path)->Vec<(PathBuf,Value)>{let mut paths=std::fs::read_dir(dir).into_iter().flatten().filter_map(Result::ok).map(|e|e.path()).filter(|p|p.file_name().is_some_and(|s|s.to_string_lossy().starts_with("gpu-stress-"))&&p.extension().is_some_and(|e|e=="json")).collect::<Vec<_>>();paths.sort();paths.reverse();paths.into_iter().take(30).filter_map(|p|{let v=serde_json::from_slice::<Value>(&std::fs::read(&p).ok()?).ok()?;Some((p,v))}).collect()}
#[cfg(test)]mod tests{use super::*;#[test]fn csv_quotes_and_formula_protection(){assert_eq!(cell(&Value::String("=1+1".into())),"\"'=1+1\"");assert_eq!(cell(&Value::String("GPU, \"A\"".into())),"\"GPU, \"\"A\"\"\"");}}

pub fn filter_spikes(values:&[f32],threshold:f32)->Vec<f32>{let mut last=None;values.iter().map(|&v|{let filtered=last.map(|old:f32|if (v-old).abs()>threshold{old}else{v}).unwrap_or(v);last=Some(v);filtered}).collect()}
