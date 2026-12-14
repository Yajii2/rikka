use rikka_types::{Color, Point, RoundedRect};

const SIGMA_PER_SOFTNESS: f32 = 0.5;

const SIGMA_REACH: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
#[must_use]
pub struct Shadows {
    softness: f32,
    spread: f32,
    offset: Point,
    color: Color,
    focused: f32,
    unfocused: f32,
}

impl Shadows {
    pub fn new(softness: f32, color: Color) -> Self {
        Self {
            softness: softness.max(0.0),
            spread: 0.0,
            offset: Point::ZERO,
            color: color.with_alpha(1.0),
            focused: 1.0,
            unfocused: 1.0,
        }
    }

    pub fn with_spread(mut self, spread: f32) -> Self {
        self.spread = spread;
        self
    }

    pub fn with_offset(mut self, offset: Point) -> Self {
        self.offset = offset;
        self
    }

    pub fn with_opacity(mut self, focused: f32, unfocused: f32) -> Self {
        self.focused = focused.clamp(0.0, 1.0);
        self.unfocused = unfocused.clamp(0.0, 1.0);
        self
    }

    #[must_use]
    pub fn softness(&self) -> f32 {
        self.softness
    }

    #[must_use]
    pub fn spread(&self) -> f32 {
        self.spread
    }

    #[must_use]
    pub fn offset(&self) -> Point {
        self.offset
    }

    #[must_use]
    pub fn sigma(&self, zoom: f32) -> f32 {
        self.softness * SIGMA_PER_SOFTNESS * zoom
    }

    #[must_use]
    pub fn ink(&self, focus: f32) -> Color {
        let focus = focus.clamp(0.0, 1.0);
        let alpha = self.unfocused + (self.focused - self.unfocused) * focus;
        self.color.with_alpha(alpha)
    }

    pub fn cast(&self, caster: RoundedRect, zoom: f32) -> RoundedRect {
        caster
            .spread(self.spread * zoom)
            .translate(Point::new(self.offset.x * zoom, self.offset.y * zoom))
    }

    #[must_use]
    pub fn reach(&self) -> f32 {
        let offset = self.offset.x.abs().max(self.offset.y.abs());
        (self.sigma(1.0) * SIGMA_REACH + self.spread + offset).max(0.0)
    }
}
