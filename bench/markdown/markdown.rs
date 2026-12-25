// pulldown-cmark (https://github.com/pulldown-cmark/pulldown-cmark) in a program like markdown.sf's.
use std::{env, fs};

fn main() {
    let input = fs::read(env::var_os("MARKDOWN").expect("MARKDOWN names the file to read")).expect("can be read");
    let text = String::from_utf8_lossy(&input);
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, pulldown_cmark::Parser::new(&text));
    fs::write(env::var_os("HTML").expect("HTML names the file to write"), html).expect("can be written");
}
