//! Rendering to a picture with no window: the app is stepped by hand, and
//! every frame is waited for.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bevy::app::SubApps;
use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::{PollType, TextureFormat};
use bevy::render::renderer::RenderDevice;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::render::RenderPlugin;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;

const PATIENCE: Duration = Duration::from_secs(60);

/// The models: beside the game, in a Mac app's Resources, or in the source
/// tree when the game runs from there.
pub(crate) fn assets() -> AssetPlugin {
    let packed = std::env::current_exe().ok().and_then(|exe| {
        let home = exe.parent()?;
        ["assets", "../Resources/assets"]
            .map(|folder| home.join(folder))
            .into_iter()
            .find(|folder| folder.is_dir())
    });
    let folder = packed.unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"));
    AssetPlugin {
        file_path: folder.to_string_lossy().into_owned(),
        ..default()
    }
}

pub(crate) struct Studio {
    apps: SubApps,
    target: RenderTarget,
}

impl Studio {
    pub(crate) fn open(size: (u32, u32), build: impl FnOnce(&mut App)) -> Self {
        let mut app = App::new();
        app.add_plugins(
            DefaultPlugins
                .set(assets())
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .set(RenderPlugin {
                    synchronous_pipeline_compilation: true,
                    ..default()
                })
                .disable::<WinitPlugin>(),
        );
        build(&mut app);
        app.finish();
        app.cleanup();
        let mut apps = std::mem::take(app.sub_apps_mut());
        let mut canvas =
            Image::new_target_texture(size.0, size.1, TextureFormat::Rgba8UnormSrgb, None);
        canvas.asset_usage = RenderAssetUsages::RENDER_WORLD;
        let world = apps.main.world_mut();
        let target: RenderTarget = world.resource_mut::<Assets<Image>>().add(canvas).into();
        Self { apps, target }
    }

    pub(crate) fn target(&self) -> RenderTarget {
        self.target.clone()
    }

    pub(crate) fn world(&mut self) -> &mut World {
        self.apps.main.world_mut()
    }

    pub(crate) fn step(&mut self) {
        self.apps.update();
        let device = self.apps.main.world().resource::<RenderDevice>();
        let wait = PollType::Wait {
            submission_index: None,
            timeout: None,
        };
        if let Err(err) = device.wgpu_device().poll(wait) {
            eprintln!("The graphics device did not finish a frame: {err}");
        }
    }

    pub(crate) fn run_for(&mut self, time: Duration) {
        let start = Instant::now();
        while start.elapsed() < time {
            self.step();
            std::thread::sleep(Duration::from_millis(4));
        }
    }

    /// Steps until `done`, and says whether it came in time.
    pub(crate) fn run_until(&mut self, mut done: impl FnMut(&mut World) -> bool) -> bool {
        let start = Instant::now();
        while !done(self.world()) {
            if start.elapsed() > PATIENCE {
                return false;
            }
            self.step();
            std::thread::sleep(Duration::from_millis(2));
        }
        true
    }

    pub(crate) fn save(&mut self, path: &str) -> bool {
        let Some(image) = self.target.as_image().cloned() else {
            return false;
        };
        let _ = std::fs::remove_file(path);
        self.world()
            .spawn(Screenshot::image(image))
            .observe(save_to_disk(PathBuf::from(path)));
        let path = PathBuf::from(path);
        self.run_until(move |_| std::fs::metadata(&path).is_ok_and(|file| file.len() > 0))
    }
}
