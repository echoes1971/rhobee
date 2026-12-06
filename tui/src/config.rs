use std::{
    env, fs,
    fs::OpenOptions,
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
pub struct AppConfig {
    pub url: String,
    pub home_obj_id: String,
    #[serde(default = "default_language")]
    pub language: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            url: "http://localhost:1971/".to_string(),
            home_obj_id: "-10".to_string(),
            language: default_language(),
        }
    }
}

fn default_language() -> String {
    "en_us".to_string()
}

pub fn normalize_language(language: &str) -> String {
    let locale = language.trim().split(['.', '@']).next().unwrap_or_default();
    locale.replace('-', "_").to_ascii_lowercase()
}

impl AppConfig {
    pub fn load_or_create() -> io::Result<Self> {
        let home = env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(ErrorKind::NotFound, "HOME is not set"))?;
        let path = home.join(".config/rhobee/rhobee.json");
        Self::load_or_create_at(&path)
    }

    fn load_or_create_at(path: &Path) -> io::Result<Self> {
        match fs::read_to_string(path) {
            Ok(contents) => Self::parse(&contents, path),
            Err(error) if error.kind() == ErrorKind::NotFound => {
                let parent = path.parent().ok_or_else(|| {
                    io::Error::new(
                        ErrorKind::InvalidInput,
                        "Config path has no parent directory",
                    )
                })?;
                fs::create_dir_all(parent)?;

                let config = Self::default();
                let contents = serde_json::to_vec_pretty(&config)
                    .map_err(|error| io::Error::new(ErrorKind::InvalidData, error))?;
                let mut file = match OpenOptions::new().write(true).create_new(true).open(path) {
                    Ok(file) => file,
                    Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                        return Self::load_existing(path);
                    }
                    Err(error) => return Err(error),
                };
                file.write_all(&contents)?;
                file.write_all(b"\n")?;
                Ok(config)
            }
            Err(error) => Err(error),
        }
    }

    fn load_existing(path: &Path) -> io::Result<Self> {
        let contents = fs::read_to_string(path)?;
        Self::parse(&contents, path)
    }

    fn parse(contents: &str, path: &Path) -> io::Result<Self> {
        serde_json::from_str(contents).map_err(|error| {
            io::Error::new(
                ErrorKind::InvalidData,
                format!("Invalid config at {}: {error}", path.display()),
            )
        })
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use super::AppConfig;

    #[test]
    fn creates_default_config_and_reads_it_back() {
        let directory =
            std::env::temp_dir().join(format!("rhobee-tui-config-test-{}", std::process::id()));
        let path = directory.join(".config/rhobee/rhobee.json");

        let created = AppConfig::load_or_create_at(&path).unwrap();
        assert_eq!(created.url, "http://localhost:1971/");
        assert_eq!(created.home_obj_id, "-10");
        assert_eq!(created.language, "en_us");

        let saved: AppConfig = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved.url, created.url);
        assert_eq!(saved.home_obj_id, created.home_obj_id);
        assert_eq!(saved.language, created.language);

        fs::remove_dir_all(PathBuf::from(directory)).unwrap();
    }

    #[test]
    fn normalizes_language_locale() {
        assert_eq!(super::normalize_language("EN-US.UTF-8"), "en_us");
    }

    #[test]
    fn existing_config_without_language_uses_default() {
        let config: AppConfig =
            serde_json::from_str(r#"{"url":"http://localhost:1971/","home_obj_id":"-10"}"#)
                .unwrap();
        assert_eq!(config.language, "en_us");
    }
}
