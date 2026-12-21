use crate::chat::{read_line, Audience, Said, Voice, SAY_MAX};
use crate::map;
use crate::proto::{Channel, Message};

use crate::world::saves::valid_name;
use crate::world::World;

/// Each line costs this many ticks, and `BURST` lines may be owed at once.
pub(crate) const LINE_TICKS: u64 = 2;
pub(crate) const BURST: u64 = 5;

/// How far ahead of the clock a player has talked.
#[derive(Default)]
pub(crate) struct Pace {
    paid_until: u64,
    told: bool,
}

impl Pace {
    fn spend(&mut self, tick: u64) -> bool {
        let owed = self.paid_until.max(tick);
        if owed + LINE_TICKS > tick + BURST * LINE_TICKS {
            return false;
        }
        self.paid_until = owed + LINE_TICKS;
        self.told = false;
        true
    }
}

impl World {
    /// A typed line. The commands are read here too, so a client that does
    /// not know `/w` cannot say a whisper aloud.
    pub fn say(&mut self, id: u64, text: String) {
        let text = clean(&text);
        if self.dev_line(id, &text) || !self.may_talk(id, &text) {
            return;
        }
        match read_line(&text, &Audience::Local, None) {
            Ok((to, text)) => self.deliver(id, to, &text),
            Err(help) => self.notice(id, help),
        }
    }

    pub fn speak(&mut self, id: u64, to: Audience, text: String) {
        let text = clean(&text);
        if self.dev_line(id, &text) || !self.may_talk(id, &text) {
            return;
        }
        self.deliver(id, to, &text);
    }

    fn notice(&mut self, id: u64, text: impl Into<String>) {
        if let Some(player) = self.players.get_mut(&id) {
            player.inbox.push(Message::notice(text));
        }
    }

    fn dev_line(&mut self, id: u64, text: &str) -> bool {
        let Some(rest) = text.strip_prefix("::").filter(|_| self.dev) else {
            return false;
        };
        self.dev_command(id, rest);
        true
    }

    fn may_talk(&mut self, id: u64, text: &str) -> bool {
        let tick = self.tick;
        let Some(player) = self.players.get_mut(&id).filter(|_| !text.is_empty()) else {
            return false;
        };
        if player.pace.spend(tick) {
            return true;
        }
        if !std::mem::replace(&mut player.pace.told, true) {
            self.notice(id, "You are talking too fast. That was not sent.");
        }
        false
    }

    fn deliver(&mut self, id: u64, to: Audience, text: &str) {
        let text: String = text.chars().take(SAY_MAX).collect();
        if text.is_empty() {
            self.notice(id, "Write a message after the command.");
            return;
        }
        let Some(speaker) = self.players.get(&id) else {
            return;
        };
        let name = speaker.name.clone();
        let at = (speaker.x, speaker.y);
        match to {
            Audience::Local => {
                let line = format!("{name}: {text}");
                self.tell_all(Voice::Local, id, line, |x, y| {
                    map::in_view(at.0, at.1, x, y)
                });
            }
            Audience::Global => {
                let line = format!("[Global] {name}: {text}");
                self.tell_all(Voice::Global, id, line, |_, _| true);
            }
            Audience::Whisper(target) => self.whisper(id, &name, &target, &text),
        }
    }

    fn tell_all(&mut self, voice: Voice, id: u64, line: String, near: impl Fn(i32, i32) -> bool) {
        let Some(who) = self.players.get(&id).map(|player| player.name.clone()) else {
            return;
        };
        for player in self.players.values_mut() {
            if near(player.x, player.y) {
                let own = player.id == id;
                player.inbox.push(spoken(voice, &who, own, line.clone()));
            }
        }
    }

    fn whisper(&mut self, id: u64, name: &str, target: &str, text: &str) {
        if !valid_name(target) {
            self.notice(id, "That is not a player's name.");
            return;
        }
        let Some((to, heard_as)) = self
            .players
            .values()
            .find(|player| player.name.eq_ignore_ascii_case(target))
            .map(|player| (player.id, player.name.clone()))
        else {
            let known = self.saves_dir.join(format!("{target}.json")).exists();
            let line = if known {
                format!("{target} is not here right now. Your whisper was not sent.")
            } else {
                format!("Nobody called {target} is known here. Your whisper was not sent.")
            };
            self.notice(id, line);
            return;
        };
        if to == id {
            self.notice(id, "That is your own name.");
            return;
        }
        let copies = [
            (to, name, false, format!("[From {name}] {text}")),
            (id, &heard_as, true, format!("[To {heard_as}] {text}")),
        ];
        for (reader, who, own, line) in copies {
            if let Some(player) = self.players.get_mut(&reader) {
                player.inbox.push(spoken(Voice::Whisper, who, own, line));
            }
        }
    }
}

fn spoken(voice: Voice, who: &str, own: bool, text: String) -> Message {
    Message {
        said: Some(Said {
            voice,
            who: who.to_string(),
            own,
        }),
        ..Message::new(Channel::Chat, text)
    }
}

/// Drops control characters and the invisible marks that can reorder or hide
/// text, then trims, so nothing can sit in front of a slash command.
fn clean(text: &str) -> String {
    let kept: String = text.chars().filter(|ch| !unseen(*ch)).collect();
    kept.trim().to_string()
}

fn unseen(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch,
            '\u{ad}'
                | '\u{61c}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{feff}'
        )
}
