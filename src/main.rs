mod drop_permissions;
mod my_theme;
mod style;
mod my_page;
mod highlighter;
mod keywords;
mod col;
mod codestyle;
mod language;
mod mdt;
mod config_processor;
mod store;
mod render;
mod handlers;
mod conf_warpper;

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use actix_web::{web, App, HttpServer};
use tokio::time;

use crate::conf_warpper::{load_config_and_set_vars, md_files, port, host};
use crate::drop_permissions::drop_p;
use crate::handlers::{index, serve_file, internal_reload};
use crate::store::{load_all_files, FileStore};

const MINUTES_RELOAD: u64 = 10;

fn run_server() {
    let root = Path::new(md_files());
    let bind_addr = format!("{}:{}", host(), port());
    if !root.exists() || !root.is_dir() {
        eprintln!(
            "Fehler: MD_ROOT '{}' existiert nicht oder ist kein Verzeichnis.",
            md_files()
        );
        std::process::exit(1);
    }
    let files = match load_all_files() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("Konnte Dateien nicht laden: {}", e);
            std::process::exit(1);
        }
    };
    println!("Starte Server auf http://{}/", &bind_addr);
    println!("{} Dateien geladen (path-safe).", files.len());
    for f in &files {
        println!("  {}   ->   /{}", f.real_path, f.url_name);
    }
    let store: FileStore = Arc::new(Mutex::new(files));
    let reload_store = store.clone();
    let rt = tokio::runtime::Runtime::new().expect("Tokio-Runtime konnte nicht erstellt werden");
    rt.block_on(async move {
        tokio::spawn(async move {
            let mut interval = time::interval(Duration::from_secs(MINUTES_RELOAD * 60));
            interval.tick().await;
            loop {
                interval.tick().await;
                let result = tokio::task::spawn_blocking(load_all_files).await;
                match result {
                    Ok(Ok(new_files)) => {
                        let count = new_files.len();
                        match reload_store.lock() {
                            Ok(mut guard) => {
                                *guard = new_files;
                                println!("Auto-Reload: {} Dateien geladen.", count);
                            }
                            Err(e) => eprintln!("Auto-Reload: Mutex vergiftet: {}", e),
                        }
                    }
                    Ok(Err(e)) => eprintln!("Auto-Reload fehlgeschlagen: {}", e),
                    Err(e) => eprintln!("Auto-Reload task join error: {}", e),
                }
            }
        });
        let server = HttpServer::new(move || {
            App::new()
                .app_data(web::Data::new(store.clone()))
                .service(index)
                .service(serve_file)
                .service(internal_reload)
        })
        .bind(&bind_addr);
        match server {
            Ok(s) => {
                if let Err(e) = s.run().await {
                    eprintln!("Server-Fehler: {}", e);
                    std::process::exit(1);
                }
            }
            Err(e) => {
                eprintln!("Bind fehlgeschlagen: {}", e);
                std::process::exit(1);
            }
        }
    });
}

#[cfg(unix)]
fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

fn main() {
    load_config_and_set_vars();
    if is_root() {
        drop_p(run_server);
    } else {
        run_server();
    }
}
