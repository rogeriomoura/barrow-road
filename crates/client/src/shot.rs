use std::time::{Duration, Instant};

use barrow_proto::settings::SettingKey;
use winit::dpi::PhysicalPosition;

use crate::bench::{run_bench, BenchScene};
use crate::camera::Camera;
use crate::frame::{paint, Hud};
use crate::hud::chat::LogKind;
use crate::hud::inventory::{bag_cell, bag_menu};
use crate::hud::menus::{open_menu, tile_menu};
use crate::hud::sheets::{bag_chrome, Sheet};
use crate::hud::start::StartDesk;
use crate::hud::widgets::Canvas;
use crate::layout::{layout, FrameSize};
use crate::net::{spawn_net, Cmd};
use crate::render::composite::{composite, upscale};
use crate::render::raster::{scene_scale, SceneBuffer};
use crate::text::flush_text;
use crate::theme::BG;
use crate::view::View;

pub(crate) struct ShotPlan {
    pub(crate) path: String,
    pub(crate) screen_w: u32,
    pub(crate) screen_h: u32,
    pub(crate) scale: u32,
    pub(crate) says: Vec<String>,
    pub(crate) talk: Option<u64>,
    pub(crate) uses: Vec<u8>,
    pub(crate) drops: Vec<u8>,
    pub(crate) menu: Option<u8>,
    pub(crate) tile_menu: Option<(i32, i32)>,
    pub(crate) choose: Vec<u8>,
    pub(crate) sheet: Option<Sheet>,
    pub(crate) cursor: Option<(f64, f64)>,
    pub(crate) camera: Camera,
    pub(crate) wait: Duration,
    pub(crate) time: Option<f32>,
    pub(crate) bench: usize,
    pub(crate) world_map: bool,
    pub(crate) scroll: f32,
    pub(crate) settings: Vec<SettingKey>,
    pub(crate) typed: String,
    pub(crate) hidden: Vec<LogKind>,
    /// Paint the start screen with this notice, and join nothing.
    pub(crate) start: Option<String>,
}

pub(crate) fn shot_plan(args: &[String]) -> Option<ShotPlan> {
    let mut plan = ShotPlan {
        path: String::new(),
        screen_w: 1600,
        screen_h: 1000,
        scale: 1,
        says: Vec::new(),
        talk: None,
        uses: Vec::new(),
        drops: Vec::new(),
        menu: None,
        tile_menu: None,
        choose: Vec::new(),
        sheet: None,
        cursor: None,
        camera: Camera::new(),
        wait: Duration::from_millis(2500),
        time: None,
        bench: 0,
        world_map: false,
        scroll: 0.0,
        settings: Vec::new(),
        typed: String::new(),
        hidden: Vec::new(),
        start: None,
    };
    let mut found = false;
    let mut iter = args.iter();
    while let Some(flag) = iter.next() {
        let mut value = || iter.next().cloned().unwrap_or_default();
        match flag.as_str() {
            "--shot" => {
                plan.path = value();
                found = true;
            }
            "--size" => {
                let v = value();
                if let Some((w, h)) = v.split_once('x') {
                    plan.screen_w = w.parse().unwrap_or(plan.screen_w);
                    plan.screen_h = h.parse().unwrap_or(plan.screen_h);
                }
            }
            "--scale" => plan.scale = value().parse().unwrap_or(1).max(1),
            "--say" => plan.says.push(value()),
            "--talk" => plan.talk = value().parse().ok(),
            "--choose" => plan.choose.extend(value().parse::<u8>().ok()),
            "--use" => plan.uses.extend(value().parse::<u8>().ok()),
            "--drop" => plan.drops.extend(value().parse::<u8>().ok()),
            "--menu" => plan.menu = value().parse().ok(),
            "--tile-menu" => {
                let v = value();
                if let Some((x, y)) = v.split_once(',') {
                    plan.tile_menu = x.parse().ok().zip(y.parse().ok());
                }
            }
            "--map" => plan.world_map = true,
            "--scroll" => plan.scroll = value().parse().unwrap_or(0.0),
            "--set" => plan.settings.extend(
                serde_json::from_value::<SettingKey>(serde_json::Value::String(value())).ok(),
            ),
            "--start" => plan.start = Some(value()),
            "--typed" => plan.typed = value(),
            "--hide" => {
                let hidden = value();
                plan.hidden.extend(LogKind::ALL.into_iter().filter(|kind| {
                    hidden
                        .split(',')
                        .any(|name| name.eq_ignore_ascii_case(kind.label()))
                }));
            }
            "--sheet" => {
                plan.sheet = match value().as_str() {
                    "inventory" => Some(Sheet::Inventory),
                    "equipment" => Some(Sheet::Equipment),
                    "skills" => Some(Sheet::Skills),
                    "quests" => Some(Sheet::Quests),
                    "settings" => Some(Sheet::Settings),
                    "mixes" => Some(Sheet::Mixes),
                    _ => None,
                }
            }
            "--cursor" => {
                let v = value();
                if let Some((x, y)) = v.split_once(',') {
                    plan.cursor = x.parse().ok().zip(y.parse().ok());
                }
            }
            "--yaw" => plan.camera.yaw = value().parse().unwrap_or(plan.camera.yaw),
            "--pitch" => plan.camera.pitch = value().parse().unwrap_or(plan.camera.pitch),
            "--distance" => plan.camera.distance = value().parse().unwrap_or(plan.camera.distance),
            "--wait" => plan.wait = Duration::from_millis(value().parse().unwrap_or(2500)),
            "--time" => plan.time = value().parse().ok(),
            "--bench" => plan.bench = value().parse().unwrap_or(0),
            _ => {}
        }
    }
    found.then_some(plan)
}

pub(crate) fn take_shot(name: String, addr: String, password: String, plan: ShotPlan) {
    let desk = plan.start.clone().map(|notice| StartDesk {
        name: name.clone(),
        address: addr.clone(),
        password: password.clone(),
        notice,
        ..StartDesk::default()
    });
    let (cmds, incoming) = if desk.is_some() {
        (
            tokio::sync::mpsc::unbounded_channel().0,
            std::sync::mpsc::channel().1,
        )
    } else {
        spawn_net(name.clone(), addr.clone(), password)
    };
    let mut view = View::new(&name, &addr);
    let epoch = Instant::now();
    let pump = |view: &mut View, until: Instant| {
        while Instant::now() < until {
            while let Ok(message) = incoming.try_recv() {
                view.apply(message, Instant::now());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    pump(&mut view, Instant::now() + Duration::from_millis(400));
    if view.you.as_ref().is_some_and(|you| !you.shaped) {
        let appearance = view
            .you
            .as_ref()
            .map(|you| you.appearance)
            .unwrap_or_default();
        let _ = cmds.send(Cmd::Appear {
            appearance,
            done: true,
        });
        pump(&mut view, Instant::now() + Duration::from_millis(400));
    }
    for key in &plan.settings {
        let _ = cmds.send(Cmd::Setting {
            key: *key,
            on: true,
        });
    }
    view.chat.hidden.clone_from(&plan.hidden);
    for text in &plan.says {
        let _ = cmds.send(Cmd::Say { text: text.clone() });
        pump(&mut view, Instant::now() + Duration::from_millis(700));
    }
    for slot in &plan.uses {
        let _ = cmds.send(Cmd::Use { slot: *slot });
        pump(&mut view, Instant::now() + Duration::from_millis(700));
    }
    for slot in &plan.drops {
        let _ = cmds.send(Cmd::Drop { slot: *slot });
        pump(&mut view, Instant::now() + Duration::from_millis(700));
    }
    if let Some(npc) = plan.talk {
        let _ = cmds.send(Cmd::Talk { npc });
        let until = Instant::now() + Duration::from_secs(8);
        while Instant::now() < until
            && view
                .you
                .as_ref()
                .is_none_or(|you| you.dialogue.as_ref().is_none_or(|talk| talk.npc != npc))
        {
            pump(&mut view, Instant::now() + Duration::from_millis(100));
        }
        pump(&mut view, Instant::now() + Duration::from_millis(300));
    }
    for option in &plan.choose {
        let _ = cmds.send(Cmd::Choose { option: *option });
        pump(&mut view, Instant::now() + Duration::from_millis(1300));
    }
    pump(&mut view, Instant::now() + plan.wait);
    let size = FrameSize {
        width: plan.screen_w / plan.scale,
        height: plan.screen_h / plan.scale,
        scale: plan.scale,
        screen_w: plan.screen_w,
        screen_h: plan.screen_h,
    };
    let now = Instant::now();
    view.settle_destination(now);
    view.journal_scroll = plan.scroll;
    view.bank_desk.scroll = plan.scroll;
    let time_secs = plan
        .time
        .unwrap_or_else(|| now.saturating_duration_since(epoch).as_secs_f32());
    if plan.bench > 0 {
        run_bench(
            plan.bench,
            BenchScene {
                size,
                camera: plan.camera,
                sheet: plan.sheet,
                now,
                time_secs,
                view: &mut view,
            },
        );
    }
    let mut frame = vec![BG; (size.width * size.height) as usize];
    let mut scene = SceneBuffer::new();
    scene.scale = scene_scale(size);
    let menu = plan.menu.zip(view.you.as_ref()).map(|(slot, you)| {
        let bag = bag_chrome(&layout(size.width, size.height));
        let cell = bag_cell(bag.grid_x, bag.grid_y, slot);
        open_menu(
            bag_menu(you, slot),
            (cell.x + cell.w / 2, cell.y + cell.h / 2),
            size.width,
            size.height,
        )
    });
    let menu = menu.or_else(|| {
        let (x, y) = plan.tile_menu?;
        let middle = (size.width as i32 / 2, size.height as i32 / 2);
        Some(open_menu(
            tile_menu(&view, x, y, now),
            middle,
            size.width,
            size.height,
        ))
    });
    let cursor = plan.cursor.map(|(x, y)| PhysicalPosition::new(x, y));
    let hud = Hud {
        say: &plan.typed,
        cursor,
        sheet: plan.sheet,
        menu: menu.as_ref(),
        world_map: plan.world_map,
        start: desk.as_ref(),
        ..Hud::default()
    };
    let mut canvas = Canvas {
        buffer: &mut frame,
        width: size.width,
        height: size.height,
    };
    paint(
        &mut canvas,
        &mut scene,
        &mut view,
        &plan.camera,
        hud,
        now,
        time_secs,
    );
    let mut screen = vec![0u32; (size.screen_w * size.screen_h) as usize];
    if scene.live {
        let layout = layout(size.width, size.height);
        composite(&frame, size, Some((&scene, &layout)), &mut screen);
    } else {
        upscale(&frame, size, &mut screen);
    }
    flush_text(&mut screen, size);
    if let Err(err) = std::fs::write(
        &plan.path,
        encode_png(&screen, size.screen_w, size.screen_h),
    ) {
        eprintln!("cannot write {}: {err}", plan.path);
        std::process::exit(1);
    }
    println!("{}", view.status);
}

pub(crate) fn encode_png(pixels: &[u32], width: u32, height: u32) -> Vec<u8> {
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = !0u32;
        for &byte in bytes {
            crc ^= byte as u32;
            for _ in 0..8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let crc = crc32(&out[start..]);
        out.extend_from_slice(&crc.to_be_bytes());
    }
    let mut raw = Vec::with_capacity((width * 3 + 1) as usize * height as usize);
    for row in pixels.chunks(width as usize) {
        raw.push(0);
        for &px in row {
            raw.extend_from_slice(&[(px >> 16) as u8, (px >> 8) as u8, px as u8]);
        }
    }
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, block) in blocks.iter().enumerate() {
        zlib.push((i + 1 == blocks.len()) as u8);
        let len = block.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + byte as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &zlib);
    chunk(&mut out, b"IEND", &[]);
    out
}
