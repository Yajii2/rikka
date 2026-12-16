use rikka_theme::Theme;
use rikka_types::Color;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StateLayer {
    #[default]
    Own,
    Offered,
    Taken,
}

impl StateLayer {
    pub fn take(self) -> Self {
        match self {
            StateLayer::Offered => StateLayer::Taken,
            StateLayer::Own | StateLayer::Taken => StateLayer::Own,
        }
    }

    pub fn is_taken(self) -> bool {
        self == StateLayer::Taken
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Env {
    pub text_color: Color,
    pub font_size: f32,
    pub carried: bool,
    pub leaving: bool,
    pub state_layer: StateLayer,
}

impl Env {
    pub(crate) fn from_theme(theme: &Theme) -> Self {
        Self {
            text_color: theme.palette().text,
            font_size: theme.typography().body_size,
            carried: false,
            leaving: false,
            state_layer: StateLayer::Own,
        }
    }
}
