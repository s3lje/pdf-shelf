use crate::pdf::{Meta, PdfTools};
use eframe::egui;
use pdfium_render::prelude::*;
use std::path::Path;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

pub struct PageResponse {
    pub id: u64,
    pub page_count: u16,
    pub image: Result<egui::ColorImage, String>
}

enum Job {
    Cover { pdf: PathBuf, out: PathBuf, reply: Sender<Result<(), String>> },
    Meta  { pdf: PathBuf, reply: Sender<Option<Meta>> },
    Page  { path: PathBuf, page: u16, width: i32, id: u64 },
}

#[derive(Clone)]
pub struct PdfHandle {
    tx: Sender<Job>,
}

impl PdfHandle {
    // block until worker is done
    pub fn cover(&self, pdf: &Path, out: &Path) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        self.tx
            .send(Job::Cover { pdf: pdf.to_path_buf(), out: out.to_path_buf(), reply: tx })
            .map_err(|e| e.to_string())?;
        rx.recv().map_err(|e| e.to_string())?
    }

    pub fn meta(&self, pdf: &Path) -> Option<Meta> {
        let (tx, rx) = mpsc::channel();
        self.tx.send(Job::Meta { pdf: pdf.to_path_buf(), reply: tx }).ok()?;
        rx.recv().ok().flatten()
    }

    pub fn render_page(&self, path: PathBuf, page: u16, width: i32, id: u64) {
        let _ = self.tx.send(Job::Page {path, page, width, id });
    }
}

pub fn spawn(ctx: egui::Context) -> (PdfHandle, Receiver<PageResponse>) {
    let (tx, rx) = mpsc::channel();
    let (page_tx, page_rx) = mpsc::channel();
    thread::spawn(move || run(rx, page_tx, ctx));
    (PdfHandle { tx }, page_rx)
}

fn run(rx: Receiver<Job>, page_tx: Sender<PageResponse>, ctx: egui::Context) {
    let tools = match PdfTools::new() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("pdfium failed to load: {e}");
            return;
        }
    };

    // keep the current document open so flipping pages is fast.
    let mut open: Option<(PathBuf, PdfDocument)> = None;

    for job in rx {
        match job {
            Job::Cover { pdf, out, reply } => {
                let _ = reply.send(tools.render_cover(&pdf, &out).map_err(|e| e.to_string()));
            }
            Job::Meta { pdf, reply } => {
                let _ = reply.send(tools.metadata(&pdf).ok());
            }
            Job::Page { path, page, width, id } => {
                if open.as_ref().map_or(true, |(p, _)| *p != path) {
                    open = tools.open(&path).ok().map(|d| (path.clone(), d));
                }
                let result = match &open {
                    Some((_, doc)) => render(doc, page, width).map_err(|e| e.to_string()),
                    None => Err("could not open PDF".to_string()),
                };
                let (page_count, image) = match result {
                    Ok((n, img)) => (n, Ok(img)),
                    Err(e) => (0, Err(e)),
                };
                let _ = page_tx.send(PageResponse { id, page_count, image });
                ctx.request_repaint();
            }
        }
    }
}


fn render(doc: &PdfDocument, index: u16, width: i32) -> anyhow::Result<(u16, egui::ColorImage)> {
    let pages = doc.pages();
    let count: i32 = pages.len();
    let last = (count - 1).max(0);
    let page = pages.get((index as i32).min(last))?;
    let img = page
        .render_with_config(&PdfRenderConfig::new().set_target_width(width))?
        .as_image()?
        .into_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let count_u16 = count.clamp(0, u16::MAX as i32) as u16;
    Ok((count_u16, egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw())))
}
