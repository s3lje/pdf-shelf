use crate::db::{Book, Db};
use crate::indexer::{self, Msg};
use crate::pdfworker::{self, PdfHandle, PageResponse};
use eframe::egui;
use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;
use std::path::PathBuf;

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
    Preview,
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
    reader: Option<ReaderState>,
}

struct ReaderState {
    book_id: i64,
    title: String,
    path: String,
    page: u16,
    page_count: u16,
    zoom: f32,
    texture: Option<egui::TextureHandle>,
    requested: Option<(u16, i32)>, //(page, pixel width)
    req_id: u64,
    error: Option<String>,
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
            reader: None,
        };
        app.reload();
        app
    }

    fn reload(&mut self){
        self.books = self.db.all().unwrap_or_default();
        self.categories = self.db.categories().unwrap_or_default(); 
    }

    fn open_book(&mut self, id: i64) {
        let Some(b) = self.books.iter().find(|b| b.id == id) else { return };
        let page = self.db.last_page(id).unwrap_or(0);
        self.reader = Some(ReaderState {
            book_id: id,
            title: b.title.clone(),
            path: b.path.clone(),
            page,
            page_count: 0,
            zoom: 1.0,
            texture: None,
            requested: None,
            req_id: 0,
            error: None,
        });
    }

    fn request_page(&mut self, width: i32) {
        if let Some(r) = &mut self.reader {
            r.req_id += 1;
            r.requested = Some((r.page, width));
            self.pdf.render_page(PathBuf::from(&r.path), r.page, width, r.req_id);
        }
    }

    fn reader_ui(&mut self, ui: &mut egui::Ui) {
        while let Ok(resp) = self.page_rx.try_recv() {
            if let Some(r) = &mut self.reader {
                if resp.id == r.req_id {
                    match resp.image {
                        Ok(img) => {
                            r.page_count = resp.page_count;
                            r.texture = Some(ui.ctx().load_texture(
                                "page", img, egui::TextureOptions::LINEAR,
                            ));
                            r.error = None;
                        }
                        Err(e) => r.error = Some(e),
                    }
                }
            }
        }

        let Some(r) = &self.reader else { return };
        let (page, count, zoom, title) = (r.page, r.page_count, r.zoom, r.title.clone());
        let (tex, error, book_id) = (r.texture.clone(), r.error.clone(), r.book_id);

        let (mut close, mut dpage, mut dzoom) = (false, 0i32, 0.0f32);
        ui.input(|i| {
            if i.key_pressed(egui::Key::Escape) { close = true; }
            if i.key_pressed(egui::Key::ArrowLeft) { dpage = -1; }
            if i.key_pressed(egui::Key::ArrowRight) { dpage = 1; }
            if i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals) { dzoom = 0.1; }
            if i.key_pressed(egui::Key::Minus) { dzoom = -0.1; }
        });

        egui::Panel::top("reader_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Back").clicked() { close = true; }
                ui.separator();
                if ui.button("Prev").clicked() { dpage = -1; }
                ui.label(format!("{} / {}", page + 1, count.max(1)));
                if ui.button("Next").clicked() { dpage = 1; }
                ui.separator();
                if ui.button("-").clicked() { dzoom = -0.1; }
                ui.label(format!("{:.0}%", zoom * 100.0));
                if ui.button("+").clicked() { dzoom = 0.1; }
                ui.separator();
                ui.label(egui::RichText::new(&title).strong());
            });
        });

        let mut avail = 800.0_f32;
        egui::CentralPanel::default().show(ui, |ui| {
            avail = ui.available_width();
            egui::ScrollArea::both().show(ui, |ui| {
                if let Some(e) = &error {
                    ui.colored_label(egui::Color32::LIGHT_RED, e);
                }

                match &tex {
                    Some(t) => {
                        let s = t.resolution_vec2();
                        let w = (avail - 20.0) * zoom;
                        let size = egui::vec2(w, w * s.y / s.x);
                        ui.add(egui::Image::from_texture(
                            egui::load::SizedTexture::new(t.id(), size),
                        ));
                    }
                    None => { ui.spinner(); }
                }
            });
        });

        if close {
            self.reader = None;
            return;
        }
        let mut new_page = page;
        if dpage < 0 { new_page = page.saturating_sub(1); }
        if dpage > 0 && (count == 0 || page + 1 < count) { new_page = page + 1; }
        let new_zoom = (zoom + dzoom).clamp(0.5, 3.0);

        if let Some(r) = &mut self.reader {
            r.page = new_page;
            r.zoom = new_zoom;
        }
        if new_page != page {
            let _ = self.db.set_last_page(book_id, new_page);
        }


        let ppp = ui.ctx().pixels_per_point();
        let want_w = ((((avail - 20.0) * new_zoom * ppp) / 100.0).round() * 100.0).max(200.0) as i32;
        let needs_render = self
            .reader
            .as_ref()
            .is_some_and(|r| r.requested != Some((r.page, want_w)));
        if needs_render {
            self.request_page(want_w); 
        }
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
                if ui.button("Open in Preview").clicked() {
                    action = CardAction::Preview;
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
        let mut open_id: Option<i64> = None;
        let mut preview_path: Option<String> = None;
        let mut edit_id: Option<i64> = None;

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

        if self.reader.is_some() {
            self.reader_ui(ui);
            return;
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
                                    CardAction::Open => open_id = Some(b.id),
                                    CardAction::Preview => preview_path = Some(b.path.clone()),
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
        
        if let Some(p) = preview_path {
            let _ = std::process::Command::new("open").arg(p).spawn();
        }
        if let Some(id) = open_id {
            self.open_book(id); 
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
