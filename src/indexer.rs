use crate::{db::{self, Db}, pdfworker::PdfHandle, scanner};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

pub enum Msg {
    Progress { done: usize, total: usize },
    Updated,
    Failed(String),
    Finished,
}

pub fn spawn(root: String, ctx: eframe::egui::Context, pdf: PdfHandle) -> Receiver<Msg> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        if let Err(e) = run(&root, &tx, &ctx, &pdf) {
            let _ = tx.send(Msg::Failed(e.to_string()));
        }
        let _ = tx.send(Msg::Finished);
        ctx.request_repaint();
    });
    rx
}

fn run(root: &str, tx: &Sender<Msg>, ctx: &eframe::egui::Context, pdf: &PdfHandle) -> anyhow::Result<()> {
    // Everything pdfium-related lives in this one thread.
    let db = Db::open()?;
    let covers = db::covers_dir()?;

    for p in scanner::find_pdfs(root) {
        let title = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled");
        db.insert_if_new(&p.to_string_lossy(), title)?;
    }
    if Path::new(root).is_dir() {
        for b in db.all()? {
            let p = Path::new(&b.path);
            if p.starts_with(root) && !p.exists() {
                if let Some(c) = &b.cover_path {
                    let _ = std::fs::remove_file(c);
                }
                db.delete(b.id)?; 
            }
        }
    }

    let _ = tx.send(Msg::Updated);
    ctx.request_repaint();

    let todo: Vec<_> = db.all()?.into_iter().filter(|b| b.cover_path.is_none()).collect();
    let total = todo.len();

    for (i, b) in todo.iter().enumerate() {
        let pdf_path = Path::new(&b.path);
        let out = covers.join(format!("{}.png", b.id));

        match pdf.cover(pdf_path, &out) {
            Ok(()) => db.set_cover(b.id, &out.to_string_lossy())?,
            Err(e) => eprintln!("cover failed for {}: {e}", b.path),
        }
        if let Some(m) = pdf.meta(pdf_path) {
            if let Some(title) = m.title {
                db.set_meta(b.id, &title, m.author.as_deref())?;
            }
        }

        let _ = tx.send(Msg::Progress { done: i + 1, total });
        let _ = tx.send(Msg::Updated);
        ctx.request_repaint();
    }
    Ok(())
}

