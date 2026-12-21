//! Chat rules both sides read: who a line is for, and the slash commands.

use serde::{Deserialize, Serialize};

/// The longest message, in characters, without its slash command.
pub const SAY_MAX: usize = 80;

const NO_NAME: &str = "Write /w, a name, then your message.";
const NO_REPLY: &str = "Nobody to answer yet. Write /w, a name, then your message.";
const NO_COMMAND: &str = "No such chat command. Use /l, /g, /w name, or /r.";

/// Who a player is talking to.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    #[default]
    Local,
    Global,
    Whisper(String),
}

/// How a chat line reached you. A voice this build does not know reads as
/// `Other`, so a newer server cannot make a snapshot unreadable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Voice {
    Local,
    Global,
    Whisper,
    /// The game answering a chat line, such as a whisper to someone offline.
    Notice,
    #[serde(other)]
    Other,
}

/// Goes with a chat line. `who` is the speaker, or for a whisper the other
/// player, whichever way it went; `own` marks the copy the speaker gets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Said {
    pub voice: Voice,
    pub who: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub own: bool,
}

/// Splits a typed line into who it is for and what it says. A line without a
/// command goes to `now`; `/r` goes to `last`. An empty text means the line
/// only names a channel. A slash that is no command is refused, so a mistyped
/// whisper is never said aloud.
pub fn read_line(
    line: &str,
    now: &Audience,
    last: Option<&str>,
) -> Result<(Audience, String), &'static str> {
    let line = line.trim();
    if !line.starts_with('/') {
        return Ok((now.clone(), line.to_string()));
    }
    let (command, rest) = first_word(line);
    let (audience, text) = match command.to_ascii_lowercase().as_str() {
        "/l" | "/local" => (Audience::Local, rest),
        "/g" | "/global" => (Audience::Global, rest),
        "/r" | "/reply" => (Audience::Whisper(last.ok_or(NO_REPLY)?.to_string()), rest),
        "/w" | "/whisper" | "/tell" => match first_word(rest) {
            ("", _) => return Err(NO_NAME),
            (name, text) => (Audience::Whisper(name.to_string()), text),
        },
        _ => return Err(NO_COMMAND),
    };
    Ok((audience, text.to_string()))
}

fn first_word(text: &str) -> (&str, &str) {
    match text.split_once(char::is_whitespace) {
        Some((word, rest)) => (word, rest.trim_start()),
        None => (text, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proto::{Channel, ClientMsg, Message};

    fn read(line: &str) -> Result<(Audience, String), &'static str> {
        read_line(line, &Audience::Global, Some("Cyn"))
    }

    #[test]
    fn a_plain_line_goes_to_the_open_channel_and_a_command_picks_its_own() {
        let whisper = |name: &str| Audience::Whisper(name.into());
        assert_eq!(read(" hi all "), Ok((Audience::Global, "hi all".into())));
        assert_eq!(read("/l hi"), Ok((Audience::Local, "hi".into())));
        assert_eq!(read("/G hi"), Ok((Audience::Global, "hi".into())));
        assert_eq!(
            read("/w Bea  meet me"),
            Ok((whisper("Bea"), "meet me".into()))
        );
        assert_eq!(
            read("/r on my way"),
            Ok((whisper("Cyn"), "on my way".into()))
        );
        assert_eq!(read("/w Bea"), Ok((whisper("Bea"), String::new())));
        assert_eq!(read("::tp 5 6"), Ok((Audience::Global, "::tp 5 6".into())));
    }

    #[test]
    fn a_broken_command_is_refused_and_never_read_as_talk() {
        assert_eq!(read("/w"), Err(NO_NAME));
        assert_eq!(read("/ww Bea secret"), Err(NO_COMMAND));
        assert_eq!(read("/"), Err(NO_COMMAND));
        assert_eq!(
            read_line("/r secret", &Audience::Local, None),
            Err(NO_REPLY)
        );
    }

    #[test]
    fn old_and_new_builds_read_each_others_chat() {
        #[derive(Deserialize)]
        struct OldMessage {
            channel: Channel,
            text: String,
        }
        let mut line = Message::new(Channel::Chat, "[From Bea] hi");
        assert_eq!(
            serde_json::to_string(&line).unwrap(),
            r#"{"channel":"chat","text":"[From Bea] hi"}"#
        );
        line.said = Some(Said {
            voice: Voice::Whisper,
            who: "Bea".into(),
            own: false,
        });
        let old: OldMessage = serde_json::from_str(&serde_json::to_string(&line).unwrap()).unwrap();
        assert_eq!(
            (old.channel, old.text.as_str()),
            (Channel::Chat, "[From Bea] hi")
        );
        let new: Message = serde_json::from_str(r#"{"channel":"chat","text":"Bea: hi"}"#).unwrap();
        assert_eq!(new, Message::new(Channel::Chat, "Bea: hi"));
        let say: ClientMsg = serde_json::from_str(r#"{"op":"say","text":"hi"}"#).unwrap();
        assert!(matches!(say, ClientMsg::Say { text } if text == "hi"));
        let speak = ClientMsg::Speak {
            to: Audience::Global,
            text: "hi".into(),
        };
        assert_eq!(
            serde_json::to_string(&speak).unwrap(),
            r#"{"op":"speak","to":"global","text":"hi"}"#
        );
    }

    #[test]
    fn a_voice_from_a_newer_server_still_reads() {
        let said: Said = serde_json::from_str(r#"{"voice":"party","who":"Bea"}"#).unwrap();
        assert_eq!((said.voice, said.own), (Voice::Other, false));
        let audience = serde_json::to_string(&Audience::Whisper("Bea".into())).unwrap();
        assert_eq!(audience, r#"{"whisper":"Bea"}"#);
    }
}
