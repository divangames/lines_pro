use eframe::egui::{self, RichText};
use serde::Deserialize;
use crate::{widgets, BLUE, INK, MUTED, LINE};
#[derive(Deserialize)]
struct Topic {
    id: String, title: String, tags: String, question: String, answer: String,
    steps: Vec<String>, evidence: String, result: String, status: String,
    sources: Vec<[String; 2]>,
    #[serde(default)] category: String,
    #[serde(default)] summary: String,
}
fn section(ui: &mut egui::Ui, heading: &str, body: &str) {
    ui.add_space(12.); ui.label(RichText::new(heading).strong().color(INK));
    ui.add(egui::Label::new(body).wrap());
}
pub fn show(ui: &mut egui::Ui) {
    let topics = match serde_json::from_str::<Vec<Topic>>(include_str!("../knowledge/issues.json")) {
        Ok(v) => v, Err(_) => { ui.colored_label(crate::RED,"Не удалось прочитать библиотеку."); return; }
    };
    let selected_key=egui::Id::new("knowledge-selected");
    let selected=ui.ctx().data(|d|d.get_temp::<String>(selected_key).unwrap_or_default());
    let top=ui.cursor().min;
    if let Some(topic)=topics.iter().find(|t|t.id==selected) {
        if ui.add(widgets::button("Ко всем темам")).clicked() {
            ui.ctx().data_mut(|d|d.remove::<String>(selected_key));
            ui.scroll_to_rect(egui::Rect::from_min_size(top,egui::Vec2::ZERO),Some(egui::Align::Min));
        }
        ui.add_space(8.);
        ui.label(crate::title(&topic.title,22.));
        ui.label(RichText::new(&topic.status).color(BLUE));
        section(ui,"Вопрос",&topic.question);
        section(ui,"Короткий ответ",&topic.answer);
        widgets::disclosure("Шаги решения").default_open(true).show(ui,|ui| {
            for (i,step) in topic.steps.iter().enumerate(){ui.add(egui::Label::new(format!("{}. {}",i+1,step)).wrap());}
        });
        widgets::disclosure("Результат проверки").default_open(true).show(ui,|ui|{ui.add(egui::Label::new(&topic.result).wrap());});
        widgets::disclosure("Диагностика и источники").show(ui,|ui| {
            ui.add(egui::Label::new(&topic.evidence).wrap());
            for source in &topic.sources {ui.hyperlink_to(&source[0],&source[1]);}
        });
        return;
    }
    ui.horizontal(|ui|{
        ui.label(crate::title("Библиотека решений",24.));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label(RichText::new(format!("Тем: {}",topics.len())).color(MUTED));});
    });
    ui.label(RichText::new("Найдите похожую проблему и откройте проверенный случай.").color(MUTED));
    ui.add_space(6.);
    let key=egui::Id::new("knowledge-search");
    let mut query=ui.ctx().data(|d|d.get_temp::<String>(key).unwrap_or_default());
    widgets::text_input(ui,&mut query,ui.available_width()-28.,"Поиск по проблеме, игре или коду ошибки");
    ui.ctx().data_mut(|d|d.insert_temp(key,query.clone()));
    let query=query.trim().to_lowercase();
    let filtered:Vec<_>=topics.iter().filter(|t|format!("{} {} {} {} {} {} {} {} {}",t.title,t.tags,t.category,t.question,t.answer,t.evidence,t.result,t.summary,t.steps.join(" ")).to_lowercase().contains(&query)).collect();
    if filtered.is_empty(){ui.add_space(20.);ui.label(RichText::new("Ничего не найдено").strong());ui.label("Попробуйте «XMP», «игры» или «0xC0000005».");return;}
    let mut categories:Vec<&str>=filtered.iter().map(|t|if t.category.is_empty(){"Другие проблемы"}else{t.category.as_str()}).collect();
    categories.sort();categories.dedup();
    for category in categories {
        let group:Vec<_>=filtered.iter().filter(|t|if t.category.is_empty(){category=="Другие проблемы"}else{t.category==category}).collect();
        ui.add_space(16.);
        ui.horizontal(|ui|{widgets::icon(ui,widgets::Icon::Folder,MUTED);ui.label(RichText::new(category).strong());ui.label(RichText::new(group.len().to_string()).color(MUTED));});
        ui.add_space(2.);
        for row in group.chunks(2) {
            let width=(ui.available_width()-12.)/2.;
            ui.horizontal_top(|ui|{
                for topic in row {
                    egui::Frame::new().fill(egui::Color32::WHITE).stroke(egui::Stroke::new(1_f32,LINE)).corner_radius(16.).inner_margin(18.).show(ui,|ui|{ui.vertical(|ui|{
                        ui.set_width(width-36.); let card_top=ui.cursor().min.y;
                        ui.horizontal(|ui|{widgets::icon(ui,widgets::Icon::Memory,BLUE);ui.label(RichText::new("Разбор проблемы").small().color(MUTED));});
                        ui.add(egui::Label::new(RichText::new(&topic.title).size(17.).strong()).wrap());
                        ui.add(egui::Label::new(if topic.summary.is_empty(){&topic.question}else{&topic.summary}).wrap());
                        ui.add_space((card_top+154.-ui.cursor().min.y).max(6.));
                        if ui.add(widgets::button(RichText::new("Открыть решение").color(BLUE))).clicked(){
                            ui.ctx().data_mut(|d|d.insert_temp(selected_key,topic.id.clone()));
                            ui.scroll_to_rect(egui::Rect::from_min_size(top,egui::Vec2::ZERO),Some(egui::Align::Min));
                        }
                    });});
                }
            });
            ui.add_space(12.);
        }
    }
}


