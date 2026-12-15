use crate::languages::projection::Linker;
use crate::languages::rust::layout::{self, INDENT, pad};
use crate::languages::rust::spelling::Spelling;
use crate::languages::rust_names::primitive;
use crate::languages::rustdoc;
use crate::model::{Enum, Id, Openness, Primitive, Struct};
use crate::names::{pascal, screaming, spaced};

pub(super) fn derives(item: &Struct) -> &'static str {
    let exact = item
        .fields
        .iter()
        .all(|field| !matches!(field.ty, Primitive::F32 | Primitive::F64));
    match exact {
        true => "Clone, Copy, Debug, Default, PartialEq, Eq, Hash",
        false => "Clone, Copy, Debug, Default, PartialEq",
    }
}

pub(super) fn constants(spelling: &Spelling) -> Vec<String> {
    let api = spelling.api;
    api.constants
        .iter()
        .map(|constant| {
            format!(
                "{}pub const {}: {} = {};\n",
                rustdoc::outer("", &spelling.body(&constant.doc.body)),
                screaming(&constant.name),
                primitive(constant.ty),
                spelling.sys(&spelling.c.macro_name(&constant.name))
            )
        })
        .collect()
}

pub(super) fn structs(spelling: &Spelling) -> Vec<String> {
    let api = spelling.api;
    api.structs
        .iter()
        .map(|item| {
            let name = pascal(&item.name);
            let raw = spelling.sys_type(&item.name);
            let mut out = rustdoc::outer("", &spelling.body(&item.doc.body));
            out.push_str(&format!(
                "#[derive({})]\npub struct {name} {{\n",
                derives(item)
            ));
            for field in &item.fields {
                out.push_str(&rustdoc::outer(
                    &pad(INDENT),
                    &spelling.body(&field.doc.body),
                ));
                out.push_str(&format!(
                    "    pub {}: {},\n",
                    spelling.ident(&field.name),
                    primitive(field.ty)
                ));
            }
            out.push_str("}\n");
            let fields: Vec<String> = item
                .fields
                .iter()
                .map(|field| {
                    let field = spelling.ident(&field.name);
                    format!("{field}: value.{field}")
                })
                .collect();
            for (from, to) in [(raw.as_str(), name.as_str()), (name.as_str(), raw.as_str())] {
                out.push_str(&format!(
                    "\nimpl From<{from}> for {to} {{\n    fn from(value: {from}) -> Self {{\n"
                ));
                for line in layout::struct_literal(2 * INDENT, "", "Self", &fields, "") {
                    out.push_str(&line);
                    out.push('\n');
                }
                out.push_str("    }\n}\n");
            }
            out
        })
        .collect()
}

pub(super) fn enums(spelling: &Spelling, received: &[Id<Enum>]) -> Vec<String> {
    let api = spelling.api;
    Id::all(&api.enums)
        .map(|id| {
            let item = &api[id];
            let name = spelling.enumeration(id);
            let raw = spelling.sys_type(&item.name);
            let mut paragraphs = spelling.body(&item.doc.body);
            match item.openness {
                Openness::Open => {
                    paragraphs.push(format!("Open: any value converts, as in `{name}(0x61)`."));
                    let mut out = rustdoc::outer("", &paragraphs);
                    out.push_str(&format!(
                        "#[repr(transparent)]\n#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub struct {name}(pub u32);\n\nimpl {name} {{\n"
                    ));
                    let constants: Vec<String> = item
                        .variants
                        .iter()
                        .enumerate()
                        .map(|(index, variant)| {
                            format!(
                                "{}    pub const {}: Self = Self({});\n",
                                rustdoc::outer(&pad(INDENT), &spelling.body(&variant.doc.body)),
                                spelling.variant(id, index),
                                spelling.sys(&spelling.c.variant(id, index))
                            )
                        })
                        .collect();
                    out.push_str(&constants.join(""));
                    out.push_str("}\n");
                    out
                }
                Openness::Closed => {
                    let mut out = rustdoc::outer("", &paragraphs);
                    out.push_str(&format!(
                        "#[repr(u32)]\n#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub enum {name} {{\n"
                    ));
                    for (index, variant) in item.variants.iter().enumerate() {
                        out.push_str(&rustdoc::outer(&pad(INDENT), &spelling.body(&variant.doc.body)));
                        out.push_str(&format!(
                            "    {} = {},\n",
                            spelling.variant(id, index),
                            spelling.sys(&spelling.c.variant(id, index))
                        ));
                    }
                    out.push_str("}\n");
                    if received.contains(&id) {
                        out.push_str(&from_raw(spelling, id, &name, &raw));
                    }
                    if item.error.is_some() {
                        out.push_str(&display(spelling, id, &name));
                    }
                    out
                }
            }
        })
        .collect()
}

fn from_raw(spelling: &Spelling, id: Id<Enum>, name: &str, raw: &str) -> String {
    let item = &spelling.api[id];
    let mut out =
        format!("\nimpl {name} {{\n    fn from_raw(raw: {raw}) -> Self {{\n        match raw {{\n");
    for index in 0..item.variants.len() {
        out.push_str(&format!(
            "            {} => Self::{},\n",
            spelling.sys(&spelling.c.variant(id, index)),
            spelling.variant(id, index)
        ));
    }
    out.push_str(&format!(
        "            _ => runtime::unknown(\"{name}\", raw),\n        }}\n    }}\n}}\n"
    ));
    out
}

fn display(spelling: &Spelling, id: Id<Enum>, name: &str) -> String {
    let item = &spelling.api[id];
    let mut out = format!(
        "\nimpl fmt::Display for {name} {{\n    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {{\n        formatter.write_str(match self {{\n"
    );
    for (index, variant) in item.variants.iter().enumerate() {
        out.push_str(&format!(
            "            Self::{} => \"{}\",\n",
            spelling.variant(id, index),
            spaced(&variant.name)
        ));
    }
    out.push_str("        })\n    }\n}\n");
    out
}

pub(super) fn flags(spelling: &Spelling) -> Vec<String> {
    let api = spelling.api;
    Id::all(&api.flags)
        .map(|id| {
            let item = &api[id];
            let mut out = "bitflags::bitflags! {\n".to_owned();
            out.push_str(&rustdoc::outer(&pad(INDENT), &spelling.body(&item.doc.body)));
            out.push_str(&format!(
                "    #[repr(transparent)]\n    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\n    pub struct {}: u32 {{\n",
                spelling.flags(id)
            ));
            for (index, flag) in item.flags.iter().enumerate() {
                out.push_str(&rustdoc::outer(&pad(2 * INDENT), &spelling.body(&flag.doc.body)));
                out.push_str(&format!(
                    "        const {} = {};\n",
                    spelling.flag(id, index),
                    spelling.sys(&spelling.c.flag(id, index))
                ));
            }
            out.push_str("    }\n}\n");
            out
        })
        .collect()
}
