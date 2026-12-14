use std::sync::LazyLock;

use rikka_types::Mica;

use crate::fx::effect::{BackdropPass, BackdropShader, PassExtent, PassList};

static MICA_SHADER: LazyLock<BackdropShader> =
    LazyLock::new(|| BackdropShader::builtin(shaders::MICA_FRAG, "rikka.fx.mica"));

const LUMINOSITY_AT: usize = 8;
const ENCODING_AT: usize = 9;

pub(crate) fn tint(mica: Mica, list: &mut PassList) {
    let scale = list.passes.last().map_or(1.0, |pass| pass.scale);
    let color = mica.tint();
    let mut params = [0.0; LUMINOSITY_AT + 1];
    params[..4].copy_from_slice(&[color.r, color.g, color.b, mica.tint_opacity()]);
    params[LUMINOSITY_AT] = mica.luminosity_opacity();
    list.push(
        BackdropPass::new(MICA_SHADER.clone())
            .params(&params)
            .scale(scale)
            .encoding_at(ENCODING_AT)
            .extent(PassExtent::Plan),
    );
}

pub(crate) fn shader() -> BackdropShader {
    MICA_SHADER.clone()
}
