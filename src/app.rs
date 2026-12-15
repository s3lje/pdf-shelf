use crate::db::{Book, Db};
use eframe::egui;

pub struct App {
    db: Db,
    books: Vec<Book>,
    search: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, db: Db) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let books = db.all().unwrap_or_default();
        Self { db, books, search: String::new() }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("search");
                ui.text_edit_singleline(&mut self.search);
            });
        });

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let q = self.search.to_lowercase();
                    for b in self.books.iter().filter(|b| {
                        q.is_empty()
                            || b.title.to_lowercase().contains(&q)
                            || b.author.as_deref().unwrap_or("").to_lowercase().contains(&q)
                    })  {
                        ui.vertical(|ui| {
                            ui.set_width(160.0);
                            if let Some(cover) = &b.cover_path {
                                let img = egui::Image::new(format!("file://{cover}"))
                                    .fit_to_exact_size(egui::vec2(160.0, 220.0))
                                    .sense(egui::Sense::click());
                                if ui.add(img).clicked() {
                                    let _ = std::process::Command::new("open").arg(&b.path).spawn();
                                }
                            }
                            ui.label(egui::RichText::new(&b.title).strong());
                            if let Some(a) = &b.author {
                                ui.small(a);
                            }
                        });
                    }
                });
            });
        });
    }
}
