mod scanner;
mod db;

use anyhow::Result;

fn main() -> Result<()> {
    let root = std::env::args().nth(1).expect("usage: pdf-shelf <folder>");
    let db = db::Db::open()?;

    for p in scanner::find_pdfs(&root){
        let title = p.file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled");
        db.insert_if_new(&p.to_string_lossy(), title)?;
    }

    for b in db.all()?{
        println!("{:>4}  {}   ({})", b.id, b.title, b.path);
    }
    Ok(())
}
