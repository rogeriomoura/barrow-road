//! What the start screen remembers on this computer.

use std::path::Path;

use serde_json::{json, Value};

const FILE: &str = "join.json";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) name: String,
    pub(crate) address: String,
    /// Only when the player asked for it.
    pub(crate) password: Option<String>,
}

impl Kept {
    /// Anything missing or unreadable is left empty.
    pub(crate) fn load(folder: &Path) -> Self {
        let kept: Value = std::fs::read_to_string(folder.join(FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        let word = |key: &str| kept.get(key).and_then(Value::as_str).map(String::from);
        Self {
            name: word("name").unwrap_or_default(),
            address: word("address").unwrap_or_default(),
            password: word("password"),
        }
    }

    /// A folder that cannot be written only means nothing is remembered.
    pub(crate) fn save(&self, folder: &Path) {
        let mut kept = json!({ "name": self.name, "address": self.address });
        if let Some(password) = &self.password {
            kept["password"] = json!(password);
        }
        let half_done = folder.join("join.json.new");
        let _ = std::fs::create_dir_all(folder)
            .and_then(|()| write_private(&half_done, &kept.to_string()))
            .and_then(|()| std::fs::rename(&half_done, folder.join(FILE)));
    }
}

/// Only this user may read the file. On Windows the folder sees to that.
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let _ = std::fs::remove_file(path);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)?.write_all(text.as_bytes())
}
