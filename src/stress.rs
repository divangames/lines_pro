use eframe::{egui::{self,RichText},glow};
use std::{sync::{Arc,Mutex},time::{Instant,Duration},path::PathBuf};
use crate::{widgets,MUTED,BG,stress_renderer::Renderer};
#[derive(Clone,Copy,PartialEq)]enum Limit{Time,Frames,Manual}
fn gpu_viewport()->egui::ViewportId{egui::ViewportId::from_hash_of("linea-gpu-workload")}
struct StressApp{
 instance:crate::stress_instance::Guard,waiting_instance:bool,
 gl:Option<Arc<glow::Context>>,renderer:Option<Arc<Mutex<Renderer>>>,shape:crate::window_shape::RoundedWindow,cpu:crate::cpu_stress::CpuTest,
 error:String,page:u8,duration:u64,limit:Limit,frame_limit:u64,benchmark:bool,width:u32,height:u32,samples:u32,extreme:bool,camera:bool,fullscreen:bool,temp_limit:f32,
 started:Option<Instant>,elapsed:f64,reason:String,result_path:String,log:Vec<serde_json::Value>,last_log:String,
 sensors:crate::native_gpu::Sensors,run_monitor:Option<crate::native_gpu::RunMonitor>,seen_stamp:String,sample_seen:Instant,
 options:crate::stress_features::Options,csv_path:PathBuf,history:Vec<(PathBuf,serde_json::Value)>,smoke:Option<PathBuf>,smoke_since:Instant,smoke_pending:bool,preview:bool,window_stop:Arc<Mutex<Option<String>>>,
}
impl StressApp{
 fn new(cc:&eframe::CreationContext<'_>,instance:crate::stress_instance::Guard,waiting_instance:bool)->Self{
  crate::configure(&cc.egui_ctx);let args:Vec<_>=std::env::args().collect();
  let smoke=args.windows(2).find(|a|a[0]=="--stress-ui-smoke").map(|a|PathBuf::from(&a[1]));let preview=args.iter().any(|a|a=="--stress-preview");
  let (renderer,error)=match cc.gl.as_ref(){Some(gl)=>match unsafe{Renderer::new(gl)}{Ok(mut r)=>{let config=if preview{unsafe{r.configure(gl,640,360,0,false,true)}}else{Ok(())};match config{Ok(())=>(Some(Arc::new(Mutex::new(r))),String::new()),Err(e)=>(None,e)}},Err(e)=>(None,e)},None=>(None,"OpenGL недоступен".into())};
  let page=if preview||args.iter().any(|a|a=="--stress-setup"){1}else if args.iter().any(|a|a=="--stress-result-preview"){2}else if args.iter().any(|a|a=="--stress-cpu"){3}else if args.iter().any(|a|a=="--stress-monitor"){4}else if args.iter().any(|a|a=="--stress-history"){5}else{0};
  let mut app=Self{instance,waiting_instance,gl:cc.gl.clone(),renderer,shape:Default::default(),cpu:Default::default(),error,page,duration:60,limit:Limit::Time,frame_limit:3000,benchmark:true,width:1280,height:720,samples:0,extreme:false,camera:true,fullscreen:false,temp_limit:85.,started:None,elapsed:0.,reason:String::new(),result_path:String::new(),log:vec![],last_log:String::new(),sensors:Default::default(),run_monitor:None,seen_stamp:String::new(),sample_seen:Instant::now(),options:Default::default(),csv_path:PathBuf::new(),history:vec![],smoke,smoke_since:Instant::now(),smoke_pending:false,preview,window_stop:Arc::new(Mutex::new(None))};
  if app.smoke.is_some()&&args.iter().any(|a|a=="--stress-lifecycle-smoke"){app.width=640;app.height=360;app.limit=Limit::Frames;app.frame_limit=5;app.options.verify_pixels=args.iter().any(|a|a=="--stress-verify-pixels");app.samples=args.windows(2).find(|a|a[0]=="--stress-smoke-msaa").and_then(|a|a[1].parse().ok()).unwrap_or(0);app.options.post_fx=args.iter().any(|a|a=="--stress-smoke-postfx");app.start(&cc.egui_ctx);}
  if app.smoke.is_none(){
   if let Ok(bytes)=std::fs::read(crate::backend::reports_dir().join("stress-settings.json")){if let Ok(v)=serde_json::from_slice::<serde_json::Value>(&bytes){app.options=serde_json::from_value(v["options"].clone()).unwrap_or_default();app.width=v["width"].as_u64().unwrap_or(1280).clamp(640,3840)as u32;app.height=v["height"].as_u64().unwrap_or(720).clamp(360,2160)as u32;app.samples=v["msaa"].as_u64().filter(|n|[0,2,4,8].contains(n)).unwrap_or(0)as u32;app.duration=v["duration"].as_u64().unwrap_or(60).clamp(1,86400);app.fullscreen=v["fullScreen"].as_bool().unwrap_or(false);app.extreme=v["extreme"].as_bool().unwrap_or(false);app.camera=v["camera"].as_bool().unwrap_or(true);app.benchmark=v["benchmark"].as_bool().unwrap_or(true);app.frame_limit=v["frameLimit"].as_u64().unwrap_or(3000).clamp(1,1_000_000);app.limit=match v["limit"].as_str(){Some("frames")=>Limit::Frames,Some("manual") if !app.benchmark=>Limit::Manual,_=>Limit::Time};app.temp_limit=v["tempLimit"].as_f64().unwrap_or(85.).clamp(65.,95.)as f32;}}
  }
  if args.iter().any(|a|a=="--stress-verify-pixels"){app.options.verify_pixels=true;}
  if args.iter().any(|a|a=="--gpu-benchmark"||a=="--gpu-burn-in"){
   let value=|key:&str|args.windows(2).find(|a|a[0]==key).and_then(|a|a[1].parse::<u64>().ok());
   app.width=value("--gpu-width").unwrap_or(1280).clamp(640,3840)as u32;app.height=value("--gpu-height").unwrap_or(720).clamp(360,2160)as u32;app.samples=value("--gpu-msaa").unwrap_or(0)as u32;app.duration=value("--gpu-seconds").unwrap_or(60).clamp(1,86400);app.benchmark=!args.iter().any(|a|a=="--gpu-burn-in");app.limit=if app.benchmark||value("--gpu-seconds").is_some(){Limit::Time}else{Limit::Manual};if let Some(n)=value("--gpu-frames"){app.frame_limit=n.max(1);app.limit=Limit::Frames;}app.fullscreen=args.iter().any(|a|a=="--gpu-fullscreen");app.page=1;app.start(&cc.egui_ctx);
  }
  if app.smoke.is_some()&&args.iter().any(|a|a=="--stress-cpu-cancel-smoke"){app.page=3;app.cpu.smoke_cancel();}
  if app.smoke.is_some()&&args.iter().any(|a|a=="--stress-cpu-wave-smoke"){app.page=3;app.cpu.smoke_wave();}
  if app.page==5{app.history=crate::stress_features::history(&crate::backend::reports_dir());}
  app
 }
 fn renderer_name(&self)->String{self.renderer.as_ref().and_then(|r|r.lock().ok()).map(|r|r.name.clone()).unwrap_or_else(||"Недоступен".into())}
 fn stop(&mut self,ctx:&egui::Context,reason:&str){
  let Some(start)=self.started.take()else{return};if let Some(monitor)=self.run_monitor.take(){let(log,error)=monitor.finish();self.log=log;if !error.is_empty(){self.error=error;}}if (reason=="Температурный предел"||reason=="Аппаратный термолимит Intel")&&self.options.alarm{unsafe{windows_sys::Win32::System::Diagnostics::Debug::MessageBeep(0x30);}}self.elapsed=start.elapsed().as_secs_f64();self.reason=reason.into();self.page=2;ctx.send_viewport_cmd_to(egui::ViewportId::ROOT,egui::ViewportCommand::Focus);
  let (name,frames,pixels)=self.renderer.as_ref().and_then(|r|r.lock().ok()).map(|r|(r.name.clone(),r.frames,r.pixels)).unwrap_or_default();
  let mut data=serde_json::json!({"test":"linea-furry-lines-v3","mode":if self.benchmark{"benchmark"}else{"stress"},"renderer":name,"elapsedSeconds":self.elapsed,"frames":frames,"averageFps":frames as f64/self.elapsed.max(0.001),"renderPixels":pixels,"msaa":self.samples,"extreme":self.extreme,"dynamicCamera":self.camera,"stopReason":reason,"samples":self.log,"temperatureLimit":self.temp_limit,"pixelVerification":self.options.verify_pixels,"options":self.options,"csvPath":self.csv_path,"fullscreen":self.fullscreen,"verdict":"Автоматический вывод об исправности не делается"});
  if let Some(r)=&self.renderer{if let Ok(r)=r.lock(){data["averageFps"]=serde_json::json!(r.stats.average(frames));data["minimumFps"]=serde_json::json!(if r.stats.history.is_empty(){None}else{Some(r.stats.minimum)});data["maximumFps"]=serde_json::json!(if r.stats.history.is_empty(){None}else{Some(r.stats.maximum)});data["renderSeconds"]=serde_json::json!(r.stats.seconds);data["checkedPairs"]=serde_json::json!(r.checked_pairs);data["differentPixels"]=serde_json::json!(r.different_pixels);data["graphicsApi"]=serde_json::json!(r.info);}}
  let dir=self.smoke.clone().unwrap_or_else(crate::backend::reports_dir);let path=dir.join(format!("gpu-stress-{}.json",stamp()));
  self.result_path=path.display().to_string();match crate::stress_report::save(&path,&data){Ok(())=>self.result_path=path.display().to_string(),Err(e)=>self.error=format!("Ошибка записи отчёта: {e}")}
 }
 fn start(&mut self,ctx:&egui::Context){
  if let(Some(gl),Some(r))=(&self.gl,&self.renderer){let result=r.lock().map_err(|_|"Ошибка состояния рендера".to_owned()).and_then(|mut r|unsafe{r.configure(gl,self.width,self.height,self.samples,self.extreme,self.camera).map(|_|{r.reset();r.background=self.options.background;r.post_fx=self.options.post_fx;r.check_pixels=self.options.verify_pixels;})});
   match result{Ok(())=>{self.log.clear();self.last_log.clear();self.error.clear();self.started=Some(Instant::now());self.csv_path=PathBuf::new();if self.options.logging{let dir=self.smoke.clone().unwrap_or_else(crate::backend::reports_dir);self.csv_path=dir.join(format!("gpu-sensors-{}.csv",stamp()));if let Err(e)=crate::stress_features::start_csv(&self.csv_path){self.error=format!("Журнал датчиков недоступен: {e}");self.csv_path=PathBuf::new();}}if self.smoke.is_none()||std::env::args().any(|a|a=="--stress-live-sensors"){self.run_monitor=Some(crate::native_gpu::RunMonitor::start(self.renderer_name(),self.options.polling_ms,self.csv_path.clone(),self.started.unwrap()));}if self.smoke.is_none(){let dir=crate::backend::reports_dir();let _=std::fs::create_dir_all(&dir);let v=serde_json::json!({"width":self.width,"height":self.height,"msaa":self.samples,"duration":self.duration,"tempLimit":self.temp_limit,"options":self.options,"fullScreen":self.fullscreen,"extreme":self.extreme,"camera":self.camera,"benchmark":self.benchmark,"frameLimit":self.frame_limit,"limit":match self.limit{Limit::Time=>"time",Limit::Frames=>"frames",Limit::Manual=>"manual"}});if let Err(e)=std::fs::write(dir.join("stress-settings.json"),v.to_string()){self.error=format!("Настройки не сохранены: {e}");}}ctx.request_repaint();},Err(e)=>self.error=e}
  }
 }
 fn workload_window(&mut self,root:&egui::Context){
  let full=self.fullscreen||(self.preview&&std::env::args().any(|a|a=="--stress-fullscreen"));
  let size=egui::vec2((self.width as f32).clamp(800.,1280.),(self.height as f32).clamp(500.,800.));
  let mut builder=egui::ViewportBuilder::default().with_title("Линия — GPU-тест").with_decorations(false).with_fullscreen(full).with_icon(egui::IconData{rgba:crate::branding::pixels(64),width:64,height:64});
  if !full{builder=builder.with_inner_size(size).with_min_inner_size([800.,500.]);}
  let renderer=self.renderer.clone();let preview=self.preview;let started=self.started;let width=self.width;let height=self.height;let samples=self.samples;let benchmark=self.benchmark;let limit=self.limit;let duration=self.duration;let frame_limit=self.frame_limit;
  let options=self.options.clone();let temperatures:Vec<f32>=self.log.iter().rev().take(240).filter_map(|s|crate::sensors::number(&s["gpu"],"temperature")).collect::<Vec<_>>().into_iter().rev().collect();
  let temperatures=if options.spike_filter{crate::stress_features::filter_spikes(&temperatures,options.spike_threshold)}else{temperatures};
  let gpu=self.sensors.sample.gpu.clone();let sample_seen=self.sample_seen;let live=self.run_monitor.as_ref().map(|m|m.state.clone());let temp_limit=self.temp_limit;let stop=self.window_stop.clone();let smoke=self.smoke.clone();
  root.show_viewport_deferred(gpu_viewport(),builder,move|ctx,_|{
   // Keep the controller and sensor poller updating while the scene owns focus.
   let refresh=ctx.data_mut(|d|{let last=d.get_temp_mut_or_insert_with(egui::Id::new("gpu-controller-refresh"),Instant::now);if last.elapsed()>=Duration::from_millis(100){*last=Instant::now();true}else{false}});if refresh{ctx.request_repaint_of(egui::ViewportId::ROOT);}
   let elapsed=started.map(|s|s.elapsed()).unwrap_or_default();
   let (frames,name,error)=renderer.as_ref().and_then(|r|r.lock().ok()).map(|r|(r.frames,r.name.clone(),r.error.clone())).unwrap_or((0,"GPU недоступен".into(),"GPU недоступен".into()));
   let mut reason=None;
   let mut gpu=gpu.clone();let mut temperatures=temperatures.clone();let mut fresh=sample_seen.elapsed()<Duration::from_secs(10);let mut monitor_error=String::new();if let Some(live)=&live{if let Ok(s)=live.lock(){gpu=s.gpu.clone();fresh=s.seen.is_some_and(|t|t.elapsed()<Duration::from_secs(10));temperatures=s.samples.iter().rev().take(240).filter_map(|s|crate::sensors::number(&s["gpu"],"temperature")).collect::<Vec<_>>().into_iter().rev().collect();if options.spike_filter{temperatures=crate::stress_features::filter_spikes(&temperatures,options.spike_threshold);}monitor_error=s.error.clone();}}
   if !preview&&crate::native_gpu::thermal_stop(&gpu,&name,fresh,temp_limit){reason=Some(if crate::native_gpu::selected_gpu(&gpu,&name).is_some_and(|g|g["thermalThrottle"]==true){"Аппаратный термолимит Intel"}else{"Температурный предел"}.to_owned());}
   if ctx.input(|i|i.key_pressed(egui::Key::F1)){ctx.data_mut(|d|{let id=egui::Id::new("gpu-help");let old=d.get_temp::<bool>(id).unwrap_or(false);d.insert_temp(id,!old);});}
   if ctx.input(|i|i.key_pressed(egui::Key::H)){ctx.data_mut(|d|{let id=egui::Id::new("gpu-info-hidden");let old=d.get_temp::<bool>(id).unwrap_or(false);d.insert_temp(id,!old);});}
   let show_info=options.overlay&&!ctx.data(|d|d.get_temp::<bool>(egui::Id::new("gpu-info-hidden")).unwrap_or(false));
   if !preview&&reached(limit,elapsed,duration,frames,frame_limit){reason=Some("Достигнут заданный предел".to_owned());}
   if smoke.is_some()&&std::env::args().any(|a|a=="--stress-manual-stop-smoke")&&frames>=3{reason=Some("Остановлено пользователем".into());}
   if !error.is_empty(){reason=Some(format!("Ошибка рендера: {error}"));}
   if ctx.input(|i|i.viewport().close_requested()||i.key_pressed(egui::Key::Escape)){reason=Some("Остановлено пользователем".into());}
   if ctx.input(|i|i.key_pressed(egui::Key::F9)){ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));}
   let allow_render=reason.is_none();
   egui::CentralPanel::default().frame(egui::Frame::new().fill(egui::Color32::from_rgb(12,18,29))).show(ctx,|ui|{
    let (rect,_)=ui.allocate_exact_size(ui.available_size(),egui::Sense::hover());
    if let Some(renderer)=renderer.clone().filter(|_|allow_render){ui.painter().add(egui::PaintCallback{rect,callback:Arc::new(eframe::egui_glow::CallbackFn::new(move|_,painter|{if let Ok(mut r)=renderer.lock(){let render=if preview{r.frames<5}else{!reached(limit,started.map(|s|s.elapsed()).unwrap_or_default(),duration,r.frames,frame_limit)};unsafe{r.paint(painter.gl(),if preview{1.}else{elapsed.as_secs_f32()},render)}}}))});}
   });
   if show_info{egui::Area::new("gpu-overlay".into()).fade_in(false).anchor(egui::Align2::LEFT_TOP,[20.,20.]).show(ctx,|ui|{
    egui::Frame::new().fill(egui::Color32::from_black_alpha(185)).corner_radius(16.).inner_margin(18.).show(ui,|ui|{
     ui.set_max_width((ctx.screen_rect().width()-240.).max(400.));ui.visuals_mut().override_text_color=Some(egui::Color32::WHITE);
     ui.label(RichText::new("Линия / GPU-тест").size(21.).strong().color(egui::Color32::WHITE));
     if preview{ui.label("Предпросмотр · до 5 кадров · рендер 640 × 360");}else{ui.label(format!("{} · {} × {} · MSAA {}",if benchmark{"Benchmark"}else{"Стресс-тест"},width,height,samples));ui.label(format!("{:.1} с   ·   {frames} кадров",elapsed.as_secs_f64()));}
     ui.label(&name);
     if let Some(r)=&renderer{if let Ok(r)=r.lock(){if r.stats.history.is_empty(){ui.label(format!("Средний FPS: {:.1} · min/max: сбор измерений",r.stats.average(r.frames)));}else{ui.label(format!("FPS: {:.1} · min {:.1} · max {:.1} · средний {:.1}",r.stats.current,r.stats.minimum,r.stats.maximum,r.stats.average(r.frames)));}if options.verify_pixels{ui.label(format!("Проверено пар: {} · различий пикселей: {}",r.checked_pairs,r.different_pixels));}}}
     if !preview&&limit==Limit::Time{ui.add(egui::ProgressBar::new((elapsed.as_secs_f64()/duration as f64).clamp(0.,1.)as f32).desired_height(5.));}
     let matches:Vec<_>=gpu.iter().filter(|g|g["name"].as_str().is_some_and(|s|crate::native_gpu::matches_renderer(&name,s))).collect();
     if matches.len()==1&&fresh&&matches[0]["temperature"].as_f64().and_then(crate::gpu_vendors::temperature).is_some(){let g=matches[0];ui.label(format!("{} °C   ·   {} %   ·   {} Вт",crate::native_gpu::display(g,"temperature"),crate::native_gpu::display(g,"load"),crate::native_gpu::display(g,"power")));}
     else if matches.len()==1&&fresh&&matches[0]["thermalThrottle"].is_boolean(){ui.label("Защита: аппаратный термолимит Intel");ui.label(RichText::new("Градусы недоступны · заданный порог °C не применяется").small().color(egui::Color32::LIGHT_GRAY));}
     else{ui.label(RichText::new(if preview{"Предпросмотр без опроса датчиков"}else{"Нет свежей температуры GPU · температурная защита недоступна"}).small().color(egui::Color32::LIGHT_GRAY));}
     if !monitor_error.is_empty(){ui.label(RichText::new(&monitor_error).small().color(egui::Color32::LIGHT_RED));}
     ui.label(RichText::new("Esc — остановить    F9 — снимок    F1 — помощь    H — показатели").small().color(egui::Color32::LIGHT_GRAY));
    });
   });
   }
   if options.graph{egui::Area::new("gpu-graphs".into()).fade_in(false).anchor(egui::Align2::LEFT_BOTTOM,[20.,-20.]).show(ctx,|ui|{egui::Frame::new().fill(egui::Color32::from_black_alpha(185)).corner_radius(12.).inner_margin(12.).show(ui,|ui|{ui.set_width((ctx.screen_rect().width()-64.).min(820.));ui.columns(2,|cols|{crate::stress_features::chart(&mut cols[0],"Температура GPU · °C",&temperatures,egui::Color32::from_rgb(90,190,255));if let Some(r)=&renderer{if let Ok(r)=r.lock(){crate::stress_features::chart(&mut cols[1],"FPS · интервалы 250 мс",&r.stats.history,egui::Color32::from_rgb(120,230,180));}}});});});}
   if ctx.data(|d|d.get_temp::<bool>(egui::Id::new("gpu-help")).unwrap_or(false)){egui::Window::new("Управление тестом").resizable(false).show(ctx,|ui|{ui.label("Esc — остановить и сохранить результат");ui.label("F9 — сохранить PNG сцены");ui.label("H — показать или скрыть показатели");ui.label("F1 — закрыть эту справку");});}
   egui::Area::new("gpu-stop".into()).fade_in(false).anchor(egui::Align2::RIGHT_TOP,[-20.,20.]).show(ctx,|ui|{if ui.add(widgets::primary("Остановить · Esc")).clicked(){reason=Some("Остановлено пользователем".into());}});
   if !full{egui::Area::new("gpu-drag".into()).fixed_pos([0.,0.]).show(ctx,|ui|{crate::window_bar::drag_area(ui,egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(ctx.screen_rect().width(),18.)));});}
   let shown=ctx.data_mut(|d|*d.get_temp_mut_or_insert_with(egui::Id::new("gpu-shown"),Instant::now));
   let pending=ctx.data(|d|d.get_temp::<bool>(egui::Id::new("gpu-smoke-pending")).unwrap_or(false));
   if smoke.is_some()&&!pending&&frames>=2&&((preview&&shown.elapsed()>Duration::from_millis(700))||(!preview&&std::env::args().any(|a|a=="--stress-capture-running")&&shown.elapsed()>Duration::from_millis(1500))){ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));ctx.data_mut(|d|d.insert_temp(egui::Id::new("gpu-smoke-pending"),true));}
   let images=ctx.input(|i|i.events.iter().filter_map(|e|if let egui::Event::Screenshot{image,..}=e{Some(image.clone())}else{None}).collect::<Vec<_>>());
   for image in images{
    let dir=smoke.clone().unwrap_or_else(crate::backend::reports_dir);let path=dir.join(if preview{"preview.png".into()}else{format!("gpu-screen-{}.png",stamp())});
    if let Err(e)=save_png(&path,&image){if let Ok(mut value)=stop.lock(){*value=Some(format!("Ошибка сохранения снимка: {e}"));}}
    if smoke.is_some(){let separate=ctx.viewport_id()!=egui::ViewportId::ROOT;let data=ctx.input(|i|serde_json::json!({"separateViewport":separate,"fullscreen":i.viewport().fullscreen,"imageSize":[image.width(),image.height()],"frames":frames,"monitorSize":i.viewport().monitor_size.map(|s|[s.x,s.y]),"viewportSize":i.viewport().inner_rect.map(|r|[r.width(),r.height()])}));let _=std::fs::write(dir.join("viewport.json"),data.to_string());if let Ok(mut value)=stop.lock(){*value=Some(if preview{"Предпросмотр завершён"}else{"Снимок проверки сохранён"}.into());}ctx.request_repaint_of(egui::ViewportId::ROOT);}
   }
   if let Some(reason)=reason{
    if let Ok(mut value)=stop.lock(){*value=Some(reason);}
    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
    ctx.send_viewport_cmd_to(egui::ViewportId::ROOT,egui::ViewportCommand::Focus);
    ctx.request_repaint_of(egui::ViewportId::ROOT);
   }else if preview&&frames>=5{ctx.request_repaint_after(Duration::from_millis(100));}else{ctx.request_repaint();}
  });
 }
 fn save_screenshots(&mut self,ctx:&egui::Context){
  let images=ctx.input(|i|i.events.iter().filter_map(|e|if let egui::Event::Screenshot{image,..}=e{Some(image.clone())}else{None}).collect::<Vec<_>>());
  for image in images{let dir=self.smoke.clone().unwrap_or_else(crate::backend::reports_dir);let name=if self.preview{"preview.png".into()}else if self.smoke.is_some(){format!("page-{}.png",self.page)}else{format!("gpu-screen-{}.png",stamp())};let path=dir.join(name);let result=(||->Result<(),String>{std::fs::create_dir_all(&dir).map_err(|e|e.to_string())?;let file=std::fs::File::create(&path).map_err(|e|e.to_string())?;let mut enc=png::Encoder::new(file,image.width()as u32,image.height()as u32);enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);let mut writer=enc.write_header().map_err(|e|e.to_string())?;writer.write_image_data(&image.pixels.iter().flat_map(|p|p.to_array()).collect::<Vec<_>>()).map_err(|e|e.to_string())})();if let Err(e)=result{self.error=e;}if self.smoke.is_some(){let separate=ctx.viewport_id()!=egui::ViewportId::ROOT;let data=ctx.input(|i|serde_json::json!({"separateViewport":separate,"fullscreen":i.viewport().fullscreen,"imageSize":[image.width(),image.height()]}));let _=std::fs::write(dir.join("viewport.json"),data.to_string());if std::env::args().any(|a|a=="--stress-live-sensors"){let _=std::fs::write(dir.join("native-gpu.json"),serde_json::to_string_pretty(&self.sensors.sample.gpu).unwrap_or_default());}ctx.send_viewport_cmd(egui::ViewportCommand::Close);}}
 }
 fn monitor(&self,ui:&mut egui::Ui){
  self.sensors.status(ui);if let Some(r)=&self.renderer{if let Ok(r)=r.lock(){ui.label(&r.info);}}if self.sensors.sample.gpu.is_empty(){ui.label("Датчики GPU пока недоступны.");}
  for g in &self.sensors.sample.gpu{widgets::section(ui,widgets::Icon::Gpu,&crate::val(g,"name"),|ui|{
   ui.label(RichText::new(crate::val(g,"source")).small().color(MUTED));crate::intel_gt::sensor_ui(ui,g,"--stress-window");
   ui.columns(2,|cols|{for (i,(key,label,unit)) in [("temperature","Температура","°C"),("load","Загрузка","%"),("power","Потребление","Вт"),("coreClock","Частота ядра","МГц"),("memoryUsed","Видеопамять занято","МиБ"),("fan","Вентилятор","%"),("memoryClock","Частота памяти","МГц"),("memoryTotal","Объём видеопамяти","МиБ"),("powerLimit","Лимит мощности","Вт"),("pcieWidth","Линии PCIe",""),("pcieGen","Поколение PCIe",""),("pstate","Состояние P",""),("driver","Драйвер",""),("vbios","VBIOS","")].iter().enumerate(){widgets::row(&mut cols[i%2],label,format!("{} {}",crate::native_gpu::display(g,key),unit));}});
   widgets::history_chart(ui,crate::val(g,"name"),&self.sensors.sample.at,crate::sensors::number(g,"load"),crate::sensors::number(g,"temperature"));
  });}
 }
}
fn save_png(path:&std::path::Path,image:&egui::ColorImage)->Result<(),String>{
 if let Some(dir)=path.parent(){std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;}
 let file=std::fs::File::create(path).map_err(|e|e.to_string())?;let mut enc=png::Encoder::new(file,image.width()as u32,image.height()as u32);enc.set_color(png::ColorType::Rgba);enc.set_depth(png::BitDepth::Eight);let mut writer=enc.write_header().map_err(|e|e.to_string())?;writer.write_image_data(&image.pixels.iter().flat_map(|p|p.to_array()).collect::<Vec<_>>()).map_err(|e|e.to_string())
}
fn stamp()->u128{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()}
fn reached(limit:Limit,elapsed:Duration,seconds:u64,frames:u64,max_frames:u64)->bool{match limit{Limit::Time=>elapsed>=Duration::from_secs(seconds),Limit::Frames=>frames>=max_frames,Limit::Manual=>false}}
impl eframe::App for StressApp{
 fn update(&mut self,ctx:&egui::Context,frame:&mut eframe::Frame){
  if self.waiting_instance{
   crate::elevation::acknowledge(ctx);
   if self.instance.acquire(){self.waiting_instance=false;ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));ctx.send_viewport_cmd(egui::ViewportCommand::Focus);}
   else{if self.smoke_since.elapsed()>Duration::from_secs(30){ctx.send_viewport_cmd(egui::ViewportCommand::Close);}ctx.request_repaint_after(Duration::from_millis(50));return;}
  }
  if let Some(region)=self.shape.update(frame){if let Some(dir)=&self.smoke{let _=std::fs::create_dir_all(dir);let _=std::fs::write(dir.join("window-region.json"),region.to_string());}}
  let window_reason=self.window_stop.lock().ok().and_then(|mut value|value.take());
  if let Some(reason)=window_reason{if self.preview{ctx.send_viewport_cmd(egui::ViewportCommand::Close);}else{self.stop(ctx,&reason);}}
  if self.started.is_some(){ctx.request_repaint_after(Duration::from_millis(100));}
  if let Some(start)=self.started{let(frames,error)=self.renderer.as_ref().and_then(|r|r.lock().ok()).map(|r|(r.frames,if r.error.is_empty(){None}else{Some(r.error.clone())})).unwrap_or_default();
   if let Some(e)=error{self.stop(ctx,&format!("Ошибка рендера: {e}"));}else if ctx.input(|i|i.key_pressed(egui::Key::Escape)){self.stop(ctx,"Остановлено пользователем (Esc)");}else if reached(self.limit,start.elapsed(),self.duration,frames,self.frame_limit){self.stop(ctx,"Достигнут заданный предел");}
  }
  if ctx.input(|i|i.viewport().close_requested()){self.stop(ctx,"Окно закрыто");self.cpu.stop();}
  if (self.smoke.is_none()||std::env::args().any(|a|a=="--stress-live-sensors"))&&!self.preview&&self.started.is_none(){self.sensors.interval_ms=self.options.polling_ms;self.sensors.tick(ctx,true);if self.sensors.sample.at!=self.seen_stamp{self.seen_stamp=self.sensors.sample.at.clone();self.sample_seen=Instant::now();}}
  if ctx.input(|i|i.key_pressed(egui::Key::F9)){ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));}
  self.save_screenshots(ctx);
  if self.smoke.is_some(){if !self.preview&&!self.smoke_pending&&self.smoke_since.elapsed()>Duration::from_millis(if std::env::args().any(|a|a=="--stress-cpu-wave-smoke"){2200}else if std::env::args().any(|a|a=="--stress-live-sensors"){2500}else{650}){ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));self.smoke_pending=true;}ctx.request_repaint_after(Duration::from_millis(50));}
  egui::TopBottomPanel::top("stress-header").frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(24,16))).show(ctx,|ui|{
   let y=ui.cursor().min.y;let right=ui.max_rect().right();ui.horizontal(|ui|{crate::branding::mark(ui);ui.label(crate::title("Линия",29.));ui.label(RichText::new("Стресс-тесты").color(MUTED));ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|crate::window_bar::controls(ui,false));});
   crate::window_bar::drag_area(ui,egui::Rect::from_min_max(egui::pos2(ui.min_rect().left()+330.,y),egui::pos2(right-100.,y+38.)));
  });
  if self.page==1&&self.started.is_none()&&!self.preview{
   egui::TopBottomPanel::bottom("stress-start").frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(24,16))).show(ctx,|ui|{
    ui.horizontal(|ui|{
     if ui.add_enabled(self.renderer.is_some()&&self.smoke.is_none(),widgets::primary("Начать нагрузку")).clicked(){self.start(ctx);}
     ui.label(RichText::new("Сохраните работу: тест увеличит нагрев и энергопотребление.").color(MUTED));
    });
   });
  }
  egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::symmetric(24,16))).show(ctx,|ui|{
   if !self.error.is_empty(){ui.colored_label(crate::RED,&self.error);}
   if self.started.is_some(){
    ui.label(crate::title("Тест выполняется в отдельном окне",24.));
    ui.label("После остановки результат появится здесь.");
    ui.horizontal(|ui|{
     if ui.add(widgets::button("Показать окно теста")).clicked(){ctx.send_viewport_cmd_to(gpu_viewport(),egui::ViewportCommand::Focus);}
     if ui.add(widgets::primary("Остановить · Esc")).clicked(){self.stop(ctx,"Остановлено пользователем");}
    });return;
   }
   let mut scroll=egui::ScrollArea::vertical();if self.smoke.is_some(){if let Some(y)=std::env::args().collect::<Vec<_>>().windows(2).find(|a|a[0]=="--stress-scroll").and_then(|a|a[1].parse::<f32>().ok()){scroll=scroll.vertical_scroll_offset(y);}}
   scroll.show(ui,|ui|{match self.page{
    0=>{ui.label(crate::title("Тесты и мониторинг",24.));ui.label(RichText::new("Собственные инструменты Линии. Нагрузка запускается отдельно.").color(MUTED));ui.add_space(12.);
     ui.columns(2,|cols|{for (index,(page,icon,title,body)) in [(1,widgets::Icon::Gpu,"Видеокарта","Benchmark и стресс-тест · ворсистые линии · MSAA"),(3,widgets::Icon::Cpu,"Процессор","Вычислительная нагрузка · выбор потоков · таймер"),(4,widgets::Icon::Stress,"Мониторинг GPU","Датчики напрямую из драйвера · без внешних программ"),(5,widgets::Icon::Folder,"Результаты","История проверок и журналы датчиков")].into_iter().enumerate(){widgets::section(&mut cols[index%2],icon,title,|ui|{ui.add_sized([ui.available_width(),42.],egui::Label::new(body).wrap());if ui.add(widgets::button("Открыть")).clicked(){self.page=page;if page==5{self.history=crate::stress_features::history(&crate::backend::reports_dir());}}});}});
    },
    1=>{ui.horizontal(|ui|{if ui.add(widgets::button("К списку тестов")).clicked(){self.page=0;}ui.label(crate::title("Проверка видеокарты",22.));});ui.label(RichText::new(self.renderer_name()).color(MUTED));
     let tab_id=egui::Id::new("stress-settings-tab");let mut tab=ctx.data(|d|d.get_temp::<u8>(tab_id)).unwrap_or_else(||if std::env::args().any(|a|a=="--stress-advanced"){1}else if std::env::args().any(|a|a=="--stress-presets"){2}else{0});
     widgets::control_row(ui,|ui|{widgets::choice(ui,&mut tab,0,"Параметры");widgets::choice(ui,&mut tab,1,"Изображение и журнал");widgets::choice(ui,&mut tab,2,"Пресеты");});ctx.data_mut(|d|d.insert_temp(tab_id,tab));
     if tab==0{widgets::section(ui,widgets::Icon::Settings,"Параметры",|ui|{
      widgets::control_row(ui,|ui|{ui.add_sized([120.,38.],egui::Label::new("Режим"));widgets::choice(ui,&mut self.benchmark,true,"Benchmark");widgets::choice(ui,&mut self.benchmark,false,"Стресс-тест");});
      widgets::control_row(ui,|ui|{ui.add_sized([120.,38.],egui::Label::new("Ограничение"));widgets::choice(ui,&mut self.limit,Limit::Time,"Время");widgets::choice(ui,&mut self.limit,Limit::Frames,"Кадры");if !self.benchmark{widgets::choice(ui,&mut self.limit,Limit::Manual,"До остановки");}});if self.benchmark&&self.limit==Limit::Manual{self.limit=Limit::Time;}
      widgets::control_row(ui,|ui|{ui.add_sized([120.,38.],egui::Label::new("Предел"));if self.limit==Limit::Frames{ui.add(egui::DragValue::new(&mut self.frame_limit).range(60..=1_000_000).suffix(" кадров"));}else if self.limit==Limit::Time{for secs in [60,300,600]{widgets::choice(ui,&mut self.duration,secs,format!("{} мин",secs/60));}ui.add(egui::DragValue::new(&mut self.duration).range(1..=86400).suffix(" с"));}else{ui.label("Без таймера · остановка кнопкой или Esc");}});
      widgets::control_row(ui,|ui|{ui.add_sized([120.,38.],egui::Label::new("Рендер"));ui.add(egui::DragValue::new(&mut self.width).range(640..=3840).suffix(" px"));ui.label("×");ui.add(egui::DragValue::new(&mut self.height).range(360..=2160).suffix(" px"));for (w,h,label) in [(1280,720,"720p"),(1920,1080,"1080p"),(2560,1440,"1440p"),(3840,2160,"2160p")]{if ui.add(widgets::button(label)).clicked(){self.width=w;self.height=h;}}});
      widgets::control_row(ui,|ui|{ui.add_sized([120.,38.],egui::Label::new("MSAA"));for n in [0,2,4,8]{widgets::choice(ui,&mut self.samples,n,if n==0{"Выкл.".into()}else{format!("{n}×")});}});
      ui.horizontal_wrapped(|ui|{ui.add(widgets::checkbox(&mut self.extreme,"Усиленная нагрузка"));ui.add(widgets::checkbox(&mut self.camera,"Движение камеры"));ui.add(widgets::checkbox(&mut self.fullscreen,"Полный экран"));});
      widgets::control_row(ui,|ui|{ui.label("Остановка по температуре");ui.add(egui::DragValue::new(&mut self.temp_limit).range(65.0..=95.0).suffix(" °C"));});ui.label(RichText::new("Порог °C требует датчик температуры. Для Intel без °C — аппаратный термосигнал, если доступен.").small().color(MUTED));
     });}
     if tab==2{widgets::section(ui,widgets::Icon::Gpu,"Бенчмарк по пресету · 60 секунд",|ui|{ui.label("Фиксированные настройки Линии v3: MSAA выкл., обычная нагрузка, без проверки пикселей.");ui.horizontal_wrapped(|ui|{for(w,h,label)in[(1280,720,"Запустить 720p"),(1920,1080,"Запустить 1080p"),(2560,1440,"Запустить 1440p"),(3840,2160,"Запустить 2160p")]{if ui.add_enabled(self.smoke.is_none()&&self.renderer.is_some(),widgets::button(label)).clicked(){self.width=w;self.height=h;self.samples=0;self.benchmark=true;self.limit=Limit::Time;self.duration=60;self.extreme=false;self.camera=true;self.options.verify_pixels=false;self.options.post_fx=false;self.options.background=true;self.start(ctx);}}});});}
     if tab==1{widgets::section(ui,widgets::Icon::Settings,"Изображение и журнал",|ui|{
      ui.horizontal_wrapped(|ui|{ui.add(widgets::checkbox(&mut self.options.background,"Движущийся фон"));ui.add(widgets::checkbox(&mut self.options.post_fx,"Постобработка"));ui.add(widgets::checkbox(&mut self.options.verify_pixels,"Проверять повторяемость кадров"));});
      ui.horizontal_wrapped(|ui|{ui.add(widgets::checkbox(&mut self.options.overlay,"Показатели поверх сцены"));ui.add(widgets::checkbox(&mut self.options.graph,"Графики температуры и FPS"));ui.add(widgets::checkbox(&mut self.options.logging,"CSV датчиков"));ui.add(widgets::checkbox(&mut self.options.alarm,"Звук при перегреве"));});
      widgets::control_row(ui,|ui|{ui.label("Опрос датчиков");for ms in[250,500,1000,2000]{widgets::choice(ui,&mut self.options.polling_ms,ms,format!("{ms} мс"));}});
      widgets::control_row(ui,|ui|{ui.add(widgets::checkbox(&mut self.options.spike_filter,"Фильтр скачков на графике"));ui.add(egui::DragValue::new(&mut self.options.spike_threshold).range(5.0..=80.0).suffix(" °C"));});ui.label(RichText::new("Температурная остановка и CSV всегда используют исходные показания.").small().color(MUTED));
      ui.label(RichText::new("Проверка повторяет кадр каждые 120 кадров и сравнивает пиксели. Она снижает FPS; различия не являются диагнозом.").small().color(MUTED));
     });}
    },
    5=>{if ui.add(widgets::button("К списку тестов")).clicked(){self.page=0;}ui.label(crate::title("Результаты проверок",22.));if self.history.is_empty(){ui.label("Сохранённых GPU-тестов пока нет.");}for(path,result)in &self.history{widgets::section(ui,widgets::Icon::Gpu,result["renderer"].as_str().unwrap_or("GPU"),|ui|{ui.label(format!("{} кадров · {:.1} FPS · {}",result["frames"],result["averageFps"].as_f64().unwrap_or(0.),result["stopReason"].as_str().unwrap_or("")));ui.label(format!("{} × {} · MSAA {} · {}",result["renderPixels"][0],result["renderPixels"][1],crate::val(result,"msaa"),result["test"].as_str().unwrap_or("")));crate::stress_report::actions(ui,path,&mut self.error);});}},
    3=>{if !self.cpu.active()&&ui.add(widgets::button("К списку тестов")).clicked(){self.page=0;}self.cpu.ui(ui,self.smoke.is_some());},
    4=>{if ui.add(widgets::button("К списку тестов")).clicked(){self.page=0;}ui.label(crate::title("Мониторинг видеокарт",22.));self.monitor(ui);},
    _=>{ui.label(crate::title(if self.smoke.is_some()&&self.result_path.is_empty(){"Предпросмотр результата"}else{"Результат GPU-теста"},24.));if self.smoke.is_some()&&self.result_path.is_empty(){ui.label("Тест не запускался.");}ui.label(&self.reason);ui.label(format!("Время: {:.1} с",self.elapsed));if let Some(r)=&self.renderer{if let Ok(r)=r.lock(){ui.label(format!("Завершено кадров: {} · средний FPS: {:.1}",r.frames,r.stats.average(r.frames)));if r.stats.history.is_empty(){ui.label("FPS min/max: недостаточно кадров для интервала 250 мс");}else{ui.label(format!("FPS min {:.1} · max {:.1}",r.stats.minimum,r.stats.maximum));}if self.options.verify_pixels{ui.label(format!("Проверено пар кадров: {} · различий пикселей: {}",r.checked_pairs,r.different_pixels));}}}ui.label("Результаты относятся только к нагрузке Линии. Проверка повторяемости кадров выявляет различия, но не устанавливает причину или исправность оборудования.");if !self.result_path.is_empty(){crate::stress_report::actions(ui,&std::path::PathBuf::from(&self.result_path),&mut self.error);}if ui.add(widgets::button("К параметрам")).clicked(){self.page=1;}}
   }});
  });
  if self.started.is_some()||self.preview{self.workload_window(ctx);}
  let needs_admin=self.sensors.sample.gpu.iter().any(|g|g["temperatureAccess"]=="administrator");
  if crate::elevation::show(ctx,needs_admin&&self.smoke.is_none(),"--stress-window --stress-monitor",self.started.is_some()||self.cpu.active()){ctx.send_viewport_cmd(egui::ViewportCommand::Close);}
 }
 fn on_exit(&mut self,gl:Option<&glow::Context>){self.stop(&egui::Context::default(),"Окно тестов закрыто");self.cpu.stop();if let(Some(gl),Some(r))=(gl,&self.renderer){if let Ok(mut r)=r.lock(){unsafe{r.destroy(gl)}}}}
}
pub fn run()->eframe::Result<()>{
 let handoff=crate::background::is_admin()&&std::env::args().any(|a|a=="--elevation-token");
 let Some(mut instance)=crate::stress_instance::Guard::new()else{crate::stress_instance::focus();return Ok(());};
 let waiting=!instance.acquire();
 if waiting&&!handoff{crate::stress_instance::focus();return Ok(());}
 let options=eframe::NativeOptions{vsync:false,renderer:eframe::Renderer::Glow,viewport:egui::ViewportBuilder::default().with_inner_size([1060.,720.]).with_min_inner_size([1060.,720.]).with_decorations(false).with_resizable(false).with_maximize_button(false).with_icon(egui::IconData{rgba:crate::branding::pixels(64),width:64,height:64}).with_title("Линия — Стресс-тест").with_visible(!waiting),..Default::default()};eframe::run_native("Линия — Стресс-тест",options,Box::new(move|cc|Ok(Box::new(StressApp::new(cc,instance,waiting)))))}
#[cfg(test)]mod tests{use super::*;#[test]fn stop_limits(){assert!(!reached(Limit::Time,Duration::from_millis(59999),60,0,10));assert!(reached(Limit::Time,Duration::from_secs(60),60,0,10));assert!(reached(Limit::Frames,Duration::ZERO,60,10,10));assert!(!reached(Limit::Manual,Duration::from_secs(999999),60,999999,10));}}


