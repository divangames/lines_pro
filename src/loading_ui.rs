#[path="loading_sculpture.rs"] mod sculpture;
use eframe::egui::{self,Color32,RichText,Vec2,Pos2,Rect};
use crate::{BLUE,MUTED,LINE};
pub fn splash(ctx:&egui::Context,phase:&str,keep_in_tray:bool){let reduced=sculpture::reduced_motion();
    egui::CentralPanel::default().frame(egui::Frame::new().fill(crate::BG).inner_margin(24.)).show(ctx,|ui|{
        ui.horizontal(|ui|{crate::branding::mark(ui);ui.label(RichText::new("Линия").font(egui::FontId::new(29.,egui::FontFamily::Name("brand".into()))).extra_letter_spacing(-1.305));ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|crate::window_bar::controls(ui,keep_in_tray));});
        let r=ui.min_rect();crate::window_bar::drag_area(ui,Rect::from_min_max(r.min,Pos2::new(r.right()-100.,r.top()+38.)));
        ui.add_space(24.);ui.vertical_centered(|ui|{sculpture::show(ui);ui.add_space(14.);ui.label(crate::title("Готовим ваш компьютер",23.));ui.add_space(8.);ui.label(RichText::new(phase).color(MUTED));ui.add_space(24.);
            let(bar,_)=ui.allocate_exact_size(Vec2::new(420.,4.),egui::Sense::hover());ui.painter().rect_filled(bar,2.,LINE);
            let t=if reduced{0.}else{ui.input(|i|i.time)as f32};let x=bar.left()+(bar.width()-100.)*(0.5-0.5*(t*2.).cos());ui.painter().rect_filled(Rect::from_min_size(Pos2::new(x,bar.top()),Vec2::new(100.,4.)),2.,BLUE);
            ui.add_space(18.);ui.label(RichText::new("Обновления проверим в фоне после запуска").small().color(MUTED));
        });
    });ctx.request_repaint_after(std::time::Duration::from_millis(if reduced{500}else{33}));
}

pub fn show(ui:&mut egui::Ui,windows:&str,nvidia:&str){
    let t=ui.input(|i|i.time) as f32;
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
    ui.add_space(((ui.available_height()-378.)/2.).max(12.));
    ui.vertical_centered(|ui|{
        sculpture::show(ui);
        ui.add_space(12.);
        ui.label(crate::title("Знакомимся с вашим ПК",23.));
        ui.label(RichText::new("Собираем оборудование и проверяем драйверы").color(MUTED));
        ui.add_space(20.);
        ui.allocate_ui_with_layout(Vec2::new(540.,145.),egui::Layout::top_down(egui::Align::Min),|ui|{
            egui::Frame::new().fill(Color32::WHITE).corner_radius(16.).inner_margin(20.).show(ui,|ui|{
                ui.set_width(500.);
                for (label,state) in [("Оборудование","Определяем компоненты"),("Windows Update",windows),("NVIDIA",nvidia)]{
                    ui.horizontal(|ui|{ui.label(label);ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label(RichText::new(state).small().color(MUTED));});});
                }
                ui.add_space(10.);
                let(bar,_)=ui.allocate_exact_size(Vec2::new(ui.available_width(),4.),egui::Sense::hover());
                ui.painter().rect_filled(bar,2.,LINE);
                let length=bar.width()*0.25;let x=bar.left()+(bar.width()-length)*(0.5-0.5*(t*2.).cos());
                ui.painter().rect_filled(Rect::from_min_size(Pos2::new(x,bar.top()),Vec2::new(length,4.)),2.,BLUE);
            });
        });
        ui.add_space(12.);
        ui.label(RichText::new("Можно открыть «Диски» и «Настройки», пока идёт проверка.").small().color(MUTED));
    });
}
