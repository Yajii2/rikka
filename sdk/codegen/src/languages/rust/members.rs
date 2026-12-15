use std::collections::BTreeSet;

use crate::abi::{self, Abi, Function, Lifecycle, Origin, Return};
use crate::languages::projection::{self, Item};
use crate::languages::rust::layout::{self, INDENT, Signature, pad};
use crate::languages::rust::spelling::{ELEMENT, ERROR, Path, Spelling};
use crate::languages::rust_names::primitive;
use crate::languages::rustdoc;
use crate::model::{
    Callback, Class, DeclarationKind, Element, Id, Input, Lifetime, Member, Output, Ownership,
    Threading, Value,
};
use crate::names::pascal;

pub(super) const BODY: &str = "body";
pub(super) const BODY_TYPE: &str = "B";
pub(super) const CLOSURE_TYPE: &str = "F";
const MANY_ARGUMENTS: usize = 7;
const MUST_USE: &str = "#[must_use]";
const MANY_ARGUMENTS_ALLOWED: &str = "#[allow(clippy::too_many_arguments)]";
const RAW: &str = "self.raw.as_ptr()";
const ELEMENT_RAW: &str = "self.view.raw.as_ptr()";
const CONSUMED: &str = "self.into_raw()";

pub(super) enum Statement {
    Line(String),
    Unsafe {
        lead: String,
        callee: String,
        arguments: Vec<String>,
        tail: String,
    },
}

impl Statement {
    fn line(text: impl Into<String>) -> Self {
        Self::Line(text.into())
    }

    fn call(lead: &str, callee: impl Into<String>, arguments: Vec<String>, tail: &str) -> Self {
        Self::Unsafe {
            lead: lead.to_owned(),
            callee: callee.into(),
            arguments,
            tail: tail.to_owned(),
        }
    }

    fn render(&self, indent: usize) -> Vec<String> {
        match self {
            Self::Line(text) => vec![format!("{}{text}", pad(indent))],
            Self::Unsafe {
                lead,
                callee,
                arguments,
                tail,
            } => layout::unsafe_call(indent, lead, callee, arguments, tail),
        }
    }
}

pub(super) struct Method {
    pub(super) doc: Vec<String>,
    pub(super) attributes: Vec<String>,
    pub(super) signature: Signature,
    pub(super) body: Vec<Statement>,
}

impl Method {
    pub(super) fn render(&self, indent: usize) -> String {
        let mut out = rustdoc::outer(&pad(indent), &self.doc);
        for attribute in &self.attributes {
            out.push_str(&format!("{}{attribute}\n", pad(indent)));
        }
        for line in self.signature.render(indent) {
            out.push_str(&line);
            out.push('\n');
        }
        for statement in &self.body {
            for line in statement.render(indent + INDENT) {
                out.push_str(&line);
                out.push('\n');
            }
        }
        out.push_str(&format!("{}}}\n", pad(indent)));
        out
    }
}

pub(super) fn render_all(methods: &[Method], indent: usize) -> String {
    methods
        .iter()
        .map(|method| method.render(indent))
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Default)]
struct Invocation {
    generics: Vec<String>,
    bounds: Vec<String>,
    params: Vec<String>,
    arguments: Vec<String>,
}

fn invocation(spelling: &Spelling, function: &Function) -> Invocation {
    let mut invocation = Invocation::default();
    for param in &function.signature.params {
        let name = spelling.ident(&param.name);
        match &param.ty {
            Input::Value(value) => {
                invocation
                    .params
                    .push(format!("{name}: {}", spelling.value(*value)));
                invocation.arguments.push(spelling.outgoing(*value, &name));
            }
            Input::String => {
                invocation.params.push(format!("{name}: impl AsRef<str>"));
                invocation
                    .arguments
                    .push(format!("runtime::text({name}.as_ref())"));
            }
            Input::Object {
                class,
                ownership: Ownership::Borrowed,
            } => {
                invocation
                    .params
                    .push(format!("{name}: &{}", spelling.class(*class)));
                invocation.arguments.push(format!("{name}.as_raw()"));
            }
            Input::Object {
                class,
                ownership: Ownership::Owned,
            } => {
                invocation
                    .params
                    .push(format!("{name}: {}", spelling.class(*class)));
                invocation.arguments.push(format!("{name}.into_raw()"));
            }
            Input::Array(Element::Primitive(element)) => {
                invocation
                    .params
                    .push(format!("{name}: &[{}]", primitive(*element)));
                invocation.arguments.push(format!("{name}.as_ptr()"));
                invocation.arguments.push(format!("{name}.len()"));
            }
            Input::Array(Element::String) => {
                unreachable!("validated: only callbacks receive string arrays")
            }
            Input::Closure(closure) => {
                let single = closure.functions.len() == 1;
                let types: Vec<String> = closure
                    .functions
                    .iter()
                    .map(|part| closure_type(&part.name, single))
                    .collect();
                let packed = pack(&types);
                let values: Vec<String> = closure
                    .functions
                    .iter()
                    .map(|part| spelling.ident(&part.name))
                    .collect();
                let threads = match closure.threading {
                    Threading::AnyThread => " + Send + Sync",
                    Threading::ThisThread => "",
                };
                for (position, (part, ty)) in closure.functions.iter().zip(&types).enumerate() {
                    let callback = &spelling.api[part.callback];
                    invocation.generics.push(ty.clone());
                    invocation.bounds.push(format!(
                        "{ty}: Fn({}){threads} + 'static",
                        closure_arguments(spelling, callback)
                    ));
                    invocation
                        .params
                        .push(format!("{}: {ty}", spelling.ident(&part.name)));
                    invocation.arguments.push(format!(
                        "Some(trampolines::{}::<{packed}, {position}>)",
                        callback.name
                    ));
                }
                invocation
                    .arguments
                    .push(format!("runtime::retain({})", pack(&values)));
                invocation
                    .arguments
                    .push(format!("Some(runtime::destroy::<{packed}>)"));
            }
        }
    }
    invocation
}

pub(super) fn closure_type(name: &str, single: bool) -> String {
    match single {
        true => CLOSURE_TYPE.to_owned(),
        false => pascal(name),
    }
}

pub(super) fn pack(items: &[String]) -> String {
    match items {
        [single] => format!("({single},)"),
        many => format!("({})", many.join(", ")),
    }
}

fn closure_arguments(spelling: &Spelling, callback: &Callback) -> String {
    callback
        .params
        .iter()
        .map(|param| spelling.argument(&param.ty))
        .collect::<Vec<_>>()
        .join(", ")
}

struct Finish {
    returns: Option<String>,
    body: Vec<Statement>,
    must_use: bool,
}

fn finish(
    spelling: &Spelling,
    function: &Function,
    callee: String,
    arguments: Vec<String>,
    constructs: bool,
) -> Finish {
    let produces = |returns: String, body| Finish {
        returns: Some(returns),
        body,
        must_use: true,
    };
    let adopt = |class: Id<Class>| match constructs {
        true => "unsafe { Self::from_raw(raw) }".to_owned(),
        false => format!("unsafe {{ {}::from_raw(raw) }}", spelling.class(class)),
    };
    match (function.returns(), function.signature.returns) {
        (Return::Void, _) => Finish {
            returns: None,
            body: vec![Statement::call("", callee, arguments, ";")],
            must_use: false,
        },
        (Return::Value(value), _) if spelling.is_error(value) => Finish {
            returns: Some(spelling.returned(value)),
            body: vec![
                Statement::call("let status = ", callee, arguments, ";"),
                Statement::line(format!("{ERROR}::check(status)")),
            ],
            must_use: false,
        },
        (Return::Value(value @ Value::Primitive(_)), _) => produces(
            spelling.value(value),
            vec![Statement::call("", callee, arguments, "")],
        ),
        (Return::Value(value), _) => produces(
            spelling.value(value),
            vec![
                Statement::call("let raw = ", callee, arguments, ";"),
                Statement::line(spelling.incoming(value, "raw")),
            ],
        ),
        (Return::Str, _) => produces(
            "String".to_owned(),
            vec![
                Statement::call("let text = ", callee, arguments, ";"),
                Statement::line("unsafe { runtime::copy(text) }"),
            ],
        ),
        (Return::String, _) => produces(
            "String".to_owned(),
            vec![
                Statement::call("let text = ", callee, arguments, ";"),
                Statement::line("unsafe { runtime::take(text) }"),
            ],
        ),
        (
            Return::Object(class),
            Some(Output::Object {
                ownership: Ownership::Borrowed,
                ..
            }),
        ) => {
            let reference = spelling.sys_origin(Origin::Lifecycle(class, Lifecycle::Ref));
            produces(
                spelling.class(class),
                vec![
                    Statement::call("let raw = ", callee, arguments, ";"),
                    Statement::call("let raw = ", reference, vec!["raw".to_owned()], ";"),
                    Statement::line(adopt(class)),
                ],
            )
        }
        (Return::Object(class), _) => produces(
            match constructs {
                true => "Self".to_owned(),
                false => spelling.class(class),
            },
            vec![
                Statement::call("let raw = ", callee, arguments, ";"),
                Statement::line(adopt(class)),
            ],
        ),
    }
}

fn head(name: &str, generics: &[String]) -> String {
    match generics.is_empty() {
        true => format!("pub fn {name}"),
        false => format!("pub fn {name}<{}>", generics.join(", ")),
    }
}

fn attributes(must_use: bool, params: &[String]) -> Vec<String> {
    let mut attributes = Vec::new();
    if must_use {
        attributes.push(MUST_USE.to_owned());
    }
    if params.len() > MANY_ARGUMENTS {
        attributes.push(MANY_ARGUMENTS_ALLOWED.to_owned());
    }
    attributes
}

fn docs(spelling: &Spelling, function: &Function, extra: &[(&str, &str)]) -> Vec<String> {
    let api = spelling.api;
    let docs = projection::docs(api, function, spelling);
    let mut paragraphs = docs.body;
    let arguments: Vec<String> = docs
        .params
        .iter()
        .filter(|(_, text)| !text.is_empty())
        .map(|(name, text)| rustdoc::item(&spelling.ident(name), text))
        .chain(extra.iter().map(|(name, text)| rustdoc::item(name, text)))
        .collect();
    if !arguments.is_empty() {
        paragraphs.push(rustdoc::heading("Arguments"));
        paragraphs.extend(arguments);
    }
    let returned_error = function.returned_error(api);
    if !docs.returns.is_empty() && returned_error.is_none() {
        paragraphs.push(rustdoc::heading("Returns"));
        paragraphs.push(docs.returns);
    }
    if let Some(error) = returned_error.or(function.signature.throws) {
        paragraphs.push(rustdoc::heading("Errors"));
        paragraphs.push(format!(
            "Fails with an [`{ERROR}`] that carries the [`{}`] the library reported.",
            spelling.enumeration(error)
        ));
    }
    paragraphs
}

pub(super) struct ClassCode {
    pub(super) methods: Vec<Method>,
    pub(super) default: bool,
}

pub(super) fn class(spelling: &Spelling, abi: &Abi, class: Id<Class>) -> ClassCode {
    let api = spelling.api;
    let owner = &api[class];
    let mut methods = Vec::new();
    let mut default = false;
    for (index, item) in projection::items(api, abi, class).into_iter().enumerate() {
        let name = spelling.member(class, index);
        match item {
            Item::Constructor {
                function,
                constructor,
            } => {
                default |= constructor.name.is_none() && function.signature.params.is_empty();
                let invocation = invocation(spelling, function);
                let finished = finish(
                    spelling,
                    function,
                    spelling.sys_function(function),
                    invocation.arguments,
                    true,
                );
                methods.push(Method {
                    doc: docs(spelling, function, &[]),
                    attributes: attributes(true, &invocation.params),
                    signature: Signature {
                        head: head(&name, &invocation.generics),
                        params: invocation.params,
                        returns: finished.returns,
                        bounds: invocation.bounds,
                    },
                    body: finished.body,
                });
            }
            Item::Method {
                function,
                method,
                chained,
            } => {
                let invocation = invocation(spelling, function);
                let (receiver, raw) = match (method.receiver, chained, owner.lifetime) {
                    (Ownership::Owned, ..) => ("self", CONSUMED),
                    (Ownership::Borrowed, true, _) => ("self", RAW),
                    (Ownership::Borrowed, false, Lifetime::Owned) => ("&mut self", RAW),
                    (Ownership::Borrowed, false, _) => ("&self", RAW),
                };
                let mut params = vec![receiver.to_owned()];
                params.extend(invocation.params);
                let mut arguments = vec![raw.to_owned()];
                arguments.extend(invocation.arguments);
                let callee = spelling.sys_function(function);
                let (returns, body, must_use) = match chained {
                    true => (
                        Some("Self".to_owned()),
                        vec![
                            Statement::call("", callee, arguments, ";"),
                            Statement::line("self"),
                        ],
                        true,
                    ),
                    false => {
                        let finished = finish(spelling, function, callee, arguments, false);
                        (finished.returns, finished.body, finished.must_use)
                    }
                };
                methods.push(Method {
                    doc: docs(spelling, function, &[]),
                    attributes: attributes(must_use, &params),
                    signature: Signature {
                        head: head(&name, &invocation.generics),
                        params,
                        returns,
                        bounds: invocation.bounds,
                    },
                    body,
                });
            }
            Item::Property { getter, setter } => {
                let receiver = "&self".to_owned();
                let finished = finish(
                    spelling,
                    getter,
                    spelling.sys_function(getter),
                    vec![RAW.to_owned()],
                    false,
                );
                methods.push(Method {
                    doc: docs(spelling, getter, &[]),
                    attributes: attributes(finished.must_use, &[]),
                    signature: Signature {
                        head: head(&name, &[]),
                        params: vec![receiver],
                        returns: finished.returns,
                        bounds: Vec::new(),
                    },
                    body: finished.body,
                });
                if let Some(setter) = setter {
                    let invocation = invocation(spelling, setter);
                    let receiver = match owner.lifetime {
                        Lifetime::Owned => "&mut self",
                        _ => "&self",
                    };
                    let mut params = vec![receiver.to_owned()];
                    params.extend(invocation.params);
                    let mut arguments = vec![RAW.to_owned()];
                    arguments.extend(invocation.arguments);
                    methods.push(Method {
                        doc: docs(spelling, setter, &[]),
                        attributes: attributes(false, &params),
                        signature: Signature {
                            head: head(&spelling.setter(class, index), &[]),
                            params,
                            returns: None,
                            bounds: Vec::new(),
                        },
                        body: vec![Statement::call(
                            "",
                            spelling.sys_function(setter),
                            arguments,
                            ";",
                        )],
                    });
                }
            }
            Item::Declaration {
                function,
                declaration,
            } => {
                if declaration.kind == DeclarationKind::Modifier {
                    continue;
                }
                let mut invocation = invocation(spelling, function);
                let mut params = vec!["&mut self".to_owned()];
                params.extend(invocation.params);
                let mut arguments = vec![RAW.to_owned()];
                arguments.extend(invocation.arguments);
                let mut body = vec![Statement::call(
                    "",
                    spelling.sys_function(function),
                    arguments,
                    ";",
                )];
                let mut extra = Vec::new();
                if declaration.kind == DeclarationKind::Container {
                    invocation.generics.push(BODY_TYPE.to_owned());
                    invocation.bounds.push(format!(
                        "{BODY_TYPE}: FnOnce(&mut {})",
                        spelling.class(class)
                    ));
                    params.push(format!("{BODY}: {BODY_TYPE}"));
                    extra.push((BODY, "Declares the children."));
                    body.push(Statement::line(format!("{BODY}(self);")));
                    body.push(Statement::call(
                        "",
                        spelling.sys_origin(Origin::End(class)),
                        vec![RAW.to_owned()],
                        ";",
                    ));
                }
                body.push(Statement::line(format!("{ELEMENT} {{ view: self }}")));
                methods.push(Method {
                    doc: docs(spelling, function, &extra),
                    attributes: attributes(false, &params),
                    signature: Signature {
                        head: head(&name, &invocation.generics),
                        params,
                        returns: Some(format!("{ELEMENT}<'_>")),
                        bounds: invocation.bounds,
                    },
                    body,
                });
            }
        }
    }
    ClassCode { methods, default }
}

pub(super) fn element(spelling: &Spelling, abi: &Abi) -> Vec<Method> {
    let mut methods = Vec::new();
    for function in &abi.functions {
        let Origin::Member(owner, index) = function.origin else {
            continue;
        };
        if !projection::is_modifier(spelling.api, owner, index) {
            continue;
        }
        let invocation = invocation(spelling, function);
        let mut params = vec!["self".to_owned()];
        params.extend(invocation.params);
        let mut arguments = vec![ELEMENT_RAW.to_owned()];
        arguments.extend(invocation.arguments);
        methods.push(Method {
            doc: docs(spelling, function, &[]),
            attributes: attributes(false, &params),
            signature: Signature {
                head: head(&spelling.member(owner, index), &invocation.generics),
                params,
                returns: Some("Self".to_owned()),
                bounds: invocation.bounds,
            },
            body: vec![
                Statement::call("", spelling.sys_function(function), arguments, ";"),
                Statement::line("self"),
            ],
        });
    }
    methods
}

pub(super) fn free(spelling: &Spelling, abi: &Abi) -> Vec<Method> {
    abi.functions
        .iter()
        .filter_map(|function| {
            let Origin::Function(id) = function.origin else {
                return None;
            };
            let invocation = invocation(spelling, function);
            let finished = finish(
                spelling,
                function,
                spelling.sys_function(function),
                invocation.arguments,
                false,
            );
            Some(Method {
                doc: docs(spelling, function, &[]),
                attributes: attributes(finished.must_use, &invocation.params),
                signature: Signature {
                    head: head(
                        &spelling.ident(&spelling.api[id].name),
                        &invocation.generics,
                    ),
                    params: invocation.params,
                    returns: finished.returns,
                    bounds: invocation.bounds,
                },
                body: finished.body,
            })
        })
        .collect()
}

pub(super) fn interop(spelling: &Spelling, class: Id<Class>) -> Vec<Method> {
    let api = spelling.api;
    let name = spelling.class(class);
    let raw = format!("*mut {}", spelling.sys_class(class));
    let as_raw = |doc: &str| Method {
        doc: vec![doc.to_owned()],
        attributes: Vec::new(),
        signature: Signature {
            head: "pub fn as_raw".to_owned(),
            params: vec!["&self".to_owned()],
            returns: Some(raw.clone()),
            bounds: Vec::new(),
        },
        body: vec![Statement::line("self.raw.as_ptr()")],
    };
    let adopt = |head: &str| Statement::line(format!("{head}runtime::handle(raw, \"{name}\"),"));
    let construct = |head: &str| {
        vec![
            Statement::line(format!("{head}Self {{")),
            adopt("    raw: "),
            Statement::line("}"),
        ]
    };
    match api[class].lifetime {
        Lifetime::Scoped => vec![
            Method {
                doc: Vec::new(),
                attributes: Vec::new(),
                signature: Signature {
                    head: "unsafe fn lent".to_owned(),
                    params: vec![format!("raw: {raw}")],
                    returns: Some("Self".to_owned()),
                    bounds: Vec::new(),
                },
                body: construct(""),
            },
            as_raw("The handle for the C API, lent for as long as this object."),
        ],
        lifetime => {
            let counted = lifetime != Lifetime::Owned;
            let (adopted, kept, released) = match counted {
                false => (
                    "Takes ownership of a handle from the C API.",
                    "The handle for the C API, still owned by this object.",
                    "Gives up ownership of the handle to the caller, who must release it.",
                ),
                true => (
                    "Takes over one reference to a handle from the C API.",
                    "The handle for the C API; this object keeps its reference.",
                    "Gives this object's reference to the caller, who must release it.",
                ),
            };
            let held = match (counted, lifetime) {
                (false, _) => "`raw` must be a handle the caller owns",
                (true, Lifetime::Local) => {
                    "`raw` must carry a reference the caller owns and belong to this thread"
                }
                (true, _) => "`raw` must carry a reference the caller owns",
            };
            vec![
                Method {
                    doc: vec![
                        adopted.to_owned(),
                        rustdoc::heading("Safety"),
                        format!("{held}; dropping the result releases it."),
                        rustdoc::heading("Panics"),
                        "Panics if `raw` is null.".to_owned(),
                    ],
                    attributes: Vec::new(),
                    signature: Signature {
                        head: "pub unsafe fn from_raw".to_owned(),
                        params: vec![format!("raw: {raw}")],
                        returns: Some("Self".to_owned()),
                        bounds: Vec::new(),
                    },
                    body: construct(""),
                },
                as_raw(kept),
                Method {
                    doc: vec![released.to_owned()],
                    attributes: vec![MUST_USE.to_owned()],
                    signature: Signature {
                        head: "pub fn into_raw".to_owned(),
                        params: vec!["self".to_owned()],
                        returns: Some(raw.clone()),
                        bounds: Vec::new(),
                    },
                    body: vec![Statement::line("ManuallyDrop::new(self).raw.as_ptr()")],
                },
            ]
        }
    }
}

pub(super) fn is_thread_safe(spelling: &Spelling, abi: &Abi, class: Id<Class>) -> bool {
    spelling.api[class].lifetime == Lifetime::Shared
        && abi.functions.iter().all(|function| match function.origin {
            Origin::Member(owner, _) | Origin::Setter(owner, _) | Origin::Lifecycle(owner, _) => {
                owner != class || function.thread_safe
            }
            Origin::Function(_) | Origin::End(_) => true,
        })
}

pub(super) fn lifetime_note(lifetime: Lifetime, thread_safe: bool) -> &'static str {
    match (lifetime, thread_safe) {
        (Lifetime::Owned, _) => "Dropping it releases what it owns.",
        (Lifetime::Shared, true) => {
            "Clones share one reference-counted object, usable from any thread."
        }
        (Lifetime::Shared, false) => "Clones share one reference-counted object.",
        (Lifetime::Local, _) => {
            "Clones share one reference-counted object, usable only on the thread that made it."
        }
        (Lifetime::Scoped, _) => "Lent to a callback for as long as it runs.",
    }
}

pub(super) struct Trampolines {
    pub(super) functions: Vec<String>,
    pub(super) imports: BTreeSet<String>,
    pub(super) borrows: bool,
}

pub(super) fn trampolines(spelling: &Spelling, callbacks: &[Id<Callback>]) -> Trampolines {
    let mut imports = BTreeSet::new();
    let mut borrows = false;
    let functions = callbacks
        .iter()
        .map(|id| trampoline(spelling, *id, &mut imports, &mut borrows))
        .collect();
    Trampolines {
        functions,
        imports,
        borrows,
    }
}

fn trampoline(
    spelling: &Spelling,
    id: Id<Callback>,
    imports: &mut BTreeSet<String>,
    borrows: &mut bool,
) -> String {
    let api = spelling.api;
    let callback = &api[id];
    let slots: Vec<String> = abi::callback_slots(callback)
        .iter()
        .map(|slot| {
            format!(
                "{}: {}",
                spelling.ident(&slot.name),
                spelling.raw_slot(slot, Path::Sys)
            )
        })
        .collect();
    let mut body = Vec::new();
    let mut arguments = Vec::new();
    for param in &callback.params {
        let name = spelling.ident(&param.name);
        let count = spelling.ident(&abi::count_name(&param.name));
        match &param.ty {
            Input::Object { class, .. } if spelling.is_scoped(*class) => {
                let class = spelling.class(*class);
                body.push(format!(
                    "let mut {name} = unsafe {{ {class}::lent({name}) }};"
                ));
                arguments.push(format!("&mut {name}"));
                imports.insert(class);
            }
            Input::Object { class, .. } => {
                let class = spelling.class(*class);
                body.push(format!(
                    "let {name} = ManuallyDrop::new(unsafe {{ {class}::from_raw({name}) }});"
                ));
                arguments.push(format!("&{name}"));
                imports.insert(class);
                *borrows = true;
            }
            Input::Value(Value::Primitive(_)) => arguments.push(name),
            Input::Value(value) => {
                body.push(format!(
                    "let {name} = {};",
                    spelling.incoming(*value, &name)
                ));
                arguments.push(name);
                imports.insert(match spelling.is_error(*value) {
                    true => ERROR.to_owned(),
                    false => spelling.value(*value),
                });
            }
            Input::String => {
                body.push(format!("let {name} = unsafe {{ runtime::view({name}) }};"));
                arguments.push(name);
            }
            Input::Array(Element::String) => {
                body.push(format!(
                    "let {name} = unsafe {{ runtime::views({name}, {count}) }};"
                ));
                arguments.push(format!("&{name}"));
            }
            Input::Array(Element::Primitive(_)) => {
                body.push(format!(
                    "let {name} = unsafe {{ runtime::slice({name}, {count}) }};"
                ));
                arguments.push(name);
            }
            Input::Closure(_) => unreachable!("validated: callbacks receive no closures"),
        }
    }
    let userdata = abi::USERDATA;
    body.push(format!(
        "let function = unsafe {{ runtime::part::<P, N>({userdata}) }};"
    ));
    let mut out = Signature {
        head: format!(
            "pub(crate) unsafe extern \"C\" fn {}<P, const N: usize>",
            callback.name
        ),
        params: slots,
        returns: None,
        bounds: vec![
            "P: Part<N>".to_owned(),
            format!("P::Item: Fn({})", closure_arguments(spelling, callback)),
        ],
    }
    .render(0)
    .join("\n");
    out.push('\n');
    out.push_str(&layout::indented(INDENT, &body));
    for line in layout::call(INDENT, "", "function", &arguments, ";") {
        out.push_str(&line);
        out.push('\n');
    }
    out.push('}');
    out
}

pub(super) fn member_name(spelling: &Spelling, class: Id<Class>, index: usize) -> Vec<String> {
    match spelling.api.member(class, index) {
        Member::Property(property) if property.access == crate::model::Access::ReadWrite => {
            vec![spelling.member(class, index), spelling.setter(class, index)]
        }
        _ => vec![spelling.member(class, index)],
    }
}
