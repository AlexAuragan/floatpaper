use crate::audio::{self, Response};
use anyhow::{bail, Context, Result};
use bytemuck::{Pod, Zeroable};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    f64::consts::TAU,
    fs,
    path::{Path, PathBuf},
};

fn fps_default() -> u32 {
    30
}
fn default_true() -> bool {
    true
}
fn one() -> f32 {
    1.0
}
fn one_u32() -> u32 {
    1
}
fn white() -> String {
    "#ffffff".into()
}
fn black() -> String {
    "#000000".into()
}
fn transparent() -> String {
    "#00000000".into()
}
fn size_default() -> [f32; 2] {
    [0.08, 0.08]
}
fn center_default() -> [f32; 2] {
    [0.5, 0.5]
}
fn radius_default() -> [f32; 2] {
    [0.15, 0.15]
}
fn intensity_default() -> f32 {
    0.1
}
fn period_default() -> f64 {
    10.0
}
fn sides_default() -> u32 {
    5
}
fn spacing_default() -> f32 {
    48.0
}
fn effect_color_default() -> String {
    "#000000ff".into()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    #[serde(default = "fps_default")]
    pub fps: u32,
    /// Default font family for text shapes without an explicit override.
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default)]
    pub loop_seconds: Option<f64>,
    /// Keep relative shape area proportional to viewport area, calibrated at this aspect ratio.
    #[serde(default)]
    pub size_reference_aspect: Option<f32>,
    #[serde(default)]
    pub seed: u64,
    #[serde(default = "black")]
    pub background: String,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub anchors: BTreeMap<String, Anchor>,
    #[serde(default)]
    pub text_sources: BTreeMap<String, TextSource>,
    #[serde(default)]
    pub audio: AudioConfig,
    /// Optional trusted command source emitting normalized local day phase (0..1).
    #[serde(default)]
    pub day_clock: Option<String>,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AudioConfig {
    pub enabled: bool,
    pub sensitivity: f32,
}
impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            sensitivity: 1.0,
        }
    }
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShapeAudio {
    #[serde(default)]
    pub signal: audio::Signal,
    #[serde(default = "audio_attack")]
    pub attack: f32,
    #[serde(default = "audio_decay")]
    pub decay: f32,
    #[serde(default = "one")]
    pub power: f32,
    #[serde(default = "default_true")]
    pub logarithmic: bool,
    #[serde(default)]
    pub size: f32,
    #[serde(default)]
    pub position: [f32; 2],
    #[serde(default)]
    pub spin: f64,
    /// Additional motion speed as a multiple of the base rate.
    #[serde(default)]
    pub speed: f64,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub opacity: f32,
}
fn audio_attack() -> f32 {
    0.01
}
fn audio_decay() -> f32 {
    0.15
}
impl ShapeAudio {
    pub fn response(&self) -> Response {
        Response {
            signal: self.signal,
            attack: self.attack,
            decay: self.decay,
            power: self.power,
            logarithmic: self.logarithmic,
        }
    }
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectAudio {
    #[serde(default)]
    pub signal: audio::Signal,
    #[serde(default = "audio_attack")]
    pub attack: f32,
    #[serde(default = "audio_decay")]
    pub decay: f32,
    #[serde(default = "one")]
    pub power: f32,
    #[serde(default = "default_true")]
    pub logarithmic: bool,
    #[serde(default)]
    pub intensity: f32,
}
impl EffectAudio {
    pub fn response(&self) -> Response {
        Response {
            signal: self.signal,
            attack: self.attack,
            decay: self.decay,
            power: self.power,
            logarithmic: self.logarithmic,
        }
    }
}
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TextSource {
    Sequence {
        frames: Vec<String>,
        frame_seconds: f64,
        default: String,
    },
    Command {
        command: Vec<String>,
        interval: f64,
        timeout: f64,
        default: String,
        #[serde(default)]
        layout: Option<String>,
    },
}
impl TextSource {
    pub fn frames(&self) -> Vec<&str> {
        match self {
            Self::Sequence {
                frames, default, ..
            } => std::iter::once(default.as_str())
                .chain(frames.iter().map(String::as_str))
                .collect(),
            Self::Command {
                default, layout, ..
            } => vec![
                default.as_str(),
                layout.as_deref().unwrap_or(default.as_str()),
            ],
        }
    }
    pub fn is_command(&self) -> bool {
        matches!(self, Self::Command { .. })
    }
    // Frame zero is the explicit fallback. The remaining frames are cyclic.
    pub fn frame(&self, t: f64, duration: Option<f64>, paused: bool) -> usize {
        if paused {
            return 0;
        }
        match self {
            Self::Command { .. } => 0,
            Self::Sequence {
                frames,
                frame_seconds,
                ..
            } => {
                let rate = cyclic_rate(1.0 / (*frame_seconds * frames.len() as f64), duration);
                1 + ((t * rate).rem_euclid(1.0) * frames.len() as f64)
                    .floor()
                    .min((frames.len() - 1) as f64) as usize
            }
        }
    }
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    #[serde(default = "one")]
    pub opacity: f32,
    #[serde(default = "transparent")]
    pub background: String,
    #[serde(default)]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub shapes: Vec<Shape>,
}
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    Circle,
    Rectangle,
    Triangle,
    Polygon,
    Ray,
    Spectrum,
    Svg,
    Png,
    Text,
}
impl ShapeKind {
    pub fn is_sprite(self) -> bool {
        matches!(self, Self::Svg | Self::Png | Self::Text)
    }
}
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    #[default]
    Static,
    Orbit,
    Drift,
    Wrap,
    Radial,
    Linear,
}
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Inward,
    Outward,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    #[serde(default = "center_default")]
    pub center: [f32; 2],
    #[serde(default)]
    pub offset_unit: AnchorOffsetUnit,
}
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnchorOffsetUnit {
    #[default]
    Screen,
    Height,
}
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    #[default]
    Relative,
    Px,
}
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    TopLeft,
    TopCenter,
    TopRight,
    CenterLeft,
    #[default]
    Center,
    CenterRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}
impl Origin {
    fn point(self) -> [f32; 2] {
        match self {
            Self::TopLeft => [0., 0.],
            Self::TopCenter => [0.5, 0.],
            Self::TopRight => [1., 0.],
            Self::CenterLeft => [0., 0.5],
            Self::Center => [0.5, 0.5],
            Self::CenterRight => [1., 0.5],
            Self::BottomLeft => [0., 1.],
            Self::BottomCenter => [0.5, 1.],
            Self::BottomRight => [1., 1.],
        }
    }
}
fn angle_spread_default() -> f64 {
    360.0
}
fn travel_default() -> [f32; 2] {
    [1.0, 0.0]
}
fn recycle_fade_default() -> f32 {
    0.15
}
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeComposite {
    #[default]
    Over,
    Cutout,
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    pub kind: ShapeKind,
    #[serde(default = "one_u32")]
    pub count: u32,
    #[serde(default = "center_default")]
    pub center: [f32; 2],
    #[serde(default)]
    pub origin: Option<Origin>,
    #[serde(default)]
    pub attachment: Option<Origin>,
    #[serde(default)]
    pub position: Option<[f32; 2]>,
    #[serde(default)]
    pub position_unit: Unit,
    #[serde(default)]
    pub size_unit: Unit,
    #[serde(default)]
    pub anchor: Option<String>,
    #[serde(default)]
    pub anchor_offset: [f32; 2],
    #[serde(default)]
    pub spread: [f32; 2],
    #[serde(default = "size_default")]
    pub size: [f32; 2],
    #[serde(default)]
    pub size_jitter: f32,
    #[serde(default = "white")]
    pub color: String,
    #[serde(default)]
    pub gradient: Option<Gradient>,
    #[serde(default = "one")]
    pub opacity: f32,
    /// Outline width as a fraction of shape radius; zero means filled.
    #[serde(default)]
    pub outline: f32,
    #[serde(default = "sides_default")]
    pub sides: u32,
    #[serde(default)]
    pub motion: Motion,
    /// Drive orbit phase from the scene day clock instead of animation time.
    #[serde(default)]
    pub day_orbit: bool,
    /// Reverse horizontal wrap travel without changing the period.
    #[serde(default)]
    pub wrap_left: bool,
    #[serde(default = "radius_default")]
    pub radius: [f32; 2],
    #[serde(default)]
    pub direction: Direction,
    #[serde(default)]
    pub heading: f64,
    #[serde(default = "angle_spread_default")]
    pub angle_spread: f64,
    #[serde(default = "travel_default")]
    pub travel: [f32; 2],
    #[serde(default)]
    pub align_to_motion: bool,
    #[serde(default = "recycle_fade_default")]
    pub recycle_fade: f32,
    #[serde(default)]
    pub fade: f32,
    #[serde(default)]
    pub glow: f32,
    /// Requested period in seconds; snapped to a whole number of cycles for looping scenes.
    #[serde(default = "period_default")]
    pub period: f64,
    #[serde(default)]
    pub phase: f64,
    /// Signed turns per second; snapped to whole turns per scene loop.
    #[serde(default)]
    pub spin: f64,
    #[serde(default)]
    pub rotation: f64,
    /// Maximum random angle offset in degrees; omitted preserves the original random rotation.
    #[serde(default)]
    pub rotation_jitter: Option<f64>,
    /// Maximum rocking angle in degrees on either side of the base rotation.
    #[serde(default)]
    pub sway: f64,
    /// Requested rocking cycle in seconds; snapped to the scene loop.
    #[serde(default = "period_default")]
    pub sway_period: f64,
    #[serde(default)]
    pub pulse: f32,
    #[serde(default)]
    pub composite: ShapeComposite,
    #[serde(default)]
    pub path: Option<PathBuf>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub text_source: Option<String>,
    #[serde(default)]
    pub font_family: Option<String>,
    #[serde(default = "font_size_default")]
    pub font_size: f32,
    #[serde(default = "line_height_default")]
    pub line_height: f32,
    #[serde(default = "raster_size_default")]
    pub raster_size: u32,
    #[serde(default)]
    pub preserve_color: bool,
    #[serde(default)]
    pub audio: Option<ShapeAudio>,
    #[serde(default)]
    pub bars: Option<u32>,
    #[serde(default)]
    pub gap: Option<f32>,
    #[serde(default)]
    pub attack: Option<f32>,
    #[serde(default)]
    pub decay: Option<f32>,
    #[serde(default)]
    pub logarithmic: Option<bool>,
}
impl Shape {
    fn spectrum_bars(&self) -> u32 {
        self.bars.unwrap_or(64)
    }
    fn spectrum_response(&self, band: usize) -> Response {
        Response {
            signal: audio::Signal::Spectrum(band as u8),
            attack: self.attack.unwrap_or(0.005),
            decay: self.decay.unwrap_or(0.08),
            power: 1.,
            logarithmic: self.logarithmic.unwrap_or(true),
        }
    }
}
fn font_size_default() -> f32 {
    64.0
}
fn line_height_default() -> f32 {
    1.2
}
fn raster_size_default() -> u32 {
    1024
}
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    pub kind: EffectKind,
    /// Author guarantees the custom shader is independent of time and audio.
    #[serde(default, rename = "static")]
    pub static_shader: bool,
    #[serde(default = "default_true")]
    pub continuous: bool,
    #[serde(default)]
    pub glitch_style: GlitchStyle,
    #[serde(default = "intensity_default")]
    pub intensity: f32,
    #[serde(default = "period_default")]
    pub period: f64,
    #[serde(default)]
    pub pulse: f32,
    #[serde(default)]
    pub shader: Option<PathBuf>,
    #[serde(default)]
    pub offset: [f32; 2],
    #[serde(default, alias = "orientation")]
    pub rotation: Option<f32>,
    #[serde(default)]
    pub spacing: Option<f32>,
    #[serde(default = "effect_color_default")]
    pub color: String,
    #[serde(default)]
    pub audio: Option<EffectAudio>,
}

impl Effect {
    pub fn effective_spacing(&self) -> f32 {
        self.spacing.unwrap_or_else(|| match self.kind {
            EffectKind::Crt => 3.0,
            EffectKind::Noise => 1.0,
            // Zero is an internal sentinel for the original resolution-relative
            // band count. Explicit spacing is always positive pixel pitch.
            EffectKind::Glitch => 0.0,
            _ => spacing_default(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    Noise,
    Crt,
    Glitch,
    Blur,
    Grid,
    #[serde(rename = "vignette")]
    Vignette,
    #[serde(rename = "chromatic_aberration")]
    ChromaticAberration,
    #[serde(rename = "film_grain")]
    FilmGrain,
    #[serde(rename = "fog")]
    Fog,
    #[serde(rename = "glitch_3")]
    Glitch3,
    #[serde(rename = "glitch_2")]
    Glitch2,
    #[serde(rename = "snow")]
    Snow,
    #[serde(rename = "atmosphere")]
    Atmosphere,
    #[serde(rename = "contact_shadow")]
    ContactShadow,
    #[serde(rename = "crystal")]
    Crystal,
    #[serde(rename = "grass")]
    Grass,
    #[serde(rename = "ground")]
    Ground,
    #[serde(rename = "stone")]
    Stone,
    Custom,
}

impl EffectKind {
    pub fn supports_spacing(self) -> bool {
        !matches!(
            self,
            Self::Blur | Self::Vignette | Self::ChromaticAberration
        )
    }
    pub fn supports_rotation(self) -> bool {
        matches!(
            self,
            Self::Crt
                | Self::Glitch
                | Self::Blur
                | Self::Grid
                | Self::Fog
                | Self::Snow
                | Self::ContactShadow
                | Self::Crystal
                | Self::Grass
                | Self::Ground
                | Self::Stone
                | Self::Custom
        )
    }
    pub fn supports_offset(self) -> bool {
        matches!(
            self,
            Self::Noise
                | Self::Crt
                | Self::Glitch
                | Self::Grid
                | Self::ChromaticAberration
                | Self::Grass
                | Self::Stone
                | Self::Custom
        )
    }
    pub fn supports_color(self) -> bool {
        matches!(
            self,
            Self::Grid
                | Self::Fog
                | Self::Snow
                | Self::Atmosphere
                | Self::Crystal
                | Self::Grass
                | Self::Ground
                | Self::Stone
                | Self::Custom
        )
    }
    pub fn is_bundled_shader(self) -> bool {
        matches!(
            self,
            Self::Vignette
                | Self::ChromaticAberration
                | Self::FilmGrain
                | Self::Fog
                | Self::Glitch3
                | Self::Glitch2
                | Self::Snow
                | Self::Atmosphere
                | Self::ContactShadow
                | Self::Crystal
                | Self::Grass
                | Self::Ground
                | Self::Stone
        )
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlitchStyle {
    #[default]
    Legacy,
    Fine,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientKind {
    Linear,
    Radial,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GradientStop {
    pub position: f32,
    pub color: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gradient {
    pub kind: GradientKind,
    #[serde(default)]
    pub rotation: f32,
    pub stops: Vec<GradientStop>,
}

impl Gradient {
    fn validate(&self) -> Result<()> {
        if !(2..=4).contains(&self.stops.len()) {
            bail!("Gradient requires 2..=4 stops");
        }
        if !self.rotation.is_finite() {
            bail!("Gradient rotation must be finite");
        }
        let mut previous = -1.0;
        for stop in &self.stops {
            unit(stop.position, "gradient stop position")?;
            if stop.position <= previous {
                bail!("Gradient stop positions must strictly increase");
            }
            parse_color(&stop.color)?;
            previous = stop.position;
        }
        Ok(())
    }

    fn instance_data(&self) -> ([f32; 4], [f32; 4], [[f32; 4]; 4]) {
        let mut colors = [[0.0; 4]; 4];
        let mut positions = [1.0; 4];
        for (i, stop) in self.stops.iter().enumerate() {
            let mut color = parse_color(&stop.color).expect("validated gradient color");
            for channel in 0..3 {
                color[channel] *= color[3];
            }
            colors[i] = color;
            positions[i] = stop.position;
        }
        for i in self.stops.len()..4 {
            colors[i] = colors[self.stops.len() - 1];
            positions[i] = positions[self.stops.len() - 1];
        }
        let angle = self.rotation.to_radians();
        (
            [
                match self.kind {
                    GradientKind::Linear => 1.0,
                    GradientKind::Radial => 2.0,
                },
                angle.cos(),
                angle.sin(),
                self.stops.len() as f32,
            ],
            positions,
            colors,
        )
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Instance {
    pub center_size: [f32; 4],
    pub color: [f32; 4],
    pub params: [f32; 4], // radians, kind (0 circle / 1 box / 2 polygon / 3 sprite / 4 ray), kind-specific data
    pub gradient: [f32; 4],
    pub gradient_positions: [f32; 4],
    pub gradient_colors: [[f32; 4]; 4],
}

#[derive(Debug, Clone, Default)]
pub struct LayerInstances {
    pub over: Vec<Instance>,
    pub cutout: Vec<Instance>,
}

impl Scene {
    pub fn text_font_family<'a>(&'a self, shape: &'a Shape) -> Option<&'a str> {
        shape.font_family.as_deref().or(self.font_family.as_deref())
    }

    pub fn load(path: &Path) -> Result<Self> {
        let source =
            fs::read_to_string(path).with_context(|| format!("Reading {}", path.display()))?;
        let scene: Self = toml::from_str(&source).context("Parsing scene TOML")?;
        scene.validate(path.parent().unwrap_or(Path::new(".")))?;
        Ok(scene)
    }
    pub fn has_commands(&self) -> bool {
        self.text_sources.values().any(TextSource::is_command)
    }
    pub fn day_phase(&self, value: Option<&str>) -> f32 {
        let Some(name) = &self.day_clock else {
            return 0.0;
        };
        let Some(TextSource::Command { default, .. }) = self.text_sources.get(name) else {
            return 0.0;
        };
        let parse = |s: &str| {
            s.trim()
                .parse::<u16>()
                .ok()
                .filter(|v| *v < 360)
                .map(|v| f32::from(v) / 360.0)
        };
        if let Some(value) = value {
            if let Some(phase) = parse(value) {
                return phase;
            }
        }
        parse(default).expect("validated day clock fallback")
    }
    pub fn audio_responses(&self) -> Vec<Response> {
        let mut responses: Vec<_> = self
            .layers
            .iter()
            .flat_map(|l| &l.shapes)
            .filter_map(|s| s.audio.as_ref().map(ShapeAudio::response))
            .chain(
                self.effects
                    .iter()
                    .chain(self.layers.iter().flat_map(|l| &l.effects))
                    .filter_map(|e| e.audio.as_ref().map(EffectAudio::response)),
            )
            .collect();
        for shape in self
            .layers
            .iter()
            .flat_map(|l| &l.shapes)
            .filter(|s| matches!(s.kind, ShapeKind::Spectrum))
        {
            responses.extend((0..audio::SPECTRUM_BANDS).map(|i| shape.spectrum_response(i)));
        }
        responses.sort_by_key(|r| r.key());
        responses.dedup_by_key(|r| r.key());
        responses
    }
    pub fn shape_count(&self) -> usize {
        self.layers
            .iter()
            .flat_map(|l| &l.shapes)
            .map(|s| {
                if matches!(s.kind, ShapeKind::Spectrum) {
                    s.spectrum_bars() as usize
                } else {
                    s.count as usize
                }
            })
            .sum()
    }
    pub fn validate(&self, base: &Path) -> Result<()> {
        if !(0.25..=4.0).contains(&self.audio.sensitivity) {
            bail!("Audio sensitivity must be 0.25..=4");
        }
        if let Some(aspect) = self.size_reference_aspect {
            if !(0.1..=10.0).contains(&aspect) {
                bail!("size_reference_aspect must be 0.1..=10");
            }
        }
        if !(1..=240).contains(&self.fps) {
            bail!("fps must be 1..=240");
        }
        if let Some(t) = self.loop_seconds {
            positive(t, "loop_seconds")?;
        }
        if self.shape_count() > 100_000 {
            bail!("At most 100000 shapes per scene");
        }
        if self.layers.len() > 64 {
            bail!("At most 64 layers");
        }
        parse_color(&self.background)?;
        if parse_color(&self.background)?[3] != 1.0 {
            bail!("Scene background must be opaque");
        }
        validate_effects(&self.effects, base)?;
        for (name, anchor) in &self.anchors {
            if name.trim().is_empty()
                || !anchor
                    .center
                    .iter()
                    .all(|v| v.is_finite() && v.abs() <= 100.0)
            {
                bail!("Invalid anchor {name}");
            }
        }
        if self.text_sources.len() > 64 {
            bail!("At most 64 text sources");
        }
        for (name, source) in &self.text_sources {
            if name.trim().is_empty() {
                bail!("Empty text source name");
            }
            match source {
                TextSource::Sequence {
                    frames,
                    frame_seconds,
                    default,
                } => {
                    if frames.is_empty() || frames.len() > 128 {
                        bail!("Sequence {name} requires 1..=128 frames");
                    }
                    positive(*frame_seconds, "frame_seconds")?;
                    if frames
                        .iter()
                        .chain(std::iter::once(default))
                        .any(|s| s.len() > 16384)
                    {
                        bail!("Text source {name} exceeds 16384 bytes per frame");
                    }
                }
                TextSource::Command {
                    command,
                    interval,
                    timeout,
                    default,
                    layout,
                } => {
                    if command.is_empty()
                        || command[0].trim().is_empty()
                        || command.len() > 128
                        || command.iter().any(|a| a.contains('\0') || a.len() > 16384)
                    {
                        bail!("Invalid command arguments for {name}");
                    }
                    if !(0.25..=86400.0).contains(interval) || !(0.05..=60.0).contains(timeout) {
                        bail!(
                            "Command {name}: interval must be 0.25..=86400s and timeout 0.05..=60s"
                        );
                    }
                    if default.len() > 16384 || layout.as_ref().is_some_and(|s| s.len() > 16384) {
                        bail!("Command {name}: default/layout exceeds 16384 bytes");
                    }
                }
            }
        }
        if let Some(name) = &self.day_clock {
            match self.text_sources.get(name) {
                Some(TextSource::Command { default, .. }) => {
                    let degrees = default
                        .trim()
                        .parse::<u16>()
                        .context("day_clock default must be integer degrees")?;
                    if degrees >= 360 {
                        bail!("day_clock default must be in 0..360 degrees");
                    }
                }
                _ => bail!("day_clock must reference a command text source"),
            }
        }
        for layer in &self.layers {
            unit(layer.opacity, "layer.opacity")?;
            parse_color(&layer.background)?;
            validate_effects(&layer.effects, base)?;
            for shape in &layer.shapes {
                parse_color(&shape.color)?;
                if shape.day_orbit
                    && (self.day_clock.is_none() || !matches!(shape.motion, Motion::Orbit))
                {
                    bail!("day_orbit requires motion=orbit and a scene day_clock");
                }
                if let Some(gradient) = &shape.gradient {
                    if !matches!(
                        shape.kind,
                        ShapeKind::Circle
                            | ShapeKind::Rectangle
                            | ShapeKind::Triangle
                            | ShapeKind::Polygon
                    ) {
                        bail!("Gradient requires circle, rectangle, triangle or polygon");
                    }
                    if shape.audio.as_ref().is_some_and(|a| a.color.is_some()) {
                        bail!("Gradient does not support audio color modulation");
                    }
                    gradient.validate()?;
                }
                if matches!(shape.kind, ShapeKind::Spectrum) {
                    if !(1..=64).contains(&shape.spectrum_bars()) {
                        bail!("Spectrum bars must be 1..=64");
                    }
                    if !(0.0..=0.95).contains(&shape.gap.unwrap_or(0.25)) {
                        bail!("Spectrum gap must be 0..=0.95");
                    }
                    shape.spectrum_response(0).validate()?;
                    if shape.count != 1
                        || shape.audio.is_some()
                        || !matches!(shape.motion, Motion::Static)
                        || shape.spin != 0.
                        || shape.sway != 0.
                        || shape.rotation != 0.
                        || shape.pulse != 0.
                        || shape.spread != [0., 0.]
                        || shape.size_jitter != 0.
                    {
                        bail!("Spectrum uses its own bar count and audio response; motion, rotation, pulse and shape audio are unsupported");
                    }
                } else if shape.bars.is_some()
                    || shape.gap.is_some()
                    || shape.attack.is_some()
                    || shape.decay.is_some()
                    || shape.logarithmic.is_some()
                {
                    bail!("bars/gap/attack/decay/logarithmic at shape level require kind=spectrum");
                }
                if let Some(a) = &shape.audio {
                    a.response().validate()?;
                    if !(-0.99..=10.0).contains(&a.size)
                        || !(-1.0..=1.0).contains(&a.opacity)
                        || !(-100.0..=100.0).contains(&a.spin)
                        || !(-1.0..=20.0).contains(&a.speed)
                        || !a.position.iter().all(|p| (-1.0..=1.0).contains(p))
                    {
                        bail!("Invalid shape audio modulation range");
                    }
                    if let Some(color) = &a.color {
                        parse_color(color)?;
                        if shape.preserve_color {
                            bail!("Audio color requires a tinted sprite or analytic shape");
                        }
                    }
                }
                match shape.kind {
                    ShapeKind::Png => {
                        let path =
                            base.join(shape.path.as_ref().context("PNG shape requires path")?);
                        if !path.is_file() {
                            bail!("PNG asset not found: {}", path.display());
                        }
                        if shape.text.is_some() || shape.font_family.is_some() {
                            bail!("PNG shape cannot use text fields");
                        }
                    }
                    ShapeKind::Svg => {
                        let path =
                            base.join(shape.path.as_ref().context("SVG shape requires path")?);
                        if !path.is_file() {
                            bail!("SVG asset not found: {}", path.display());
                        }
                        if !(16..=4096).contains(&shape.raster_size) {
                            bail!("raster_size must be in 16..=4096");
                        }
                        if shape.text.is_some() || shape.font_family.is_some() {
                            bail!("SVG shape cannot use text fields");
                        }
                    }
                    ShapeKind::Text => {
                        match (&shape.text, &shape.text_source) {
                            (Some(text), None) if text.len() <= 16384 => {},
                            (None, Some(name)) if self.text_sources.contains_key(name) => {},
                            _ => bail!("Text shape requires exactly one valid text or text_source (maximum 16384 bytes)"),
                        }
                        if !(8.0..=256.0).contains(&shape.font_size)
                            || !(0.5..=3.0).contains(&shape.line_height)
                        {
                            bail!("Invalid text font_size or line_height");
                        }
                        if shape.path.is_some() || shape.preserve_color {
                            bail!(
                                "Text shapes use a tinted glyph mask, not path or preserve_color"
                            );
                        }
                    }
                    _ => {
                        if shape.path.is_some()
                            || shape.text.is_some()
                            || shape.font_family.is_some()
                            || shape.preserve_color
                        {
                            bail!("Sprite fields require svg, png or text shape");
                        }
                    }
                }
                if !matches!(shape.kind, ShapeKind::Text) && shape.text_source.is_some() {
                    bail!("text_source requires text shape");
                }
                if shape.kind.is_sprite() && shape.outline != 0.0 {
                    bail!("Sprite shapes do not support analytic outline");
                }
                unit(shape.opacity, "shape.opacity")?;
                unit(shape.fade, "shape.fade")?;
                unit(shape.glow, "shape.glow")?;
                if !(0.0..=0.5).contains(&shape.recycle_fade) {
                    bail!("recycle_fade must be in [0,0.5]");
                }
                if !(0.0..=360.0).contains(&shape.angle_spread)
                    || !shape.heading.is_finite()
                    || shape.heading.abs() > 1e6
                {
                    bail!("Invalid motion heading or angle_spread");
                }
                if !shape
                    .travel
                    .iter()
                    .chain(&shape.anchor_offset)
                    .all(|v| v.is_finite() && v.abs() <= 100.0)
                {
                    bail!("Invalid travel or anchor_offset");
                }
                if let Some(name) = &shape.anchor {
                    if !self.anchors.contains_key(name) {
                        bail!("Unknown shape anchor: {name}");
                    }
                } else if shape.anchor_offset != [0.0, 0.0] {
                    bail!("anchor_offset requires anchor");
                }
                if !matches!(shape.kind, ShapeKind::Ray) && (shape.fade != 0.0 || shape.glow != 0.0)
                {
                    bail!("fade and glow require ray shape");
                }
                if matches!(shape.kind, ShapeKind::Ray) && shape.outline != 0.0 {
                    bail!("Ray shapes do not support outline");
                }
                if matches!(shape.motion, Motion::Radial)
                    && !(shape.radius[0] >= 0.0 && shape.radius[1] > shape.radius[0])
                {
                    bail!("Radial radius must be [inner, outer] with 0 <= inner < outer");
                }
                if matches!(shape.motion, Motion::Linear) && shape.travel == [0.0, 0.0] {
                    bail!("Linear travel must be nonzero");
                }
                if shape.align_to_motion && !matches!(shape.motion, Motion::Radial | Motion::Linear)
                {
                    bail!("align_to_motion requires radial or linear motion");
                }
                unit(shape.outline, "shape.outline")?;
                unit(shape.size_jitter, "shape.size_jitter")?;
                unit(shape.pulse, "shape.pulse")?;
                positive(shape.period, "shape.period")?;
                positive(shape.sway_period, "shape.sway_period")?;
                if !(0.0..=360.0).contains(&shape.sway) {
                    bail!("sway must be in [0,360] degrees");
                }
                if shape.count == 0 || !(3..=32).contains(&shape.sides) {
                    bail!("Invalid shape count or polygon sides");
                }
                if shape.position.is_some() || shape.origin.is_some() {
                    if shape.anchor.is_some() || shape.center != center_default() {
                        bail!(
                            "origin/position cannot be combined with anchor or nondefault center"
                        );
                    }
                }
                if let Some(p) = shape.position {
                    let max = if matches!(shape.position_unit, Unit::Px) {
                        100000.0
                    } else {
                        100.0
                    };
                    if !p.iter().all(|v| v.is_finite() && v.abs() <= max) {
                        bail!("Invalid shape position");
                    }
                }
                let max_size = if matches!(shape.size_unit, Unit::Px) {
                    100000.0
                } else {
                    10.0
                };
                if !shape
                    .size
                    .iter()
                    .all(|v| v.is_finite() && *v > 0.0 && *v <= max_size)
                {
                    bail!(
                        "Shape sizes must be finite and positive, within the selected unit limit"
                    );
                }
                if !shape
                    .center
                    .iter()
                    .chain(&shape.spread)
                    .chain(&shape.radius)
                    .all(|v| v.is_finite() && v.abs() <= 100.0)
                {
                    bail!("Invalid shape coordinates");
                }
                if ![shape.phase, shape.spin, shape.rotation]
                    .iter()
                    .all(|v| v.is_finite() && v.abs() <= 1e6)
                {
                    bail!("Invalid shape phase/spin/rotation");
                }
                if let Some(jitter) = shape.rotation_jitter {
                    if !(0.0..=360.0).contains(&jitter) {
                        bail!("rotation_jitter must be in [0,360] degrees");
                    }
                }
            }
        }
        Ok(())
    }
    pub fn time(&self, t: f64) -> f64 {
        match self.loop_seconds {
            Some(d) => t.rem_euclid(d),
            None => t,
        }
    }
    #[cfg(test)]
    pub fn instances(&self, t: f64) -> Vec<LayerInstances> {
        self.instances_for_aspect(t, 1.0)
    }
    #[cfg(test)]
    pub fn instances_for_aspect(&self, t: f64, aspect: f32) -> Vec<LayerInstances> {
        self.instances_for_viewport(t, aspect, 1.0, 1.0)
    }
    #[cfg(test)]
    pub fn instances_for_viewport(
        &self,
        t: f64,
        width: f32,
        height: f32,
        pixel_scale: f32,
    ) -> Vec<LayerInstances> {
        self.instances_with_audio(t, width, height, pixel_scale, &audio::Frame::default())
    }
    #[cfg(test)]
    pub fn instances_with_audio(
        &self,
        t: f64,
        width: f32,
        height: f32,
        pixel_scale: f32,
        audio: &audio::Frame,
    ) -> Vec<LayerInstances> {
        self.instances_with_day(t, width, height, pixel_scale, audio, self.day_phase(None))
    }
    pub fn instances_with_day(
        &self,
        t: f64,
        width: f32,
        height: f32,
        pixel_scale: f32,
        audio: &audio::Frame,
        day_phase: f32,
    ) -> Vec<LayerInstances> {
        assert!(width > 0.0 && height > 0.0 && pixel_scale > 0.0);
        let aspect = width / height;
        let relative_scale = self
            .size_reference_aspect
            .map_or(1.0, |reference| (aspect / reference).sqrt());
        let t = self.time(t);
        self.layers
            .iter()
            .enumerate()
            .map(|(li, layer)| {
                let mut out = LayerInstances::default();
                for (si, shape) in layer.shapes.iter().enumerate() {
                    let mut color = parse_color(&shape.color).expect("validated color");
                    let (gradient, gradient_positions, gradient_colors) = shape
                        .gradient
                        .as_ref()
                        .map_or(([0.0; 4], [0.0; 4], [[0.0; 4]; 4]), Gradient::instance_data);
                    let modulation = shape
                        .audio
                        .as_ref()
                        .map_or(audio::Modulation::default(), |a| audio.get(a.response()));
                    let mut audio_size = 1.0;
                    let mut audio_opacity = shape.opacity;
                    let mut audio_spin = 0.;
                    let mut audio_motion_time = 0.;
                    let mut audio_position = [0.; 2];
                    if let Some(a) = &shape.audio {
                        let v = modulation.value;
                        audio_size += a.size * v;
                        audio_opacity = (shape.opacity + a.opacity * v).clamp(0., 1.);
                        audio_spin = (a.spin * modulation.integral).rem_euclid(1.);
                        audio_motion_time = a.speed * modulation.integral;
                        audio_position = [a.position[0] * v, a.position[1] * v];
                        if let Some(target) = &a.color {
                            let target = parse_color(target).expect("validated audio color");
                            for k in 0..4 {
                                color[k] += (target[k] - color[k]) * v;
                            }
                        }
                    }
                    let origin = shape.origin.unwrap_or_default();
                    let attachment = shape.attachment.unwrap_or(origin).point();
                    let size = match shape.size_unit {
                        Unit::Relative => [
                            shape.size[0] * relative_scale,
                            shape.size[1] * relative_scale,
                        ],
                        Unit::Px => [
                            shape.size[0] * pixel_scale / height,
                            shape.size[1] * pixel_scale / height,
                        ],
                    };
                    let center = if shape.position.is_some() || shape.origin.is_some() {
                        let p = origin.point();
                        let mut offset = shape.position.unwrap_or([0., 0.]);
                        if matches!(shape.position_unit, Unit::Px) {
                            offset[0] *= pixel_scale / width;
                            offset[1] *= pixel_scale / height;
                        }
                        // Positive offsets point inward from right/bottom edges.
                        [
                            p[0] + offset[0] * if p[0] == 1. { -1. } else { 1. },
                            p[1] + offset[1] * if p[1] == 1. { -1. } else { 1. },
                        ]
                    } else {
                        match &shape.anchor {
                            Some(name) => {
                                let a = &self.anchors[name];
                                let [dx, dy] = shape.anchor_offset;
                                let offset = match a.offset_unit {
                                    AnchorOffsetUnit::Screen => [dx, dy],
                                    // Match relative shape size, including optional aspect-area scaling.
                                    AnchorOffsetUnit::Height => {
                                        [dx * relative_scale / aspect, dy * relative_scale]
                                    }
                                };
                                [a.center[0] + offset[0], a.center[1] + offset[1]]
                            }
                            None => shape.center,
                        }
                    };
                    if matches!(shape.kind, ShapeKind::Spectrum) {
                        let bars = shape.spectrum_bars() as usize;
                        let pitch = size[0] / bars as f32;
                        let bar_width = pitch * (1. - shape.gap.unwrap_or(0.25));
                        let left = center[0] - attachment[0] * size[0] / aspect;
                        let bottom = center[1] + (1. - attachment[1]) * size[1];
                        for i in 0..bars {
                            let first = i * audio::SPECTRUM_BANDS / bars;
                            let end = (i + 1) * audio::SPECTRUM_BANDS / bars;
                            let value = (first..end)
                                .map(|band| audio.get(shape.spectrum_response(band)).value)
                                .fold(0.0_f32, f32::max);
                            if value <= 0.0001 {
                                continue;
                            }
                            let h = size[1] * value;
                            let instance = Instance {
                                center_size: [
                                    left + (i as f32 + 0.5) * pitch / aspect,
                                    bottom - h * 0.5,
                                    bar_width,
                                    h,
                                ],
                                color: [color[0], color[1], color[2], color[3] * shape.opacity],
                                params: [0., 1., 4., shape.outline],
                                gradient,
                                gradient_positions,
                                gradient_colors,
                            };
                            match shape.composite {
                                ShapeComposite::Over => out.over.push(instance),
                                ShapeComposite::Cutout => out.cutout.push(instance),
                            }
                        }
                        continue;
                    }
                    for i in 0..shape.count {
                        let key = self.seed
                            ^ (li as u64).wrapping_mul(0xD6E8FEB86659FD93)
                            ^ (si as u64).wrapping_mul(0xA0761D6478BD642F)
                            ^ (i as u64).wrapping_mul(0xE7037ED1A0B428DB);
                        let r =
                            |n: u64| random(key.wrapping_add(n.wrapping_mul(0x9E3779B97F4A7C15)));
                        let mut x = center[0] + shape.spread[0] * (2.0 * r(1) - 1.0) as f32;
                        let mut y = center[1] + shape.spread[1] * (2.0 * r(2) - 1.0) as f32;
                        let phase = (shape.phase + if shape.count > 1 { r(3) } else { 0.0 }) * TAU;
                        let rate = cyclic_rate(1.0 / shape.period, self.loop_seconds);
                        let motion_cycles = rate * t + (rate * audio_motion_time).rem_euclid(1.);
                        let a = TAU * motion_cycles + phase;
                        let orbit_angle = if shape.day_orbit {
                            TAU * f64::from(day_phase) + phase
                        } else {
                            a
                        };
                        let mut motion_angle = 0.0;
                        let mut motion_alpha = 1.0;
                        let progress = (motion_cycles + phase / TAU).rem_euclid(1.0) as f32;
                        match shape.motion {
                            Motion::Static => {}
                            Motion::Orbit => {
                                x += shape.radius[0] * orbit_angle.cos() as f32;
                                y += shape.radius[1] * orbit_angle.sin() as f32;
                            }
                            Motion::Drift => {
                                x += shape.radius[0]
                                    * (0.72 * a.sin() + 0.28 * (3.0 * a + r(4) * TAU).sin()) as f32;
                                y += shape.radius[1]
                                    * (0.7 * (2.0 * a + r(5) * TAU).cos() + 0.3 * (5.0 * a).sin())
                                        as f32;
                            }
                            Motion::Radial => {
                                let heading = (shape.heading
                                    + if shape.count > 1 {
                                        (r(8) - 0.5) * shape.angle_spread
                                    } else {
                                        0.0
                                    })
                                .to_radians();
                                let inward = matches!(shape.direction, Direction::Inward);
                                let u = if inward { 1.0 - progress } else { progress };
                                let distance =
                                    shape.radius[0] + (shape.radius[1] - shape.radius[0]) * u;
                                x += distance * heading.cos() as f32 / aspect;
                                y += distance * heading.sin() as f32;
                                motion_angle = heading + if inward { TAU * 0.5 } else { 0.0 };
                                motion_alpha = recycle_envelope(progress, shape.recycle_fade);
                            }
                            Motion::Linear => {
                                x += shape.travel[0] * (progress - 0.5) / aspect;
                                y += shape.travel[1] * (progress - 0.5);
                                motion_angle =
                                    f64::from(shape.travel[1]).atan2(f64::from(shape.travel[0]));
                                motion_alpha = recycle_envelope(progress, shape.recycle_fade);
                            }
                            Motion::Wrap => {
                                // Travel horizontally; shader draws edge copies for a continuous wrap.
                                let direction = if shape.wrap_left { -1.0 } else { 1.0 };
                                x = (x + (direction * motion_cycles) as f32).rem_euclid(1.0);
                                y += shape.radius[1] * a.sin() as f32;
                            }
                        }
                        let jitter = 1.0 + shape.size_jitter * (2.0 * r(6) - 1.0) as f32;
                        let scale = jitter.max(0.01)
                            * (1.0 - shape.pulse * 0.5 + shape.pulse * 0.5 * a.sin() as f32);
                        let alpha = color[3] * audio_opacity * motion_alpha;
                        // Smooth deterministic displacement along an instance-specific direction.
                        if audio_position[0] != 0. {
                            x += audio_position[0] * (2.0 * r(9) - 1.0) as f32;
                        }
                        if audio_position[1] != 0. {
                            y += audio_position[1] * (2.0 * r(10) - 1.0) as f32;
                        }
                        let angle_offset = if shape.count > 1 {
                            match shape.rotation_jitter {
                                Some(jitter) => jitter * (2.0 * r(7) - 1.0) / 360.0,
                                None if shape.align_to_motion => 0.0,
                                None => r(7), // preserve the original scene behavior
                            }
                        } else {
                            0.0
                        };
                        let sway_angle = if shape.sway == 0.0 {
                            0.0
                        } else {
                            let rate = cyclic_rate(1.0 / shape.sway_period, self.loop_seconds);
                            shape.sway.to_radians() * (TAU * rate * t + phase).sin()
                        };
                        let angle = (shape.rotation / 360.0
                            + cyclic_rate(shape.spin, self.loop_seconds) * t
                            + angle_offset
                            + audio_spin)
                            * TAU
                            + sway_angle
                            + if shape.align_to_motion {
                                motion_angle
                            } else {
                                0.0
                            };
                        let (kind, sides) = match shape.kind {
                            ShapeKind::Circle => (0., 3.),
                            ShapeKind::Rectangle => (1., 4.),
                            ShapeKind::Spectrum => unreachable!("spectrum expanded above"),
                            ShapeKind::Triangle => (2., 3.),
                            ShapeKind::Polygon => (2., shape.sides as f32),
                            ShapeKind::Ray => (4., shape.fade),
                            // Shape index identifies the immutable texture within this layer.
                            ShapeKind::Svg | ShapeKind::Png | ShapeKind::Text => (3., si as f32),
                        };
                        let sx = size[0] * scale * audio_size;
                        let sy = size[1] * scale * audio_size;
                        let dx = (0.5 - attachment[0]) * sx;
                        let dy = (0.5 - attachment[1]) * sy;
                        // Rotate around the selected attachment, not the quad center.
                        if dx != 0.0 || dy != 0.0 {
                            let (sin, cos) = angle.sin_cos();
                            x += (dx * cos as f32 - dy * sin as f32) / aspect;
                            y += dx * sin as f32 + dy * cos as f32;
                        }
                        let instance = Instance {
                            center_size: [x, y, sx, sy],
                            color: [
                                color[0],
                                color[1],
                                color[2],
                                if shape.gradient.is_some() {
                                    audio_opacity * motion_alpha
                                } else {
                                    alpha
                                },
                            ],
                            gradient,
                            gradient_positions,
                            gradient_colors,
                            params: [
                                angle.rem_euclid(TAU) as f32,
                                kind,
                                sides,
                                if matches!(shape.kind, ShapeKind::Ray) {
                                    shape.glow
                                } else if shape.preserve_color {
                                    1.0
                                } else {
                                    shape.outline
                                },
                            ],
                        };
                        match shape.composite {
                            ShapeComposite::Over => out.over.push(instance),
                            ShapeComposite::Cutout => out.cutout.push(instance),
                        }
                        if matches!(shape.motion, Motion::Wrap) {
                            for dx in [-1.0, 1.0] {
                                let mut copy = instance;
                                copy.center_size[0] += dx;
                                match shape.composite {
                                    ShapeComposite::Over => out.over.push(copy),
                                    ShapeComposite::Cutout => out.cutout.push(copy),
                                }
                            }
                        }
                    }
                }
                out
            })
            .collect()
    }
}

fn recycle_envelope(progress: f32, fade: f32) -> f32 {
    if fade == 0.0 {
        return 1.0;
    }
    let p = (progress.min(1.0 - progress) / fade).clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

pub fn cyclic_rate(rate: f64, duration: Option<f64>) -> f64 {
    match duration {
        Some(d) if rate != 0.0 => (rate.abs() * d).round().max(1.0).copysign(rate) / d,
        _ => rate,
    }
}
pub fn effect_values(
    e: &Effect,
    t: f64,
    duration: Option<f64>,
    audio: &audio::Frame,
) -> (f32, f32) {
    let phase = (t * cyclic_rate(1.0 / e.period, duration)).rem_euclid(1.0);
    let strength = e.intensity * (1.0 - e.pulse * 0.5 + e.pulse * 0.5 * (phase * TAU).sin() as f32);
    let strength = e.audio.as_ref().map_or(strength, |a| {
        (strength + a.intensity * audio.get(a.response()).value).clamp(0., 100.)
    });
    (strength, phase as f32)
}
fn random(mut x: u64) -> f64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
    x ^= x >> 31;
    (x >> 11) as f64 / ((1u64 << 53) as f64)
}
fn positive(x: f64, field: &str) -> Result<()> {
    if !x.is_finite() || !(0.001..=1e7).contains(&x) {
        bail!("{field} must be finite and in [0.001, 10000000]");
    }
    Ok(())
}
fn unit(x: f32, field: &str) -> Result<()> {
    if !(0.0..=1.0).contains(&x) {
        bail!("{field} must be in [0,1]");
    }
    Ok(())
}
fn validate_effects(effects: &[Effect], base: &Path) -> Result<()> {
    if effects.len() > 16 {
        bail!("At most 16 effects per layer/global chain");
    }
    for e in effects {
        if !e.intensity.is_finite() || !(0.0..=100.0).contains(&e.intensity) {
            bail!("Effect intensity must be in [0,100]");
        }
        if let Some(a) = &e.audio {
            a.response().validate()?;
            if !(-100.0..=100.0).contains(&a.intensity) {
                bail!("Audio effect intensity must be -100..=100");
            }
        }
        positive(e.period, "effect.period")?;
        unit(e.pulse, "effect.pulse")?;
        if e.static_shader {
            if e.kind != EffectKind::Custom && !e.kind.is_bundled_shader() {
                bail!("static is only valid for custom or bundled shader effects");
            }
            if e.pulse != 0.0 || e.audio.is_some() {
                bail!("Static custom effects cannot use pulse or audio modulation");
            }
        }
        match (&e.kind, &e.shader) {
            (EffectKind::Custom, Some(p)) => {
                fs::read_to_string(base.join(p))
                    .with_context(|| format!("Reading custom shader {}", base.join(p).display()))?;
            }
            (EffectKind::Custom, None) => bail!("Custom effect requires shader path"),
            (_, Some(_)) => bail!("shader path is only valid for kind=custom"),
            _ => {}
        }
        if !e.offset.iter().all(|v| v.is_finite()) {
            bail!("Effect offset must contain finite values")
        }
        if let Some(rotation) = e.rotation {
            if !rotation.is_finite() {
                bail!("Effect rotation must be finite");
            }
        }
        if e.spacing.is_some_and(|s| !s.is_finite() || s <= 0.0) {
            bail!("Effect spacing must be > 0");
        }

        if e.glitch_style != GlitchStyle::Legacy && e.kind != EffectKind::Glitch {
            bail!("glitch_style is only valid for glitch effects");
        }
        parse_color(&e.color)?;
        // Keep existing scenes compatible while reporting unsupported controls.
        let k = e.kind;
        if k != EffectKind::Custom {
            if e.rotation.is_some() && !k.supports_rotation() {
                eprintln!("Warning: {:?} ignores rotation", k);
            }
            if e.offset != [0.0, 0.0] && !k.supports_offset() {
                eprintln!("Warning: {:?} ignores offset", k);
            }
            if e.spacing.is_some() && !k.supports_spacing() {
                eprintln!("Warning: {:?} ignores spacing", k);
            }
            if e.color != effect_color_default() && !k.supports_color() {
                eprintln!("Warning: {:?} ignores color", k);
            }
            if !e.continuous && k != EffectKind::Glitch {
                eprintln!("Warning: {:?} ignores continuous", k);
            }
        }
    }
    Ok(())
}
pub fn parse_color(s: &str) -> Result<[f32; 4]> {
    let h = s.strip_prefix('#').context("Color must begin with #")?;
    if !h.is_ascii() || ![6, 8].contains(&h.len()) {
        bail!("Expected #RRGGBB or #RRGGBBAA: {s}");
    }
    let mut c = [1.0; 4];
    for i in 0..h.len() / 2 {
        c[i] = u8::from_str_radix(&h[2 * i..2 * i + 2], 16)
            .with_context(|| format!("Invalid color {s}"))? as f32
            / 255.0;
    }
    for v in &mut c[..3] {
        *v = if *v <= 0.04045 {
            *v / 12.92
        } else {
            ((*v + 0.055) / 1.055).powf(2.4)
        };
    }
    Ok(c)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sway_is_bounded_additive_and_loopable() {
        let s: Scene = toml::from_str(
            r#"
loop_seconds = 24.0
[[layers]]
name = "rocking"
[[layers.shapes]]
kind = "rectangle"
rotation = 10.0
sway = 5.0
sway_period = 8.0
[[layers.shapes]]
kind = "rectangle"
rotation = 10.0
sway = 5.0
sway_period = 8.0
phase = 0.5
motion = "drift"
period = 12.0
"#,
        )
        .unwrap();
        s.validate(Path::new(".")).unwrap();
        for (t, first, second) in [(0.0, 10.0, 10.0), (2.0, 15.0, 5.0), (6.0, 5.0, 15.0), (24.0, 10.0, 10.0)] {
            let frame = s.instances(t);
            assert!((frame[0].over[0].params[0].to_degrees() - first).abs() < 0.001);
            assert!((frame[0].over[1].params[0].to_degrees() - second).abs() < 0.001);
        }
        let mut invalid = s.clone();
        invalid.layers[0].shapes[0].sway_period = 0.0;
        assert!(invalid.validate(Path::new(".")).is_err());
        invalid.layers[0].shapes[0].sway_period = 8.0;
        invalid.layers[0].shapes[0].sway = -1.0;
        assert!(invalid.validate(Path::new(".")).is_err());
    }

    #[test]
    fn scene_font_family_inherits_and_allows_shape_override() {
        let scene: Scene = toml::from_str(
            r#"
font_family = "Space Grotesk"
[[layers]]
name = "Typography"
[[layers.shapes]]
kind = "text"
text = "SIGNAL"
[[layers.shapes]]
kind = "text"
text = "01"
font_family = "JetBrains Mono"
"#,
        )
        .unwrap();
        let shapes = &scene.layers[0].shapes;
        assert_eq!(scene.text_font_family(&shapes[0]), Some("Space Grotesk"));
        assert_eq!(scene.text_font_family(&shapes[1]), Some("JetBrains Mono"));
        let default: Scene = toml::from_str("").unwrap();
        assert_eq!(default.text_font_family(&shapes[0]), None);
    }

    #[test]
    fn effect_spacing_defaults_and_explicit_crt_spacing() {
        for (kind, default) in [
            ("crt", 3.0),
            ("grid", 48.0),
            ("custom", 48.0),
            ("noise", 1.0),
            ("glitch", 0.0),
        ] {
            let e: Effect = toml::from_str(&format!("kind = \"{kind}\"")).unwrap();
            assert_eq!(e.effective_spacing(), default);
        }
        for spacing in [6.0, 48.0] {
            let e: Effect =
                toml::from_str(&format!("kind = \"crt\"\nspacing = {spacing}")).unwrap();
            assert_eq!(e.effective_spacing(), spacing);
            assert!(validate_effects(&[e], Path::new(".")).is_ok());
        }
    }
    #[test]
    fn effect_parameter_capabilities_and_glitch_spacing() {
        for style in ["legacy", "fine"] {
            let e: Effect = toml::from_str(&format!("kind = \"glitch\"\nglitch_style = \"{style}\"\nspacing = 12.0\noffset = [3.0, 4.0]")).unwrap();
            assert_eq!(e.effective_spacing(), 12.0);
            assert!(e.kind.supports_spacing() && e.kind.supports_offset());
            assert!(validate_effects(&[e], Path::new(".")).is_ok());
        }
        let invalid: Effect = toml::from_str("kind = \"glitch\"\nspacing = 0.0").unwrap();
        assert!(validate_effects(&[invalid], Path::new(".")).is_err());
        assert!(EffectKind::Noise.supports_spacing());
        assert!(EffectKind::Glitch3.supports_spacing());
        assert!(EffectKind::Glitch2.supports_spacing());
        assert!(!EffectKind::Blur.supports_spacing());
        assert!(!EffectKind::Vignette.supports_color());
        assert!(EffectKind::Stone.supports_offset());
        assert!(!EffectKind::ContactShadow.supports_color());
    }
    #[test]
    fn static_custom_effect_validation() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("scenes");
        let valid: Effect = toml::from_str(
            r#"
kind = "custom"
shader = "../assets/materials/stone.wgsl"
static = true
"#,
        )
        .unwrap();
        assert!(valid.static_shader);
        assert!(validate_effects(&[valid.clone()], &base).is_ok());
        let mut invalid = valid.clone();
        invalid.pulse = 0.1;
        assert!(validate_effects(&[invalid], &base).is_err());
        let mut invalid = valid;
        invalid.kind = EffectKind::Grid;
        invalid.shader = None;
        assert!(validate_effects(&[invalid], &base).is_err());
        let ordinary: Effect = toml::from_str("kind = \"custom\"").unwrap();
        assert!(!ordinary.static_shader);
    }
    #[test]
    fn gradients_validate_and_pack_premultiplied_stops() {
        let gradient: Gradient = toml::from_str(
            r##"
kind = "radial"
stops = [{position = 0.0, color = "#ffffff80"}, {position = 1.0, color = "#ff000000"}]
"##,
        )
        .unwrap();
        gradient.validate().unwrap();
        let (meta, positions, colors) = gradient.instance_data();
        assert_eq!(meta[0], 2.0);
        assert_eq!(positions, [0.0, 1.0, 1.0, 1.0]);
        assert_eq!(colors[0], [128.0 / 255.0; 4]);
        assert_eq!(colors[1], [0.0; 4]);
        let mut invalid = gradient;
        invalid.stops[1].position = 0.0;
        assert!(invalid.validate().is_err());
    }
    #[test]
    fn colors_are_linear() {
        assert!((parse_color("#80808080").unwrap()[0] - 0.21586).abs() < 0.0001);
        assert!(parse_color("#ééé").is_err());
    }
    #[test]
    fn rate_snaps_to_integer_cycles() {
        assert_eq!(cyclic_rate(0.03, Some(100.)), 0.03);
        assert_eq!(cyclic_rate(-0.001, Some(100.)), -0.01);
        assert_eq!(cyclic_rate(0., Some(100.)), 0.);
    }
    #[test]
    fn example_scenes_validate() {
        fn validate_directory(dir: &Path, count: &mut usize) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    // Assets may contain independent script projects and configuration
                    // files, not scene definitions. Scene::load still validates assets
                    // referenced by each actual scene.
                    if path.file_name().and_then(|name| name.to_str()) != Some("assets") {
                        validate_directory(&path, count);
                    }
                } else if path.extension().and_then(|e| e.to_str()) == Some("toml") {
                    Scene::load(&path)
                        .unwrap_or_else(|error| panic!("{}: {error:#}", path.display()));
                    *count += 1;
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        for (directory, expected) in [("scenes", 16), ("examples", 10)] {
            let mut count = 0;
            validate_directory(&root.join(directory), &mut count);
            assert!(count >= expected, "Expected at least {expected} scenes in {directory}, found {count}");
        }
    }
    #[test]
    fn height_anchor_offsets_match_shape_dimensions_across_aspects() {
        let mut s: Scene = toml::from_str(
            r#"
[anchors.ship]
center = [0.333333, 0.64]
offset_unit = "height"
[anchors.legacy]
center = [0.333333, 0.64]
[[layers]]
name = "parts"
[[layers.shapes]]
kind = "rectangle"
anchor = "ship"
anchor_offset = [-0.12, -0.08]
size = [0.24, 0.16]
[[layers.shapes]]
kind = "triangle"
anchor = "ship"
anchor_offset = [0.12, -0.08]
size = [0.24, 0.16]
[[layers.shapes]]
kind = "rectangle"
anchor = "legacy"
anchor_offset = [0.12, -0.08]
size = [0.24, 0.16]
"#,
        )
        .unwrap();
        s.validate(Path::new(".")).unwrap();
        for reference in [None, Some(16.0 / 9.0)] {
            s.size_reference_aspect = reference;
            for (w, h, pixel_scale) in [
                (955.0, 1038.0, 1.0),
                (1920.0, 1080.0, 1.0),
                (1080.0, 1920.0, 1.0),
                (3840.0, 2160.0, 2.0),
                (3440.0, 1440.0, 1.0),
            ] {
                let instances = s.instances_for_viewport(0.0, w, h, pixel_scale);
                let a = instances[0].over[0].center_size;
                let b = instances[0].over[1].center_size;
                let legacy = instances[0].over[2].center_size;
                // Neighboring shapes remain one shape-width apart in screen pixels.
                assert!(((b[0] - a[0]) * w / (a[2] * h) - 1.0).abs() < 1e-5);
                assert!(((0.64 - a[1]) / a[3] - 0.5).abs() < 1e-5);
                assert!((a[1] - b[1]).abs() < 1e-6);
                assert!((legacy[0] - (0.333333 + 0.12)).abs() < 1e-6);
                assert!((legacy[1] - (0.64 - 0.08)).abs() < 1e-6);
            }
        }
    }
    #[test]
    fn relative_area_is_stable_across_aspects_when_enabled() {
        let scene: Scene = toml::from_str(
            r#"
size_reference_aspect = 1.7777778
[[layers]]
name = "shape"
[[layers.shapes]]
kind = "circle"
size = [0.2,0.2]
"#,
        )
        .unwrap();
        let landscape = scene.instances_for_viewport(0., 1920., 1080., 1.);
        let portrait = scene.instances_for_viewport(0., 1080., 1920., 1.);
        let a = landscape[0].over[0].center_size;
        let b = portrait[0].over[0].center_size;
        assert!((a[2] - 0.2).abs() < 1e-6);
        assert!((b[2] - 0.1125).abs() < 1e-6);
        assert!((a[2] * a[3] / (1920. / 1080.) - b[2] * b[3] / (1080. / 1920.)).abs() < 1e-6);
        assert_eq!(a[0..2], b[0..2]);
    }
    #[test]
    fn wrap_left_and_audio_speed_are_continuous() {
        let s: Scene = toml::from_str(
            r#"
[[layers]]
name = "stars"
[[layers.shapes]]
kind = "circle"
motion = "wrap"
wrap_left = true
radius = [0.0,0.0]
period = 10.0
[layers.shapes.audio]
signal = "bass"
speed = 2.0
attack = 0.0
decay = 0.0
"#,
        )
        .unwrap();
        s.validate(Path::new(".")).unwrap();
        let responses = s.audio_responses();
        let mut frame = audio::Frame::default();
        let x = |t, f: &audio::Frame| {
            s.instances_with_audio(t, 100., 100., 1., f)[0].over[0].center_size[0]
        };
        assert!((x(1., &frame) - 0.4).abs() < 1e-6);
        frame.advance(
            audio::Signals {
                bass: 1.,
                ..Default::default()
            },
            &responses,
            1.,
            true,
        );
        assert!((x(1., &frame) - 0.2).abs() < 1e-6);
        frame.advance(audio::Signals::default(), &responses, 1., true);
        assert!((x(2., &frame) - 0.1).abs() < 1e-6);
    }
    #[test]
    fn spectrum_bars_grow_from_fixed_bottom_and_hide_in_silence() {
        let s: Scene = toml::from_str(
            r#"
[[layers]]
name = "spectrum"
[[layers.shapes]]
kind = "spectrum"
bars = 4
center = [0.5,0.8]
size = [1.0,0.2]
attack = 0.0
decay = 0.0
logarithmic = false
"#,
        )
        .unwrap();
        s.validate(Path::new(".")).unwrap();
        assert_eq!(s.shape_count(), 4);
        let mut frame = audio::Frame::default();
        let responses = s.audio_responses();
        let mut signals = audio::Signals::default();
        signals.spectrum[0] = 0.5;
        signals.spectrum[16] = 1.0;
        frame.advance(signals, &responses, 1., true);
        let a = s.instances_with_audio(0., 1920., 1080., 1., &frame);
        assert_eq!(a[0].over.len(), 2);
        for bar in &a[0].over {
            assert!((bar.center_size[1] + bar.center_size[3] * 0.5 - 0.9).abs() < 1e-6);
        }
        assert!((a[0].over[0].center_size[3] - 0.1).abs() < 1e-6);
        frame.advance(audio::Signals::default(), &responses, 1., false);
        assert!(s.instances_with_audio(0., 1920., 1080., 1., &frame)[0]
            .over
            .is_empty());
    }
    #[test]
    fn glitch_and_audio_defaults_are_opt_out() {
        let effect: Effect = toml::from_str("kind = \"glitch\"").unwrap();
        assert!(effect.continuous);
        assert_eq!(effect.glitch_style, GlitchStyle::Legacy);
        let fine: Effect = toml::from_str("kind = \"glitch\"\nglitch_style = \"fine\"").unwrap();
        assert_eq!(fine.glitch_style, GlitchStyle::Fine);
        let effect: Effect = toml::from_str("kind = \"glitch\"\ncontinuous = false").unwrap();
        assert!(!effect.continuous);
        let shape: ShapeAudio = toml::from_str("signal = \"bass\"").unwrap();
        let audio: EffectAudio = toml::from_str("signal = \"bass\"").unwrap();
        assert!(shape.response().logarithmic && audio.response().logarithmic);
        let shape: ShapeAudio =
            toml::from_str("signal = \"bass\"\nlogarithmic = false\npower = 2.0").unwrap();
        assert!(!shape.response().logarithmic);
        shape.response().validate().unwrap();
    }
    #[test]
    fn audio_modulation_changes_shape_and_effect_without_restarting_rotation() {
        let s: Scene = toml::from_str(
            r##"
[audio]
enabled = true
[[layers]]
name = "audio"
[[layers.effects]]
kind = "blur"
intensity = 1.0
[layers.effects.audio]
signal = "bass"
attack = 0.0
decay = 0.0
intensity = 3.0
[[layers.shapes]]
kind = "rectangle"
size = [0.1,0.2]
opacity = 0.5
color = "#000000"
[layers.shapes.audio]
signal = "bass"
attack = 0.0
decay = 0.0
size = 0.5
spin = 0.25
opacity = 0.5
color = "#ffffff"
"##,
        )
        .unwrap();
        s.validate(Path::new(".")).unwrap();
        let responses = s.audio_responses();
        assert_eq!(responses.len(), 1);
        let mut frame = audio::Frame::default();
        frame.advance(
            audio::Signals {
                bass: 1.,
                ..Default::default()
            },
            &responses,
            1.,
            true,
        );
        let a = s.instances_with_audio(0., 1920., 1080., 1., &frame)[0].over[0];
        assert!((a.center_size[2] - 0.15).abs() < 1e-6);
        assert_eq!(a.color, [1., 1., 1., 1.]);
        assert!((a.params[0] - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(
            effect_values(&s.layers[0].effects[0], 0., None, &frame).0,
            4.
        );
        frame.advance(audio::Signals::default(), &responses, 1., true);
        let b = s.instances_with_audio(0., 1920., 1080., 1., &frame)[0].over[0];
        assert_eq!(a.params[0], b.params[0]);
        assert!((b.center_size[2] - 0.1).abs() < 1e-6);
        assert_eq!(
            effect_values(&s.layers[0].effects[0], 0., None, &frame).0,
            1.
        );
    }
    #[test]
    fn cutouts_are_separate_and_loop() {
        // Keep the test independent of the editable wallpaper examples.
        let s: Scene = toml::from_str(
            r#"
loop_seconds = 30.0
seed = 7

[[layers]]
name = "background"
[[layers.shapes]]
kind = "triangle"
count = 8

[[layers]]
name = "cutouts"
[[layers.shapes]]
kind = "rectangle"
composite = "cutout"
count = 18
motion = "orbit"
period = 10.0
rotation = 10.0
rotation_jitter = 8.0
"#,
        )
        .unwrap();
        s.validate(Path::new(".")).unwrap();
        let a = s.instances(0.0);
        let b = s.instances(s.loop_seconds.unwrap());
        assert_eq!(a[0].over.len(), 8);
        assert_eq!(a[1].cutout.len(), 18);
        assert!(a[1].over.is_empty());
        assert!(a[0].cutout.is_empty());
        for instance in &a[1].cutout {
            let degrees = instance.params[0].to_degrees();
            assert!((2.0..=18.0).contains(&degrees));
        }
        assert_eq!(
            bytemuck::cast_slice::<Instance, u8>(&a[1].cutout),
            bytemuck::cast_slice::<Instance, u8>(&b[1].cutout)
        );
    }
    #[test]
    fn radial_and_linear_motion_align_in_pixel_space() {
        let s: Scene = toml::from_str(
            r#"
loop_seconds = 10.0
[anchors.ship]
center = [0.7, 0.6]
[[layers]]
name = "rays"
[[layers.shapes]]
kind = "ray"
anchor = "ship"
motion = "radial"
heading = 180.0
radius = [0.1, 0.9]
period = 10.0
align_to_motion = true
fade = 1.0
[[layers.shapes]]
kind = "ray"
motion = "linear"
travel = [0.4, 0.2]
period = 10.0
align_to_motion = true
"#,
        )
        .unwrap();
        s.validate(Path::new(".")).unwrap();
        let a = s.instances_for_aspect(2.5, 2.0);
        let b = s.instances_for_aspect(5.0, 2.0);
        let ray = a[0].over[0];
        // At quarter cycle the inward radius is 0.1 + 0.8 * 0.75 = 0.7;
        // viewport aspect 2 converts this to a normalized x offset of 0.35.
        assert!((ray.center_size[0] - 0.35).abs() < 1e-6);
        assert!((ray.center_size[1] - 0.6).abs() < 1e-6);
        assert!((ray.params[0].cos() - 1.0).abs() < 1e-6);
        assert!(b[0].over[0].center_size[0] > ray.center_size[0]);
        let l = a[0].over[1];
        assert!((l.params[0] - 0.5f32.atan()).abs() < 1e-6);
        assert_eq!(s.instances_for_aspect(0.0, 2.0)[0].over[0].color[3], 0.0);
        let end = s.instances_for_aspect(12.5, 2.0);
        assert_eq!(
            bytemuck::cast_slice::<Instance, u8>(&a[0].over),
            bytemuck::cast_slice::<Instance, u8>(&end[0].over)
        );
    }
    #[test]
    fn pixel_layout_keeps_edge_margins_at_different_resolutions_and_scales() {
        let s: Scene = toml::from_str(
            r#"
[[layers]]
name = "HUD"
[[layers.shapes]]
kind = "rectangle"
origin = "top_right"
position = [50.0, 40.0]
position_unit = "px"
size = [240.0, 60.0]
size_unit = "px"
"#,
        )
        .unwrap();
        s.validate(Path::new(".")).unwrap();
        for (w, h, scale) in [(1920., 1080., 1.), (1440., 2560., 1.), (3840., 2160., 2.)] {
            let a = s.instances_for_viewport(0., w, h, scale)[0].over[0].center_size;
            assert!((a[0] * w + a[2] * h / 2. - (w - 50. * scale)).abs() < 0.001);
            assert!((a[1] * h - a[3] * h / 2. - 40. * scale).abs() < 0.001);
            assert!((a[2] * h - 240. * scale).abs() < 0.001);
        }
    }
    #[test]
    fn text_sequence_loops_and_uses_default_when_paused() {
        let source = TextSource::Sequence {
            frames: vec![" ".into(), ".".into()],
            frame_seconds: 0.5,
            default: "-".into(),
        };
        assert_eq!(source.frame(0.0, Some(10.), false), 1);
        assert_eq!(source.frame(0.5, Some(10.), false), 2);
        assert_eq!(source.frame(1.0, Some(10.), false), 1);
        assert_eq!(source.frame(0.5, Some(10.), true), 0);
        assert_eq!(source.frame(10.5, Some(10.), false), 2);
    }
    #[test]
    fn command_day_clock_drives_opposite_orbits() {
        let s: Scene = toml::from_str(
            r#"
day_clock = "clock"
loop_seconds = 120.0
[text_sources.clock]
kind = "command"
command = ["printf", "180"]
interval = 1.0
timeout = 1.0
default = "90"
[[layers]]
name = "orbit"
[[layers.shapes]]
kind = "circle"
motion = "orbit"
day_orbit = true
radius = [0.4, 0.3]
phase = 0.0
[[layers.shapes]]
kind = "circle"
motion = "orbit"
day_orbit = true
radius = [0.4, 0.3]
phase = 0.5
"#,
        )
        .unwrap();
        s.validate(Path::new(".")).unwrap();
        assert_eq!(s.day_phase(Some("180")), 0.5);
        assert_eq!(s.day_phase(Some("360")), 0.25);
        assert_eq!(s.day_phase(Some("0")), 0.0);
        assert_eq!(s.day_phase(Some("NaN")), 0.25);
        assert_eq!(s.day_phase(None), 0.25);
        let a = s.instances_with_day(0.0, 1000.0, 1000.0, 1.0, &audio::Frame::default(), 0.25);
        let b = s.instances_with_day(50.0, 1000.0, 1000.0, 1.0, &audio::Frame::default(), 0.25);
        for i in 0..2 {
            assert_eq!(a[0].over[i].center_size, b[0].over[i].center_size);
        }
        assert!((a[0].over[0].center_size[1] + a[0].over[1].center_size[1] - 1.0).abs() < 0.0001);
    }
    #[test]
    fn scene_repeats() {
        let s: Scene =
            toml::from_str(include_str!("../scenes/pure_black/pure_black.toml")).unwrap();
        let a = s.instances(0.0);
        let b = s.instances(s.loop_seconds.unwrap());
        for (a, b) in a.iter().zip(b.iter()) {
            assert_eq!(
                bytemuck::cast_slice::<Instance, u8>(&a.over),
                bytemuck::cast_slice::<Instance, u8>(&b.over)
            );
            assert_eq!(
                bytemuck::cast_slice::<Instance, u8>(&a.cutout),
                bytemuck::cast_slice::<Instance, u8>(&b.cutout)
            );
        }
        let a = s.instances(0.125);
        let b = s.instances(s.loop_seconds.unwrap() + 0.125);
        for (a, b) in a.iter().zip(b.iter()) {
            assert_eq!(
                bytemuck::cast_slice::<Instance, u8>(&a.over),
                bytemuck::cast_slice::<Instance, u8>(&b.over)
            );
            assert_eq!(
                bytemuck::cast_slice::<Instance, u8>(&a.cutout),
                bytemuck::cast_slice::<Instance, u8>(&b.cutout)
            );
        }
    }
}
