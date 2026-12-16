#![allow(dead_code)]

mod scanner;
mod db;
mod pdf;
mod pdfworker;
mod app;
mod indexer;

fn main() -> anyhow::Result<()> {
    let root = std::env::args().nth(1).expect("usage: pdf-shelf <folder>");
    let db = db::Db::open()?;

    eframe::run_native(
        "PDF Shelf",
        eframe::NativeOptions::default(),
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, db, root)))),
    ).map_err(|e| anyhow::anyhow!("{e}"))
}
