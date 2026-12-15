use crate::abi::{self, Abi};
use crate::diagnostic::{Diagnostic, Span};
use crate::languages::keywords::{RUST, RUST_UNESCAPABLE};
use crate::model::{Api, Primitive};

pub(crate) fn ident(name: &str) -> String {
    match RUST.contains(&name) {
        true => format!("r#{name}"),
        false => name.to_owned(),
    }
}

pub(crate) fn primitive(primitive: Primitive) -> &'static str {
    match primitive {
        Primitive::Bool => "bool",
        Primitive::U8 => "u8",
        Primitive::U16 => "u16",
        Primitive::U32 => "u32",
        Primitive::U64 => "u64",
        Primitive::I32 => "i32",
        Primitive::I64 => "i64",
        Primitive::Usize => "usize",
        Primitive::F32 => "f32",
        Primitive::F64 => "f64",
    }
}

pub(crate) fn escapable(name: &str, span: Span) -> Result<(), Diagnostic> {
    match RUST_UNESCAPABLE.contains(&name) {
        true => Err(Diagnostic::new(
            span,
            format!("`{name}` cannot name a Rust item, variable or field"),
        )),
        false => Ok(()),
    }
}

pub(crate) fn validate_escapable(api: &Api, abi: &Abi) -> Result<(), Diagnostic> {
    for field in api.structs.iter().flat_map(|item| &item.fields) {
        escapable(&field.name, field.span)?;
    }
    for param in api.callbacks.iter().flat_map(|callback| &callback.params) {
        for slot in abi::param_slots(param) {
            escapable(&slot.name, param.span)?;
        }
    }
    for function in &abi.functions {
        for (slot, span) in function.located_slots(api) {
            escapable(&slot.name, span)?;
        }
    }
    Ok(())
}
