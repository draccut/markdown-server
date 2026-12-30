use actix_web::{get, web, HttpResponse, Responder, Result};
use html_escape::encode_text;
use mime::TEXT_HTML_UTF_8;

use crate::conf_warpper::title;
use crate::my_page::page_template;
use crate::my_theme::ACTIVE_THEME;
use crate::render::render_markdown;
use crate::store::{FileStore, is_safe_relative_path, load_all_files, resolve_by_url};

fn has_extension(filename: &str, extension: &str) -> bool {
    match filename.rsplitn(2, '.').next() {
        Some(ext) if !ext.is_empty() && filename.contains('.') => {
            ext == extension
        }
        _ => false,
    }
}

#[get("/")]
pub async fn index(store: web::Data<FileStore>) -> Result<impl Responder> {
    let files = store.lock().unwrap();
    let mut list_html = format!("<h1>{}</h1>\n<ul class=\"file-list\">\n", title());
    for f in files.iter() {
        if has_extension(&f.real_path, "md") {
            list_html.push_str(&format!(
                r#"<li><a href="/{}">{}</a></li>"#,
                encode_text(&f.url_name),
                encode_text(&f.real_path)
            ));
        }
    }
    list_html.push_str("</ul>\n");
    let html = page_template("Index", &list_html, ACTIVE_THEME);
    Ok(HttpResponse::Ok()
        .content_type(TEXT_HTML_UTF_8.to_string())
        .body(html))
}

#[get("/{filename:.*}")]
pub async fn serve_file(
    path: web::Path<(String,)>,
    store: web::Data<FileStore>,
) -> Result<impl Responder> {
    let requested = &path.0;

    if !is_safe_relative_path(requested) {
        let html = page_template("403", "<h1>403  -  Ungültiger Pfad</h1>", ACTIVE_THEME);
        return Ok(HttpResponse::Forbidden()
            .content_type(TEXT_HTML_UTF_8.to_string())
            .body(html));
    }

    let files = store.lock().unwrap();

    let entry = match resolve_by_url(requested, &files) {
        Some(e) => e,
        None => {
            let html = page_template("404", "<h1>404  -  Datei nicht gefunden</h1>", ACTIVE_THEME);
            return Ok(HttpResponse::NotFound()
                .content_type(TEXT_HTML_UTF_8.to_string())
                .body(html));
        }
    };

    if entry.is_image {
        let content_type = match entry.real_path.to_ascii_lowercase() {
            ref n if n.ends_with(".png") => "image/png",
            ref n if n.ends_with(".jpg") || n.ends_with(".jpeg") => "image/jpeg",
            ref n if n.ends_with(".gif") => "image/gif",
            ref n if n.ends_with(".webp") => "image/webp",
            ref n if n.ends_with(".svg") => "image/svg+xml",
            _ => "application/octet-stream",
        };
        return Ok(HttpResponse::Ok()
            .content_type(content_type)
            .body(entry.bytes.clone()));
    }

    if entry.is_markdown {
        let html_body = render_markdown(&entry.text);
        let html = page_template(
            &format!("View  -  {}", encode_text(&entry.real_path)),
            &html_body,
            ACTIVE_THEME,
        );
        return Ok(HttpResponse::Ok()
            .content_type(TEXT_HTML_UTF_8.to_string())
            .body(html));
    }

    Ok(HttpResponse::Ok()
        .content_type("text/plain; charset=utf-8")
        .body(entry.text.clone()))
}

#[get("/_internal/reload")]
pub async fn internal_reload(store: web::Data<FileStore>) -> Result<impl Responder> {
    match load_all_files() {
        Ok(new_files) => {
            let count = new_files.len();
            let mut guard = store.lock().unwrap();
            *guard = new_files;
            Ok(HttpResponse::Ok().body(format!("reloaded ({} files)", count)))
        }
        Err(e) => {
            let msg = format!("Reload-Fehler: {}", e);
            eprintln!("{}", &msg);
            Ok(HttpResponse::InternalServerError().body(msg))
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_has_extension_true() {
        assert!(has_extension("dokument.pdf", "pdf"));
        assert!(has_extension("archiv.tar.gz", "gz"));
        assert!(has_extension(".hidden.conf", "conf"));
    }

    #[test]
    fn test_has_extension_false() {
        assert!(!has_extension("dokument.pdf", "txt"));
        assert!(!has_extension("kein_punkt", "txt"));
        assert!(!has_extension("datei.", "txt"));
        assert!(!has_extension("datei.PDF", "pdf"));
    }
}
