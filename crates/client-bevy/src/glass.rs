//! The interface: the same panels, clicks and keys as the software client's,
//! painted by `barrow-client` and laid over the scene like a sheet of glass.

use std::time::Instant;

use barrow_client::overlay::{
    self, MouseScrollDelta, NamedKey, Overlay, PhysicalPosition, Picture,
};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::input::gestures::{PinchGesture, RotationGesture};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
use bevy::input::InputSystems;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::{ComputeTaskPool, ParallelSlice};
use bevy::window::{CursorMoved, WindowFocused, WindowOccluded};

use crate::valley::Listen;

/// The side of a pane, in screen pixels. Only panes that changed are sent to
/// the graphics card.
const PANE: usize = 256;

/// Not `Send`: it belongs to the main thread, as its text and icons do.
pub(crate) struct Glass(pub(crate) Overlay);

#[derive(Component)]
struct Pane(Handle<Image>);

/// The panes across the window, and what they last showed.
#[derive(Resource, Default)]
struct Glazing {
    size: (u32, u32),
    shown: Vec<u32>,
    squares: Vec<Square>,
    panes: Vec<Entity>,
}

pub(crate) fn glass_plugin(app: &mut App) {
    app.init_resource::<Glazing>()
        .add_systems(
            PreUpdate,
            (fit, touch)
                .chain()
                .after(InputSystems)
                .before(Listen)
                .run_if(any_with_component::<Window>),
        )
        .add_systems(
            PostUpdate,
            (glaze, paint, entitle)
                .chain()
                .before(bevy::ui::UiSystems::Prepare),
        );
}

/// The moment this frame stands for.
pub(crate) fn moment(time: &Time<Real>) -> Instant {
    time.last_update().unwrap_or_else(Instant::now)
}

fn fit(mut glass: NonSendMut<Glass>, windows: Query<&Window>) {
    if let Ok(window) = windows.single() {
        glass.0.resize(
            window.physical_width(),
            window.physical_height(),
            f64::from(window.scale_factor()),
        );
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Touches<'w, 's> {
    moves: MessageReader<'w, 's, CursorMoved>,
    buttons: MessageReader<'w, 's, MouseButtonInput>,
    wheels: MessageReader<'w, 's, MouseWheel>,
    pinches: MessageReader<'w, 's, PinchGesture>,
    turns: MessageReader<'w, 's, RotationGesture>,
    keys: MessageReader<'w, 's, KeyboardInput>,
    focus: MessageReader<'w, 's, WindowFocused>,
    covers: MessageReader<'w, 's, WindowOccluded>,
}

fn touch(
    mut glass: NonSendMut<Glass>,
    mut touches: Touches,
    held: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window>,
) {
    let glass = &mut glass.0;
    let density = windows
        .single()
        .map_or(1.0, |window| f64::from(window.scale_factor()));
    for moved in touches.moves.read() {
        let place = moved.position.as_dvec2() * density;
        glass.point(place.x, place.y);
    }
    let any = |keys: [KeyCode; 4]| held.any_pressed(keys);
    let command = any([
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
    ]);
    let shift = held.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    glass.hold(command, shift);
    for click in touches.buttons.read() {
        let button = match click.button {
            MouseButton::Left => overlay::MouseButton::Left,
            MouseButton::Right => overlay::MouseButton::Right,
            MouseButton::Middle => overlay::MouseButton::Middle,
            _ => continue,
        };
        glass.press(button, click.state.is_pressed());
    }
    for wheel in touches.wheels.read() {
        glass.wheel(match wheel.unit {
            MouseScrollUnit::Line => MouseScrollDelta::LineDelta(wheel.x, wheel.y),
            MouseScrollUnit::Pixel => MouseScrollDelta::PixelDelta(PhysicalPosition::new(
                f64::from(wheel.x),
                f64::from(wheel.y),
            )),
        });
    }
    for pinch in touches.pinches.read() {
        glass.pinch(f64::from(pinch.0));
    }
    for turn in touches.turns.read() {
        glass.rotate(turn.0);
    }
    for press in touches.keys.read() {
        if let Some(key) = key(&press.logical_key) {
            glass.key(&key, press.state.is_pressed(), press.repeat);
        }
    }
    for change in touches.focus.read() {
        if !change.focused {
            glass.lose_focus();
        }
    }
    for cover in touches.covers.read() {
        glass.hide(cover.occluded);
    }
}

/// The keys the interface knows.
fn key(key: &Key) -> Option<overlay::Key> {
    let named = match key {
        Key::Character(text) => return Some(overlay::Key::Character(text.as_str().into())),
        Key::Space => NamedKey::Space,
        Key::Enter => NamedKey::Enter,
        Key::Tab => NamedKey::Tab,
        Key::Escape => NamedKey::Escape,
        Key::Backspace => NamedKey::Backspace,
        Key::ArrowLeft => NamedKey::ArrowLeft,
        Key::ArrowRight => NamedKey::ArrowRight,
        Key::ArrowUp => NamedKey::ArrowUp,
        Key::ArrowDown => NamedKey::ArrowDown,
        _ => return None,
    };
    Some(overlay::Key::Named(named))
}

fn entitle(glass: NonSend<Glass>, mut windows: Query<&mut Window>) {
    if let Ok(mut window) = windows.single_mut() {
        let title = glass.0.title();
        if window.title != title {
            window.title = title;
        }
    }
}

/// Cuts new panes when the window takes another size.
fn glaze(
    mut commands: Commands,
    glass: NonSend<Glass>,
    mut images: ResMut<Assets<Image>>,
    mut glazing: ResMut<Glazing>,
    windows: Query<&Window>,
) {
    let size = glass.0.size();
    if glazing.size == size || size.0 == 0 || size.1 == 0 {
        return;
    }
    for entity in glazing.panes.drain(..) {
        commands.entity(entity).despawn();
    }
    let density = windows.single().map_or(1.0, Window::scale_factor);
    glazing.size = size;
    glazing.shown = vec![!0; size.0 as usize * size.1 as usize];
    glazing.squares = cut(size).collect();
    glazing.panes = glazing
        .squares
        .iter()
        .map(|&square| commands.spawn(pane(square, density, &mut images)).id())
        .collect();
}

fn paint(
    mut glass: NonSendMut<Glass>,
    mut images: ResMut<Assets<Image>>,
    mut panes: Query<(&Pane, &mut Visibility)>,
    mut glazing: ResMut<Glazing>,
    time: Res<Time<Real>>,
) {
    let picture = glass.0.paint(moment(&time));
    let Glazing {
        size,
        shown,
        squares,
        panes: order,
    } = &mut *glazing;
    if *size != (picture.width, picture.height) {
        return;
    }
    let old = &*shown;
    let news = squares.par_splat_map(ComputeTaskPool::get(), None, |_, squares| {
        let news = squares.iter().map(|square| square.redraw(&picture, old));
        news.collect::<Vec<_>>()
    });
    let squares = squares.iter().zip(order.iter());
    for ((square, &entity), news) in squares.zip(news.into_iter().flatten()) {
        let Some(bytes) = news else { continue };
        let Ok((pane, mut seen)) = panes.get_mut(entity) else {
            continue;
        };
        square.keep(&picture, shown);
        seen.set_if_neq(if bytes.is_empty() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        if let Some(mut image) = images.get_mut(&pane.0).filter(|_| !bytes.is_empty()) {
            image.data = Some(bytes);
        }
    }
}

/// One pane's place in the picture, in screen pixels.
#[derive(Clone, Copy)]
struct Square {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}

fn cut((width, height): (u32, u32)) -> impl Iterator<Item = Square> {
    let (width, height) = (width as usize, height as usize);
    (0..height).step_by(PANE).flat_map(move |y| {
        (0..width).step_by(PANE).map(move |x| Square {
            x,
            y,
            w: PANE.min(width - x),
            h: PANE.min(height - y),
        })
    })
}

impl Square {
    fn rows(self, width: u32) -> impl Iterator<Item = std::ops::Range<usize>> {
        (self.y..self.y + self.h).map(move |y| {
            let start = y * width as usize + self.x;
            start..start + self.w
        })
    }

    /// The pane's pixels if any have changed, or nothing at all in them if it
    /// is clear all over.
    fn redraw(self, picture: &Picture, old: &[u32]) -> Option<Vec<u8>> {
        let rows = || self.rows(picture.width);
        if rows().all(|row| picture.pixels[row.clone()] == old[row]) {
            return None;
        }
        let mut pixels = rows().flat_map(|row| &picture.pixels[row]);
        if pixels.all(|pixel| pixel >> 24 == 0xff) {
            return Some(Vec::new());
        }
        let mut bytes = Vec::with_capacity(self.w * self.h * 4);
        for row in rows() {
            for &pixel in &picture.pixels[row] {
                bytes.extend_from_slice(&unweigh(pixel).to_le_bytes());
            }
        }
        Some(bytes)
    }

    fn keep(self, picture: &Picture, old: &mut [u32]) {
        for row in self.rows(picture.width) {
            old[row.clone()].copy_from_slice(&picture.pixels[row]);
        }
    }
}

/// A pixel whose top byte says how clear it is, as one whose top byte says
/// how solid it is, with its colour back at full weight.
fn unweigh(pixel: u32) -> u32 {
    let solid = 255 - (pixel >> 24);
    match solid {
        255 => pixel | 0xff00_0000,
        0 => 0,
        _ => {
            let whole = |shift: u32| (((pixel >> shift) & 0xff) * 255 / solid).min(255) << shift;
            solid << 24 | whole(16) | whole(8) | whole(0)
        }
    }
}

fn pane(rect: Square, density: f32, images: &mut Assets<Image>) -> impl Bundle {
    let mut image = Image::new(
        Extent3d {
            width: rect.w as u32,
            height: rect.h as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        vec![0; rect.w * rect.h * 4],
        TextureFormat::Bgra8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::nearest();
    let image = images.add(image);
    let place = |pixels: usize| px(pixels as f32 / density);
    (
        Pane(image.clone()),
        ImageNode::new(image),
        Node {
            position_type: PositionType::Absolute,
            left: place(rect.x),
            top: place(rect.y),
            width: place(rect.w),
            height: place(rect.h),
            ..default()
        },
        Visibility::Hidden,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_solid_pixel_keeps_its_colour_and_a_thin_one_gets_it_back() {
        assert_eq!(unweigh(0x00_12_34_56), 0xff_12_34_56);
        assert_eq!(unweigh(0xff_00_00_00), 0);
        assert_eq!(unweigh(0x7f_40_20_10), 0x80_7f_3f_1f);
    }

    #[test]
    fn panes_cover_the_window_once() {
        let mut hits = vec![0; 700 * 300];
        for rect in cut((700, 300)) {
            rect.rows(700).flatten().for_each(|at| hits[at] += 1);
        }
        assert!(hits.iter().all(|&count| count == 1));
    }

    #[test]
    fn a_pane_is_sent_only_when_it_changes() {
        let size = (300, 300);
        let count = 300 * 300;
        let mut old = vec![!0; count];
        let mut pixels = vec![0xff00_0000; count];
        let sent = |pixels: &[u32], old: &[u32]| {
            let picture = Picture {
                pixels,
                width: size.0,
                height: size.1,
                scene: true,
            };
            let news = cut(size).map(|rect| rect.redraw(&picture, old));
            news.map(|news| news.map(|bytes| bytes.len()))
                .collect::<Vec<_>>()
        };
        assert_eq!(sent(&pixels, &old), [Some(0); 4]);
        old.copy_from_slice(&pixels);
        assert_eq!(sent(&pixels, &old), [None; 4]);
        pixels[299] = 0x00ff_ffff;
        assert_eq!(sent(&pixels, &old), [None, Some(44 * 256 * 4), None, None]);
    }
}
