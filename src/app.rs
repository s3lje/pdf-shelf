use crate::db::{Book, Db};
use eframe::egui;

struct Edit {
    id: i64,
    title: String,
    author: String,
    publisher: String,
    category: String,
}

pub struct App {
    db: Db,
    books: Vec<Book>,
    search: String,
    categories: Vec<String>,
    selected: Option<String>,
    editing: Option<Edit>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, db: Db) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let books = db.all().unwrap_or_default();
        let categories =db.categories().unwrap_or_default();
        Self { db, books, categories, selected: None, editing: None, search: String::new()}
    }

    fn reload(&mut self){
        self.books = self.db.all().unwrap_or_default();
        self.categories = self.db.categories().unwrap_or_default(); 
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut edit_id: Option<i64> = None;

        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("search");
                ui.text_edit_singleline(&mut self.search);
            });
        });
        
        egui::Panel::left("cats").show(ui, |ui| {
            ui.heading("Library");
            if ui.selectable_label(self.selected.is_none(), "All").clicked() {
                self.selected = None; 
            }

            for c in &self.categories {
                let active = self.selected.as_deref() == Some(c.as_str());
                if ui.selectable_label(active, c).clicked() {
                    self.selected = Some(c.clone());
                }
            }
        });

        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let q = self.search.to_lowercase();
                    for b in self.books.iter().filter(|b| {
                        q.is_empty()
                            || b.title.to_lowercase().contains(&q)
                            || b.author.as_deref().unwrap_or("").to_lowercase().contains(&q)
                            && self.selected.as_ref().map_or(true, |c| b.category.as_ref() == Some(c))
                    })  {
                        ui.vertical(|ui| {
                            ui.set_width(160.0);
                            if let Some(cover) = &b.cover_path {
                                let img = egui::Image::new(format!("file://{cover}"))
                                    .fit_to_exact_size(egui::vec2(160.0, 220.0))
                                    .sense(egui::Sense::click());
                                let resp = ui.add(img);
                                if resp.clicked() {
                                    let _ = std::process::Command::new("open").arg(&b.path).spawn();
                                }
                                resp.context_menu(|ui| {
                                    if ui.button("Edit details").clicked() {
                                        edit_id = Some(b.id);
                                        ui.close();
                                    }
                                }); 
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

        if let Some(id) = edit_id {
            if let Some(b) = self.books.iter().find(|b| b.id == id) {
                self.editing = Some(Edit {
                    id,
                    title: b.title.clone(),
                    author: b.author.clone().unwrap_or_default(),
                    publisher: b.publisher.clone().unwrap_or_default(),
                    category: b.category.clone().unwrap_or_default(),
                }); 
            }
        }

        let (mut save, mut cancel) = (false, false);
        if let Some(e) = &mut self.editing {
            egui::Window::new("Edit Book").collapsible(false).show(ui.ctx(), |ui| {
                egui::Grid::new("edit_grid").num_columns(2).show(ui, |ui| {
                    ui.label("Title");     ui.text_edit_singleline(&mut e.title);     ui.end_row();
                    ui.label("Author");    ui.text_edit_singleline(&mut e.author);    ui.end_row();
                    ui.label("Publisher"); ui.text_edit_singleline(&mut e.publisher); ui.end_row();
                    ui.label("Category");  ui.text_edit_singleline(&mut e.category);  ui.end_row();
                });
                ui.horizontal(|ui| {
                    save = ui.button("Save").clicked();
                    cancel = ui.button("Cancel").clicked(); 
                });
            });
        }
        if save {
            if let Some(e) = self.editing.take() {
                let _ = self.db.update_book(e.id, &e.title, &e.author, &e.publisher, &e.category);
                self.reload();
            }
        } else if cancel {
            self.editing = None; 
        }

    }
}
