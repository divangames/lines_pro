use std::{sync::{Arc,atomic::{AtomicBool,Ordering},mpsc::{self,Receiver}},time::{Instant,Duration}};
use eframe::egui::{self,RichText};
use serde::{Serialize,Deserialize};
#[derive(Clone,Serialize,Deserialize)]pub struct Measurement{pub name:String,pub value:f64,pub unit:String,pub note:String}
#[derive(Clone,Serialize,Deserialize)]pub struct ResultSet{pub method:String,pub buffer_mib:usize,pub results:Vec<Measurement>,pub cancelled:bool}
fn elapsed_rate(work:f64,start:Instant)->f64{work/start.elapsed().as_secs_f64().max(0.000000001)}
fn measure(name:&str,unit:&str,note:&str,duration:Duration,cancel:&AtomicBool,mut body:impl FnMut()->f64)->Measurement{let start=Instant::now();let mut work=0.;while start.elapsed()<duration&&!cancel.load(Ordering::Relaxed){work+=std::hint::black_box(body());}Measurement{name:name.into(),value:elapsed_rate(work,start),unit:unit.into(),note:note.into()}}
pub fn benchmark(mib:usize,duration:Duration,cancel:&AtomicBool)->Result<ResultSet,String>{
    if !(1..=128).contains(&mib){return Err("Размер буфера вне диапазона 1–128 МиБ".into())}
    let n=mib*1024*1024/8;
    fn buffer(n:usize)->Result<Vec<u64>,String>{let mut v=Vec::new();v.try_reserve_exact(n).map_err(|e|format!("Недостаточно памяти: {e}"))?;v.resize(n,0);Ok(v)}
    let mut a=buffer(n)?;let mut b=buffer(n)?;
    for (i,x) in a.iter_mut().enumerate(){*x=(i as u64).wrapping_mul(0x9E3779B97F4A7C15);}
    b.copy_from_slice(&a); // Prefault both arrays before timing.
    let bytes=(n*8)as f64/1e9;
    let mut out=ResultSet{method:"Linea CPU/RAM v1 · один рабочий поток · разогретые страницы · без сброса кэшей".into(),buffer_mib:mib,results:Vec::new(),cancelled:false};
    out.results.push(measure("Чтение памяти","ГБ/с","Суммирование u64; учитываются только прочитанные байты",duration,cancel,||{let sum=std::hint::black_box(&a).iter().fold(0u64,|acc,&v|acc.wrapping_add(v));std::hint::black_box(sum);bytes}));
    out.results.push(measure("Запись памяти","ГБ/с","Заполнение u64; учитываются записанные байты",duration,cancel,||{std::hint::black_box(&mut b).fill(0xA5A5A5A5A5A5A5A5);std::hint::black_box(&b);bytes}));
    out.results.push(measure("Копирование памяти","ГБ/с","Размер полезных данных; чтение + запись не удваиваются",duration,cancel,||{std::hint::black_box(&mut b).copy_from_slice(std::hint::black_box(&a));std::hint::black_box(&b);bytes}));
    if !cancel.load(Ordering::Relaxed){
        // A randomized single cycle visits every 64-byte slot exactly once.
        let count=(n/8).max(2);let mut order:Vec<usize>=(0..count).collect();let mut rng=0x9e3779b97f4a7c15u64;
        for i in (1..count).rev(){rng^=rng<<13;rng^=rng>>7;rng^=rng<<17;order.swap(i,rng as usize%(i+1));}
        for i in 0..count{a[order[i]*8]=(order[(i+1)%count]*8)as u64;}drop(order);
        let mut index=0usize;let start=Instant::now();let mut hops=0u64;
        while start.elapsed()<duration&&!cancel.load(Ordering::Relaxed){for _ in 0..4096{index=std::hint::black_box(a[index] as usize);}hops+=4096;}
        if hops>0{out.results.push(Measurement{name:"Зависимый обход памяти".into(),value:start.elapsed().as_secs_f64()*1e9/hops as f64,unit:"нс/переход".into(),note:"Случайная цепочка с шагом по строкам 64 байта; включает кэши, TLB и проверку индекса; не чистая задержка DRAM".into()});}
    }
    let mut x=1u64;out.results.push(measure("CPU · целочисленная цепочка","млн итераций/с","Одна итерация: xor, сдвиги и умножение u64",duration,cancel,||{for _ in 0..65536{x^=x>>12;x^=x<<25;x^=x>>27;x=x.wrapping_mul(2685821657736338717);}std::hint::black_box(x);0.065536}));
    let mut x=0.1_f64;out.results.push(measure("CPU · вычисления f64","млн итераций/с","Одна итерация: sin + сложение + sqrt; не FLOPS",duration,cancel,||{for _ in 0..4096{x=(x.sin()+1.1).sqrt();}std::hint::black_box(x);0.004096}));
    out.cancelled=cancel.load(Ordering::Relaxed);if out.cancelled{out.results.clear();}Ok(out)
}
#[derive(Default)]struct Tests{page:usize,rx:Option<Receiver<Result<ResultSet,String>>>,cancel:Arc<AtomicBool>,result:Option<ResultSet>,error:String,pattern:Option<usize>,saved:String,smoke:Option<std::path::PathBuf>,since:Option<Instant>,pending:bool}
impl Drop for Tests{fn drop(&mut self){self.cancel.store(true,Ordering::Relaxed);}}
impl eframe::App for Tests{fn update(&mut self,ctx:&egui::Context,_frame:&mut eframe::Frame){
    if let Some(rx)=&self.rx{if let Ok(r)=rx.try_recv(){match r{Ok(v)=>self.result=Some(v),Err(e)=>self.error=e}self.rx=None;}}if self.rx.is_some(){ctx.request_repaint_after(Duration::from_millis(100));}
    if let Some(path)=&self.smoke{for image in ctx.input(|i|i.events.iter().filter_map(|e|if let egui::Event::Screenshot{image,..}=e{Some(image.clone())}else{None}).collect::<Vec<_>>()){
        let _=std::fs::create_dir_all(path);if let Ok(f)=std::fs::File::create(path.join("diagnostics.png")){let mut e=png::Encoder::new(f,image.width()as u32,image.height()as u32);e.set_color(png::ColorType::Rgba);e.set_depth(png::BitDepth::Eight);if let Ok(mut w)=e.write_header(){let bytes:Vec<u8>=image.pixels.iter().flat_map(|p|p.to_array()).collect();let _=w.write_image_data(&bytes);}}ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }if !self.pending&&self.since.is_some_and(|s|s.elapsed()>Duration::from_millis(700)){ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));self.pending=true;}ctx.request_repaint();}
    if let Some(mut p)=self.pattern{if ctx.input(|i|i.key_pressed(egui::Key::Escape)){self.pattern=None;ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));return}if ctx.input(|i|i.key_pressed(egui::Key::ArrowRight)||i.pointer.primary_clicked()){p=(p+1)%9;}if ctx.input(|i|i.key_pressed(egui::Key::ArrowLeft)){p=(p+8)%9;}self.pattern=Some(p);egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx,|ui|{pattern(ui.painter(),ui.max_rect(),p)});return}
    egui::TopBottomPanel::top("diagnostics-header").frame(egui::Frame::new().fill(crate::BG).inner_margin(egui::Margin::symmetric(24,16))).show(ctx,|ui|{
        let y=ui.cursor().min.y;let right=ui.max_rect().right();
        ui.horizontal(|ui|{crate::branding::mark(ui);ui.label(RichText::new("Линия").font(egui::FontId::new(29.,egui::FontFamily::Name("brand".into()))).extra_letter_spacing(-1.305).color(crate::INK));ui.label(RichText::new("Диагностика").color(crate::MUTED));ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|crate::window_bar::controls(ui,false));});
        crate::window_bar::drag_area(ui,egui::Rect::from_min_max(egui::pos2(ui.min_rect().left(),y),egui::pos2(right-100.,y+38.)));
    });
    egui::CentralPanel::default().frame(egui::Frame::new().fill(crate::BG).inner_margin(24.)).show(ctx,|ui|{
        ui.label(crate::title("Диагностика и измерения",24.));ui.add_space(12.);ui.horizontal(|ui|{crate::widgets::choice(ui,&mut self.page,0,"CPU и память");crate::widgets::choice(ui,&mut self.page,1,"Проверка экрана");});ui.add_space(12.);
        ui.spacing_mut().scroll=egui::style::ScrollStyle::solid();ui.spacing_mut().scroll.foreground_color=true;
        egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).show(ui,|ui|{if self.page==0{
            ui.label("Один поток · буферы по 128 МиБ · около 6 секунд измерений");ui.label(RichText::new("Собственная методика Линии. Значения не сопоставимы напрямую с AIDA64. Фоновые процессы, частоты CPU и кэши влияют на результат.").color(crate::MUTED));
            ui.horizontal(|ui|{if ui.add_enabled(self.rx.is_none(),crate::widgets::primary("Начать измерение")).clicked(){let(tx,rx)=mpsc::channel();self.cancel=Arc::new(AtomicBool::new(false));let cancel=self.cancel.clone();self.rx=Some(rx);self.result=None;self.error.clear();self.saved.clear();std::thread::spawn(move||{let _=tx.send(benchmark(128,Duration::from_secs(1),&cancel));});}if self.rx.is_some(){ui.spinner();if ui.add(crate::widgets::button("Остановить")).clicked(){self.cancel.store(true,Ordering::Relaxed);}}});
            if let Some(r)=&self.result{if r.cancelled{ui.label("Измерение отменено. Незавершённые результаты отброшены.");}else{crate::widgets::section(ui,crate::widgets::Icon::Memory,"Результаты",|ui|{for m in &r.results{crate::widgets::row(ui,&m.name,format!("{:.2} {}",m.value,m.unit));ui.label(RichText::new(&m.note).small().color(crate::MUTED));ui.separator();}});if ui.add(crate::widgets::button("Сохранить JSON")).clicked(){let path=crate::backend::reports_dir().join(format!("cpu-memory-{}.json",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()));match std::fs::create_dir_all(crate::backend::reports_dir()).and_then(|_|std::fs::write(&path,serde_json::to_vec_pretty(r).unwrap_or_default())){Ok(_)=>self.saved=path.display().to_string(),Err(e)=>self.error=e.to_string()}}}}
            if !self.error.is_empty(){ui.colored_label(crate::RED,&self.error);}if !self.saved.is_empty(){ui.label(format!("Сохранено: {}",self.saved));}
        }else{
            ui.label("Сплошные цвета, градации серого, сетка и шахматное поле.");ui.label(RichText::new("Проверьте битые пиксели, равномерность и различимость оттенков. Это визуальная проверка, не измерение цветопередачи или времени отклика.").color(crate::MUTED));ui.label("В полноэкранном режиме: ← / → или щелчок — следующий рисунок; Esc — выйти.");
            for row in 0..3{ui.horizontal(|ui|{for col in 0..3{let p=row*3+col;let names=["Белый","Чёрный","Красный","Зелёный","Синий","Серый","Градации","Сетка","Шахматное поле"];if ui.add_sized([185.,42.],crate::widgets::button(names[p])).clicked(){self.pattern=Some(p);ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));}}});}
        }});
    });
}}
fn pattern(p:&egui::Painter,r:egui::Rect,kind:usize){let colors=[egui::Color32::WHITE,egui::Color32::BLACK,egui::Color32::RED,egui::Color32::GREEN,egui::Color32::BLUE,egui::Color32::from_gray(128)];if kind<6{p.rect_filled(r,0.,colors[kind]);return}p.rect_filled(r,0.,egui::Color32::BLACK);if kind==6{for i in 0..256{let a=r.left()+r.width()*i as f32/256.;let b=r.left()+r.width()*(i+1)as f32/256.;p.rect_filled(egui::Rect::from_min_max(egui::pos2(a,r.top()),egui::pos2(b,r.bottom())),0.,egui::Color32::from_gray(i as u8));}}else{let step=if kind==7{32.}else{16.};let nx=(r.width()/step).ceil()as usize;let ny=(r.height()/step).ceil()as usize;for y in 0..ny{for x in 0..nx{let cell=egui::Rect::from_min_size(r.min+egui::vec2(x as f32*step,y as f32*step),egui::vec2(step,step)).intersect(r);if kind==7{p.rect_stroke(cell,0.,egui::Stroke::new(1_f32,egui::Color32::WHITE),egui::StrokeKind::Inside);}else if(x+y)%2==0{p.rect_filled(cell,0.,egui::Color32::WHITE);}}}}}
pub fn run()->eframe::Result{
    let args:Vec<_>=std::env::args().collect();let smoke=args.windows(2).find(|a|a[0]=="--diagnostics-smoke").map(|a|std::path::PathBuf::from(&a[1]));
    eframe::run_native("Линия · диагностика",eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_decorations(false).with_icon(egui::IconData{rgba:crate::branding::pixels(64),width:64,height:64}).with_inner_size(if args.iter().any(|a|a=="--diagnostics-narrow"){[760.,520.]}else{[1060.,720.]}).with_min_inner_size([760.,520.]),..Default::default()},Box::new(move|cc|{crate::configure(&cc.egui_ctx);let mut app=Tests::default();app.page=if args.iter().any(|a|a=="--monitor-tests"){1}else{0};app.smoke=smoke;app.since=Some(Instant::now());if let Some(pair)=args.windows(2).find(|a|a[0]=="--diagnostics-result"){app.result=std::fs::read(&pair[1]).ok().and_then(|b|serde_json::from_slice(&b).ok());}if let Some(pair)=args.windows(2).find(|a|a[0]=="--monitor-pattern"){app.pattern=pair[1].parse::<usize>().ok().filter(|n|*n<9);}Ok(Box::new(app))}))
}
#[cfg(test)]mod tests{use super::*;
#[test]fn benchmark_validated_and_cancellable(){assert!(benchmark(0,Duration::ZERO,&AtomicBool::new(false)).is_err());let r=benchmark(1,Duration::from_millis(5),&AtomicBool::new(false)).unwrap();assert_eq!(r.results.len(),6);assert!(r.results.iter().all(|v|v.value.is_finite()&&v.value>0.));let cancelled=benchmark(1,Duration::from_millis(5),&AtomicBool::new(true)).unwrap();assert!(cancelled.cancelled&&cancelled.results.is_empty());}
}
