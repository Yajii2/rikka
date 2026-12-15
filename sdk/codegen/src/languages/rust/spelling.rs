use crate::abi::{Function, Origin, Slot, SlotType};
use crate::languages::c;
use crate::languages::projection::{Linker, SETTER, builder_name, chained, is_modifier};
use crate::languages::rust_names::{ident, primitive};
use crate::model::{
    Api, Class, Element, Enum, Flags, Id, Input, Lifetime, Member, Openness, Target, Value,
};
use crate::names::{pascal, screaming};

pub(super) const ELEMENT: &str = "Element";
pub(super) const ERROR: &str = "Error";
pub(super) const SYS: &str = "sys";
const CONSTRUCTOR: &str = "from_";
const DEFAULT_CONSTRUCTOR: &str = "new";
pub(super) const DESTROY_FN: &str = "destroy_fn";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Path {
    Sys,
    Local,
}

pub(super) struct Spelling<'a> {
    pub(super) api: &'a Api,
    pub(super) c: c::Spelling<'a>,
}

impl<'a> Spelling<'a> {
    pub(super) fn new(api: &'a Api) -> Self {
        Self {
            api,
            c: c::Spelling::new(api),
        }
    }

    pub(super) fn ident(&self, name: &str) -> String {
        ident(name)
    }

    pub(super) fn class(&self, class: Id<Class>) -> String {
        pascal(&self.api[class].name)
    }

    pub(super) fn enumeration(&self, id: Id<Enum>) -> String {
        pascal(&self.api[id].name)
    }

    pub(super) fn flags(&self, id: Id<Flags>) -> String {
        pascal(&self.api[id].name)
    }

    pub(super) fn variant(&self, id: Id<Enum>, index: usize) -> String {
        let item = &self.api[id];
        match item.openness {
            Openness::Open => screaming(&item.variants[index].name),
            Openness::Closed => pascal(&item.variants[index].name),
        }
    }

    pub(super) fn flag(&self, id: Id<Flags>, index: usize) -> String {
        screaming(&self.api[id].flags[index].name)
    }

    pub(super) fn member(&self, class: Id<Class>, index: usize) -> String {
        let owner = &self.api[class];
        match &owner.members[index] {
            Member::Constructor(constructor) => match &constructor.name {
                None => DEFAULT_CONSTRUCTOR.to_owned(),
                Some(name) => self.ident(&format!("{CONSTRUCTOR}{name}")),
            },
            Member::Method(method) => self.ident(builder_name(method, chained(owner, method))),
            Member::Property(property) => self.ident(&property.name),
            Member::Declaration(declaration) => self.ident(&declaration.name),
        }
    }

    pub(super) fn setter(&self, class: Id<Class>, index: usize) -> String {
        match self.api.member(class, index) {
            Member::Property(property) => self.ident(&format!("{SETTER}{}", property.name)),
            _ => unreachable!("only properties have setters"),
        }
    }

    pub(super) fn owner(&self, class: Id<Class>, index: usize) -> String {
        match is_modifier(self.api, class, index) {
            true => ELEMENT.to_owned(),
            false => self.class(class),
        }
    }

    pub(super) fn value(&self, value: Value) -> String {
        match value {
            Value::Primitive(primitive) => self::primitive(primitive).to_owned(),
            Value::Struct(id) => pascal(&self.api[id].name),
            Value::Enum(id) => self.enumeration(id),
            Value::Flags(id) => self.flags(id),
        }
    }

    pub(super) fn is_error(&self, value: Value) -> bool {
        matches!(value, Value::Enum(id) if self.api[id].error.is_some())
    }

    pub(super) fn is_scoped(&self, class: Id<Class>) -> bool {
        self.api[class].lifetime == Lifetime::Scoped
    }

    pub(super) fn sys(&self, name: &str) -> String {
        format!("{SYS}::{name}")
    }

    pub(super) fn raw_type(&self, name: &str, path: Path) -> String {
        let raw = self.c.type_name(name);
        match path {
            Path::Sys => self.sys(&raw),
            Path::Local => raw,
        }
    }

    pub(super) fn sys_type(&self, name: &str) -> String {
        self.raw_type(name, Path::Sys)
    }

    pub(super) fn sys_class(&self, class: Id<Class>) -> String {
        self.sys_type(&self.api[class].name)
    }

    pub(super) fn sys_function(&self, function: &Function) -> String {
        self.sys(&self.c.abi_function(function))
    }

    pub(super) fn sys_origin(&self, origin: Origin) -> String {
        self.sys(&self.c.function(origin))
    }

    pub(super) fn raw_value(&self, value: Value, path: Path) -> String {
        let api = self.api;
        match value {
            Value::Primitive(primitive) => self::primitive(primitive).to_owned(),
            Value::Struct(id) => self.raw_type(&api[id].name, path),
            Value::Enum(id) => self.raw_type(&api[id].name, path),
            Value::Flags(id) => self.raw_type(&api[id].name, path),
        }
    }

    pub(super) fn raw_slot(&self, slot: &Slot, path: Path) -> String {
        let api = self.api;
        match slot.ty {
            SlotType::Value(value) => self.raw_value(value, path),
            SlotType::Str => self.raw_type("str", path),
            SlotType::Object(class) => format!("*mut {}", self.raw_type(&api[class].name, path)),
            SlotType::Pointer(Element::Primitive(primitive)) => {
                format!("*const {}", self::primitive(primitive))
            }
            SlotType::Pointer(Element::String) => format!("*const {}", self.raw_type("str", path)),
            SlotType::Count => "usize".to_owned(),
            SlotType::Callback(callback) => self.raw_type(&api[callback].name, path),
            SlotType::Userdata => "*mut c_void".to_owned(),
            SlotType::Destroy => self.raw_type(DESTROY_FN, path),
        }
    }

    pub(super) fn outgoing(&self, value: Value, expression: &str) -> String {
        match value {
            Value::Primitive(_) => expression.to_owned(),
            Value::Struct(_) => format!("{expression}.into()"),
            Value::Enum(id) => match self.api[id].openness {
                Openness::Open => format!("{expression}.0"),
                Openness::Closed => {
                    format!("{expression} as {}", self.raw_value(value, Path::Sys))
                }
            },
            Value::Flags(_) => format!("{expression}.bits()"),
        }
    }

    pub(super) fn incoming(&self, value: Value, expression: &str) -> String {
        match value {
            Value::Primitive(_) => expression.to_owned(),
            Value::Struct(_) => format!("{}::from({expression})", self.value(value)),
            Value::Enum(_) if self.is_error(value) => format!("{ERROR}::check({expression})"),
            Value::Enum(id) => match self.api[id].openness {
                Openness::Open => format!("{}({expression})", self.value(value)),
                Openness::Closed => format!("{}::from_raw({expression})", self.value(value)),
            },
            Value::Flags(_) => format!("{}::from_bits_retain({expression})", self.value(value)),
        }
    }

    pub(super) fn returned(&self, value: Value) -> String {
        match self.is_error(value) {
            true => format!("Result<(), {ERROR}>"),
            false => self.value(value),
        }
    }

    pub(super) fn argument(&self, input: &Input) -> String {
        match input {
            Input::Value(value) => self.returned(*value),
            Input::String => "&str".to_owned(),
            Input::Object { class, .. } if self.is_scoped(*class) => {
                format!("&mut {}", self.class(*class))
            }
            Input::Object { class, .. } => format!("&{}", self.class(*class)),
            Input::Array(Element::String) => "&[&str]".to_owned(),
            Input::Array(Element::Primitive(primitive)) => {
                format!("&[{}]", self::primitive(*primitive))
            }
            Input::Closure(_) => unreachable!("validated: callbacks receive no closures"),
        }
    }
}

impl Linker for Spelling<'_> {
    fn link(&self, target: Target) -> String {
        let api = self.api;
        let path = match target {
            Target::Constant(id) => screaming(&api[id].name),
            Target::Struct(id) => pascal(&api[id].name),
            Target::Field(id, index) => {
                format!(
                    "{}::{}",
                    pascal(&api[id].name),
                    self.ident(&api[id].fields[index].name)
                )
            }
            Target::Enum(id) => self.enumeration(id),
            Target::Variant(id, index) => {
                format!("{}::{}", self.enumeration(id), self.variant(id, index))
            }
            Target::Flags(id) => self.flags(id),
            Target::Flag(id, index) => format!("{}::{}", self.flags(id), self.flag(id, index)),
            Target::Callback(id) => return format!("`{}`", api[id].name),
            Target::Class(id) => self.class(id),
            Target::Member(class, index) => {
                format!(
                    "{}::{}",
                    self.owner(class, index),
                    self.member(class, index)
                )
            }
            Target::Function(id) => self.ident(&api[id].name),
        };
        format!("[`{path}`]")
    }
}
