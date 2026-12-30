use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigMode {
    Normal,
    Test,
    Build,
}

impl ConfigMode {
    pub fn filename(self) -> &'static str {
        match self {
            ConfigMode::Normal => "config.property",
            ConfigMode::Test => "config.test.property",
            ConfigMode::Build => "config.build.property",
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct ConfigProcessor {
    map: HashMap<String, String>,
}


impl ConfigProcessor {

    pub fn load(mode: ConfigMode) -> io::Result<Self> {
        Self::from_path(Path::new(mode.filename()))
    }

    pub fn from_path(path: &Path) -> io::Result<Self> {
        let content = fs::read_to_string(path)?;
        Ok(Self::parse(&content))
    }

    fn parse(content: &str) -> Self {
        let mut map = HashMap::new();
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                let key = key.trim();
                let value = value.trim();
                if !key.is_empty() {
                    map.insert(key.to_string(), value.to_string());
                }
            }
        }
        Self { map }
    }

    /*
     * public key to value funktion
     */
    pub fn get(&self, key: &str) -> Option<&str> {
        self.map.get(key).map(String::as_str)
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn create_tmp_property(content: &str) -> PathBuf {
        let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_nanos();
        let mut path = std::env::temp_dir();
        path.push(format!("config_processor_test_{}_{}.property", std::process::id(), nanos));
        let mut file = fs::File::create(&path).expect("tmp file create");
        file.write_all(content.as_bytes()).expect("tmp write");
        path
    }

    fn cleanup(path: &Path) {
        let _ = fs::remove_file(path);
    }

    #[test]
    fn parses_key_value_and_strips_whitespace() {
        let path = create_tmp_property(
            r#"
            # Kommentarzeile
            host = localhost
            port=8080
            user  =  alice
            "#,
        );
        let cfg = ConfigProcessor::from_path(&path).expect("parse");
        cleanup(&path);
        assert_eq!(cfg.get("host"), Some("localhost"));
        assert_eq!(cfg.get("port"), Some("8080"));
        assert_eq!(cfg.get("user"), Some("alice"));
        assert_eq!(cfg.get("missing"), None);
    }

    #[test]
    fn ignores_comments_and_empty_lines() {
        let path = create_tmp_property(
            r#"
            # full line comment
            a=1

            # another
            b = 2
            #c=3
            "#,
        );
        let cfg = ConfigProcessor::from_path(&path).expect("parse");
        cleanup(&path);
        assert_eq!(cfg.get("a"), Some("1"));
        assert_eq!(cfg.get("b"), Some("2"));
        assert_eq!(cfg.get("c"), None);
    }

    #[test]
    fn value_may_contain_equals() {
        let path = create_tmp_property("url = https://example.com?a=1&b=2\n");
        let cfg = ConfigProcessor::from_path(&path).expect("parse");
        cleanup(&path);
        assert_eq!(cfg.get("url"), Some("https://example.com?a=1&b=2"));
    }

    #[test]
    fn mode_filenames_are_split_for_normal_test_build() {
        assert_eq!(ConfigMode::Normal.filename(), "config.property");
        assert_eq!(ConfigMode::Test.filename(), "config.test.property");
        assert_eq!(ConfigMode::Build.filename(), "config.build.property");
    }

    #[test]
    fn load_test_mode_from_tmp_named_like_test_file() {
        let content = "env = test\nfeature = on\n";
        let mut path = std::env::temp_dir();
        path.push(ConfigMode::Test.filename());
        fs::write(&path, content).expect("write test property");
        let cfg = ConfigProcessor::from_path(&path).expect("parse");
        let _ = fs::remove_file(&path);
        assert_eq!(cfg.get("env"), Some("test"));
        assert_eq!(cfg.get("feature"), Some("on"));
    }
}
