mod audio;
mod control;
mod platform;
mod export;
mod renderer;
mod scene;
mod scene_path;
mod sprites;
mod text_commands;
use platform::desktop;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// Inspect live playback audio signals (no GPU).
    AudioTest {
        #[arg(long)]
        target: Option<String>,
        #[arg(long, default_value_t = 1.0)]
        sensitivity: f32,
    },
    /// Check configuration and animation parameters (no GPU required).
    Validate { scene: PathBuf },
    /// Open a normal window for scene development.
    Preview {
        scene: PathBuf,
        #[arg(long, default_value_t = 960)]
        width: u32,
        #[arg(long, default_value_t = 540)]
        height: u32,
    },
    /// Draw on the desktop background; defaults to all connected outputs.
    Live {
        scene: PathBuf,
        #[arg(long)]
        output: Option<String>,
    },
    /// Authorize the current command declarations of a scene (trusted scripts only).
    Trust { scene: PathBuf },
    /// Revoke saved authorization; restart or reload any running instance.
    Untrust { scene: PathBuf },
    /// Freeze the running live wallpaper without removing it.
    Pause,
    /// Resume the running live wallpaper.
    Resume,
    /// Toggle manual pause on the running live wallpaper.
    Toggle,
    /// Print the running live wallpaper's manual pause state.
    Status,
    /// Gracefully stop the controlled live wallpaper.
    Stop,
    /// Render a single deterministic PNG frame (no FFmpeg required).
    Screenshot {
        scene: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = 1920)]
        width: u32,
        #[arg(long, default_value_t = 1080)]
        height: u32,
        #[arg(long, default_value_t = 0.0)]
        time: f64,
        #[arg(long)]
        overwrite: bool,
    },
    /// Render a deterministic H.264 video using FFmpeg.
    Export {
        scene: PathBuf,
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long, default_value_t = 1920)]
        width: u32,
        #[arg(long, default_value_t = 1080)]
        height: u32,
        #[arg(long)]
        fps: Option<u32>,
        #[arg(long)]
        duration: Option<f64>,
        #[arg(long, default_value_t = 18)]
        crf: u8,
        /// Permit an export whose duration does not match a full scene loop.
        #[arg(long)]
        allow_non_loop: bool,
        #[arg(long)]
        overwrite: bool,
    },
    /// Play a video on the desktop background.
    Play {
        video: PathBuf,
        #[arg(long, default_value = "ALL")]
        output: String,
        #[arg(long, default_value = "auto-safe")]
        hwdec: String,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Action::AudioTest {
            target,
            sensitivity,
        } => platform::audio_test(target, sensitivity),
        Action::Validate { scene: path } => {
            let scene = scene::Scene::load(&scene_path::resolve(&path)?)?;
            println!(
                "Valid scene: {} layers, {} shapes, {} fps, loop {:?} s",
                scene.layers.len(),
                scene.shape_count(),
                scene.fps,
                scene.loop_seconds
            );
            println!("Configuration only; use preview or export to validate WGSL on a GPU.");
            Ok(())
        }
        Action::Preview {
            scene,
            width,
            height,
        } => desktop::run(&scene_path::resolve(&scene)?, desktop::Mode::Preview { width, height }),
        Action::Live { scene, output } => desktop::run(&scene_path::resolve(&scene)?, desktop::Mode::Live { output }),
        Action::Trust { scene } => platform::change_trust(&scene_path::resolve(&scene)?, true),
        Action::Untrust { scene } => platform::change_trust(&scene_path::resolve(&scene)?, false),
        Action::Pause => control::send(control::Command::Pause),
        Action::Resume => control::send(control::Command::Resume),
        Action::Toggle => control::send(control::Command::Toggle),
        Action::Status => control::send(control::Command::Status),
        Action::Stop => control::send(control::Command::Stop),
        Action::Screenshot { scene, output, width, height, time, overwrite } =>
            export::screenshot(&scene_path::resolve(&scene)?, &output, width, height, time, overwrite),
        Action::Export {
            scene,
            output,
            width,
            height,
            fps,
            duration,
            crf,
            allow_non_loop,
            overwrite,
        } => export::run(
            &scene_path::resolve(&scene)?,
            &output,
            export::Options {
                width,
                height,
                fps,
                duration,
                crf,
                allow_non_loop,
                overwrite,
            },
        ),
        Action::Play {
            video,
            output,
            hwdec,
        } => platform::play(&video, output, hwdec),
    }
}
