use crate::codestyle::code_style;
use crate::mdt::{mdt_from_str, is_mdt};
use crate::my_page::get_subcontent_tags;
use pulldown_cmark::{html, Options, Parser};

enum Segment {
    Text(String),
    Code { lang: Option<String>, text: String },
    Table(String),
}

fn split_markdown_sections(md: &str) -> Vec<Segment> {
    let lines: Vec<&str> = md.lines().collect();
    let mut segments = Vec::new();
    let mut normal_buf = String::new();
    let mut code_buf = String::new();
    let mut i = 0;

    fn flush_normal(segments: &mut Vec<Segment>, buf: &mut String) {
        if !buf.is_empty() {
            segments.push(Segment::Text(buf.clone()));
            buf.clear();
        }
    }

    fn collect_table(lines: &[&str], i: &mut usize) -> String {
        let mut table_lines = Vec::new();
        while *i < lines.len() && lines[*i].trim().starts_with('|') {
            table_lines.push(lines[*i]);
            *i += 1;
        }
        table_lines.join("\n")
    }

    fn collect_fenced_code(lines: &[&str], i: &mut usize, code_buf: &mut String) {
        code_buf.clear();
        while *i < lines.len() {
            let line = lines[*i];
            if line.starts_with("```") {
                *i += 1;
                break;
            }
            code_buf.push_str(line);
            code_buf.push('\n');
            *i += 1;
        }
    }

    fn collect_indented_code(lines: &[&str], i: &mut usize, code_buf: &mut String) {
        code_buf.clear();
        while *i < lines.len() {
            let line = lines[*i];
            let is_indented = line.starts_with('\t') || line.starts_with("    ");
            if !is_indented {
                break;
            }
            code_buf.push_str(line.trim_start());
            code_buf.push('\n');
            *i += 1;
        }
    }

    while i < lines.len() {
        let line = lines[i];
        if is_mdt(&lines, i) {
            flush_normal(&mut segments, &mut normal_buf);
            let table_text = collect_table(&lines, &mut i);
            segments.push(Segment::Table(table_text));
            continue;
        }
        if line.starts_with("```") {
            flush_normal(&mut segments, &mut normal_buf);
            let lang = line.trim_start_matches("```").trim();
            let fenced_lang = if lang.is_empty() {
                None
            } else {
                Some(lang.to_string())
            };
            i += 1;
            collect_fenced_code(&lines, &mut i, &mut code_buf);
            segments.push(Segment::Code {
                lang: fenced_lang,
                text: code_buf.clone(),
            });
            continue;
        }
        let is_indented = line.starts_with('\t') || line.starts_with("    ");
        if is_indented {
            flush_normal(&mut segments, &mut normal_buf);
            collect_indented_code(&lines, &mut i, &mut code_buf);
            segments.push(Segment::Code {
                lang: None,
                text: code_buf.clone(),
            });
            continue;
        }
        normal_buf.push_str(line);
        normal_buf.push('\n');
        i += 1;
    }
    flush_normal(&mut segments, &mut normal_buf);
    segments
}

fn render_code_block(code: &str, _lang: Option<&str>) -> String {
    code_style(code)
}

pub fn render_markdown(md: &str) -> String {
    let sections = split_markdown_sections(md);
    let mut options = Options::empty();
    options.insert(Options::ENABLE_FOOTNOTES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let mut html_output = String::new();
    for seg in sections {
        match seg {
            Segment::Text(text_md) => {
                let parser = Parser::new_ext(&text_md, options);
                html::push_html(&mut html_output, parser);
            }
            Segment::Code { lang, text } => {
                html_output.push_str(&render_code_block(&text, lang.as_deref()));
            }
            Segment::Table(table) => {
                html_output.push_str(&mdt_from_str(&table));
            }
        }
    }
    get_subcontent_tags(&html_output)
}
