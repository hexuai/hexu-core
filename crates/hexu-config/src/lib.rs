use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
pub struct Setting {
    pub name: String,
    pub default: String,
    pub description: String,
    pub path: Option<String>,
}

/// CLI setting definitions in display order. Defaults retain their CLI spelling.
pub static SETTINGS: LazyLock<Vec<Setting>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../shared/settings.json"))
        .expect("invalid bundled settings")
});
