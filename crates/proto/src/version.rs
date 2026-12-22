//! Whether a client and a server can play together.

/// Raise this whenever an older client could not play on: a new variant of
/// anything in a snapshot, or a field that lost its meaning. A side that
/// sends no number is from before the check, and reads as 0.
pub const PROTOCOL: u32 = 1;

pub const DOWNLOADS: &str = "github.com/rogeriomoura/barrow-road/releases";

/// What a server tells a client it cannot serve. Clients from before the
/// check show it too, since it travels as a plain error.
pub fn refuse_client(client: u32) -> Option<String> {
    if client < PROTOCOL {
        Some(format!(
            "This game is older than the server. Get the new one at {DOWNLOADS}"
        ))
    } else if client > PROTOCOL {
        Some("This game is newer than the server. Ask whoever runs the server to update it.".into())
    } else {
        None
    }
}

/// What a client says about a server that let it in but plays by other rules.
/// Only a server from before the check does that.
pub fn refuse_server(server: u32) -> Option<String> {
    if server < PROTOCOL {
        Some("The server is older than this game. Ask whoever runs it to update it.".into())
    } else if server > PROTOCOL {
        Some(format!(
            "The server is newer than this game. Get the new one at {DOWNLOADS}"
        ))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_same_number_plays_together() {
        assert_eq!(refuse_client(PROTOCOL), None);
        assert_eq!(refuse_server(PROTOCOL), None);
        assert!(refuse_client(0).unwrap().contains(DOWNLOADS));
        assert!(refuse_client(PROTOCOL + 1).unwrap().contains("newer"));
        assert!(refuse_server(0).unwrap().contains("older"));
        assert!(refuse_server(PROTOCOL + 1).unwrap().contains(DOWNLOADS));
    }
}
