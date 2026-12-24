//! A picture of the live game, taken with no window.

use std::time::{Duration, Instant};

use barrow_proto::proto::Recipe;
use bevy::camera::ShadowLodOrigin;
use bevy::prelude::*;
use winit::event::MouseButton;
use winit::keyboard::{Key, NamedKey};

use crate::net::Cmd;
use crate::overlay::Overlay;
use crate::scene::eye::lens;
use crate::scene::glass::Glass;
use crate::scene::models::Library;
use crate::scene::stage;
use crate::scene::studio::Studio;
use crate::scene::town::Props;
use crate::scene::valley::Valley;

/// Something to do before the picture is taken.
enum Step {
    Send(Cmd),
    Wait(Duration),
    Open(String),
    Point(f64, f64),
    Click(MouseButton),
    Key(String),
}

pub(crate) struct ShotPlan {
    path: String,
    size: (u32, u32),
    density: f64,
    steps: Vec<Step>,
    turn: [Option<f32>; 3],
    /// Leave a new player on the screen where they choose their looks.
    unshaped: bool,
    frames: usize,
}

fn pair<T: std::str::FromStr>(text: &str, between: char) -> Option<(T, T)> {
    let (a, b) = text.split_once(between)?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

pub(crate) fn shot_plan(args: &[String]) -> Option<ShotPlan> {
    let mut plan = ShotPlan {
        path: String::new(),
        size: (1600, 1000),
        density: 1.0,
        steps: Vec::new(),
        turn: [None; 3],
        unshaped: false,
        frames: 0,
    };
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let mut value = || args.next().map(String::as_str).unwrap_or_default();
        match flag.as_str() {
            "--shot" => plan.path = value().into(),
            "--size" => plan.size = pair(value(), 'x').unwrap_or(plan.size),
            "--scale" => plan.density = value().parse().unwrap_or(1.0),
            "--say" => plan.steps.push(Step::Send(Cmd::Say {
                text: value().into(),
            })),
            "--use" => plan.order(value(), |slot| Cmd::Use { slot }),
            "--drop" => plan.order(value(), |slot| Cmd::Drop { slot }),
            "--talk" => plan.order(value(), |npc| Cmd::Talk { npc }),
            "--attack" => plan.order(value(), |npc| Cmd::Attack { npc }),
            "--choose" => plan.order(value(), |option| Cmd::Choose { option }),
            "--fire" => plan.steps.push(Step::Send(Cmd::Make {
                recipe: Recipe::Fire,
                tier: 0,
            })),
            "--walk" => {
                if let Some((x, y)) = pair(value(), ',') {
                    plan.steps.push(Step::Send(Cmd::Walk { x, y }));
                }
            }
            "--wait" => {
                let ms = value().parse().unwrap_or(1000);
                plan.steps.push(Step::Wait(Duration::from_millis(ms)));
            }
            "--sheet" => plan.steps.push(Step::Open(value().into())),
            "--map" => plan.steps.push(Step::Open("map".into())),
            "--key" => plan.steps.push(Step::Key(value().into())),
            "--cursor" => plan.reach(value(), None),
            "--click" => plan.reach(value(), Some(MouseButton::Left)),
            "--right-click" => plan.reach(value(), Some(MouseButton::Right)),
            "--unshaped" => plan.unshaped = true,
            "--yaw" => plan.turn[0] = value().parse().ok(),
            "--pitch" => plan.turn[1] = value().parse().ok(),
            "--distance" => plan.turn[2] = value().parse().ok(),
            "--bench" => plan.frames = value().parse().unwrap_or(0),
            _ => {}
        }
    }
    (!plan.path.is_empty()).then_some(plan)
}

impl ShotPlan {
    fn order<T: std::str::FromStr>(&mut self, value: &str, make: impl Fn(T) -> Cmd) {
        if let Ok(value) = value.parse() {
            self.steps.push(Step::Send(make(value)));
        }
    }

    /// Moves the pointer, and clicks there if asked to.
    fn reach(&mut self, place: &str, button: Option<MouseButton>) {
        if let Some((x, y)) = pair(place, ',') {
            self.steps.push(Step::Point(x, y));
            self.steps.extend(button.map(Step::Click));
        }
    }
}

/// Times frames end to end. A frame is drawn while the next is prepared, so
/// the mean over them all is the honest number, and one frame alone is not.
fn time_frames(studio: &mut Studio, frames: usize, turn: f32) -> String {
    let start = Instant::now();
    let mut times: Vec<f32> = (0..frames)
        .map(|_| {
            glass(studio).turn_by(turn);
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

fn glass(studio: &mut Studio) -> &mut Overlay {
    &mut studio.world().non_send_mut::<Glass>().into_inner().0
}

fn press(glass: &mut Overlay, name: &str) {
    let named = match name {
        "enter" => Some(NamedKey::Enter),
        "escape" => Some(NamedKey::Escape),
        "tab" => Some(NamedKey::Tab),
        _ => None,
    };
    if let Some(key) = named {
        glass.key(&Key::Named(key), true, false);
        return;
    }
    for letter in name.chars() {
        let key = match letter {
            ' ' => Key::Named(NamedKey::Space),
            letter => Key::Character(letter.to_string().as_str().into()),
        };
        glass.key(&key, true, false);
    }
}

/// Plays the steps in order and saves the picture. The game must already be
/// built into the studio.
pub(crate) fn take_shot(plan: ShotPlan, build: impl FnOnce(&mut App)) -> Result<(), String> {
    let mut studio = Studio::open(plan.size, build);
    let target = studio.target();
    let [yaw, pitch, distance] = plan.turn;
    glass(&mut studio).resize(plan.size.0, plan.size.1, plan.density);
    glass(&mut studio).turn_to(yaw, pitch, distance);
    studio.world().spawn((
        Camera3d::default(),
        IsDefaultUiCamera,
        ShadowLodOrigin,
        stage::TONES,
        stage::haze(),
        target,
        lens(1.0),
    ));
    let joined = studio.run_until(|world| {
        let ready = world.resource::<Valley>().known
            && world.resource::<Library>().complete()
            && world.resource::<Props>().complete();
        ready || world.non_send::<Glass>().0.refused().is_some()
    });
    if let Some(why) = glass(&mut studio).refused() {
        return Err(why.into());
    }
    if !joined {
        return Err("The game did not start in time.".into());
    }
    if !plan.unshaped {
        glass(&mut studio).accept_looks();
        studio.run_for(Duration::from_millis(100));
    }
    for step in plan.steps {
        match step {
            Step::Send(cmd) => glass(&mut studio).send(cmd),
            Step::Wait(time) => studio.run_for(time),
            Step::Open(name) => glass(&mut studio).open(&name),
            Step::Point(x, y) => glass(&mut studio).point(x, y),
            Step::Click(button) => {
                glass(&mut studio).press(button, true);
                glass(&mut studio).press(button, false);
            }
            Step::Key(name) => press(glass(&mut studio), &name),
        }
        studio.run_for(Duration::from_millis(60));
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
