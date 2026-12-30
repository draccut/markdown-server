use std::sync::OnceLock;
use crate::config_processor::{ConfigProcessor, ConfigMode};

static HOST: OnceLock<String> = OnceLock::new();
static PORT: OnceLock<String> = OnceLock::new();
static MD_FILES: OnceLock<String> = OnceLock::new();
static TITLE: OnceLock<String> = OnceLock::new();

pub fn host() -> &'static str {
    HOST.get().expect("HOST nicht initialisiert  -  load_config_and_set_vars() zuerst aufrufen")
}

pub fn port() -> &'static str {
    PORT.get().expect("PORT nicht initialisiert")
}

pub fn md_files() -> &'static str {
    MD_FILES.get().expect("MD_FILES nicht initialisiert")
}

pub fn title() -> &'static str {
    TITLE.get().expect("TITLE nicht initialisiert")
}

pub fn load_config_and_set_vars() {
    let cfg = match ConfigProcessor::load(ConfigMode::Normal) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Config konnte nicht geladen werden: {e}");
            std::process::exit(1);
        }
    };

    let require = |key: &str| -> String {
        match cfg.get(key) {
            Some(v) => {
                println!("{v}");
                v.to_string()
            }
            None => {
                eprintln!("Config-Schlüssel fehlt: {key}");
                std::process::exit(1);
            }
        }
    };
    let _ = HOST.set(require("host"));
    let _ = PORT.set(require("port"));
    let _ = MD_FILES.set(require("md_files"));
    let _ = TITLE.set(require("title"));
}
