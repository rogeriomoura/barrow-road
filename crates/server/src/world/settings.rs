use crate::proto::Channel;
use crate::settings::SettingKey;

use crate::world::World;

impl World {
    pub fn set_setting(&mut self, id: u64, key: SettingKey, on: bool) {
        let Some(player) = self.players.get_mut(&id) else {
            return;
        };
        player.settings.set(key, on);
        let state = if on { "on" } else { "off" };
        self.log(
            id,
            Channel::System,
            format!("{} is now {state}.", key.title()),
        );
    }
}
