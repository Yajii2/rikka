use animator_effects::{Recipe, recipe_for};
use rikka_app::prelude::*;
use rikka_shader_graph::{Graph, Library, NodeKind};

pub fn node_title(graph: &Graph, library: &Library, kind: &NodeKind) -> Label {
    if let Some(recipe) = recipe_for(graph, kind) {
        return tr!(&recipe.title_key());
    }
    match kind {
        NodeKind::Parameter(name) | NodeKind::Call(name) => Label::from(name.as_str()),
        NodeKind::Constant(constant) if constant.width() > 1 => {
            tr!(
                "animator.node.constant.vector.title",
                width = constant.width()
            )
        }
        NodeKind::Swizzle(mask) => tr!("animator.node.swizzle.title", mask = mask.as_str()),
        NodeKind::Blend(mode) => {
            let mode = tr!(&format!(
                "animator.node.blend.mode.{}",
                snake(&format!("{mode:?}"))
            ));
            tr!("animator.node.blend.title", mode = mode.as_str())
        }
        NodeKind::FunctionInput(name) => {
            tr!("animator.node.function_input.title", name = name.as_str())
        }
        NodeKind::FunctionOutput(name) => {
            tr!("animator.node.function_output.title", name = name.as_str())
        }
        NodeKind::Extern(id) if library.get(id).is_none() => Label::from(id.as_str()),
        _ => tr!(&format!("{}.title", key(kind))),
    }
}

pub fn node_doc(graph: &Graph, library: &Library, kind: &NodeKind) -> Option<Label> {
    if let Some(recipe) = recipe_for(graph, kind) {
        return recipe_summary(recipe);
    }
    match kind {
        NodeKind::Call(name) => match graph.function(name) {
            Some(function) if !function.doc.is_empty() => Some(Label::from(function.doc.as_str())),
            _ => Some(tr!("animator.node.call.doc")),
        },
        NodeKind::Extern(id) if library.get(id).is_none() => None,
        _ => optional(&format!("{}.doc", key(kind))),
    }
}

pub(crate) fn recipe_summary(recipe: &Recipe) -> Option<Label> {
    optional(&recipe.summary_key())
}

fn optional(key: &str) -> Option<Label> {
    rikka_i18n::translate(key).map(|_| tr!(key))
}

fn key(kind: &NodeKind) -> String {
    let name = match kind {
        NodeKind::Op(op) => format!("op.{}", snake(&format!("{op:?}"))),
        NodeKind::Constant(constant) => match constant.width() {
            1 => "constant.number".to_owned(),
            _ => "constant.vector".to_owned(),
        },
        NodeKind::Parameter(_) => "parameter".to_owned(),
        NodeKind::Input(input) => format!("input.{}", snake(&format!("{input:?}"))),
        NodeKind::Swizzle(_) => "swizzle".to_owned(),
        NodeKind::Texture(texture) => format!("texture_map.{}", snake(&format!("{texture:?}"))),
        NodeKind::Fbm(noise) => format!("fbm.{}", snake(&format!("{noise:?}"))),
        NodeKind::Blend(_) => "blend".to_owned(),
        NodeKind::ColorRamp(_) => "color_ramp".to_owned(),
        NodeKind::Curve(_) => "curve".to_owned(),
        NodeKind::Lighting => "lighting".to_owned(),
        NodeKind::Emission => "emission".to_owned(),
        NodeKind::Transparent => "transparent".to_owned(),
        NodeKind::MixShader => "mix_shader".to_owned(),
        NodeKind::AddShader => "add_shader".to_owned(),
        NodeKind::ShaderToRgb => "shader_to_rgb".to_owned(),
        NodeKind::Layer(layer) => format!("layer.{}", layer.name()),
        NodeKind::Sample => "sample".to_owned(),
        NodeKind::Extern(id) => id.clone(),
        NodeKind::Call(_) => "call".to_owned(),
        NodeKind::FunctionInput(_) => "function_input".to_owned(),
        NodeKind::FunctionOutput(_) => "function_output".to_owned(),
        NodeKind::Output => "output".to_owned(),
    };
    format!("animator.node.{name}")
}

fn snake(debug: &str) -> String {
    let mut name = String::with_capacity(debug.len() + 4);
    let mut after_lower = false;
    for letter in debug.chars() {
        match letter {
            '(' => {
                name.push('_');
                after_lower = false;
            }
            ')' | ' ' => {}
            upper if upper.is_uppercase() => {
                if after_lower {
                    name.push('_');
                }
                name.extend(upper.to_lowercase());
                after_lower = false;
            }
            other => {
                name.push(other);
                after_lower = other.is_lowercase() || other.is_ascii_digit();
            }
        }
    }
    name
}
