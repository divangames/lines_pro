use eframe::egui::{self,Color32,Stroke,Vec2,Pos2,Rect,RichText};
use crate::{BLUE,MUTED};
#[derive(Clone,Debug)]struct Sample{time:f64,load:Option<f32>,temp:Option<f32>}
#[derive(Clone,Default)]struct History{stamp:String,points:std::collections::VecDeque<Sample>,frozen:Option<(f64,Vec<Sample>)>}
fn checked(v:Option<f32>,max:f32)->Option<f32>{v.filter(|v|v.is_finite()&&(0.0..=max).contains(v))}
fn nearest(points:&[Sample],time:f64)->Option<&Sample>{points.iter().min_by(|a,b|(a.time-time).abs().total_cmp(&(b.time-time).abs()))}
pub fn chart(ui:&mut egui::Ui,key:impl std::hash::Hash,stamp:&str,load:Option<f32>,temp:Option<f32>,height:f32,compact:bool){
 let id=egui::Id::new(key).with("paired-chart-v2");let now=ui.input(|i|i.time);let mut h=ui.ctx().data(|d|d.get_temp::<History>(id)).unwrap_or_default();
 if !stamp.is_empty()&&h.stamp!=stamp{h.stamp=stamp.into();h.points.push_back(Sample{time:now,load:checked(load,100.),temp:checked(temp,125.)});}
 while h.points.front().is_some_and(|s|now-s.time>65.)||h.points.len()>1000{h.points.pop_front();}
 let (r,response)=ui.allocate_exact_size(Vec2::new(ui.available_width(),height),egui::Sense::hover());
 let plot=Rect::from_min_max(r.min+if compact{Vec2::new(4.,4.)}else{Vec2::new(38.,36.)},r.max-if compact{Vec2::new(4.,4.)}else{Vec2::new(38.,24.)});
 let hover=response.hover_pos().filter(|p|plot.contains(*p));
 if hover.is_some(){if h.frozen.is_none(){h.frozen=Some((now-1.0,h.points.iter().cloned().collect()));}}else{h.frozen=None;}
 // One-second playback buffer reveals segments between real samples continuously.
 let (end,points)=h.frozen.clone().unwrap_or_else(||(now-1.0,h.points.iter().cloned().collect()));
 let p=ui.painter();p.rect_filled(r,if compact{6.}else{12.},Color32::from_rgb(246,249,255));let ink=p.with_clip_rect(plot);
 let x=|t:f64|plot.right()-((end-t)/60.)as f32*plot.width();
 let point=|s:&Sample,v:f32,max:f32|Pos2::new(x(s.time),plot.bottom()-v/max*plot.height());
 for n in 0..=4{let y=plot.bottom()-plot.height()*n as f32/4.;ink.line_segment([Pos2::new(plot.left(),y),Pos2::new(plot.right(),y)],Stroke::new(0.7_f32,Color32::from_rgb(216,227,246)));if !compact{p.text(Pos2::new(r.left()+4.,y),egui::Align2::LEFT_CENTER,format!("{}",n*25),egui::FontId::proportional(10.),MUTED);if temp.is_some()||points.iter().any(|s|s.temp.is_some()){p.text(Pos2::new(r.right()-3.,y),egui::Align2::RIGHT_CENTER,format!("{:.0}",n as f32*31.25),egui::FontId::proportional(10.),MUTED);}}}
 for n in 0..=12{let px=plot.left()+plot.width()*n as f32/12.;ink.line_segment([Pos2::new(px,plot.top()),Pos2::new(px,plot.bottom())],Stroke::new(0.5_f32,Color32::from_rgb(222,232,248)));}
 let orange=Color32::from_rgb(174,77,12);
 for temperature in [false,true]{let mut path=vec![];let mut previous:Option<&Sample>=None;let mut missing=false;let max=if temperature{125.}else{100.};let color=if temperature{orange}else{BLUE};
  for s in &points{let value=if temperature{s.temp}else{s.load};if let Some(v)=value{
   if let Some(prev)=previous{if missing||s.time-prev.time>10.{if path.len()>1{ink.add(egui::Shape::line(std::mem::take(&mut path),Stroke::new(1.8_f32,color)));}else{path.clear();}
    // Missing readings are explicitly marked, never invented as a measured line.
    let a=x(prev.time);let b=x(s.time);let mut px=a.max(plot.left());while px<b.min(plot.right()){ink.line_segment([Pos2::new(px,plot.bottom()-2.),Pos2::new((px+3.).min(b),plot.bottom()-2.)],Stroke::new(1_f32,MUTED));px+=7.;}
   }}path.push(point(s,v,max));previous=Some(s);missing=false;
  }else{missing=true;}}
  if path.len()>1{ink.add(egui::Shape::line(path,Stroke::new(if compact{1.4_f32}else{1.8_f32},color)));}
 }
 let selected=hover.and_then(|pointer|{ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);let t=end-(plot.right()-pointer.x)as f64/plot.width()as f64*60.;nearest(&points,t).filter(|s|s.time<=end+0.001&&s.time>=end-60.&&(s.time-t).abs()<=3.5)});
 if let Some(s)=selected{let px=x(s.time);ink.line_segment([Pos2::new(px,plot.top()),Pos2::new(px,plot.bottom())],Stroke::new(1_f32,MUTED));for(v,max,color)in[(s.load,100.,BLUE),(s.temp,125.,orange)]{if let Some(v)=v{let pos=point(s,v,max);ink.circle_filled(pos,4.,Color32::WHITE);ink.circle_stroke(pos,4.,Stroke::new(1.5_f32,color));}}
 }
 let text=|s:Option<&Sample>|{let load=s.and_then(|s|s.load).map(|v|format!("{v:.1} %")).unwrap_or("нет данных".into());let temp=s.and_then(|s|s.temp).map(|v|format!("{v:.1} °C")).unwrap_or("нет данных".into());format!("Нагрузка {load}    Температура {temp}")};
 if !compact{p.text(r.min+Vec2::new(12.,9.),egui::Align2::LEFT_TOP,text(selected.or_else(||points.last())),egui::FontId::proportional(12.),crate::INK);p.text(Pos2::new(plot.left(),r.bottom()-5.),egui::Align2::LEFT_BOTTOM,"−60 с · % слева / °C справа",egui::FontId::proportional(10.),MUTED);p.text(Pos2::new(plot.right(),r.bottom()-5.),egui::Align2::RIGHT_BOTTOM,selected.map(|s|format!("Замер {:.1} с назад · пауза",now-s.time)).unwrap_or_else(||"Наведите для анализа".into()),egui::FontId::proportional(10.),MUTED);}
 if hover.is_some(){if let Some(s)=selected{egui::show_tooltip_at_pointer(ui.ctx(),ui.layer_id(),id.with("readout"),|ui|{ui.set_width(245.);ui.label(RichText::new(text(Some(s))).strong());ui.label(format!("Замер {:.1} с назад",now-s.time));ui.label("История на паузе, сбор продолжается");});}}
 if points.is_empty()&&!compact{p.text(plot.center(),egui::Align2::CENTER_CENTER,"Ожидаем измерения",egui::FontId::proportional(12.),MUTED);}
 if ui.input(|i|i.viewport().focused!=Some(false))&&ui.is_rect_visible(r)&&h.points.back().is_some_and(|s|now-s.time<10.){ui.ctx().request_repaint_after(std::time::Duration::from_millis(if hover.is_some(){100}else{16}));}
 ui.ctx().data_mut(|d|d.insert_temp(id,h));
}
#[cfg(test)]mod tests{use super::*;
 #[test]fn selection_keeps_paired_values_and_missing_readings(){let p=vec![Sample{time:1.,load:Some(20.),temp:Some(45.)},Sample{time:2.,load:None,temp:Some(48.)}];let s=nearest(&p,1.1).unwrap();assert_eq!((s.load,s.temp),(Some(20.),Some(45.)));assert_eq!(nearest(&p,2.).unwrap().load,None);assert_eq!(checked(Some(f32::NAN),100.),None);assert_eq!(checked(Some(126.),125.),None);}
}

pub fn preview()->eframe::Result<()>{
 struct Preview;
 impl eframe::App for Preview{fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){egui::CentralPanel::default().show(ctx,|ui|{ui.heading("Проверка графиков · тестовые данные");ui.label("Наведите на линию: нагрузка и температура одного замера. История замрёт до ухода курсора.");let now=ui.input(|i|i.time);for (key,compact) in [("gpu-preview",false),("cpu-preview",false),("thread-preview",true)]{let id=egui::Id::new(key).with("paired-chart-v2");if !ctx.data(|d|d.get_temp::<History>(id).is_some()){let mut h=History::default();for n in 0..120{h.points.push_back(Sample{time:now-60.+n as f64*0.5,load:if n==50{None}else{Some(25.+(n as f32*0.6).sin()*14.)},temp:if key=="gpu-preview"{Some(50.+(n as f32*0.13).sin()*8.)}else{None}});}ctx.data_mut(|d|d.insert_temp(id,h));}ui.label(key);chart(ui,key,&format!("{}",(now*2.)as u64),Some(25.+(now as f32*1.2).sin()*14.),if key=="gpu-preview"{Some(50.+(now as f32*0.26).sin()*8.)}else{None},if compact{44.}else{172.},compact);}});}}
 eframe::run_native("Линия — Проверка графиков",eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([850.,560.]),..Default::default()},Box::new(|cc|{crate::configure(&cc.egui_ctx);Ok(Box::new(Preview))}))
}
