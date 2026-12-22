//! The Barrow Road server.
//!
//! One thread owns the world and advances it every 600ms. Connections only
//! enqueue what a player asked to do. Combat, quests, and movement resolve
//! on that thread, which is what makes the tick authoritative.

#![forbid(unsafe_code)]

mod command;
mod map;
mod net;
mod sim;
mod world;

pub use barrow_proto::{
    anim, casting, chat, clock, folk, gear, ground, proto, quests, settings, styles, trade, version,
};

use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use tokio::net::TcpListener;

use crate::command::Command;

fn saves_dir() -> PathBuf {
    std::env::var_os("BARROW_SAVES").map_or_else(|| "saves".into(), PathBuf::from)
}

/// The save of one player as indented JSON, without the password hash.
pub fn export(name: &str) -> Result<String, String> {
    world::export(&saves_dir(), name)
}

pub async fn run() -> io::Result<()> {
    let addr = std::env::var("BARROW_ADDR").unwrap_or_else(|_| "127.0.0.1:7070".into());
    let mut sim = sim::launch(saves_dir());
    let behind_proxy = std::env::var_os("BARROW_PROXY").is_some();
    let listener = TcpListener::bind(addr).await?;
    print_banner(listener.local_addr()?);

    let commands = sim.sender();
    tokio::select! {
        () = accept_loop(listener, commands, behind_proxy) => {}
        () = world_ended(&sim) => {
            return Err(io::Error::other("the world stopped"));
        }
        _ = asked_to_stop() => {
            println!("stopping");
        }
    }
    sim.stop();
    Ok(())
}

/// A server whose world has died would go on taking connections that nobody
/// answers, so it ends, and whatever runs it can start it again.
async fn world_ended(sim: &sim::Sim) {
    while sim.running() {
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Ctrl+C, or the SIGTERM that `kill` and service managers send.
async fn asked_to_stop() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = term.recv() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

fn print_banner(addr: SocketAddr) {
    println!("Barrow Road");
    println!("listening on {addr}");
    println!(
        "tick {}ms — clients send intents, the world thread decides what happens",
        proto::TICK_MS
    );
    println!();
    println!(
        "  {{\"op\":\"join\",\"name\":\"Ada\",\"protocol\":{}}}",
        version::PROTOCOL
    );
    println!("  {{\"op\":\"walk\",\"x\":16,\"y\":14}}");
    println!("  {{\"op\":\"talk\",\"npc\":{}}}", world::ID_MARSHAL);
    println!("  {{\"op\":\"attack\",\"npc\":{}}}", world::ID_WOLF);
    println!("  {{\"op\":\"attack\",\"npc\":{}}}", world::ID_BANDIT);
    println!("  {{\"op\":\"say\",\"text\":\"hello\"}}");
    println!();
    println!(
        "marshal {}   wolf {}   bandit {}",
        world::ID_MARSHAL,
        world::ID_WOLF,
        world::ID_BANDIT
    );
}

async fn accept_loop(
    listener: TcpListener,
    commands: std::sync::mpsc::Sender<Command>,
    behind_proxy: bool,
) {
    loop {
        let socket = match listener.accept().await {
            Ok((socket, _)) => socket,
            Err(err) => {
                eprintln!("accept: {err}");
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }
        };
        let commands = commands.clone();
        tokio::spawn(async move {
            if let Err(err) = net::handle_connection(socket, commands, behind_proxy).await {
                eprintln!("connection: {err}");
            }
        });
    }
}
