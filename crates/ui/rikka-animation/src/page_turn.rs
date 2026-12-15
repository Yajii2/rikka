use crate::{Curve, DurationToken, Easing};

pub const TRAVEL: f32 = 28.0;

pub const OUT: Curve = Curve::Tween {
    easing: Easing::EmphasizedAccel,
    duration: DurationToken::Short3,
};

pub const IN_DELAY: DurationToken = DurationToken::Short2;

pub const IN: Curve = Curve::Tween {
    easing: Easing::EmphasizedDecel,
    duration: DurationToken::Short4,
};
