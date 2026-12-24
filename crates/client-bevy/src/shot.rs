//! A picture of the live game, taken with no window.

use std::time::{Duration, Instant};

use barrow_proto::proto::ClientMsg;
use bevy::camera::ShadowLodOrigin;
use bevy::prelude::*;

use crate::eye::{lens, Eye};
use crate::models::Library;
use crate::stage;
use crate::studio::Studio;
use crate::town::Props;
use crate::valley::Valley;
use crate::wire::Wire;

/// Something for the player to do before the picture.
enum Step {
    Send(ClientMsg),
    Wait(Duration),
}

pub(crate) struct ShotPlan {
    path: String,
    size: (u32, u32),
    steps: Vec<Step>,
    eye: Eye,
    frames: usize,
}

pub(crate) fn shot_plan(args: &[String]) -> Option<ShotPlan> {
    let mut plan = ShotPlan {
        path: String::new(),
        size: (1600, 1000),
        steps: Vec::new(),
        eye: Eye::default(),
        frames: 0,
    };
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let mut value = || args.next().map(String::as_str).unwrap_or_default();
        match flag.as_str() {
            "--shot" => plan.path = value().into(),
            "--size" => {
                let size = value().split_once('x');
                let size = size.and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
                plan.size = size.unwrap_or(plan.size);
            }
            "--say" => {
                let text = value().into();
                plan.steps.push(Step::Send(ClientMsg::Say { text }));
            }
            "--use" => plan.order(value(), |slot| ClientMsg::Use { slot }),
            "--talk" => plan.order(value(), |npc| ClientMsg::Talk { npc }),
            "--attack" => plan.order(value(), |npc| ClientMsg::Attack { npc }),
            "--choose" => plan.order(value(), |option| ClientMsg::Choose { option }),
            "--walk" => {
                let place = value().split_once(',');
                let place = place.and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
                if let Some((x, y)) = place {
                    plan.steps.push(Step::Send(ClientMsg::Walk { x, y }));
                }
            }
            "--wait" => {
                let ms = value().parse().unwrap_or(1000);
                plan.steps.push(Step::Wait(Duration::from_millis(ms)));
            }
            "--yaw" => plan.eye.yaw = value().parse().unwrap_or(plan.eye.yaw),
            "--pitch" => plan.eye.pitch = value().parse().unwrap_or(plan.eye.pitch),
            "--distance" => plan.eye.distance = value().parse().unwrap_or(plan.eye.distance),
            "--bench" => plan.frames = value().parse().unwrap_or(0),
            _ => {}
        }
    }
    (!plan.path.is_empty()).then_some(plan)
}

impl ShotPlan {
    fn order<T: std::str::FromStr>(&mut self, value: &str, make: impl Fn(T) -> ClientMsg) {
        if let Ok(value) = value.parse() {
            self.steps.push(Step::Send(make(value)));
        }
    }
}

/// Times frames end to end. A frame is drawn while the next is prepared, so
/// the mean over them all is the honest number, and one frame alone is not.
fn time_frames(studio: &mut Studio, frames: usize, turn: f32) -> String {
    let start = Instant::now();
    let mut times: Vec<f32> = (0..frames)
        .map(|_| {
            studio.world().resource_mut::<Eye>().yaw += turn;
            let start = Instant::now();
            studio.step();
            start.elapsed().as_secs_f32() * 1000.0
        })
        .collect();
    let mean = start.elapsed().as_secs_f32() * 1000.0 / frames as f32;
    times.sort_by(f32::total_cmp);
    let at = |share: f32| times[((frames - 1) as f32 * share) as usize];
    format!(
        "mean {mean:.2}  median {:.2}  p95 {:.2} ms",
        at(0.5),
        at(0.95)
    )
}

/// Plays the steps in order and saves the picture. The game must already be
/// built into the studio.
pub(crate) fn take_shot(plan: ShotPlan, build: impl FnOnce(&mut App)) -> Result<(), String> {
    let mut studio = Studio::open(plan.size, build);
    let target = studio.target();
    let world = studio.world();
    world.insert_resource(plan.eye);
    world.spawn((
        Camera3d::default(),
        IsDefaultUiCamera,
        ShadowLodOrigin,
        stage::TONES,
        stage::haze(),
        target,
        lens(),
    ));
    let joined = studio.run_until(|world| {
        let valley = world.resource::<Valley>();
        let known = valley.you.is_some()
            && world.resource::<Library>().complete()
            && world.resource::<Props>().complete();
        known || valley.lost.is_some()
    });
    if let Some(why) = studio.world().resource::<Valley>().lost.clone() {
        return Err(why);
    }
    if !joined {
        return Err("The game did not start in time.".into());
    }
    for step in plan.steps {
        match step {
            Step::Send(message) => {
                studio.world().resource::<Wire>().send(message);
                studio.run_for(Duration::from_millis(60));
            }
            Step::Wait(time) => studio.run_for(time),
        }
    }
    studio.run_for(Duration::from_millis(700));
    if plan.frames > 0 {
        for (label, turn) in [("still", 0.0), ("turning", 0.01)] {
            println!("{label:8} {}", time_frames(&mut studio, plan.frames, turn));
        }
    }
    if studio.save(&plan.path) {
        Ok(())
    } else {
        Err(format!("Could not write {}.", plan.path))
    }
}
