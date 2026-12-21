use barrow_proto::folk::DoorView;
use barrow_proto::proto::SelfView;

use crate::camera::Camera;
use crate::hud::hover::HoverLabel;
use crate::hud::menus::{MenuAct, MenuRow};
use crate::hud::quest_marks::{giver, quest_mark, QuestMark};
use crate::layout::Viewport;
use crate::pick::ground_tile;
use crate::render::terrain::surface_at;
use crate::theme::{kind_color, DIM, INK};
use crate::view::View;

/// The middle of a door: it is set in the south wall of its tile.
fn door_face(door: &DoorView, height: f32) -> (f32, f32, f32) {
    let (x, y) = (door.x as f32 + 0.5, door.y as f32 + 1.0);
    (x, y, surface_at(x, y) + height)
}

/// Who a click at the mouse would knock for. With several people behind the
/// door it is the one with a quest mark, or else the first.
pub(crate) fn door_at<'a>(
    view: &'a View,
    camera: &Camera,
    focus: (f32, f32, f32),
    viewport: Viewport,
    mouse: (f32, f32),
) -> Option<&'a DoorView> {
    let mut best: Option<(f32, (i32, i32))> = None;
    for door in &view.doors {
        let Some(screen) = camera.project(door_face(door, 0.4), focus, viewport) else {
            continue;
        };
        let (dx, dy) = (screen.x - mouse.0, screen.y - mouse.1);
        let dist2 = dx * dx + dy * dy;
        let radius = (260.0 / screen.z.max(1.0)).clamp(16.0, 60.0);
        if dist2 <= radius * radius && best.is_none_or(|(near, _)| dist2 < near) {
            best = Some((dist2, (door.x, door.y)));
        }
    }
    let tile = best
        .map(|(_, tile)| tile)
        .or_else(|| ground_tile(camera, focus, viewport, mouse))?;
    let marked = view
        .you
        .as_ref()
        .and_then(|you| door_mark(you, &view.doors, tile))
        .map(|(npc, _)| npc);
    behind(&view.doors, tile).find(|door| marked.is_none_or(|npc| npc == door.npc))
}

fn behind(doors: &[DoorView], tile: (i32, i32)) -> impl Iterator<Item = &DoorView> {
    doors.iter().filter(move |door| (door.x, door.y) == tile)
}

/// The mark over a door, and whose it is. A quest to hand in comes first.
pub(crate) fn door_mark(
    you: &SelfView,
    doors: &[DoorView],
    tile: (i32, i32),
) -> Option<(u64, QuestMark)> {
    behind(doors, tile)
        .filter_map(|door| Some((door.npc, quest_mark(you, &giver(&door.kind, &door.name))?)))
        .min_by_key(|(_, mark)| *mark != QuestMark::TurnIn)
}

/// Each marked door once, with the spot on the ground its mark floats over.
pub(crate) fn door_marks(view: &View) -> Vec<((f32, f32, f32), QuestMark)> {
    let Some(you) = view.you.as_ref() else {
        return Vec::new();
    };
    let mut tiles: Vec<(i32, i32)> = view.doors.iter().map(|door| (door.x, door.y)).collect();
    tiles.sort_unstable();
    tiles.dedup();
    tiles
        .into_iter()
        .filter_map(|tile| {
            let (npc, mark) = door_mark(you, &view.doors, tile)?;
            let door = view.doors.iter().find(|door| door.npc == npc)?;
            Some((door_face(door, 0.0), mark))
        })
        .collect()
}

pub(crate) fn door_label(door: &DoorView) -> HoverLabel {
    HoverLabel {
        parts: vec![
            ("Knock for ".into(), INK),
            (door.name.clone(), kind_color(&door.kind)),
        ],
    }
}

pub(crate) fn door_rows(doors: &[DoorView], tile: (i32, i32)) -> Vec<MenuRow> {
    let knocks = behind(doors, tile).map(|door| MenuRow {
        parts: door_label(door).parts,
        act: MenuAct::Talk(door.npc),
    });
    let looks = behind(doors, tile).map(|door| MenuRow {
        parts: vec![
            ("Examine ".into(), DIM),
            (format!("{}'s door", door.name), kind_color(&door.kind)),
        ],
        act: MenuAct::Examine(if door.lit {
            format!("{} is in, with a lamp lit.", door.name)
        } else {
            format!("{} is asleep inside.", door.name)
        }),
    });
    knocks.chain(looks).collect()
}
