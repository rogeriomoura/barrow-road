use crate::chat::{Audience, Said, Voice, SAY_MAX};
use crate::command::Command;
use crate::proto::{ItemKind, Message};

use crate::world::chat::{BURST, LINE_TICKS};
use crate::world::tests::{count, heard, place, world};
use crate::world::World;

const SECRET: &str = "the key is under the well";

fn join(world: &mut World, name: &str) -> u64 {
    let id = world.connect(name, "").unwrap().id;
    world.snapshot_for(id);
    id
}

fn say(world: &mut World, player: u64, text: &str) {
    world.handle(Command::Say {
        player,
        text: text.into(),
    });
}

fn speak(world: &mut World, player: u64, to: Audience, text: &str) {
    world.handle(Command::Speak {
        player,
        to,
        text: text.into(),
    });
}

fn whisper(name: &str) -> Audience {
    Audience::Whisper(name.into())
}

fn lines(world: &mut World, id: u64) -> Vec<Message> {
    world.snapshot_for(id).unwrap().messages
}

#[test]
fn local_talk_stops_at_the_view_and_global_talk_does_not() {
    let mut world = world("chat_reach");
    let (ada, bea, cyn) = (
        join(&mut world, "Ada"),
        join(&mut world, "Bea"),
        join(&mut world, "Cyn"),
    );
    place(&mut world, cyn, 88, 30);
    say(&mut world, ada, "hello");
    speak(&mut world, ada, Audience::Global, "hello all");
    let near = lines(&mut world, bea);
    assert_eq!(near.len(), 2);
    assert_eq!(near[0].text, "Ada: hello");
    assert_eq!(near[1].text, "[Global] Ada: hello all");
    assert_eq!(
        near[1].said,
        Some(Said {
            voice: Voice::Global,
            who: "Ada".into(),
            own: false
        })
    );
    let far = lines(&mut world, cyn);
    assert_eq!(far.len(), 1);
    assert_eq!(far[0].text, "[Global] Ada: hello all");
    assert!(lines(&mut world, ada)
        .iter()
        .all(|line| line.said.as_ref().is_some_and(|said| said.own)));
}

#[test]
fn a_whisper_reaches_one_player_and_nobody_else() {
    let mut world = world("chat_whisper");
    let ada = join(&mut world, "Ada");
    let bea = join(&mut world, "Bea");
    let cyn = join(&mut world, "Cyn");
    place(&mut world, bea, 88, 30);
    speak(&mut world, ada, whisper("bea"), SECRET);
    say(&mut world, ada, &format!("/w Bea {SECRET}"));
    for id in [ada, bea] {
        let got = lines(&mut world, id);
        assert_eq!(got.len(), 2);
        let said = got[0].said.clone().unwrap();
        let (text, who) = if id == ada {
            (format!("[To Bea] {SECRET}"), "Bea")
        } else {
            (format!("[From Ada] {SECRET}"), "Ada")
        };
        assert_eq!(got[0], got[1]);
        assert_eq!(got[0].text, text);
        assert_eq!(said.voice, Voice::Whisper);
        assert_eq!(said.who, who);
        assert_eq!(said.own, id == ada);
    }
    let seen = serde_json::to_string(&world.snapshot_for(cyn).unwrap()).unwrap();
    assert!(!seen.contains(SECRET));
}

#[test]
fn a_whisper_that_fails_is_told_to_the_speaker_alone() {
    let mut world = world("chat_failed");
    let ada = join(&mut world, "Ada");
    let bea = join(&mut world, "Bea");
    let cyn = join(&mut world, "Cyn");
    world.save_player(cyn);
    world.disconnect(cyn);
    let tries = [
        ("/w Cyn", "Cyn is not here right now."),
        ("/w Dot", "Nobody called Dot is known here."),
        ("/w ../Ada", "That is not a player's name."),
        ("/w Ada", "That is your own name."),
        ("/ww Bea", "No such chat command."),
        ("/r", "Nobody to answer yet."),
        ("\u{1} /ww Bea", "No such chat command."),
        ("\u{200b}/ww Bea", "No such chat command."),
    ];
    for (command, answer) in tries {
        say(&mut world, ada, &format!("{command} {SECRET}"));
        assert!(heard(&world, ada, answer), "{command}");
        assert!(!heard(&world, ada, SECRET), "{command}");
        let inbox = &world.players[&ada].inbox;
        assert!(inbox.iter().all(|line| line
            .said
            .as_ref()
            .is_some_and(|said| said.voice == Voice::Notice)));
        world.players.get_mut(&ada).unwrap().inbox.clear();
        world.tick += LINE_TICKS;
    }
    say(&mut world, ada, "/w Bea");
    assert!(heard(&world, ada, "Write a message after the command."));
    assert!(lines(&mut world, bea).is_empty());
}

#[test]
fn whispers_held_back_for_a_slow_reader_stay_theirs() {
    let mut world = world("chat_held");
    let mut ada = world.connect("Ada", "").unwrap();
    let mut bea = world.connect("Bea", "").unwrap();
    let mut cyn = world.connect("Cyn", "").unwrap();
    for _ in 0..40 {
        world.publish();
    }
    speak(&mut world, ada.id, whisper("Bea"), SECRET);
    for _ in 0..3 {
        world.publish();
    }
    assert!(!world.players[&bea.id].held_messages.is_empty());
    assert!(world.players[&cyn.id]
        .held_messages
        .iter()
        .all(|line| !line.text.contains(SECRET)));
    let mut told = |session: &mut crate::command::Session| {
        let mut all = String::new();
        while let Ok(snap) = session.snaps.try_recv() {
            all += &serde_json::to_string(&snap).unwrap();
        }
        world.publish();
        while let Ok(snap) = session.snaps.try_recv() {
            all += &serde_json::to_string(&snap).unwrap();
        }
        all.matches(SECRET).count()
    };
    assert_eq!(told(&mut bea), 1);
    assert_eq!(told(&mut ada), 1);
    assert_eq!(told(&mut cyn), 0);
}

#[test]
fn a_flood_is_cut_off_with_one_notice_and_the_pace_comes_back() {
    let mut world = world("chat_pace");
    let ada = join(&mut world, "Ada");
    let bea = join(&mut world, "Bea");
    for n in 0..20 {
        let to = [Audience::Global, Audience::Local, whisper("Bea")][n % 3].clone();
        speak(&mut world, ada, to, "again");
    }
    assert_eq!(lines(&mut world, bea).len(), BURST as usize);
    let own = lines(&mut world, ada);
    assert_eq!(own.len(), BURST as usize + 1);
    assert!(own.last().unwrap().text.contains("too fast"));
    say(&mut world, bea, "one talker does not silence another");
    assert_eq!(lines(&mut world, ada).len(), 1);
    lines(&mut world, bea);
    world.tick += LINE_TICKS;
    say(&mut world, ada, "one");
    say(&mut world, ada, "two");
    assert_eq!(lines(&mut world, bea).len(), 1);
    world.tick += 1000;
    for _ in 0..20 {
        say(&mut world, ada, "again");
    }
    assert_eq!(lines(&mut world, bea).len(), BURST as usize);
}

#[test]
fn long_lines_are_cut_and_unseen_characters_dropped() {
    let mut world = world("chat_clean");
    let ada = join(&mut world, "Ada");
    let long = "é".repeat(SAY_MAX * 3);
    say(&mut world, ada, &format!("/g {long}"));
    say(&mut world, ada, "a\u{7}b\r\nc\u{202e}d\u{200b}e");
    say(&mut world, ada, "\u{200b}\n\t ");
    let own = lines(&mut world, ada);
    assert_eq!(own.len(), 2);
    assert_eq!(
        own[0].text,
        format!("[Global] Ada: {}", "é".repeat(SAY_MAX))
    );
    assert_eq!(own[1].text, "Ada: abcde");
}

#[test]
fn dev_commands_work_in_any_channel_only_on_a_dev_server_and_are_not_paced() {
    let mut world = world("chat_dev");
    let ada = join(&mut world, "Ada");
    let bea = join(&mut world, "Bea");
    world.dev = false;
    say(&mut world, ada, "::give log 3");
    assert_eq!(count(&world, ada, ItemKind::Log), 0);
    assert_eq!(lines(&mut world, bea).len(), 1);
    world.dev = true;
    for _ in 0..10 {
        say(&mut world, ada, "::give log 1");
        speak(&mut world, ada, Audience::Global, "::give log 1");
    }
    assert_eq!(count(&world, ada, ItemKind::Log), 20);
    assert!(lines(&mut world, bea).is_empty());
}
