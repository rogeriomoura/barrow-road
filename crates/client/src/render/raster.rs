use barrow_proto::proto::ResourceView;

use crate::bench::{note, Phase};
use crate::layout::{layout, FrameSize, Viewport};
use crate::math::{dot, sub, P3};
use crate::render::horizon::{Backdrop, Ridge, SkyTones, HAZE as HAZE_COLOR};
use crate::render::light::Light;
use crate::render::materials::{block_texel, cacheable, sample, tile_of, GroundCache};
use crate::render::painter::Facet;
use crate::theme::{mix_color, SUN};
use crate::view::View;

const SUN_DIR: P3 = (0.4212, 0.1605, 0.8926);
pub(crate) const UP: P3 = (0.0, 0.0, 1.0);
pub(crate) const MESH_CHUNK: usize = 32;
const SKY_HORIZON: u32 = HAZE_COLOR;
const HAZE: P3 = (
    ((HAZE_COLOR >> 16) & 0xff) as f32,
    ((HAZE_COLOR >> 8) & 0xff) as f32,
    (HAZE_COLOR & 0xff) as f32,
);
pub(crate) const SCENE_STRIP: usize = 16;
const SCENE_PIXEL_BUDGET: f32 = 4_000_000.0;
pub(crate) const WALL_TOP: f32 = 1.15;
pub(crate) const FULL_TURN: (f32, f32) =
    (-std::f32::consts::FRAC_PI_2, std::f32::consts::FRAC_PI_2);

#[derive(Clone, Copy)]
pub(crate) struct Vert {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) z: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Material {
    Grass,
    Meadow,
    Path,
    Earth,
    Cobble,
    Crypt,
    Field,
    Gravel,
    Ash,
    Planks,
    TownWall,
    Ashlar,
    BarrowWall,
    Rock,
    Moss,
    Plaster,
    Timber,
    Bark,
    Roof,
    Leaves(u8),
    Ore(u8),
    Glow(u32),
    /// Shaded like `Flat`, and like `Glow` it keeps its colour in the dark.
    Ember(u32),
    Water(u32),
    Flat(u32),
    Cloth(u32),
}

#[derive(Clone, Copy)]
pub(crate) struct Paint {
    pub(crate) material: Material,
    pub(crate) dim: bool,
    pub(crate) blend: f32,
}

impl Paint {
    pub(crate) fn of(material: Material) -> Self {
        Self {
            material,
            dim: false,
            blend: 0.0,
        }
    }

    pub(crate) fn dim(material: Material, dim: bool) -> Self {
        Self {
            material,
            dim,
            blend: 0.0,
        }
    }

    pub(crate) fn glaze(material: Material, blend: f32) -> Self {
        Self {
            material,
            dim: false,
            blend,
        }
    }
}

pub(crate) struct SceneBuffer {
    pub(crate) color: Vec<u32>,
    pub(crate) depth: Vec<f32>,
    pub(crate) width: usize,
    pub(crate) height: usize,
    pub(crate) scale: f32,
    pub(crate) live: bool,
    pub(crate) ground: GroundCache,
    pub(crate) base_color: Vec<u32>,
    pub(crate) base_depth: Vec<f32>,
    pub(crate) base_key: Option<StaticKey>,
    pub(crate) pending_key: Option<StaticKey>,
    pub(crate) dirty: Vec<bool>,
    pub(crate) mesh: Vec<Facet>,
    pub(crate) mesh_bounds: Vec<(P3, P3)>,
    pub(crate) mesh_key: Option<ShapeKey>,
    pub(crate) light: Light,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct StaticKey {
    pub(crate) lens: [f32; 15],
    pub(crate) size: (usize, usize),
    pub(crate) shape: ShapeKey,
}

/// What the static mesh is built from; the camera is not part of it.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ShapeKey {
    pub(crate) center: (i32, i32),
    pub(crate) radius: i32,
    pub(crate) map: (usize, usize),
    pub(crate) felled: u64,
}

impl StaticKey {
    pub(crate) fn of(lens: &Lens, scene: &SceneBuffer, view: &View, center: (i32, i32)) -> Self {
        let l = lens;
        Self {
            lens: [
                l.eye.0,
                l.eye.1,
                l.eye.2,
                l.right.0,
                l.right.1,
                l.right.2,
                l.up.0,
                l.up.1,
                l.up.2,
                l.forward.0,
                l.forward.1,
                l.forward.2,
                l.focal,
                l.cx,
                l.cy,
            ],
            size: (scene.width, scene.height),
            shape: ShapeKey {
                center,
                radius: view.view_radius,
                map: (view.tiles.as_ptr() as usize, view.tiles.len()),
                felled: felled_print(&view.resources),
            },
        }
    }
}

fn felled_print(nodes: &[ResourceView]) -> u64 {
    nodes
        .iter()
        .filter(|node| node.down)
        .fold(0xcbf2_9ce4_8422_2325u64, |hash, node| {
            let key = ((node.x as u64) << 32) ^ node.y as u64;
            (hash ^ key).wrapping_mul(0x0100_0000_01b3)
        })
}

pub(crate) enum Prefill<'a> {
    Sky(Sky),
    Copy(&'a [u32], &'a [f32]),
}

impl SceneBuffer {
    pub(crate) fn new() -> Self {
        Self {
            color: Vec::new(),
            depth: Vec::new(),
            width: 1,
            height: 1,
            scale: 1.0,
            live: false,
            ground: GroundCache::default(),
            base_color: Vec::new(),
            base_depth: Vec::new(),
            base_key: None,
            pending_key: None,
            dirty: Vec::new(),
            mesh: Vec::new(),
            mesh_bounds: Vec::new(),
            mesh_key: None,
            light: Light::default(),
        }
    }

    pub(crate) fn fit(&mut self, view_w: i32, view_h: i32) {
        self.width = ((view_w.max(1) as f32 * self.scale).round() as usize).max(1);
        self.height = ((view_h.max(1) as f32 * self.scale).round() as usize).max(1);
        let pixels = self.width * self.height;
        if self.color.len() < pixels {
            self.color.resize(pixels, SKY_HORIZON);
            self.depth.resize(pixels, f32::MAX);
        }
    }

    /// The picture to show: as lit at this hour, or as drawn by day.
    pub(crate) fn shown(&self) -> &[u32] {
        self.light.shown().unwrap_or(&self.color)
    }

    pub(crate) fn viewport(&self) -> Viewport {
        Viewport {
            x: 0.0,
            y: 0.0,
            w: self.width as f32,
            h: self.height as f32,
        }
    }
}

pub(crate) fn scene_scale(size: FrameSize) -> f32 {
    let layout = layout(size.width, size.height);
    let frame_pixels = layout.view_w.max(1) as f32 * layout.view_h.max(1) as f32;
    let fit = (SCENE_PIXEL_BUDGET / frame_pixels).sqrt();
    (size.scale as f32).min(fit).max(1.0)
}

fn worker_count() -> usize {
    static COUNT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *COUNT.get_or_init(|| {
        std::thread::available_parallelism()
            .map(|count| count.get())
            .unwrap_or(4)
            .clamp(1, 16)
    })
}

type Job = &'static (dyn Fn() + Sync);

struct Pool {
    workers: Vec<std::sync::mpsc::Sender<(Job, std::sync::mpsc::Sender<bool>)>>,
}

thread_local! {
    static IN_POOL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn pool() -> &'static std::sync::Mutex<Pool> {
    static POOL: std::sync::OnceLock<std::sync::Mutex<Pool>> = std::sync::OnceLock::new();
    POOL.get_or_init(|| {
        let workers = (1..worker_count())
            .map(|index| {
                let (tx, rx) = std::sync::mpsc::channel::<(Job, std::sync::mpsc::Sender<bool>)>();
                std::thread::Builder::new()
                    .name(format!("raster{index}"))
                    .spawn(move || {
                        IN_POOL.with(|flag| flag.set(true));
                        while let Ok((job, done)) = rx.recv() {
                            let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                            let _ = done.send(ok.is_ok());
                        }
                    })
                    .expect("spawn raster worker");
                tx
            })
            .collect();
        std::sync::Mutex::new(Pool { workers })
    })
}

/// Runs `work` over `items` on this thread and the long-lived raster workers,
/// so a frame does not spawn threads. Returns once every item is done.
pub(crate) fn run_parallel<T: Send>(items: Vec<T>, work: impl Fn(T) + Sync) {
    let threads = worker_count().min(items.len());
    if threads <= 1 || IN_POOL.with(|flag| flag.get()) {
        items.into_iter().for_each(work);
        return;
    }
    let slots: Vec<std::sync::Mutex<Option<T>>> = items
        .into_iter()
        .map(|item| std::sync::Mutex::new(Some(item)))
        .collect();
    let cursor = std::sync::atomic::AtomicUsize::new(0);
    let next = || {
        let index = cursor.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        slots.get(index)?.lock().ok()?.take()
    };
    let drain = || {
        while let Some(item) = next() {
            work(item);
        }
    };
    let job: &(dyn Fn() + Sync) = &drain;
    // SAFETY: the job borrows from this frame. It is only reachable through
    // the workers' channels, and every worker reports back on `done` before
    // this function returns, panics included, so no worker can call it later.
    let job: Job = unsafe { std::mem::transmute::<&(dyn Fn() + Sync), Job>(job) };
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    let sent = {
        let pool = pool()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        pool.workers
            .iter()
            .take(threads - 1)
            .filter(|worker| worker.send((job, done_tx.clone())).is_ok())
            .count()
    };
    drop(done_tx);
    let mine = std::panic::catch_unwind(std::panic::AssertUnwindSafe(drain));
    let mut ok = mine.is_ok();
    for _ in 0..sent {
        ok &= done_rx.recv().unwrap_or(false);
    }
    if let Err(panic) = mine {
        std::panic::resume_unwind(panic);
    }
    assert!(ok, "a raster worker panicked");
}

#[derive(Clone, Copy)]
pub(crate) struct Lens {
    pub(crate) eye: P3,
    pub(crate) right: P3,
    pub(crate) up: P3,
    pub(crate) forward: P3,
    pub(crate) focal: f32,
    pub(crate) cx: f32,
    pub(crate) cy: f32,
}

impl Lens {
    /// True when no triangle inside the box can reach a `width` x `height`
    /// screen: the box is wholly behind the near plane, or wholly in front
    /// of it and past one screen edge. Points that project past an edge form
    /// a half-space, so checking the eight corners covers the box; the
    /// margins absorb rounding.
    pub(crate) fn misses(&self, (low, high): (P3, P3), width: f32, height: f32) -> bool {
        let mut behind = true;
        let mut ahead = true;
        let mut sides = [true; 4];
        for i in 0..8 {
            let corner = (
                if i & 1 == 0 { low.0 } else { high.0 },
                if i & 2 == 0 { low.1 } else { high.1 },
                if i & 4 == 0 { low.2 } else { high.2 },
            );
            let rel = sub(corner, self.eye);
            let z = dot(rel, self.forward);
            behind &= z < 0.49;
            ahead &= z > 0.51;
            let scale = self.focal / z.max(0.51);
            let x = self.cx + dot(rel, self.right) * scale;
            let y = self.cy - dot(rel, self.up) * scale;
            sides[0] &= x < -2.0;
            sides[1] &= x > width + 2.0;
            sides[2] &= y < -2.0;
            sides[3] &= y > height + 2.0;
        }
        behind || (ahead && sides.iter().any(|&side| side))
    }

    pub(crate) fn project(&self, point: P3) -> Option<(f32, f32, f32)> {
        let rel = sub(point, self.eye);
        let z = dot(rel, self.forward);
        if z < 0.5 {
            return None;
        }
        let scale = self.focal / z;
        Some((
            self.cx + dot(rel, self.right) * scale,
            self.cy - dot(rel, self.up) * scale,
            z,
        ))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Corner {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) z: f32,
    pub(crate) world: P3,
    pub(crate) light: P3,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Plane {
    pub(crate) dx: f32,
    pub(crate) dy: f32,
    pub(crate) c: f32,
}

impl Plane {
    pub(crate) fn fit(a: &Corner, b: &Corner, c: &Corner, area: f32, f: [f32; 3]) -> Self {
        let dx = ((f[1] - f[0]) * (c.y - a.y) - (f[2] - f[0]) * (b.y - a.y)) / area;
        let dy = ((f[2] - f[0]) * (b.x - a.x) - (f[1] - f[0]) * (c.x - a.x)) / area;
        Self {
            dx,
            dy,
            c: f[0] - dx * a.x - dy * a.y,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Tri {
    pub(crate) x0: i32,
    pub(crate) x1: i32,
    pub(crate) y0: i32,
    pub(crate) y1: i32,
    pub(crate) near: f32,
    pub(crate) edges: [(f32, f32, f32); 3],
    pub(crate) z: Plane,
    pub(crate) world: [Plane; 3],
    pub(crate) light: [Plane; 3],
    pub(crate) paint: Paint,
    pub(crate) tile: Option<(i32, i32)>,
}

impl Tri {
    /// The first and last pixel this triangle covers on the row whose centre
    /// is `py`.
    #[inline]
    fn span(&self, py: f32) -> Option<(usize, usize)> {
        let mut lo = self.x0 as f32;
        let mut hi = (self.x1 - 1) as f32;
        for &(a, b, c) in &self.edges {
            let k = b * py + c;
            if a > 0.0 {
                lo = lo.max((-k / a - 0.5).ceil());
            } else if a < 0.0 {
                hi = hi.min((-k / a - 0.5).floor());
            } else if k < 0.0 {
                hi = lo - 1.0;
            }
        }
        (lo <= hi).then_some((lo as usize, hi as usize))
    }
}

pub(crate) fn setup_tri(
    a: Corner,
    b: Corner,
    c: Corner,
    paint: Paint,
    width: i32,
    height: i32,
) -> Option<Tri> {
    let (mut b, mut c) = (b, c);
    let mut area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    if area.abs() < 0.5 {
        return None;
    }
    if area < 0.0 {
        std::mem::swap(&mut b, &mut c);
        area = -area;
    }
    let x0 = a.x.min(b.x).min(c.x).floor().max(0.0) as i32;
    let x1 = a.x.max(b.x).max(c.x).ceil().min(width as f32) as i32;
    let y0 = a.y.min(b.y).min(c.y).floor().max(0.0) as i32;
    let y1 = a.y.max(b.y).max(c.y).ceil().min(height as f32) as i32;
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let edge = |p: &Corner, q: &Corner| {
        (
            -(q.y - p.y),
            q.x - p.x,
            (q.y - p.y) * p.x - (q.x - p.x) * p.y,
        )
    };
    let fit = |f: [f32; 3]| Plane::fit(&a, &b, &c, area, f);
    Some(Tri {
        x0,
        x1,
        y0,
        y1,
        near: a.z.min(b.z).min(c.z),
        edges: [edge(&b, &c), edge(&c, &a), edge(&a, &b)],
        z: fit([a.z, b.z, c.z]),
        world: [
            fit([a.world.0, b.world.0, c.world.0]),
            fit([a.world.1, b.world.1, c.world.1]),
            fit([a.world.2, b.world.2, c.world.2]),
        ],
        light: [
            fit([a.light.0, b.light.0, c.light.0]),
            fit([a.light.1, b.light.1, c.light.1]),
            fit([a.light.2, b.light.2, c.light.2]),
        ],
        paint,
        tile: if cacheable(paint.material) {
            tile_of([a.world, b.world, c.world])
        } else {
            None
        },
    })
}

pub(crate) fn raster_rows(
    tri: &Tri,
    ground: &GroundCache,
    color: &mut [u32],
    depth: &mut [f32],
    width: usize,
    top: i32,
    bottom: i32,
) {
    let texture = tri_texture(tri, ground);
    let dim = if tri.paint.dim { 0.42 } else { 1.0 };
    let glaze = tri.paint.blend;
    for y in tri.y0.max(top)..tri.y1.min(bottom) {
        let py = y as f32 + 0.5;
        let Some((lo, hi)) = tri.span(py) else {
            continue;
        };
        let base = |plane: Plane| (plane.c + plane.dy * py, plane.dx);
        let z = base(tri.z);
        let world = tri.world.map(base);
        let light = tri.light.map(base);
        let row = (y - top) as usize * width;
        let depths = &mut depth[row + lo..=row + hi];
        let colors = &mut color[row + lo..=row + hi];
        for (i, (stored, pixel)) in depths.iter_mut().zip(colors.iter_mut()).enumerate() {
            let px = (lo + i) as f32 + 0.5;
            let d = z.0 + z.1 * px;
            if d >= *stored {
                continue;
            }
            *stored = d;
            let at = |plane: (f32, f32)| plane.0 + plane.1 * px;
            let (wx, wy) = (at(world[0]), at(world[1]));
            let albedo = match texture {
                Texture::Block(block, ox, oy) => block_texel(block, wx - ox, wy - oy),
                Texture::Lookup => ground
                    .lookup(tri.paint.material, wx, wy)
                    .unwrap_or_else(|| sample(tri.paint.material, wx, wy, at(world[2]))),
                Texture::Procedural => sample(tri.paint.material, wx, wy, at(world[2])),
            };
            let lit = tone(
                albedo,
                (at(light[0]), at(light[1]), at(light[2])),
                dim,
                fog_at(d),
            );
            *pixel = if glaze > 0.0 {
                mix_color(*pixel, lit, glaze)
            } else {
                lit
            };
        }
    }
}

/// Draws a triangle of something that shines over the lit picture, wherever
/// nothing in `depth` stands in front of it.
pub(crate) fn shine_rows(
    tri: &Tri,
    color: &mut [u32],
    depth: &[f32],
    width: usize,
    top: i32,
    bottom: i32,
) {
    let (Material::Glow(albedo) | Material::Ember(albedo)) = tri.paint.material else {
        return;
    };
    let blend = tri.paint.blend;
    for y in tri.y0.max(top)..tri.y1.min(bottom) {
        let py = y as f32 + 0.5;
        let Some((lo, hi)) = tri.span(py) else {
            continue;
        };
        let row = (y - top) as usize * width;
        let at = |plane: &Plane, px: f32| plane.c + plane.dy * py + plane.dx * px;
        for x in lo..=hi {
            let px = x as f32 + 0.5;
            let z = tri.z.c + tri.z.dy * py + tri.z.dx * px;
            if z > depth[row + x] {
                continue;
            }
            let light = &tri.light;
            let light = (at(&light[0], px), at(&light[1], px), at(&light[2], px));
            let lit = tone(albedo, light, 1.0, fog_at(z));
            let pixel = &mut color[row + x];
            *pixel = if blend > 0.0 {
                mix_color(*pixel, lit, blend)
            } else {
                lit
            };
        }
    }
}

#[derive(Clone, Copy)]
enum Texture<'a> {
    Block(&'a [u32], f32, f32),
    Lookup,
    Procedural,
}

fn tri_texture<'a>(tri: &Tri, ground: &'a GroundCache) -> Texture<'a> {
    if !cacheable(tri.paint.material) {
        return Texture::Procedural;
    }
    match tri.tile.and_then(|tile| {
        ground
            .block(tri.paint.material, tile)
            .map(|block| (block, tile))
    }) {
        Some((block, (x, y))) => Texture::Block(block, x as f32, y as f32),
        None => Texture::Lookup,
    }
}

#[inline]
fn tone(albedo: u32, light: P3, dim: f32, fog: f32) -> u32 {
    let channel = |value: u32, light: f32, haze: f32| {
        let lit = value as f32 * light * dim;
        let lit = lit - (lit - 200.0).max(0.0) * 0.55;
        (lit + (haze - lit) * fog).clamp(0.0, 255.0) as u32
    };
    let r = channel((albedo >> 16) & 0xff, light.0, HAZE.0);
    let g = channel((albedo >> 8) & 0xff, light.1, HAZE.1);
    let b = channel(albedo & 0xff, light.2, HAZE.2);
    (r << 16) | (g << 8) | b
}

fn fog_at(depth: f32) -> f32 {
    let t = ((depth - 22.0) / 78.0).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t) * 0.78
}

pub(crate) fn light_at(normal: P3) -> P3 {
    let sun = dot(normal, SUN_DIR).max(0.0) * 0.82;
    let sky = 0.5 + 0.5 * normal.2;
    let bounce = 1.0 - sky;
    (
        sun + sky * 0.50 + bounce * 0.30,
        sun * 0.94 + sky * 0.55 + bounce * 0.26,
        sun * 0.82 + sky * 0.64 + bounce * 0.20,
    )
}

#[derive(Clone, Copy)]
pub(crate) struct Sky {
    pub(crate) sun: Option<(f32, f32)>,
    pub(crate) radius: f32,
    pub(crate) backdrop: Backdrop,
}

impl Sky {
    pub(crate) fn fill(
        &self,
        ridges: &[Ridge],
        color: &mut [u32],
        width: usize,
        row0: usize,
        _height: usize,
    ) {
        for (r, line) in color.chunks_mut(width).enumerate() {
            let y = (row0 + r) as f32 + 0.5;
            self.backdrop.paint_row(y, line, ridges, &SkyTones::DAY);
            let Some((sx, sy)) = self.sun else {
                continue;
            };
            let dy = y - sy;
            if dy.abs() >= self.radius {
                continue;
            }
            let reach = (self.radius * self.radius - dy * dy).sqrt();
            let x0 = (sx - reach).floor().max(0.0) as usize;
            let x1 = ((sx + reach).ceil().max(0.0) as usize).min(width);
            for (x, pixel) in line.iter_mut().enumerate().take(x1).skip(x0) {
                let dx = x as f32 - sx;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < self.radius && y < self.backdrop.horizon - ridges[x].far {
                    let halo = (1.0 - dist / self.radius).powi(3);
                    let core = (1.0 - dist / (self.radius * 0.12)).clamp(0.0, 1.0);
                    let lit = mix_color(*pixel, SUN, halo * 0.55);
                    *pixel = mix_color(lit, 0xfffbe8, core.sqrt());
                }
            }
        }
    }
}

pub(crate) fn rasterize(
    target: (&mut [u32], &mut [f32]),
    width: usize,
    height: usize,
    prefill: Prefill,
    ground: &GroundCache,
    layers: &[(&[Tri], &[Tri])],
) {
    rasterize_strips(target, width, height, prefill, ground, layers, None);
}

/// With `dirty` (one flag per strip, true where the target may differ from
/// the copied base), a Copy prefill skips strips that are clean and get no
/// triangles, and the flags are updated for the next frame.
fn rasterize_strips(
    target: (&mut [u32], &mut [f32]),
    width: usize,
    height: usize,
    prefill: Prefill,
    ground: &GroundCache,
    layers: &[(&[Tri], &[Tri])],
    dirty: Option<&mut Vec<bool>>,
) {
    let pixels = width * height;
    let strip = SCENE_STRIP * width;
    let ridges = match &prefill {
        Prefill::Sky(sky) => sky.backdrop.ridges(width),
        Prefill::Copy(..) => Vec::new(),
    };
    let count = height.div_ceil(SCENE_STRIP);
    let bins = bin_strips(count, layers);
    let skip: Vec<bool> = match (&prefill, dirty) {
        (Prefill::Copy(..), Some(dirty)) => {
            dirty.resize(count, true);
            let skip = (0..count)
                .map(|i| !dirty[i] && bins[i].is_empty())
                .collect();
            for (flag, bin) in dirty.iter_mut().zip(&bins) {
                *flag = !bin.is_empty();
            }
            skip
        }
        (_, dirty) => {
            if let Some(dirty) = dirty {
                dirty.clear();
                dirty.resize(count, true);
            }
            vec![false; count]
        }
    };
    let strips: Vec<Strip> = target.0[..pixels]
        .chunks_mut(strip)
        .zip(target.1[..pixels].chunks_mut(strip))
        .zip(bins.iter())
        .enumerate()
        .filter(|(index, _)| !skip[*index])
        .map(|(index, ((color, depth), bin))| (index * SCENE_STRIP, color, depth, &bin[..]))
        .collect();
    run_parallel(strips, |(row0, color, depth, bin)| {
        let rows = color.len() / width;
        match &prefill {
            Prefill::Sky(sky) => {
                let start = std::time::Instant::now();
                sky.fill(&ridges, color, width, row0, height);
                note(Phase::Sky, start);
                depth.fill(f32::MAX);
            }
            Prefill::Copy(base_color, base_depth) => {
                let at = row0 * width;
                color.copy_from_slice(&base_color[at..at + color.len()]);
                depth.copy_from_slice(&base_depth[at..at + depth.len()]);
            }
        }
        let (top, bottom) = (row0 as i32, (row0 + rows) as i32);
        for tri in bin {
            raster_rows(tri, ground, color, depth, width, top, bottom);
        }
    });
}

/// Each strip's triangles, in drawing order: equal depths keep the first
/// triangle drawn, so the order decides pixels.
pub(crate) fn bin_strips<'a>(
    strips: usize,
    layers: &[(&'a [Tri], &'a [Tri])],
) -> Vec<Vec<&'a Tri>> {
    let mut bins: Vec<Vec<&Tri>> = (0..strips).map(|_| Vec::new()).collect();
    for (solid, glazed) in layers {
        for tri in solid.iter().chain(glazed.iter()) {
            let first = tri.y0.max(0) as usize / SCENE_STRIP;
            let last = ((tri.y1 - 1).max(0) as usize / SCENE_STRIP).min(strips.saturating_sub(1));
            for bin in bins.iter_mut().take(last + 1).skip(first) {
                bin.push(tri);
            }
        }
    }
    bins
}

pub(crate) fn split_layer(tris: Vec<Tri>) -> (Vec<Tri>, Vec<Tri>) {
    let (mut solid, glazed): (Vec<Tri>, Vec<Tri>) =
        tris.into_iter().partition(|tri| tri.paint.blend <= 0.0);
    solid.sort_unstable_by(|a, b| a.near.total_cmp(&b.near));
    (solid, glazed)
}

/// One horizontal band of the target: its first row, colour and depth
/// rows, and the triangles binned to it.
type Strip<'a> = (usize, &'a mut [u32], &'a mut [f32], &'a [&'a Tri]);

pub(crate) fn present_scene(
    scene: &mut SceneBuffer,
    key: StaticKey,
    sky: Sky,
    statics: Option<Vec<Tri>>,
    dynamic: Vec<Tri>,
) {
    let (width, height) = (scene.width, scene.height);
    let pixels = width * height;
    let dynamic = split_layer(dynamic);
    let SceneBuffer {
        color,
        depth,
        ground,
        base_color,
        base_depth,
        base_key,
        pending_key,
        dirty,
        ..
    } = scene;
    let Some(statics) = statics else {
        rasterize_strips(
            (color, depth),
            width,
            height,
            Prefill::Copy(base_color, base_depth),
            ground,
            &[(&dynamic.0, &dynamic.1)],
            Some(dirty),
        );
        return;
    };
    let statics = split_layer(statics);
    if *pending_key != Some(key) {
        *pending_key = Some(key);
        *base_key = None;
        rasterize_strips(
            (color, depth),
            width,
            height,
            Prefill::Sky(sky),
            ground,
            &[(&statics.0, &statics.1), (&dynamic.0, &dynamic.1)],
            Some(dirty),
        );
        return;
    }
    if base_color.len() < pixels {
        base_color.resize(pixels, SKY_HORIZON);
        base_depth.resize(pixels, f32::MAX);
    }
    rasterize(
        (base_color, base_depth),
        width,
        height,
        Prefill::Sky(sky),
        ground,
        &[(&statics.0, &statics.1)],
    );
    *base_key = Some(key);
    dirty.clear();
    rasterize_strips(
        (color, depth),
        width,
        height,
        Prefill::Copy(base_color, base_depth),
        ground,
        &[(&dynamic.0, &dynamic.1)],
        Some(dirty),
    );
}
