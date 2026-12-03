use eframe::egui;
/// Geometry from linesonline.pro's actual header LogoMark: viewBox 0 0 30 30,
/// M5 23 15 7 M13 23 23 7, stroke 4.5, round caps, #1759e8.
pub fn mark(ui:&mut egui::Ui){let(r,_)=ui.allocate_exact_size(egui::vec2(30.0,30.0),egui::Sense::hover());let p=ui.painter();for(a,b)in[(egui::vec2(5.0,23.0),egui::vec2(15.0,7.0)),(egui::vec2(13.0,23.0),egui::vec2(23.0,7.0))]{let a=r.min+a;let b=r.min+b;p.line_segment([a,b],egui::Stroke::new(4.5_f32,crate::BLUE));p.circle_filled(a,2.25,crate::BLUE);p.circle_filled(b,2.25,crate::BLUE);}}
pub fn pixels(size:usize)->Vec<u8>{match size{32=>include_bytes!("../assets/linea-icon-32.rgba").to_vec(),64=>include_bytes!("../assets/linea-icon-64.rgba").to_vec(),_=>panic!("Unsupported app icon size")}}