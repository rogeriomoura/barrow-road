//! Walking with the arrow keys. It asks for the same walk a click on the
//! ground does, one or two open tiles ahead, so the server needs no new rule.

use crate::app::HeldArrows;
use crate::camera::Camera;
use crate::view::View;

type Tile = (i32, i32);

/// Ticks without a step before the same walk is asked for again.
const STALL_TICKS: u64 = 3;

struct Leg {
    from: Tile,
    heading: Tile,
    step: Tile,
    goal: Tile,
    tick: u64,
}

#[derive(Default)]
pub(crate) struct KeyWalk {
    leg: Option<Leg>,
    yielded: Option<HeldArrows>,
}

impl KeyWalk {
    /// The mouse gave another order: keys held now stay idle until they change.
    pub(crate) fn yield_to_mouse(&mut self, arrows: HeldArrows) {
        self.leg = None;
        self.yielded = Some(arrows);
    }

    /// Stops asking, and leaves whatever walk is under way alone.
    pub(crate) fn forget(&mut self) {
        self.leg = None;
    }

    /// The tile to walk to now, if a new walk is needed. One tile on the first
    /// press, so a tap is one step; two while held, so the walk has no gaps.
    pub(crate) fn steer(
        &mut self,
        view: &View,
        camera: &Camera,
        arrows: HeldArrows,
    ) -> Option<Tile> {
        if self.yielded.is_some_and(|held| held == arrows) {
            return None;
        }
        self.yielded = None;
        let you = view.you.as_ref()?;
        let from = (you.x, you.y);
        let Some(heading) = heading(camera, arrows) else {
            let leg = self.leg.take()?;
            let next = add(from, leg.step);
            return (from != leg.goal && next != leg.goal && open(view, from, leg.step))
                .then_some(next);
        };
        if let Some(leg) = &self.leg {
            let stalled = view.server_tick >= leg.tick + STALL_TICKS;
            if leg.from == from && leg.heading == heading && !stalled {
                return None;
            }
        }
        let Some(step) = ways(heading)
            .into_iter()
            .find(|step| open(view, from, *step))
        else {
            self.leg = None;
            return None;
        };
        let next = add(from, step);
        let goal = if self.leg.is_some() && open(view, next, step) {
            add(next, step)
        } else {
            next
        };
        self.leg = Some(Leg {
            from,
            heading,
            step,
            goal,
            tick: view.server_tick,
        });
        Some(goal)
    }
}

fn add(tile: Tile, step: Tile) -> Tile {
    (tile.0 + step.0, tile.1 + step.1)
}

/// The held arrows as one of the eight steps on the ground, as the camera
/// sees them.
pub(crate) fn heading(camera: &Camera, arrows: HeldArrows) -> Option<Tile> {
    let side = (arrows.right as i32 - arrows.left as i32) as f32;
    let ahead = (arrows.up as i32 - arrows.down as i32) as f32;
    if side == 0.0 && ahead == 0.0 {
        return None;
    }
    let (_, right, _, forward) = camera.axes((0.0, 0.0, 0.0));
    let depth = forward.0.hypot(forward.1);
    let x = right.0 * side + forward.0 / depth * ahead;
    let y = right.1 * side + forward.1 / depth * ahead;
    let eighth = std::f32::consts::FRAC_PI_4;
    let snapped = (y.atan2(x) / eighth).round() * eighth;
    Some((snapped.cos().round() as i32, snapped.sin().round() as i32))
}

/// The heading, then for a slanted one its two straight parts, which slides
/// along a wall.
fn ways((dx, dy): Tile) -> Vec<Tile> {
    if dx != 0 && dy != 0 {
        vec![(dx, dy), (dx, 0), (0, dy)]
    } else {
        vec![(dx, dy)]
    }
}

/// The server's rule for one step: no walls, and no cutting a corner.
fn open(view: &View, (x, y): Tile, (dx, dy): Tile) -> bool {
    !view.wall_at(x + dx, y + dy) && !view.wall_at(x + dx, y) && !view.wall_at(x, y + dy)
}
