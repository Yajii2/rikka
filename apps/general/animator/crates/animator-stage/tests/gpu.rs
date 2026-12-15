use std::sync::Arc;
use std::time::{Duration, Instant};

use animator_cast::{Clock, LoadedProp, Prop, PropTrack};
use animator_look::{Look, Name, SCREEN_MATERIAL, screen_material, shared_library};
use animator_panorama::{EYE_DISTANCE, Panorama, Rig};
use animator_prop::{Board, BuiltinModel, PropLevels};
use animator_screen::{Display, Fit, Source};
use animator_shader::{SharedCompiler, SharedShaders};
use animator_stage::{
    Capture, CaptureView, Dressing, PanoramaRecorder, Render, Stage, StageScene, replica,
};
use rikka_physics_tailor::Quality;
use rikka_shader_graph::{Builder, Graph, GraphKind, NodeKind};
use rikka_sync::Mutex;
use rikka_types::PixelSize;
use rikka_viewport::{SceneCtx, ViewportScene};

const SIZE: u32 = 48;
const WALL: &str = "Wall";
const FILMING: &str = "Filming";
const PATIENCE: Duration = Duration::from_secs(150);
const PANORAMA_WIDTH: u32 = 128;

fn red() -> Graph {
    let library = shared_library();
    let mut builder = Builder::new(GraphKind::Material, library);
    let glow = builder.shader(NodeKind::Emission, [("color", [1.0, 0.0, 0.0].into())]);
    builder.output([("surface", glow.into())]);
    builder.finish().expect("a red material")
}

fn compile(shaders: &SharedShaders, compiler: &SharedCompiler, key: &str, graph: &Graph) {
    let job = shaders
        .lock()
        .request(key, 1, graph, &Arc::new(shared_library().clone()))
        .expect("a compile job");
    let compiler = compiler.get().expect("libslang loads");
    let outcome = job.run(&compiler);
    assert!(shaders.lock().finish(outcome).is_none());
}

fn item(
    name: &str,
    builtin: Option<BuiltinModel>,
    levels: PropLevels,
) -> (Prop, Option<rikka_model_gpu::Prepared>) {
    match builtin {
        Some(builtin) => {
            let LoadedProp { mut prop, prepared } = Prop::builtin(name.to_owned(), builtin, None);
            prop.motion.levels = levels;
            (prop, Some(prepared))
        }
        None => {
            let mut prop = Prop::camera(name.to_owned());
            prop.motion.levels = levels;
            (prop, None)
        }
    }
}

fn is_red(pixel: &[u8]) -> bool {
    pixel[0] > 180 && pixel[1] < 70 && pixel[2] < 70
}

#[test]
fn panoramas_put_what_lies_ahead_in_the_middle() {
    let (_gpu, renderer) = rikka_test_renderer::renderer_3d("animator-panorama-test")
        .expect("a Vulkan device for the stage")
        .split();
    let shaders = SharedShaders::default();
    let compiler = SharedCompiler::default();
    let wall_graph = red();
    compile(&shaders, &compiler, WALL, &wall_graph);
    let mut look = Look::default();
    look.materials.insert(WALL.into(), Arc::new(wall_graph));
    look.slots.assign(Name::new(WALL), 0, Some(WALL.into()));
    let (wall, prepared) = item(
        WALL,
        Some(BuiltinModel::Board(Board {
            width: 8.0,
            height: 8.0,
        })),
        PropLevels {
            y: -3.0,
            z: -6.0,
            ..PropLevels::default()
        },
    );
    let mut stage = Stage::new(Arc::new(Mutex::new(Clock::default())), false, Quality::Low);
    stage.supply_prop(wall.id, prepared.expect("a built-in board"));
    stage.set_props(&[PropTrack::new(Arc::new(wall))]);
    stage.set_look(Arc::new(look));
    let stage = Arc::new(Mutex::new(stage));
    let render = Arc::new(Mutex::new(Render::new(
        false,
        Dressing::new(shaders, compiler),
    )));
    let rig = Rig::new(Panorama::Mono, PANORAMA_WIDTH, EYE_DISTANCE);
    let frame = rig.frame();
    let mut recorder = PanoramaRecorder::open(replica(&stage, &render), renderer, rig)
        .expect("a panorama recorder");
    let mut picture = Vec::new();
    recorder
        .render_frame(0.0, &[], &mut picture)
        .expect("a stitched frame");
    assert_eq!(picture.len(), (frame.width * frame.height * 4) as usize);
    let pixel = |x: u32, y: u32| {
        let at = ((y * frame.width + x) * 4) as usize;
        &picture[at..at + 4]
    };
    let middle = frame.height / 2;
    assert!(
        is_red(pixel(frame.width / 2, middle)),
        "the wall ahead fills the middle of the panorama: {:?}",
        pixel(frame.width / 2, middle)
    );
    assert!(
        !is_red(pixel(0, middle)),
        "nothing red stands behind: {:?}",
        pixel(0, middle)
    );
}

#[test]
fn a_board_shows_what_a_camera_item_films() {
    let mut renderer = rikka_test_renderer::renderer_3d("animator-screen-test")
        .expect("a Vulkan device for the stage");
    let shaders = SharedShaders::default();
    let compiler = SharedCompiler::default();
    let wall_graph = red();
    let screen_graph = screen_material(
        shared_library(),
        &Display {
            source: Source::Camera(FILMING.into()),
            fit: Fit::Fill,
        },
    )
    .expect("a screen material");
    compile(&shaders, &compiler, WALL, &wall_graph);
    compile(&shaders, &compiler, SCREEN_MATERIAL, &screen_graph);

    let mut look = Look::default();
    look.materials.insert(WALL.into(), Arc::new(wall_graph));
    look.materials
        .insert(SCREEN_MATERIAL.into(), Arc::new(screen_graph));
    look.slots.assign(Name::new(WALL), 0, Some(WALL.into()));
    look.slots
        .assign(Name::new("TV"), 0, Some(SCREEN_MATERIAL.into()));

    let at = |x: f32, y: f32, z: f32| PropLevels {
        x,
        y,
        z,
        fov: 50.0,
        ..PropLevels::default()
    };
    let wall = Board {
        width: 8.0,
        height: 8.0,
    };
    let props = [
        item(WALL, Some(BuiltinModel::Board(wall)), at(0.0, -2.0, -6.0)),
        item(
            "TV",
            Some(BuiltinModel::Board(Board::default())),
            at(0.0, 0.0, 0.0),
        ),
        item(FILMING, None, at(0.0, 2.0, -2.0)),
        item("Viewer", None, at(0.0, 0.45, 1.2)),
    ];
    let viewer = props[3].0.id;
    let mut stage = Stage::new(Arc::new(Mutex::new(Clock::default())), false, Quality::Low);
    let tracks: Vec<PropTrack> = props
        .into_iter()
        .map(|(prop, prepared)| {
            if let Some(prepared) = prepared {
                stage.supply_prop(prop.id, prepared);
            }
            PropTrack::new(Arc::new(prop))
        })
        .collect();
    stage.set_props(&tracks);
    stage.set_look(Arc::new(look));
    stage.look_through(Some(viewer));
    let (done, mut pictures) = tokio::sync::oneshot::channel();
    stage.capture(Capture {
        frames: vec![0],
        view: CaptureView::Free,
        size: PixelSize::new(SIZE, SIZE),
        done,
    });
    let stage = Arc::new(Mutex::new(stage));
    let render = Arc::new(Mutex::new(Render::new(
        false,
        Dressing::new(shaders, compiler),
    )));
    let mut scene = StageScene::new(&stage, &render);
    let uploads = renderer.uploads();
    let deadline = Instant::now() + PATIENCE;
    let picture = loop {
        let draft = scene.build(SceneCtx {
            gpu: renderer.gpu(),
            uploads: &uploads,
            width: SIZE,
            height: SIZE,
        });
        if let Some(draft) = draft {
            scene.record(draft, &mut renderer);
        }
        match pictures.try_recv() {
            Ok(result) => break result.expect("the capture renders").remove(0),
            Err(_) => assert!(Instant::now() < deadline, "the capture finishes in time"),
        }
    };
    let centre = ((SIZE / 2 * SIZE + SIZE / 2) * 4) as usize;
    let pixel = &picture.rgba[centre..centre + 3];
    assert!(
        is_red(pixel),
        "the board in the middle of the view shows the red wall the camera item films: {pixel:?}"
    );
}
