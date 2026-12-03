use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use crate::INK;

/// The drag region never overlaps the window buttons.
pub fn drag_area(ui:&egui::Ui,rect:Rect){
    if rect.width()>0. && rect.height()>0. && ui.interact(rect,ui.id().with("header-drag"),Sense::drag()).drag_started_by(egui::PointerButton::Primary){ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);}
}
pub fn controls(ui:&mut egui::Ui,keep_in_tray:bool){
    let (r,_)=ui.allocate_exact_size(Vec2::new(96.,38.),Sense::hover());
    let close=Rect::from_min_max(Pos2::new(r.right()-48.,r.top()),r.right_bottom());
    let minimize=close.translate(Vec2::new(-48.,0.));            for (rect,is_close,label) in [(minimize,false,"Свернуть"),(close,true,if keep_in_tray{"Закрыть в трей"}else{"Закрыть"})] {
                let response=ui.interact(rect,ui.id().with(label),Sense::click());
                response.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,label));
                let active=response.hovered()||response.has_focus();
                let color=if active&&is_close{Color32::WHITE}else{INK};
                if active {ui.painter().rect_filled(rect,8.,if is_close{Color32::from_rgb(196,43,52)}else{Color32::from_rgb(235,238,243)});}
                let c=rect.center();let stroke=Stroke::new(1.4_f32,color);
                if is_close {
                    ui.painter().line_segment([c+Vec2::new(-4.5,-4.5),c+Vec2::new(4.5,4.5)],stroke);
                    ui.painter().line_segment([c+Vec2::new(4.5,-4.5),c+Vec2::new(-4.5,4.5)],stroke);
                } else {ui.painter().line_segment([c+Vec2::new(-5.,1.),c+Vec2::new(5.,1.)],stroke);}
                if response.clicked() {
                    if keep_in_tray{ui.ctx().data_mut(|d|d.insert_temp(egui::Id::new("linea-hidden"),true));}
                    ui.ctx().send_viewport_cmd(if !is_close {if keep_in_tray{egui::ViewportCommand::Visible(false)}else{egui::ViewportCommand::Minimized(true)}}else if keep_in_tray{egui::ViewportCommand::Visible(false)}else{egui::ViewportCommand::Close});
                }
                response.on_hover_text(RichText::new(label));
            }
}


#[cfg(test)]
mod tests {
    use super::*;
    fn show(ctx:&egui::Context,keep:bool){egui::TopBottomPanel::top("test-header").exact_height(38.).frame(egui::Frame::new().inner_margin(0.)).show(ctx,|ui|{let r=ui.max_rect();drag_area(ui,Rect::from_min_max(r.left_top(),Pos2::new(r.right()-96.,r.bottom())));ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|controls(ui,keep));});}
    fn pointer_event(pos:Pos2,pressed:bool)->egui::Event {egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed,modifiers:Default::default()}}
    fn commands(keep:bool,events:Vec<Vec<egui::Event>>)->Vec<egui::ViewportCommand>{
        let ctx=egui::Context::default();let mut commands=vec![];
        let _=ctx.run(egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(1060.,720.))),..Default::default()},|ctx|show(ctx,keep));
        for events in events {let out=ctx.run(egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,Vec2::new(1060.,720.))),events,..Default::default()},|ctx|show(ctx,keep));for v in out.viewport_output.values(){commands.extend(v.commands.clone());}}
        commands
    }
    fn click(keep:bool,x:f32)->Vec<egui::ViewportCommand>{let p=Pos2::new(x,17.);commands(keep,vec![vec![egui::Event::PointerMoved(p),pointer_event(p,true)],vec![pointer_event(p,false)]])}
    #[test]fn minimize_does_not_drag_or_close(){let c=click(false,988.);assert!(c.iter().any(|c|matches!(c,egui::ViewportCommand::Minimized(true))));assert!(!c.iter().any(|c|matches!(c,egui::ViewportCommand::StartDrag|egui::ViewportCommand::Close)));}
    #[test]fn close_preserves_tray_preference(){assert!(click(false,1036.).iter().any(|c|matches!(c,egui::ViewportCommand::Close)));let c=click(true,1036.);assert!(c.iter().any(|c|matches!(c,egui::ViewportCommand::Visible(false))));assert!(!c.iter().any(|c|matches!(c,egui::ViewportCommand::Close)));}
    #[test]fn blank_header_starts_window_drag(){let a=Pos2::new(150.,17.);let b=Pos2::new(200.,17.);let c=commands(false,vec![vec![egui::Event::PointerMoved(a),pointer_event(a,true)],vec![egui::Event::PointerMoved(b)]]);assert!(c.iter().any(|c|matches!(c,egui::ViewportCommand::StartDrag)));}
}
