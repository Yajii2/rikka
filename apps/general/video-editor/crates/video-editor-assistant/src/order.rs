use std::path::PathBuf;

use rikka_effects::Effect;
use rikka_figure::{ShapeKind, TextAlign};
use rikka_keyframe::Easing;
use rikka_types::{Color, Point};
use serde_json::{Map, Value as Json};
use video_editor_export::{Preset, Target};
use video_editor_project::{
    AnimationPresetKind, Direction, Edge, FadeShape, Interpolation, LoopKind, MarkerColor, Media,
    MediaId, Placing, Project, Rate, Streams, TransitionAlignment, TransitionKind,
};

use crate::time::{Length, Span, Time};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ClipRef(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MediaRef {
    Path(PathBuf),
    Id(u64),
}

impl MediaRef {
    #[must_use]
    pub fn find<'a>(&self, project: &'a Project) -> Option<&'a Media> {
        match self {
            MediaRef::Id(number) => project.media(MediaId::from_number(*number)),
            MediaRef::Path(path) => project
                .all_media()
                .map(|(_, media)| media)
                .find(|media| media.path() == path),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Program,
    Media(MediaRef),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Project(ProjectOrder),
    Media(Vec<PathBuf>),
    Shots(ShotsOrder),
    Listen(ListenOrder),
    View(ViewOrder),
    Change(Change),
    Settings(SettingsOrder),
    History(HistoryOrder),
    Save(Option<PathBuf>),
    Open(OpenOrder),
    New(NewOrder),
    Export(ExportOrder),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectOrder {
    pub clip: Option<ClipRef>,
    pub span: Option<Span>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShotsOrder {
    pub media: MediaRef,
    pub sheet: bool,
    pub width: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ListenOrder {
    pub source: Source,
    pub span: Option<Span>,
    pub silence: f32,
    pub shortest: Length,
    pub beats: bool,
    pub curve: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Frames {
    At(Vec<Time>),
    Spread { span: Option<Span>, count: u32 },
    Cuts { span: Option<Span> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ViewOrder {
    pub source: Source,
    pub frames: Frames,
    pub width: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub name: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Edit(EditStep),
    Item(Box<ItemStep>),
    Effect(EffectStep),
    Animate(AnimateStep),
    Transition(TransitionStep),
    Sound(SoundStep),
    Marker(MarkerStep),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Excerpt {
    pub media: MediaRef,
    pub from: Time,
    pub to: Time,
    pub streams: Streams,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Targets {
    pub clips: Vec<ClipRef>,
    pub alone: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shift {
    By(Length),
    To(Time),
}

#[derive(Clone, Debug, PartialEq)]
pub enum EditStep {
    Lay {
        excerpts: Vec<Excerpt>,
        at: Time,
        layer: usize,
        placing: Placing,
    },
    Move {
        targets: Targets,
        shift: Option<Shift>,
        layers: i32,
    },
    Trim {
        targets: Targets,
        edge: Edge,
        shift: Shift,
        ripple: bool,
    },
    Roll {
        targets: Targets,
        edge: Edge,
        shift: Shift,
    },
    Slip {
        targets: Targets,
        by: Length,
    },
    Slide {
        targets: Targets,
        by: Length,
    },
    Split {
        targets: Option<Targets>,
        at: Time,
    },
    Delete {
        targets: Targets,
        ripple: bool,
    },
    Extract {
        spans: Vec<Span>,
    },
    Speed {
        targets: Targets,
        percent: f32,
    },
    Detach {
        clips: Vec<ClipRef>,
    },
    Link {
        clips: Vec<ClipRef>,
    },
    Unlink {
        clips: Vec<ClipRef>,
    },
    Layer {
        layer: usize,
        shown: Option<bool>,
        locked: Option<bool>,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub position: Option<Point>,
    pub anchor: Option<Point>,
    pub zoom: Option<f32>,
    pub aspect: Option<f32>,
    pub rotation: Option<f32>,
    pub opacity: Option<f32>,
    pub three_d: Option<bool>,
    pub depth: Option<f32>,
    pub tilt_x: Option<f32>,
    pub tilt_y: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stroke {
    pub color: Color,
    pub width: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowLook {
    pub color: Color,
    pub offset: Point,
    pub blur: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandLook {
    pub color: Color,
    pub padding: f32,
    pub radius: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLook {
    pub text: Option<String>,
    pub font: Option<String>,
    pub size: Option<f32>,
    pub weight: Option<u16>,
    pub italic: Option<bool>,
    pub color: Option<Color>,
    pub align: Option<TextAlign>,
    pub wrap: Option<Option<u32>>,
    pub letter_spacing: Option<f32>,
    pub line_spacing: Option<f32>,
    pub outlines: Option<Vec<Stroke>>,
    pub shadow: Option<Option<ShadowLook>>,
    pub band: Option<Option<BandLook>>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShapeLook {
    pub shape: Option<ShapeKind>,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub corner: Option<f32>,
    pub sides: Option<u32>,
    pub points: Option<u32>,
    pub fill: Option<Option<Color>>,
    pub stroke: Option<Option<Stroke>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Timing {
    pub at: Time,
    pub until: Option<Time>,
    pub length: Option<Length>,
    pub layer: Option<usize>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct FootageLook {
    pub radius: Option<f32>,
    pub flip_horizontal: Option<bool>,
    pub flip_vertical: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RegionLook {
    pub whole: Option<bool>,
    pub shape: ShapeLook,
    pub feather: Option<f32>,
    pub invert: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CameraLook {
    pub interest: Option<Point>,
    pub dolly: Option<f32>,
    pub zoom: Option<f32>,
    pub roll: Option<f32>,
    pub pan: Option<f32>,
    pub tilt: Option<f32>,
    pub angle: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Caption {
    pub text: String,
    pub from: Time,
    pub to: Time,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ItemStep {
    Text {
        timing: Timing,
        look: TextLook,
        place: Place,
    },
    Shape {
        timing: Timing,
        look: ShapeLook,
        place: Place,
    },
    Line {
        timing: Timing,
        from: Point,
        to: Point,
        stroke: Stroke,
        arrow: bool,
    },
    Range {
        timing: Timing,
        look: RegionLook,
        place: Place,
        effect: Option<Effect>,
    },
    Camera {
        timing: Timing,
        look: CameraLook,
    },
    Set {
        clip: ClipRef,
        place: Place,
        text: TextLook,
        shape: ShapeLook,
        footage: FootageLook,
        region: RegionLook,
        camera: CameraLook,
    },
    Captions {
        captions: Vec<Caption>,
        look: TextLook,
        place: Place,
        layer: Option<usize>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum EffectStep {
    Add {
        clips: Vec<ClipRef>,
        effect: Effect,
    },
    Set {
        clip: ClipRef,
        slot: usize,
        retune: Retune,
    },
    Remove {
        clip: ClipRef,
        slot: usize,
    },
    Move {
        clip: ClipRef,
        slot: usize,
        to: usize,
    },
    Enable {
        clip: ClipRef,
        slot: usize,
        on: bool,
    },
    Clear {
        clips: Vec<ClipRef>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Retune {
    Settings(Map<String, Json>),
    Lookup(Effect),
}

#[derive(Clone, Debug, PartialEq)]
pub enum KeyValue {
    Number(f32),
    Point(Point),
    Color(Color),
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyOrder {
    pub at: Time,
    pub value: Option<KeyValue>,
    pub ease: Option<Interpolation>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    In,
    Out,
    Loop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PresetChoice {
    None,
    Enter(AnimationPresetKind),
    Repeat(LoopKind),
}

#[derive(Clone, Debug, PartialEq)]
pub enum AnimateStep {
    Key {
        clip: ClipRef,
        property: String,
        keys: Vec<KeyOrder>,
    },
    Unkey {
        clip: ClipRef,
        property: String,
        at: Option<Time>,
    },
    Tween {
        clip: ClipRef,
        on: Option<bool>,
        ease: Option<Easing>,
        reverse: bool,
    },
    Preset {
        clip: ClipRef,
        way: Way,
        choice: PresetChoice,
        length: Option<Length>,
        ease: Option<Easing>,
        strength: Option<f32>,
        direction: Option<Direction>,
        letters: Option<Option<f32>>,
    },
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransitionTuning {
    pub amount: Option<f32>,
    pub softness: Option<f32>,
    pub blur: Option<f32>,
    pub size: Option<f32>,
    pub shutter: Option<f32>,
    pub tint: Option<Color>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TransitionStep {
    Set {
        clip: ClipRef,
        edge: Edge,
        kind: TransitionKind,
        length: Option<Length>,
        align: Option<TransitionAlignment>,
        direction: Option<Direction>,
        ease: Option<Easing>,
        tuning: TransitionTuning,
        sound: Option<bool>,
    },
    Remove {
        clip: ClipRef,
        edge: Edge,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ducking {
    Clips(Vec<ClipRef>),
    Layers(Vec<usize>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum SoundStep {
    Level {
        targets: Targets,
        volume: Option<f32>,
        pan: Option<f32>,
        mute: Option<bool>,
        fade_in: Option<Length>,
        fade_out: Option<Length>,
        shape: Option<FadeShape>,
    },
    Normalize {
        clips: Vec<ClipRef>,
        lufs: f32,
    },
    Duck {
        clips: Vec<ClipRef>,
        under: Ducking,
        by: f32,
        ramp: Length,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct MarkerLook {
    pub length: Option<Length>,
    pub name: Option<String>,
    pub note: Option<String>,
    pub color: Option<MarkerColor>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MarkerStep {
    Add {
        clip: Option<ClipRef>,
        at: Time,
        look: MarkerLook,
    },
    Set {
        clip: Option<ClipRef>,
        marker: u64,
        at: Option<Time>,
        look: MarkerLook,
    },
    Remove {
        clip: Option<ClipRef>,
        marker: u64,
    },
    Clear {
        clip: Option<ClipRef>,
    },
    MarkIn(Time),
    MarkOut(Time),
    ClearMarks,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsOrder {
    pub name: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub rate: Option<Rate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryOrder {
    Undo(u32),
    Redo(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpenOrder {
    pub path: PathBuf,
    pub discard: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewOrder {
    pub discard: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ExportRange {
    Whole,
    Marks,
    Span(Span),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExportOrder {
    pub target: Target,
    pub quality: Option<Preset>,
    pub path: Option<PathBuf>,
    pub range: ExportRange,
    pub at: Option<Time>,
    pub short_side: Option<u32>,
    pub overwrite: bool,
}
