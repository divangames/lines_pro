use eframe::egui::{self,Color32,Stroke,Vec2,Pos2,Rect,RichText};
use crate::{BLUE,INK,MUTED,LINE};
#[derive(Clone,Copy,Debug,PartialEq)] pub enum Icon {Stress,Book,Pc,Cpu,Gpu,Disk,Driver,Settings,Memory,Board,Network,Folder,Trash,Download,Audio,Usb,Bluetooth,Keyboard,Mouse,Camera,Printer,Battery,Shield,Device}
pub fn icon(ui:&mut egui::Ui,kind:Icon,color:Color32){let(r,_)=ui.allocate_exact_size(Vec2::splat(22.),egui::Sense::hover());draw(ui.painter(),r,kind,color);}
pub fn settings_button(ui:&mut egui::Ui,selected:bool)->egui::Response{
    let r=ui.add_sized(Vec2::splat(38.),egui::Button::new("").corner_radius(100.).selected(selected));
    draw(ui.painter(),Rect::from_center_size(r.rect.center(),Vec2::splat(22.)),Icon::Settings,if selected{BLUE}else{MUTED});
    r.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,"Настройки"));
    r.on_hover_text("Настройки")
}
/// Reserve the complete control height before egui lays out any child.
/// ComboBox nests a horizontal layout, so both levels need the same height.
pub fn control_row<R>(ui:&mut egui::Ui,body:impl FnOnce(&mut egui::Ui)->R)->egui::InnerResponse<R>{
    ui.scope(|ui|{ui.spacing_mut().interact_size.y=38.;ui.horizontal(body).inner})
}
pub fn button(text:impl Into<egui::WidgetText>)->egui::Button<'static>{egui::Button::new(text).corner_radius(100.).min_size(Vec2::new(0.,38.))}
pub fn primary(text:&str)->egui::Button<'static>{button(RichText::new(text).strong().color(Color32::WHITE)).fill(BLUE).stroke(Stroke::NONE)}
pub fn choice_button(selected:bool,text:impl Into<String>)->egui::Button<'static>{button(RichText::new(text).color(if selected{BLUE}else{INK})).selected(selected).stroke(Stroke::NONE)}
pub fn choice<T:PartialEq>(ui:&mut egui::Ui,current:&mut T,value:T,text:impl Into<String>)->egui::Response{let mut r=ui.add(choice_button(*current==value,text));if r.clicked()&&*current!=value{*current=value;r.mark_changed();}r}
pub fn checkbox<'a>(checked:&'a mut bool,text:impl Into<egui::WidgetText>+'a)->impl egui::Widget+'a{move|ui:&mut egui::Ui|{
    ui.scope(|ui|{ui.spacing_mut().icon_width=18.;ui.spacing_mut().icon_spacing=8.;ui.spacing_mut().interact_size.y=28.;
        let v=&mut ui.style_mut().visuals;for w in [&mut v.widgets.inactive,&mut v.widgets.hovered,&mut v.widgets.active]{w.corner_radius=4.into();w.bg_fill=if *checked{BLUE}else{Color32::WHITE};w.weak_bg_fill=w.bg_fill;w.bg_stroke=Stroke::new(1_f32,if *checked{BLUE}else{LINE});w.fg_stroke=Stroke::new(2_f32,if *checked{Color32::WHITE}else{BLUE});}
        ui.add(egui::Checkbox::new(checked,text.into().color(INK)))
    }).inner
}}
pub fn field_scope<R>(ui:&mut egui::Ui,body:impl FnOnce(&mut egui::Ui)->R)->egui::InnerResponse<R>{ui.scope(|ui|{
    let v=&mut ui.style_mut().visuals;
    for w in [&mut v.widgets.inactive,&mut v.widgets.hovered,&mut v.widgets.active]{w.corner_radius=12.into();w.weak_bg_fill=crate::BG;}
    body(ui)
})}
pub fn text_input(ui:&mut egui::Ui,text:&mut String,width:f32,hint:&str)->egui::Response{field_scope(ui,|ui|ui.add(egui::TextEdit::singleline(text).font(egui::TextStyle::Button).desired_width(width).margin(Vec2::new(14.,10.)).background_color(crate::BG).hint_text(hint))).inner}
pub fn history_chart(ui:&mut egui::Ui,key:impl std::hash::Hash,stamp:&str,value:Option<f32>,temperature:Option<f32>){crate::chart::chart(ui,key,stamp,value,temperature,172.,false);}
pub fn wave_chart(ui:&mut egui::Ui,key:impl std::hash::Hash,stamp:&str,value:Option<f32>,height:f32,compact:bool){crate::chart::chart(ui,key,stamp,value,None,height,compact);}
pub fn draw(p:&egui::Painter,r:Rect,k:Icon,c:Color32){
    let pt=|x:f32,y:f32|Pos2::new(r.left()+r.width()*x/24.,r.top()+r.height()*y/24.);
    let s=Stroke::new(r.width()/24.*1.8,c);let line=|a:(f32,f32),b:(f32,f32)|{p.line_segment([pt(a.0,a.1),pt(b.0,b.1)],s);};
    let rect=|a:(f32,f32),b:(f32,f32)|{p.rect_stroke(Rect::from_two_pos(pt(a.0,a.1),pt(b.0,b.1)),r.width()/24.*1.5,s,egui::StrokeKind::Middle);};
    match k{ Icon::Stress=>{let points=(0..=24).map(|i|{let a=std::f32::consts::PI+i as f32*std::f32::consts::PI/24.;pt(12.+9.*a.cos(),15.+9.*a.sin())}).collect();p.add(egui::Shape::line(points,s));line((3.,15.),(3.,20.));line((3.,20.),(21.,20.));line((21.,20.),(21.,15.));line((12.,15.),(17.,8.));p.circle_filled(pt(12.,15.),1.8,c);}, Icon::Book=>{line((12.,5.),(12.,21.));line((12.,5.),(4.,3.));line((4.,3.),(2.,4.));line((2.,4.),(2.,19.));line((2.,19.),(12.,21.));line((12.,5.),(20.,3.));line((20.,3.),(22.,4.));line((22.,4.),(22.,19.));line((22.,19.),(12.,21.));line((5.,8.),(9.,9.));line((15.,9.),(19.,8.));},
    Icon::Audio=>{rect((2.,9.),(7.,15.));line((7.,9.),(12.,5.));line((12.,5.),(12.,19.));line((12.,19.),(7.,15.));for rad in [4.,7.]{let pts=(0..=12).map(|i|{let a=-0.9+i as f32*1.8/12.;pt(13.+rad*a.cos(),12.+rad*a.sin())}).collect();p.add(egui::Shape::line(pts,s));}},
    Icon::Usb=>{line((12.,3.),(12.,20.));line((12.,3.),(9.,6.));line((12.,3.),(15.,6.));line((12.,16.),(6.,12.));line((6.,12.),(6.,8.));line((12.,13.),(18.,10.));line((18.,10.),(18.,6.));p.circle_stroke(pt(12.,21.),1.5,s);p.circle_stroke(pt(6.,7.),1.5,s);rect((16.,3.),(20.,7.));},
    Icon::Bluetooth=>{line((11.,2.),(11.,22.));line((11.,2.),(18.,7.));line((18.,7.),(6.,17.));line((11.,22.),(18.,17.));line((18.,17.),(6.,7.));},
    Icon::Keyboard=>{rect((1.,5.),(23.,19.));for y in [9.,12.]{for x in [5.,9.,13.,17.]{line((x,y),(x+1.,y));}}line((7.,16.),(17.,16.));},
    Icon::Mouse=>{rect((6.,2.),(18.,22.));line((6.,10.),(18.,10.));line((12.,2.),(12.,10.));},
    Icon::Camera=>{rect((2.,6.),(22.,21.));rect((7.,3.),(16.,7.));p.circle_stroke(pt(12.,13.),r.width()*4./24.,s);},
    Icon::Printer=>{rect((2.,8.),(22.,18.));rect((6.,2.),(18.,8.));rect((6.,14.),(18.,22.));},
    Icon::Battery=>{rect((2.,6.),(20.,18.));line((22.,10.),(22.,14.));line((10.,8.),(7.,13.));line((7.,13.),(14.,11.));line((14.,11.),(11.,16.));},
    Icon::Shield=>{let pts=[(12.,2.),(21.,6.),(20.,15.),(12.,22.),(4.,15.),(3.,6.),(12.,2.)].iter().map(|(x,y)|pt(*x,*y)).collect();p.add(egui::Shape::line(pts,s));line((8.,12.),(11.,15.));line((11.,15.),(17.,9.));},
    Icon::Device=>{rect((5.,2.),(19.,22.));line((9.,6.),(15.,6.));p.circle_filled(pt(12.,18.),1.2,c);},
    Icon::Pc=>{rect((2.,3.),(22.,17.));line((12.,17.),(12.,21.));line((7.,21.),(17.,21.));},
    Icon::Board=>{rect((3.,2.),(21.,22.));rect((6.,5.),(14.,13.));line((17.,5.),(17.,13.));line((6.,16.),(18.,16.));line((6.,19.),(13.,19.));},
    Icon::Cpu=>{rect((5.,5.),(19.,19.));rect((9.,9.),(15.,15.));for x in [8.,12.,16.]{line((x,2.),(x,5.));line((x,19.),(x,22.));line((2.,x),(5.,x));line((19.,x),(22.,x));}},
    Icon::Gpu=>{rect((5.,6.),(21.,17.));p.circle_stroke(pt(13.,11.5),r.width()*3./24.,s);line((2.,4.),(2.,20.));line((2.,7.),(5.,7.));line((2.,16.),(5.,16.));line((8.,20.),(17.,20.));line((8.,17.),(8.,20.));line((17.,17.),(17.,20.));},
    Icon::Disk=>{rect((4.,3.),(20.,21.));line((4.,15.),(20.,15.));p.circle_filled(pt(16.,18.),r.width()/24.,c);line((7.,18.),(11.,18.));},
    Icon::Memory=>{rect((3.,6.),(21.,16.));for x in [6.,11.,16.]{line((x,9.),(x,13.));}for x in [6.,9.,12.,15.,18.]{line((x,16.),(x,19.));}},
    Icon::Driver|Icon::Download=>{line((12.,2.),(12.,15.));line((7.,10.),(12.,15.));line((12.,15.),(17.,10.));line((3.,16.),(3.,21.));line((3.,21.),(21.,21.));line((21.,21.),(21.,16.));},
    Icon::Network=>{p.circle_stroke(pt(12.,12.),r.width()*9./24.,s);line((3.,12.),(21.,12.));let points=(0..=32).map(|i|{let a=i as f32*std::f32::consts::TAU/32.;pt(12.+4.*a.cos(),12.+9.*a.sin())}).collect();p.add(egui::Shape::line(points,s));},
    Icon::Folder=>{rect((2.,7.),(22.,21.));line((2.,7.),(2.,3.));line((2.,3.),(9.,3.));line((9.,3.),(12.,7.));},
    Icon::Trash=>{rect((5.,7.),(19.,22.));line((3.,5.),(21.,5.));line((9.,2.),(15.,2.));line((9.,10.),(9.,18.));line((15.,10.),(15.,18.));},
    Icon::Settings=>{let mut points=Vec::new();for tooth in 0..8{for(offset,radius)in[(-0.5,7.2),(-0.28,7.2),(-0.20,9.5),(0.20,9.5),(0.28,7.2)]{let a=(tooth as f32+offset)*std::f32::consts::TAU/8.;points.push(pt(12.+radius*a.cos(),12.+radius*a.sin()));}}p.add(egui::Shape::closed_line(points,s));p.circle_stroke(pt(12.,12.),r.width()*3./24.,s);},
    }
}
pub fn section(ui:&mut egui::Ui,k:Icon,name:&str,body:impl FnOnce(&mut egui::Ui)){
    egui::Frame::new().fill(Color32::WHITE).corner_radius(12.).inner_margin(18.).show(ui,|ui|{ui.set_width(ui.available_width());ui.horizontal(|ui|{icon(ui,k,BLUE);ui.label(RichText::new(name).size(17.).strong().color(INK));});ui.add_space(5.);body(ui);});ui.add_space(5.);
}
pub fn tab(ui:&mut egui::Ui,k:Icon,label:&str,selected:bool)->egui::Response{
    let galley=ui.painter().layout_no_wrap(label.into(),egui::FontId::proportional(14.),INK);
    let(r,response)=ui.allocate_exact_size(Vec2::new(galley.size().x+49.,38.),egui::Sense::click());
    response.widget_info(||egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel,true,selected,label));
    if selected||response.hovered()||response.has_focus(){ui.painter().rect_filled(r,19.,if selected{Color32::from_rgb(222,233,255)}else{Color32::from_rgb(233,239,253)});}
    draw(ui.painter(),Rect::from_min_size(r.left_top()+Vec2::new(10.,9.),Vec2::splat(20.)),k,if selected{BLUE}else{MUTED});
    ui.painter().galley(r.left_top()+Vec2::new(36.,(38.-galley.size().y)/2.),galley,INK);response
}
pub fn row(ui:&mut egui::Ui,key:&str,value:impl AsRef<str>){ui.horizontal_top(|ui|{
    ui.allocate_ui_with_layout(Vec2::new(160.,20.),egui::Layout::top_down(egui::Align::Min),|ui|{ui.set_min_width(160.);ui.add(egui::Label::new(RichText::new(key).color(MUTED)).wrap());});
    ui.add(egui::Label::new(value.as_ref()).wrap());
});}
pub fn meter(ui:&mut egui::Ui,id:impl std::hash::Hash,label:&str,value:Option<f32>,max:f32,unit:&str){
    ui.horizontal(|ui|{ui.label(RichText::new(label).color(MUTED));ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label(RichText::new(value.map(|v|format!("{v:.0} {unit}")).unwrap_or_else(||"Недоступно".into())).strong());});});
    usage_bar(ui,id,value.filter(|v|v.is_finite()).filter(|_|max>0.&&max.is_finite()).map(|v|(v/max).clamp(0.,1.)),7.);ui.add_space(6.);
}
pub fn load_color(f:f32)->Color32{
    let f=f.clamp(0.,1.);let hue=if f<0.65{0.615+(0.12-0.615)*(f/0.65)}else{0.12*(1.-(f-0.65)/0.35)};
    Color32::from(egui::ecolor::Hsva::new(hue,0.86,0.91,1.))
}pub fn usage_bar(ui:&mut egui::Ui,id:impl std::hash::Hash,value:Option<f32>,height:f32){
    let id=egui::Id::new(id).with("smooth-usage");let target=value.unwrap_or(0.).clamp(0.,1.);let dt=ui.input(|i|i.stable_dt).clamp(0.,0.1);
    let last=ui.ctx().data(|d|d.get_temp::<f32>(id)).unwrap_or(target);let delta=target-last;
    let shown=if delta.abs()<0.0005{target}else{last+delta*(1.-(-dt/0.28).exp())};ui.ctx().data_mut(|d|d.insert_temp(id,shown));
    if (target-shown).abs()>0.0005{ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));}
    let (r,response)=ui.allocate_exact_size(Vec2::new(ui.available_width(),height),egui::Sense::hover());response.on_hover_text("Цвет показывает долю шкалы, а не неисправность устройства.");ui.painter().rect_filled(r,height/2.,LINE);
    if value.is_some()&&shown>0.{let fill=Rect::from_min_size(r.min,Vec2::new(r.width()*shown,height));ui.painter().rect_filled(fill,height/2.,load_color(shown));}
}
#[cfg(test)]mod control_tests{
    use super::*;
    #[test]fn search_and_combo_share_height_and_center(){
        let ctx=egui::Context::default();crate::configure(&ctx);let mut text=String::new();let mut rects=None;
        for _ in 0..2{let _=ctx.run(egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(1060.,720.))),..Default::default()},|ctx|{egui::CentralPanel::default().show(ctx,|ui|{control_row(ui,|ui|{let a=ui.scope(|ui|{text_input(ui,&mut text,280.,"Поиск");}).response.rect;let b=field_scope(ui,|ui|combo("test-kind").width(210.).selected_text("Все типы устройств").show_ui(ui,|ui|{ui.label("Видеокарта");}).response.rect).inner;rects=Some((a,b));});});});}
        let(a,b)=rects.unwrap();assert!((a.height()-b.height()).abs()<0.01,"input {a:?}, combo {b:?}");assert!((a.center().y-b.center().y).abs()<0.01,"input {a:?}, combo {b:?}");
    }
}
#[cfg(test)]mod input_tests{
    use super::*;
    #[test]fn checkbox_click_toggles_once_and_disabled_does_not(){
        for enabled in [true,false]{
            let ctx=egui::Context::default();crate::configure(&ctx);let mut checked=false;let mut target=Pos2::ZERO;let mut changes=0;
            for step in 0..3{let events=if step==0{vec![]}else{vec![egui::Event::PointerMoved(target),egui::Event::PointerButton{pos:target,button:egui::PointerButton::Primary,pressed:step==1,modifiers:Default::default()}]};let _=ctx.run(egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(400.,200.))),events,..Default::default()},|ctx|{egui::CentralPanel::default().show(ctx,|ui|{let r=ui.add_enabled(enabled,checkbox(&mut checked,"Проверка"));target=r.rect.center();if r.changed(){changes+=1;}});});}
            assert_eq!(checked,enabled);assert_eq!(changes,if enabled{1}else{0});
        }
    }
    #[test]fn choice_click_selects_value_and_reports_change(){
        let ctx=egui::Context::default();crate::configure(&ctx);let mut value=0;let mut target=Pos2::ZERO;let mut changes=0;
        for step in 0..3{let events=if step==0{vec![]}else{vec![egui::Event::PointerMoved(target),egui::Event::PointerButton{pos:target,button:egui::PointerButton::Primary,pressed:step==1,modifiers:Default::default()}]};let _=ctx.run(egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(400.,200.))),events,..Default::default()},|ctx|{egui::CentralPanel::default().show(ctx,|ui|{let r=choice(ui,&mut value,1,"Память");target=r.rect.center();if r.changed(){changes+=1;}});});}
        assert_eq!(value,1);assert_eq!(changes,1);
    }
}

pub fn disclosure(text: impl Into<egui::WidgetText>) -> egui::CollapsingHeader {
    egui::CollapsingHeader::new(text).icon(|ui, openness, response| {
        let center=response.rect.center();
        let rotation=egui::emath::Rot2::from_angle(openness*std::f32::consts::FRAC_PI_2);
        let color=if response.hovered()||response.has_focus(){BLUE}else{MUTED};
        let points=[Vec2::new(-2.5,-4.),Vec2::new(1.5,0.),Vec2::new(-2.5,4.)].map(|v|center+rotation*v);
        ui.painter().add(egui::Shape::line(points.to_vec(),Stroke::new(1.8_f32,color)));
    })
}

pub fn library_button(ui:&mut egui::Ui,selected:bool)->egui::Response{
    let r=ui.add_sized(Vec2::splat(38.),egui::Button::new("").corner_radius(100.).selected(selected));
    draw(ui.painter(),Rect::from_center_size(r.rect.center(),Vec2::splat(22.)),Icon::Book,if selected{BLUE}else{MUTED});
    r.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,"Библиотека решений"));
    r.on_hover_text("Библиотека решений")
}
pub fn combo(id:impl std::hash::Hash)->egui::ComboBox{
    egui::ComboBox::from_id_salt(id).icon(|ui,rect,visuals,open,_|{
        let c=rect.center();let direction=if open{-1.}else{1.};
        ui.painter().add(egui::Shape::line(vec![c+Vec2::new(-4.,-2.*direction),c+Vec2::new(0.,2.*direction),c+Vec2::new(4.,-2.*direction)],Stroke::new(1.8_f32,visuals.fg_stroke.color)));
    })
}


