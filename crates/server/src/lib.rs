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
    anim, casting, chat, clock, folk, gear, ground, proto, quests, settings, styles, trade,
};

use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;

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
    let sim = sim::launch(saves_dir());
    let listener = TcpListener::bind(addr).await?;
    print_banner(listener.local_addr()?);

    let commands = sim.sender();
    tokio::select! {
        result = accept_loop(listener, commands) => result?,
        _ = asked_to_stop() => {
            println!("stopping");
        }
    }
    drop(sim);
    Ok(())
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
    println!("  {{\"op\":\"join\",\"name\":\"Ada\"}}");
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
) -> io::Result<()> {
    loop {
        let (socket, _) = listener.accept().await?;
        let commands = commands.clone();
        tokio::spawn(async move {
            if let Err(err) = net::handle_connection(socket, commands).await {
                eprintln!("connection: {err}");
            }
        });
    }
}
