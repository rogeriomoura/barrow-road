use serde::{Deserialize, Serialize};

/// One player toggle. The settings sheet lists `SettingKey::ALL` in order,
/// so a new toggle is a variant here plus its arms below.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingKey {
    AutoRetaliate,
    MinimapColours,
    LargeChat,
}

impl SettingKey {
    pub const ALL: [SettingKey; 3] = [
        SettingKey::AutoRetaliate,
        SettingKey::MinimapColours,
        SettingKey::LargeChat,
    ];

    pub fn title(self) -> &'static str {
        match self {
            SettingKey::AutoRetaliate => "Auto-retaliate",
            SettingKey::MinimapColours => "Minimap colours",
            SettingKey::LargeChat => "Large chat text",
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            SettingKey::AutoRetaliate => "Fight back when attacked while idle or working",
            SettingKey::MinimapColours => "Use blue and orange instead of green and red",
            SettingKey::LargeChat => "Bigger letters in the messages and the chat line",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub auto_retaliate: bool,
    #[serde(default)]
    pub minimap_colours: bool,
    #[serde(default)]
    pub large_chat: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            auto_retaliate: true,
            minimap_colours: false,
            large_chat: false,
        }
    }
}

impl Settings {
    pub fn get(&self, key: SettingKey) -> bool {
        match key {
            SettingKey::AutoRetaliate => self.auto_retaliate,
            SettingKey::MinimapColours => self.minimap_colours,
            SettingKey::LargeChat => self.large_chat,
        }
    }

    pub fn set(&mut self, key: SettingKey, on: bool) {
        match key {
            SettingKey::AutoRetaliate => self.auto_retaliate = on,
            SettingKey::MinimapColours => self.minimap_colours = on,
            SettingKey::LargeChat => self.large_chat = on,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_settings_read_as_the_defaults() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(settings.auto_retaliate);
        assert!(!settings.minimap_colours);
        assert!(!settings.large_chat);
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn every_key_reads_back_what_was_set() {
        let mut settings = Settings::default();
        for key in SettingKey::ALL {
            settings.set(key, false);
            assert!(!settings.get(key));
            settings.set(key, true);
            assert!(settings.get(key));
            assert!(!key.title().is_empty() && !key.hint().is_empty());
        }
        assert_eq!(
            serde_json::to_string(&SettingKey::AutoRetaliate).unwrap(),
            r#""auto_retaliate""#
        );
        assert_eq!(
            serde_json::to_string(&SettingKey::MinimapColours).unwrap(),
            r#""minimap_colours""#
        );
    }
}
