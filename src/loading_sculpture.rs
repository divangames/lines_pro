//! Native adaptation of PlanSculpture in linesonline.pro's local source:
//! VPS/portal/src/information.jsx and style.css. No browser or network required.
use eframe::egui::{self, Color32, Vec2};

#[derive(Clone)]
struct Motion {
    started: f64,
    last: f64,
    look: Vec2,
    opening: Vec2,
    hover: f32,
    entered: f64,
    was_hovered: bool,
    reduced: bool,
}

pub(super) fn reduced_motion() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};
    let mut enabled = 1i32;
    unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&mut enabled as *mut i32).cast(), 0); }
    enabled == 0
}

fn rotate(v: Vec2, angle: f32) -> Vec2 {
    let (s, c) = angle.sin_cos();
    Vec2::new(c * v.x - s * v.y, s * v.x + c * v.y)
}

fn gaze(delta: Vec2, tilt: f32, turn: f32) -> (Vec2, Vec2) {
    // Invert the tilted plate, so the eyes follow the actual screen direction.
    let local = rotate(Vec2::new(delta.x, delta.y / tilt.cos()), -turn);
    let look = local * (5. / local.length().max(36.));
    let squint = ((delta.x.abs() - 5.) / (delta.length() - 5.).max(40.)).clamp(0., 1.);
    (look, Vec2::new(if delta.x > 0. { 1. - 0.48 * squint } else { 1. }, if delta.x < 0. { 1. - 0.48 * squint } else { 1. }))
}

fn keyframes(phase: f32, keys: &[(f32, f32)]) -> f32 {
    for pair in keys.windows(2) {
        if phase <= pair[1].0 {
            let t = ((phase - pair[0].0) / (pair[1].0 - pair[0].0)).clamp(0., 1.);
            return egui::lerp(pair[0].1..=pair[1].1, t);
        }
    }
    keys.last().unwrap().1
}

fn contour(half: Vec2, radius: f32) -> Vec<Vec2> {
    let r = radius.min(half.x).min(half.y);
    let mut points = Vec::with_capacity(36);
    for (center, angle) in [(Vec2::new(half.x-r, half.y-r),0.),(Vec2::new(-half.x+r,half.y-r),90.),(Vec2::new(-half.x+r,-half.y+r),180.),(Vec2::new(half.x-r,-half.y+r),270.)] {
        for i in 0..=8 {
            let angle = (angle + i as f32 * 90. / 8.).to_radians();
            points.push(center + Vec2::new(angle.cos(), angle.sin()) * r);
        }
    }
    points
}

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    Color32::from_rgb(egui::lerp(a.r() as f32..=b.r() as f32,t) as u8,egui::lerp(a.g() as f32..=b.g() as f32,t) as u8,egui::lerp(a.b() as f32..=b.b() as f32,t) as u8)
}

pub fn show(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(180., 140.), egui::Sense::hover());
    let now = ui.input(|i| i.time);
    let id = ui.id().with("loading-package-motion");
    let mut motion = ui.ctx().data_mut(|d| d.get_temp::<Motion>(id)).unwrap_or_else(|| Motion {started:now,last:now,look:Vec2::ZERO,opening:Vec2::splat(1.),hover:0.,entered:now,was_hovered:false,reduced:reduced_motion()});
    let dt = (now - motion.last).clamp(0., 0.05) as f32;
    let mut time = (now - motion.started) as f32;
    let mut pointer = ui.input(|i| if i.viewport().focused == Some(false) { None } else { i.pointer.hover_pos() });
    // Reproducible snapshots use the same drawing and interaction path as live input.
    let args: Vec<_> = std::env::args().collect();
    if args.iter().any(|a| a == "--smoke-loading") {
        if let Some(value) = args.windows(2).find(|a| a[0] == "--loading-phase").and_then(|a| a[1].parse::<f32>().ok()) {time = value;}
        if let Some(value) = args.windows(2).find(|a| a[0] == "--loading-cursor") {
            pointer = match value[1].as_str() {"left"=>Some(rect.center()+Vec2::new(-220.,0.)),"right"=>Some(rect.center()+Vec2::new(220.,0.)),"hover"=>Some(rect.center()+Vec2::new(30.,-20.)),_=>None};
        }
    }
    let hovered = pointer.is_some_and(|p| rect.contains(p));
    if hovered && !motion.was_hovered {motion.entered = now;}
    motion.hover += ((if hovered {1.} else {0.}) - motion.hover) * (1. - (-dt / 0.15).exp());
    let hover = if motion.reduced {0.} else {motion.hover};
    let tilt = (56. - 8. * hover).to_radians();
    let turn = (-36. + 12. * hover).to_radians();
    let mut target = (Vec2::ZERO, Vec2::splat(1.));
    if !motion.reduced {
        if let Some(p) = pointer {target = gaze(p - rect.center(),tilt,turn);}
        else {
            let phase = time % 9.;
            if phase > 6. {
                let glance = keyframes((phase-6.)/1.8,&[(0.,0.),(0.18,1.),(0.42,1.),(0.62,-1.),(0.82,-1.),(1.,0.)]);
                target.0 = Vec2::new(4.,3.) * glance;
            }
        }
    }
    let smoothing = 1. - (-dt / 0.045).exp();
    motion.look += (target.0-motion.look)*smoothing;
    motion.opening += (target.1-motion.opening)*smoothing;
    let blink = if motion.reduced {1.} else {let p=(time/5.3)%1.;let middle=if hovered {0.42}else{0.63};keyframes(p,&[(0.,1.),(middle-0.02,1.),(middle,0.13),(middle+0.02,1.),(1.,1.)])};
    let hop = if motion.reduced {0.} else {keyframes((time/6.4)%1.,&[(0.,0.),(0.65,0.),(0.71,5.),(0.76,0.),(0.80,1.5),(0.84,0.),(1.,0.)])};
    let surprise = if hovered && !motion.reduced {keyframes(((now-motion.entered)/0.54) as f32,&[(0.,0.),(0.24,1.),(0.50,1.),(1.,0.)])}else{0.};
    let origin = rect.center()+Vec2::new(0.,11.-4.*hover);
    let project = |point:Vec2,z:f32| {
        let p=rotate(point,turn);
        let depth=p.y*tilt.sin()+z*tilt.cos();
        origin+Vec2::new(p.x,p.y*tilt.cos()-z*tilt.sin())*(650./(650.-depth))
    };
    let boundary=contour(Vec2::splat(47.),20.);
    let light=Color32::from_rgb(188,247,255);
    let middle=Color32::from_rgb(80,124,255);
    let edge=Color32::from_rgb(34,77,199);
    let tint=|p:Vec2| {let v=((p.x+p.y+94.)/188.).clamp(0.,1.);if v<0.55{mix(light,middle,v/0.55)}else{mix(middle,edge,(v-0.55)/0.45)}};
    let painter=ui.painter_at(rect.expand(8.));
    for layer in 0..5 {
        let z=(layer as f32-2.)*9.+if layer==4{hop}else{0.};
        let points:Vec<_>=boundary.iter().map(|p|project(*p,z)).collect();
        let side:Vec<_>=boundary.iter().map(|p|project(*p+Vec2::new(-4.,5.),z)).collect();
        painter.add(egui::Shape::convex_polygon(side,edge,egui::Stroke::NONE));
        let mut mesh=egui::Mesh::default();
        mesh.colored_vertex(project(Vec2::ZERO,z),tint(Vec2::ZERO));
        for (i,p) in boundary.iter().enumerate(){mesh.colored_vertex(points[i],tint(*p));}
        for i in 0..points.len(){mesh.add_triangle(0,(i+1)as u32,((i+1)%points.len()+1)as u32);}
        painter.add(egui::Shape::mesh(mesh));
        painter.add(egui::Shape::closed_line(points,egui::Stroke::new(1.1_f32,light)));
        if layer==4 {
            for (index,x) in [-7_f32,7.].iter().enumerate(){
                let opening=if index==0{motion.opening.x}else{motion.opening.y};
                let eye=contour(Vec2::new(3.5*(1.+0.55*surprise),15.*blink*opening*(1.+0.12*surprise)),3.5);
                let points=eye.into_iter().map(|p|{let p=Vec2::new(p.x+x-p.y*24_f32.to_radians().tan(),p.y)+motion.look;project(p,z+0.2)}).collect();
                painter.add(egui::Shape::convex_polygon(points,Color32::from_rgb(242,248,255),egui::Stroke::NONE));
            }
        }
    }
    motion.last=now;motion.was_hovered=hovered;
    let reduced=motion.reduced;
    ui.ctx().data_mut(|d|d.insert_temp(id,motion));
    if !reduced && ui.input(|i|i.viewport().minimized!=Some(true)){ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eyes_follow_screen_direction_on_tilted_plate() {
        let tilt=56_f32.to_radians();let turn=(-36_f32).to_radians();
        for delta in [Vec2::new(-200.,0.),Vec2::new(200.,0.),Vec2::new(0.,-200.),Vec2::new(0.,200.)] {
            let (look,opening)=gaze(delta,tilt,turn);let p=rotate(look,turn);let screen=Vec2::new(p.x,p.y*tilt.cos());
            assert!(screen.dot(delta)>0.);assert!(look.length()<=5.001);assert!(opening.x>=0.52&&opening.y>=0.52);
        }
        assert_eq!(gaze(Vec2::ZERO,tilt,turn).0,Vec2::ZERO);
    }
}
