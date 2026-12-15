mod scanner;

fn main() {
    let root = std::env::args().nth(1).expect("usage: pdf-shelf <folder>");
    for p in scanner::find_pdfs(&root){
        println!("{}", p.display());
    }
}
