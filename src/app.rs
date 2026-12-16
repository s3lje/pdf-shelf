use crate::db::{Book, Db};
use crate::indexer::{self, Msg};
use crate::pdfworker::{self, PdfHandle, PageResponse};
use eframe::egui;
use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

struct Edit {
    id: i64,
    title: String,
    author: String,
    publisher: String,
    category: String,
}

enum CardAction {
    None,
    Open,
    Edit,
}

pub struct App {
    db: Db,
    books: Vec<Book>,
    search: String,
    categories: Vec<String>,
    selected: Option<String>,
    editing: Option<Edit>,
    rx: Option<Receiver<Msg>>,
    progress: Option<(usize, usize)>,
    root: String,
    pdf: PdfHandle,
    page_rx: Receiver<PageResponse>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, db: Db, root: String) -> Self {
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let (pdf, page_rx) = pdfworker::spawn(cc.egui_ctx.clone());
        let mut app = Self {
            db,
            books: vec![],
            categories: vec![],
            selected: None,
            search: String::new(),
            editing: None,
            rx: Some(indexer::spawn(root.clone(), cc.egui_ctx.clone(), pdf.clone())),
            progress: None,
            root, 
            pdf,
            page_rx,
        };
        app.reload();
        app
    }

    fn reload(&mut self){
        self.books = self.db.all().unwrap_or_default();
        self.categories = self.db.categories().unwrap_or_default(); 
    }
}

fn card(ui: &mut egui::Ui, b: &Book) -> CardAction {
    let mut action = CardAction::None;
    ui.vertical(|ui| {
        ui.set_width(160.0);
        if let Some(cover) = &b.cover_path {
            let img = egui::Image::new(format!("file://{cover}"))
                .fit_to_exact_size(egui::vec2(160.0, 220.0))
                .sense(egui::Sense::click());
            let resp = ui.add(img);
            if resp.clicked() {
                action = CardAction::Open;
            }
            resp.context_menu(|ui| {
                if ui.button("Edit details").clicked() {
                    action = CardAction::Edit;
                    ui.close();
                }
            });
        } else {
            ui.add_sized([160.0, 220.0], egui::Label::new("no cover"));
        }
        ui.add(egui::Label::new(egui::RichText::new(&b.title).strong()).truncate());
        if let Some(a) = &b.author {
            ui.small(a);
        }
    });
    action
}



impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let mut edit_id: Option<i64> = None;
        let mut open_path: Option<String> = None;

        let (mut changed, mut finished) = (false, false);
        if let Some(rx) = &self.rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    Msg::Updated => changed = true,
                    Msg::Progress { done, total } => self.progress = Some((done, total)),
                    Msg::Failed(e) => eprintln!("indexing failed: {e}"),
                    Msg::Finished => { finished = true; changed = true; }
                }
            }
        }
        if finished {
            self.rx = None;
            self.progress = None;
        }
        if changed {
            self.reload(); 
        }

        egui::Panel::top("top").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("search");
                ui.text_edit_singleline(&mut self.search);
                if let Some((d, t)) = self.progress {
                    ui.add(
                        egui::ProgressBar::new(d as f32 / t.max(1) as f32)
                            .desired_width(160.0)
                            .text(format!("{d}/{t}")),
                    );
                }
                if self.rx.is_none() && ui.button("Rescan").clicked() {
                    self.rx = Some(indexer::spawn(self.root.clone(), ui.ctx().clone(), self.pdf.clone()));
                }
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
            let q = self.search.to_lowercase();
            let mut rows: BTreeMap<&str, Vec<&Book>> = BTreeMap::new();
            for b in self.books.iter().filter(|b| {
                q.is_empty()
                    || b.title.to_lowercase().contains(&q)
                    || b.author.as_deref().unwrap_or("").to_lowercase().contains(&q)
                    && self.selected.as_ref().map_or(true, |c| b.category.as_ref() == Some(c))
            })  {
                rows.entry(b.category.as_deref().unwrap_or("Uncategorized"))
                    .or_default()
                    .push(b);
            }

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (cat, books) in &rows {
                    ui.heading(*cat);
                    egui::ScrollArea::horizontal().id_salt(*cat).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for b in books {
                                match card(ui, b) {
                                    CardAction::Open => open_path = Some(b.path.clone()),
                                    CardAction::Edit => edit_id = Some(b.id),
                                    CardAction::None => {}
                                }
                            }
                        });
                    });
                    ui.add_space(12.0);
                }
            });
        });
        
        if let Some(p) = open_path {
            let _ = std::process::Command::new("open").arg(p).spawn();
        }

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
