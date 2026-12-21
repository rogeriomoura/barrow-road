use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde_json::{json, Value};

pub(crate) const STEPS: u8 = 5;
const FILE: &str = "sound.json";

/// The player's choice, kept on this machine rather than in their save.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Volume {
    /// From 1 to `STEPS`.
    pub(crate) level: u8,
    pub(crate) muted: bool,
}

impl Default for Volume {
    fn default() -> Self {
        Self {
            level: 3,
            muted: false,
        }
    }
}

impl Volume {
    pub(crate) fn gain(self) -> f32 {
        if self.muted {
            0.0
        } else {
            (f32::from(self.level) / f32::from(STEPS)).powf(1.6)
        }
    }

    pub(crate) fn at(level: u8) -> Self {
        Self {
            level: level.clamp(1, STEPS),
            muted: false,
        }
    }

    pub(crate) fn toggled(self) -> Self {
        Self {
            muted: !self.muted,
            ..self
        }
    }

    /// One step louder or softer; softer than the softest is muted.
    pub(crate) fn nudged(self, louder: bool) -> Self {
        match (louder, self.muted) {
            (true, true) => self.toggled(),
            (true, false) => Self::at(self.level + 1),
            (false, true) => self,
            (false, false) if self.level <= 1 => self.toggled(),
            (false, false) => Self::at(self.level - 1),
        }
    }

    /// Anything missing or unreadable falls back to the default.
    pub(crate) fn load(folder: &Path) -> Self {
        let read = || {
            let text = std::fs::read_to_string(folder.join(FILE)).ok()?;
            let kept: Value = serde_json::from_str(&text).ok()?;
            let level = u8::try_from(kept.get("level")?.as_u64()?).ok()?;
            Some(Self {
                muted: kept.get("muted")?.as_bool()?,
                ..Self::at(level)
            })
        };
        read().unwrap_or_default()
    }

    /// A folder that cannot be written only means the choice is not kept.
    pub(crate) fn save(self, folder: &Path) {
        let text = json!({ "level": self.level, "muted": self.muted }).to_string();
        let half_done = folder.join("sound.json.new");
        let _ = std::fs::create_dir_all(folder)
            .and_then(|()| std::fs::write(&half_done, text))
            .and_then(|()| std::fs::rename(&half_done, folder.join(FILE)));
    }
}

/// This game's own folder inside the user's config folder.
pub(crate) fn config_folder(
    system: &str,
    variable: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let folder = |name: &str| {
        variable(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    match system {
        "macos" => folder("HOME").map(|home| {
            home.join("Library")
                .join("Application Support")
                .join("Barrow Road")
        }),
        "windows" => folder("APPDATA").map(|roaming| roaming.join("Barrow Road")),
        _ => folder("XDG_CONFIG_HOME")
            .or_else(|| folder("HOME").map(|home| home.join(".config")))
            .map(|config| config.join("barrow-road")),
    }
}
