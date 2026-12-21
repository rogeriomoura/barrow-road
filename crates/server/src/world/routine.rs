//! Walks people through their schedules, one tick at a time.

use std::collections::VecDeque;

use crate::map;

use crate::world::dialogue::TALK_RANGE;
use crate::world::movement::STEP_DIRS;
use crate::world::schedule::{day_roll, schedule_of, Plan, Post, Schedule};
use crate::world::{Intent, World};

const PAUSE_TICKS: u32 = 4;

/// Someone with a schedule, and how far along it they are.
pub(crate) struct Routine {
    pub(crate) schedule: &'static Schedule,
    pub(crate) plan: Option<Plan>,
    /// At the block's place, and going about their business there.
    pub(crate) arrived: bool,
    path: VecDeque<(i32, i32)>,
    wait: u32,
    beat: usize,
}

impl Routine {
    pub(crate) fn of(who: u64) -> Option<Self> {
        schedule_of(who).map(|schedule| Self {
            schedule,
            plan: None,
            arrived: false,
            path: VecDeque::new(),
            wait: 0,
            beat: 0,
        })
    }
}

impl World {
    /// Puts everyone with a schedule where this hour has them, for a server
    /// that has just started or a clock that has just been moved.
    pub(crate) fn settle(&mut self) {
        for index in 0..self.npcs.len() {
            let Some(plan) = self.plan_for(index) else {
                continue;
            };
            let (tile, beat) = self.station(index, plan);
            let npc = &mut self.npcs[index];
            (npc.x, npc.y) = tile;
            npc.wander = None;
            npc.wander_wait = 0;
            if let Some(routine) = &mut npc.routine {
                routine.plan = Some(plan);
                routine.arrived = true;
                routine.path.clear();
                routine.wait = 0;
                routine.beat = beat;
            }
        }
    }

    fn plan_for(&self, index: usize) -> Option<Plan> {
        self.npcs[index]
            .routine
            .as_ref()
            .map(|routine| routine.schedule.plan(self.now))
    }

    /// The tile a block sends someone to, and for a beat which leg it is.
    fn station(&self, index: usize, plan: Plan) -> ((i32, i32), usize) {
        let npc = &self.npcs[index];
        let home = (npc.home_x, npc.home_y);
        let (day, block) = plan.key;
        match plan.post {
            Post::Usual => (home, 0),
            Post::Home => (
                npc.routine.as_ref().map_or(home, |routine| {
                    let (x, y) = routine.schedule.door;
                    (x, y + 1)
                }),
                0,
            ),
            Post::Near { at, reach } => {
                let ground = self.ground_near(at, reach);
                let pick = day_roll(npc.id, day, block as u64, ground.len() as u32);
                (ground[pick as usize], 0)
            }
            Post::Round(beat) => {
                let leg = day_roll(npc.id, day, block as u64, beat.len() as u32) as usize;
                (beat[leg], leg)
            }
        }
    }

    /// One tick in the life of someone with a schedule.
    pub(crate) fn follow_routine(&mut self, index: usize) {
        let id = self.npcs[index].id;
        if self.in_conversation(index) {
            return;
        }
        let Some(plan) = self.plan_for(index) else {
            return;
        };
        let was = self.npcs[index].routine.as_ref().and_then(|own| own.plan);
        if was != Some(plan) {
            self.start_block(index, plan, was);
        }
        let arrived = self.npcs[index]
            .routine
            .as_ref()
            .is_some_and(|own| own.arrived);
        if (!arrived || plan.post != Post::Usual) && self.hailed(id) {
            return;
        }
        if !arrived {
            if self.stride(index) {
                if let Some(routine) = &mut self.npcs[index].routine {
                    routine.arrived = true;
                }
            }
            return;
        }
        match plan.post {
            Post::Usual => self.npc_wander(index),
            Post::Home => {}
            Post::Near { at, reach } => self.potter(index, at, reach),
            Post::Round(beat) => self.walk_beat(index, beat),
        }
    }

    fn start_block(&mut self, index: usize, plan: Plan, was: Option<Plan>) {
        let stays = was.is_some_and(|was| was.post == plan.post);
        let (tile, beat) = self.station(index, plan);
        let route = if stays {
            None
        } else {
            self.path_to((self.npcs[index].x, self.npcs[index].y), tile)
        };
        let npc = &mut self.npcs[index];
        if let Some(routine) = &mut npc.routine {
            routine.plan = Some(plan);
            if !stays {
                npc.wander = None;
                npc.wander_wait = 0;
                routine.arrived = false;
                routine.beat = beat;
                routine.wait = 0;
                routine.path = VecDeque::from(route.unwrap_or_default());
            }
        }
    }

    /// Takes the next step of the way. True once there is no way left to go.
    fn stride(&mut self, index: usize) -> bool {
        let Some(routine) = &mut self.npcs[index].routine else {
            return true;
        };
        let Some(step) = routine.path.pop_front() else {
            return true;
        };
        if self.passable(step.0, step.1) {
            let npc = &mut self.npcs[index];
            (npc.x, npc.y) = step;
        } else if let Some(goal) = self.goal_of(index) {
            let at = (self.npcs[index].x, self.npcs[index].y);
            let way = self.path_to(at, goal).unwrap_or_default();
            if let Some(routine) = &mut self.npcs[index].routine {
                routine.path = VecDeque::from(way);
            }
        }
        self.npcs[index]
            .routine
            .as_ref()
            .is_none_or(|routine| routine.path.is_empty())
    }

    fn goal_of(&self, index: usize) -> Option<(i32, i32)> {
        self.npcs[index].routine.as_ref()?.path.back().copied()
    }

    /// Someone with nothing to do but stay near a place: a few steps, a rest.
    fn potter(&mut self, index: usize, at: (i32, i32), reach: i32) {
        if !self.rested(index) {
            return;
        }
        let ground = self.ground_near(at, reach);
        let goal = ground[self.idle_roll(index, 0, ground.len() as u32) as usize];
        self.head_for(index, goal);
    }

    fn walk_beat(&mut self, index: usize, beat: &[(i32, i32)]) {
        if !self.rested(index) {
            return;
        }
        let Some(routine) = &mut self.npcs[index].routine else {
            return;
        };
        routine.beat = (routine.beat + 1) % beat.len();
        let goal = beat[routine.beat];
        self.head_for(index, goal);
    }

    /// Walks out the current path, then stands a while. True when it is time
    /// to choose somewhere else.
    fn rested(&mut self, index: usize) -> bool {
        if self.goal_of(index).is_some() {
            self.stride(index);
            return false;
        }
        let Some(routine) = &mut self.npcs[index].routine else {
            return false;
        };
        if routine.wait > 0 {
            routine.wait -= 1;
            return false;
        }
        true
    }

    fn head_for(&mut self, index: usize, goal: (i32, i32)) {
        let at = (self.npcs[index].x, self.npcs[index].y);
        let wait = PAUSE_TICKS + self.idle_roll(index, 1, PAUSE_TICKS * 2);
        let way = self.path_to(at, goal).unwrap_or_default();
        if let Some(routine) = &mut self.npcs[index].routine {
            routine.path = VecDeque::from(way);
            routine.wait = wait;
        }
    }

    /// Small choices of the moment. They come from the tick and not from the
    /// world's own dice, which fights are rolled on.
    fn idle_roll(&self, index: usize, what: u64, n: u32) -> u32 {
        day_roll(self.npcs[index].id, self.now.day, self.tick * 2 + what, n)
    }

    /// Open tiles around a place that can be walked between without leaving
    /// its reach, so nobody goes round a wall to stand on the far side of it.
    pub(crate) fn ground_near(&self, at: (i32, i32), reach: i32) -> Vec<(i32, i32)> {
        let mut ground = vec![at];
        let mut next = 0;
        while next < ground.len() {
            let (x, y) = ground[next];
            next += 1;
            for (dx, dy) in &STEP_DIRS[..4] {
                let tile = (x + dx, y + dy);
                if map::chebyshev(tile, at) <= reach
                    && !ground.contains(&tile)
                    && self.passable(tile.0, tile.1)
                {
                    ground.push(tile);
                }
            }
        }
        ground
    }

    fn in_conversation(&self, index: usize) -> bool {
        let npc = &self.npcs[index];
        self.players.values().any(|player| {
            player.dialogue.as_ref().is_some_and(|talk| {
                talk.npc == npc.id
                    && map::chebyshev((player.x, player.y), (npc.x, npc.y)) <= TALK_RANGE
            })
        })
    }

    /// A walker is as quick as a player, so one who is being chased for a
    /// word stops and waits for it.
    fn hailed(&self, npc_id: u64) -> bool {
        let Some((_, _, at)) = self.npc_brief(npc_id) else {
            return false;
        };
        self.players.values().any(|player| {
            player.intent == Intent::Talk(npc_id) && map::in_view(player.x, player.y, at.0, at.1)
        })
    }
}
