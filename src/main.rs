#![allow(dead_code)]

mod scanner;
mod db;
mod pdf;
mod app;

use anyhow::Result;
use std::path::Path;

fn main() -> Result<()> {
    let root = std::env::args().nth(1).expect("usage: pdf-shelf <folder>");
    let db = db::Db::open()?;
    let pdfs = pdf::PdfTools::new()?;

    let covers = directories::ProjectDirs::from("", "", "pdf-shelf")
        .unwrap()
        .data_dir()
        .join("covers");
    std::fs::create_dir_all(&covers)?; 

    for p in scanner::find_pdfs(&root){
        let title = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled");
        db.insert_if_new(&p.to_string_lossy(), title)?;
    }
    
    for b in db.all()?{
        let pdf_path = Path::new(&b.path);
        let out = covers.join(format!("{}.png", b.id));

        match pdfs.render_cover(pdf_path, &out) {
            Ok(()) => db.set_cover(b.id, &out.to_string_lossy())?,
            Err(e) => eprintln!("cover failed for {}: {e}", b.path),
        }

        if let Ok(m) = pdfs.metadata(pdf_path) {
            if let Some(title) = m.title {
                db.set_meta(b.id, &title, m.author.as_deref())?;
            }
        }
    }

    for b in db.all()? {
        println!("{:>4}  {}  cover={:?}", b.id, b.title, b.cover_path);
    }
    
    eframe::run_native(
        "PDF Shelf",
        eframe::NativeOptions::default(),
        Box::new(|cc| Ok(Box::new(app::App::new(cc, db)))),
    );

    Ok(())
}
