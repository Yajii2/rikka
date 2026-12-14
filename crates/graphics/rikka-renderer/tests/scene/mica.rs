use rikka_renderer::{Blur, Node, Scene};
use rikka_test_renderer::TestRenderer;
use rikka_types::{Color, Mica, Rect};

const SIDE: u32 = 128;
const HALF: f32 = SIDE as f32 / 2.0;
const TOLERANCE: i32 = 3;

const ORANGE: Color = Color::rgb(0.9, 0.4, 0.1);
const SKY: Color = Color::rgb(0.2, 0.5, 0.95);

fn renderer() -> TestRenderer {
    rikka_test_renderer::renderer("rikka-renderer-mica")
        .expect("a Vulkan 1.3 device is required for these tests")
}

fn lum([r, g, b]: [f32; 3]) -> f32 {
    0.3 * r + 0.59 * g + 0.11 * b
}

fn clip_color(color: [f32; 3]) -> [f32; 3] {
    let l = lum(color);
    let low = color.iter().copied().fold(f32::INFINITY, f32::min);
    let high = color.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let mut color = color;
    if low < 0.0 {
        color = color.map(|c| l + (c - l) * l / (l - low));
    }
    if high > 1.0 {
        color = color.map(|c| l + (c - l) * (1.0 - l) / (high - l));
    }
    color
}

fn set_lum(color: [f32; 3], l: f32) -> [f32; 3] {
    let shift = l - lum(color);
    clip_color(color.map(|c| c + shift))
}

fn lerp(from: [f32; 3], to: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|at| from[at] + (to[at] - from[at]) * t)
}

fn expected(backdrop: Color, mica: Mica) -> [i32; 3] {
    let backdrop = [backdrop.r, backdrop.g, backdrop.b];
    let tint = mica.tint();
    let tint = [tint.r, tint.g, tint.b];
    let luminous = lerp(
        backdrop,
        set_lum(backdrop, lum(tint)),
        mica.luminosity_opacity(),
    );
    let colored = lerp(luminous, set_lum(tint, lum(luminous)), mica.tint_opacity());
    colored.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as i32)
}

fn drawn(renderer: &mut TestRenderer, mica: Mica) -> Vec<u8> {
    let mut scene = Scene::new();
    scene.set_background(Color::BLACK);
    scene.insert(Node::rect(Rect::new(0.0, 0.0, HALF, SIDE as f32)).fill(ORANGE));
    scene.insert(Node::rect(Rect::new(HALF, 0.0, HALF, SIDE as f32)).fill(SKY));
    scene.insert(
        Node::rect(Rect::new(0.0, 0.0, SIDE as f32, SIDE as f32))
            .fill(Color::TRANSPARENT)
            .backdrop(Blur::with_radius(4.0).with_mica(Some(mica)))
            .z(1),
    );
    let mut target = renderer.create_target(SIDE, SIDE).unwrap();
    renderer.draw(&mut scene, &mut target).unwrap();
    renderer.read_pixels(&mut target).unwrap()
}

fn pixel(pixels: &[u8], x: u32, y: u32) -> [i32; 3] {
    let at = ((y * SIDE + x) * 4) as usize;
    [0, 1, 2].map(|channel| i32::from(pixels[at + channel]))
}

#[test]
fn mica_follows_the_winui_recipe() {
    let cases = [
        (
            "mica dark",
            Mica::new(Color::hex(0x202020)).with_tint_opacity(0.8),
        ),
        (
            "mica light",
            Mica::new(Color::hex(0xF3F3F3)).with_tint_opacity(0.5),
        ),
        (
            "mica alt dark",
            Mica::new(Color::hex(0x0A0A0A)).with_tint_opacity(0.0),
        ),
        (
            "mica alt light",
            Mica::new(Color::hex(0xDADADA)).with_tint_opacity(0.5),
        ),
        (
            "half luminosity",
            Mica::new(Color::hex(0x7A3FA0))
                .with_tint_opacity(0.3)
                .with_luminosity_opacity(0.5),
        ),
    ];
    let mut renderer = renderer();
    for (name, mica) in cases {
        let pixels = drawn(&mut renderer, mica);
        for (backdrop, x) in [(ORANGE, SIDE / 4), (SKY, SIDE * 3 / 4)] {
            let got = pixel(&pixels, x, SIDE / 2);
            let want = expected(backdrop, mica);
            let off = (0..3).map(|at| (got[at] - want[at]).abs()).max().unwrap();
            assert!(
                off <= TOLERANCE,
                "{name} over {backdrop:?}: got {got:?}, want {want:?}"
            );
        }
    }
}
