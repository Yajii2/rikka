mod layout;
mod members;
mod spelling;
mod sys;
mod types;

use std::borrow::Borrow;
use std::collections::BTreeSet;

use askama::Template;

use crate::abi::{Abi, Lifecycle, Origin, Return, SlotType};
use crate::diagnostic::{Diagnostic, Span};
use crate::language::{Error, Language, Output};
use crate::languages::keywords::RUST_UNESCAPABLE;
use crate::languages::projection::{self, Linker, Naming, Vocabulary};
use crate::languages::rust_names::{escapable, validate_escapable};
use crate::languages::{rustdoc, unique};
use crate::license;
use crate::model::{
    Api, Callback, Class, DeclarationKind, Element, Enum, Flags, Id, Input, Lifetime, Member,
    Openness, Threading, Value,
};
use crate::names::{pascal, screaming};

use members::{BODY, BODY_TYPE, ClassCode, Method, Trampolines};
use spelling::{ELEMENT, ERROR, Spelling};

const EDITION: &str = "2024";
const RUST_VERSION: &str = "1.85";
const REPOSITORY: &str = "https://github.com/project-rikka/rikka";
const BITFLAGS: &str = "2";
const PKG_CONFIG: &str = "0.3";
const SYS_SUFFIX: &str = "-sys";
const BINDINGS_VERSION: &str = "BINDINGS_VERSION";
const RESERVED_TYPES: &[&str] = &[
    ELEMENT,
    ERROR,
    "String",
    "Result",
    "NonNull",
    "ManuallyDrop",
    "Part",
    "P",
    "N",
];
const RESERVED_MEMBERS: &[&str] = &[
    "from_raw", "as_raw", "into_raw", "lent", "clone", "fmt", "default",
];
const PANICS: &str =
    "Closures passed to the SDK must not panic: a panic leaving one aborts the process.";

pub(crate) struct Rust;

impl Language for Rust {
    fn name(&self) -> &'static str {
        "rust"
    }

    fn generate(&self, api: &Api) -> Result<Vec<Output>, Error> {
        let abi = Abi::new(api)?;
        let spelling = Spelling::new(api);
        validate(&spelling, &abi)?;
        let library = api.name.as_str();
        let sys = format!("{library}{SYS_SUFFIX}");
        let environment = format!("{}_LIB_DIR", screaming(library));
        let version = api.version.to_string();
        let summary = projection::summary(api, &spelling);
        let sys_summary = format!(
            "Raw bindings to lib{library}, the C ABI of {}",
            lowered(&summary)
        );
        let usage = Usage::new(&spelling, &abi);
        let trampolines = members::trampolines(&spelling, &usage.callbacks);
        Ok(vec![
            Output::render(
                "Cargo.toml".to_owned(),
                &Workspace {
                    library,
                    members: vec![library.to_owned(), sys.clone()],
                },
            )?,
            Output::render(
                format!("{sys}/Cargo.toml"),
                &SysManifest {
                    library,
                    name: &sys,
                    version: &version,
                    edition: EDITION,
                    rust_version: RUST_VERSION,
                    repository: REPOSITORY,
                    pkg_config: PKG_CONFIG,
                    summary: &sys_summary,
                },
            )?,
            Output::render(
                format!("{sys}/build.rs"),
                &BuildScript {
                    library,
                    version: &version,
                    environment: &environment,
                },
            )?,
            Output::render(
                format!("{sys}/src/lib.rs"),
                &sys::Bindings::new(&spelling, &abi, &sys_summary, &environment),
            )?,
            Output::render(
                format!("{library}/Cargo.toml"),
                &Manifest {
                    library,
                    sys: &sys,
                    version: &version,
                    edition: EDITION,
                    rust_version: RUST_VERSION,
                    repository: REPOSITORY,
                    bitflags: BITFLAGS,
                    summary: &summary,
                },
            )?,
            Output::render(
                format!("{library}/src/lib.rs"),
                &Crate::new(&spelling, &abi, &usage, &sys, &environment),
            )?,
            Output::render(
                format!("{library}/src/runtime.rs"),
                &Runtime::new(&spelling, &usage),
            )?,
            Output::render(
                format!("{library}/src/trampolines.rs"),
                &TrampolineModule::new(&spelling, trampolines),
            )?,
            license::BINDINGS.file(format!("{sys}/LICENSE")),
            license::BINDINGS.file(format!("{library}/LICENSE")),
        ])
    }
}

fn lowered(text: &str) -> String {
    let mut characters = text.chars();
    match characters.next() {
        Some(first) => first.to_lowercase().chain(characters).collect(),
        None => String::new(),
    }
}

impl Naming for Spelling<'_> {
    fn flags(&self, flags: Id<Flags>) -> String {
        Spelling::flags(self, flags)
    }

    fn callback(&self, callback: Id<Callback>) -> String {
        self.api[callback].name.clone()
    }

    fn members(&self, class: Id<Class>, index: usize) -> Result<Vec<String>, Diagnostic> {
        Ok(members::member_name(self, class, index))
    }
}

fn validate(spelling: &Spelling, abi: &Abi) -> Result<(), Diagnostic> {
    let api = spelling.api;
    projection::validate(
        api,
        Vocabulary {
            language: "Rust",
            type_noun: "type",
            member_noun: "method",
            error: ERROR.to_owned(),
            reserved_types: RESERVED_TYPES
                .iter()
                .map(|name| (*name).to_owned())
                .collect(),
            reserved_members: RESERVED_MEMBERS,
        },
        spelling,
    )?;

    validate_escapable(api, abi)?;
    for class in Id::all(&api.classes) {
        for (index, member) in api[class].members.iter().enumerate() {
            for name in members::member_name(spelling, class, index) {
                escapable(&name, member.span())?;
            }
            if let Member::Declaration(declaration) = member
                && declaration.kind == DeclarationKind::Container
                && let Some(param) = declaration.params.iter().find(|param| param.name == BODY)
            {
                return Err(Diagnostic::new(
                    param.span,
                    format!("a Rust container takes its children as `{BODY}`"),
                ));
            }
        }
    }

    let constants = std::iter::once((BINDINGS_VERSION.to_owned(), Span::default())).chain(
        api.constants
            .iter()
            .map(|constant| (screaming(&constant.name), constant.span)),
    );
    unique(constants, |name| {
        format!("this becomes the Rust constant `{name}`, which is taken")
    })?;
    for id in Id::all(&api.enums) {
        let item = &api[id];
        if item.error.is_some() && item.openness == Openness::Open {
            return Err(Diagnostic::new(
                item.span,
                "the Rust binding needs a closed `@error` enum".to_owned(),
            ));
        }
        let variants = item
            .variants
            .iter()
            .enumerate()
            .map(|(index, variant)| (spelling.variant(id, index), variant.span));
        if let Some(variant) =
            item.variants.iter().enumerate().find(|(index, _)| {
                RUST_UNESCAPABLE.contains(&spelling.variant(id, *index).as_str())
            })
        {
            return Err(Diagnostic::new(
                variant.1.span,
                "this cannot name a Rust variant".to_owned(),
            ));
        }
        unique(variants, |name| {
            format!("this becomes the Rust value `{name}`, which another value also does")
        })?;
    }
    for id in Id::all(&api.flags) {
        let flags = api[id]
            .flags
            .iter()
            .enumerate()
            .map(|(index, flag)| (spelling.flag(id, index), flag.span));
        unique(flags, |name| {
            format!("this becomes the Rust flag `{name}`, which another flag also does")
        })?;
    }

    for function in abi.functions.iter().filter(|function| function.thread_safe) {
        if projection::closure(function)
            .is_some_and(|closure| closure.threading == Threading::ThisThread)
        {
            return Err(Diagnostic::new(
                function.span(api),
                "a thread-safe function takes only `@any_thread` closures in the Rust binding"
                    .to_owned(),
            ));
        }
    }

    let types: BTreeSet<String> = RESERVED_TYPES
        .iter()
        .map(|name| (*name).to_owned())
        .chain(api.structs.iter().map(|item| pascal(&item.name)))
        .chain(api.enums.iter().map(|item| pascal(&item.name)))
        .chain(api.flags.iter().map(|item| pascal(&item.name)))
        .chain(api.classes.iter().map(|item| pascal(&item.name)))
        .collect();
    for function in &abi.functions {
        let generics = projection::closure(function)
            .map(|closure| {
                let single = closure.functions.len() == 1;
                closure
                    .functions
                    .iter()
                    .map(|part| members::closure_type(&part.name, single))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
            .into_iter()
            .chain([BODY_TYPE.to_owned()]);
        for generic in generics {
            if types.contains(&generic) {
                return Err(Diagnostic::new(
                    function.span(api),
                    format!(
                        "the Rust binding needs the type parameter `{generic}`, which names a type"
                    ),
                ));
            }
        }
    }
    Ok(())
}

struct Usage {
    received: Vec<Id<Enum>>,
    checks: bool,
    texts: bool,
    copies: bool,
    takes: bool,
    views: bool,
    slices: bool,
    handles: bool,
    adopts: bool,
    callbacks: Vec<Id<Callback>>,
    arities: BTreeSet<usize>,
}

impl Usage {
    fn new(spelling: &Spelling, abi: &Abi) -> Self {
        let api = spelling.api;
        let mut usage = Self {
            received: Vec::new(),
            checks: false,
            texts: false,
            copies: false,
            takes: false,
            views: false,
            slices: false,
            handles: !api.classes.is_empty(),
            adopts: api
                .classes
                .iter()
                .any(|class| class.lifetime != Lifetime::Scoped),
            callbacks: Vec::new(),
            arities: abi
                .functions
                .iter()
                .filter_map(projection::closure)
                .map(|closure| closure.functions.len())
                .collect(),
        };
        let receive = |usage: &mut Self, value: Value| {
            if let Value::Enum(id) = value {
                if spelling.is_error(value) {
                    usage.checks = true;
                }
                if api[id].openness == Openness::Closed && !usage.received.contains(&id) {
                    usage.received.push(id);
                }
            }
        };
        for function in &abi.functions {
            match function.returns() {
                Return::Value(value) => receive(&mut usage, value),
                Return::Str => usage.copies = true,
                Return::String => usage.takes = true,
                Return::Void | Return::Object(_) => {}
            }
            usage.texts |= function
                .slots(api)
                .iter()
                .any(|slot| slot.ty == SlotType::Str);
        }
        for trampoline in projection::trampolines(api, abi) {
            if usage.callbacks.contains(&trampoline.callback) {
                continue;
            }
            usage.callbacks.push(trampoline.callback);
            for param in &api[trampoline.callback].params {
                match &param.ty {
                    Input::Value(value) => receive(&mut usage, *value),
                    Input::String => usage.views = true,
                    Input::Array(Element::String) => usage.views = true,
                    Input::Array(Element::Primitive(_)) => usage.slices = true,
                    Input::Object { .. } | Input::Closure(_) => {}
                }
            }
        }
        usage
    }

    fn reads(&self) -> bool {
        self.views || self.copies || self.takes
    }

    fn closures(&self) -> bool {
        !self.callbacks.is_empty()
    }
}

fn use_line(path: &str, names: &[&str]) -> Option<String> {
    match names {
        [] => None,
        [single] => Some(format!("use {path}::{single};")),
        many => Some(format!("use {path}::{{{}}};", many.join(", "))),
    }
}

#[derive(Template)]
#[template(path = "rust/workspace.toml.j2", escape = "none")]
struct Workspace<'a> {
    library: &'a str,
    members: Vec<String>,
}

#[derive(Template)]
#[template(path = "rust/sys/Cargo.toml.j2", escape = "none")]
struct SysManifest<'a> {
    library: &'a str,
    name: &'a str,
    version: &'a str,
    edition: &'a str,
    rust_version: &'a str,
    repository: &'a str,
    pkg_config: &'a str,
    summary: &'a str,
}

#[derive(Template)]
#[template(path = "rust/sys/build.rs.j2", escape = "none")]
struct BuildScript<'a> {
    library: &'a str,
    version: &'a str,
    environment: &'a str,
}

#[derive(Template)]
#[template(path = "rust/crate/Cargo.toml.j2", escape = "none")]
struct Manifest<'a> {
    library: &'a str,
    sys: &'a str,
    version: &'a str,
    edition: &'a str,
    rust_version: &'a str,
    repository: &'a str,
    bitflags: &'a str,
    summary: &'a str,
}

#[derive(Template)]
#[template(path = "rust/crate/lib.rs.j2", escape = "none")]
struct Crate {
    library: String,
    doc: String,
    sys: String,
    header_version: String,
    imports: String,
    constants: String,
    items: String,
}

impl Crate {
    fn new(spelling: &Spelling, abi: &Abi, usage: &Usage, sys: &str, environment: &str) -> Self {
        let api = spelling.api;
        let error = error_block(spelling, usage.checks);
        let imports = [
            (error.is_some() || !api.classes.is_empty(), "use std::fmt;"),
            (usage.adopts, "use std::mem::ManuallyDrop;"),
            (usage.handles, "use std::ptr::NonNull;"),
        ]
        .into_iter()
        .filter_map(|(used, line)| used.then_some(line))
        .collect::<Vec<_>>();
        let mut doc = spelling.body(&api.doc.body);
        doc.push(PANICS.to_owned());
        doc.push(format!(
            "Linking needs lib{}: [`sys`] finds it through pkg-config, or in the folder `{environment}` names.",
            api.name
        ));
        let mut items = types::structs(spelling);
        items.extend(types::enums(spelling, &usage.received));
        items.extend(types::flags(spelling));
        items.extend(error);
        items.extend(Id::all(&api.classes).map(|class| class_block(spelling, abi, class)));
        items.extend(element_block(spelling, abi));
        items.extend(
            members::free(spelling, abi)
                .iter()
                .map(|function| function.render(0)),
        );
        Self {
            library: api.name.clone(),
            doc: rustdoc::inner(&doc),
            sys: sys.replace('-', "_"),
            header_version: spelling.c.macro_name("header_version"),
            imports: import_block(&imports),
            constants: types::constants(spelling).concat(),
            items: items.join("\n").trim_end().to_owned(),
        }
    }
}

fn error_block(spelling: &Spelling, checks: bool) -> Option<String> {
    let api = spelling.api;
    let id = Id::all(&api.enums).find(|id| api[*id].error.is_some())?;
    let codes = api[id].error.expect("found by its error codes");
    let status = spelling.enumeration(id);
    let check = match checks {
        true => format!(
            "\n    fn check(raw: {}) -> Result<(), Self> {{\n        match {status}::from_raw(raw) {{\n            {status}::{} => Ok(()),\n            status => Err(Self {{\n                status,\n                message: {}(),\n            }}),\n        }}\n    }}\n",
            spelling.sys_type(&api[id].name),
            spelling.variant(id, codes.success),
            spelling.ident(&api[codes.message].name),
        ),
        false => String::new(),
    };
    Some(format!(
        "/// An operation failed at run time.\n#[derive(Clone, Debug, PartialEq, Eq)]\npub struct {ERROR} {{\n    status: {status},\n    message: String,\n}}\n\nimpl {ERROR} {{\n    /// Why it failed.\n    #[must_use]\n    pub fn status(&self) -> {status} {{\n        self.status\n    }}\n\n    /// What the library said about the failure; empty when it said nothing.\n    #[must_use]\n    pub fn message(&self) -> &str {{\n        &self.message\n    }}\n{check}}}\n\nimpl fmt::Display for {ERROR} {{\n    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {{\n        match self.message.is_empty() {{\n            true => fmt::Display::fmt(&self.status, formatter),\n            false => formatter.write_str(&self.message),\n        }}\n    }}\n}}\n\nimpl std::error::Error for {ERROR} {{}}\n"
    ))
}

fn class_block(spelling: &Spelling, abi: &Abi, class: Id<Class>) -> String {
    let api = spelling.api;
    let owner = &api[class];
    let name = spelling.class(class);
    let thread_safe = members::is_thread_safe(spelling, abi, class);
    let mut paragraphs = spelling.body(&owner.doc.body);
    paragraphs.push(members::lifetime_note(owner.lifetime, thread_safe).to_owned());
    let mut out = rustdoc::outer("", &paragraphs);
    out.push_str(&format!(
        "pub struct {name} {{\n    raw: NonNull<{}>,\n}}\n\n",
        spelling.sys_class(class)
    ));
    let ClassCode {
        mut methods,
        default,
    } = members::class(spelling, abi, class);
    methods.extend(members::interop(spelling, class));
    out.push_str(&format!("impl {name} {{\n"));
    out.push_str(&members::render_all(&methods, layout::INDENT));
    out.push_str("}\n");
    if let Some(release) = projection::release(owner) {
        if release == Lifecycle::Unref {
            out.push('\n');
            out.push_str(&clone_impl(spelling, &name, class));
        }
        out.push('\n');
        out.push_str(&drop_impl(spelling, &name, class, release));
    }
    out.push('\n');
    out.push_str(&debug_impl(&name, &name, "raw"));
    if default {
        out.push_str(&format!(
            "\nimpl Default for {name} {{\n    fn default() -> Self {{\n        Self::new()\n    }}\n}}\n"
        ));
    }
    if thread_safe {
        out.push_str(&format!(
            "\nunsafe impl Send for {name} {{}}\n\nunsafe impl Sync for {name} {{}}\n"
        ));
    }
    out
}

fn drop_impl(spelling: &Spelling, name: &str, class: Id<Class>, lifecycle: Lifecycle) -> String {
    let release = spelling.sys_origin(Origin::Lifecycle(class, lifecycle));
    format!(
        "impl Drop for {name} {{\n    fn drop(&mut self) {{\n        unsafe {{ {release}(self.raw.as_ptr()) }};\n    }}\n}}\n"
    )
}

fn clone_impl(spelling: &Spelling, name: &str, class: Id<Class>) -> String {
    let reference = spelling.sys_origin(Origin::Lifecycle(class, Lifecycle::Ref));
    format!(
        "impl Clone for {name} {{\n    fn clone(&self) -> Self {{\n        let raw = unsafe {{ {reference}(self.raw.as_ptr()) }};\n        unsafe {{ Self::from_raw(raw) }}\n    }}\n}}\n"
    )
}

fn element_block(spelling: &Spelling, abi: &Abi) -> Option<String> {
    let declaring = projection::declaring(spelling.api)?;
    let view = spelling.class(declaring);
    let methods: Vec<Method> = members::element(spelling, abi);
    let mut out = rustdoc::outer(
        "",
        &[
            "The element declared last, which its modifiers change. It borrows the view, so its modifiers chain right after the declaration.",
        ],
    );
    out.push_str(&format!(
        "pub struct {ELEMENT}<'a> {{\n    view: &'a mut {view},\n}}\n\nimpl {ELEMENT}<'_> {{\n"
    ));
    out.push_str(&members::render_all(&methods, layout::INDENT));
    out.push_str("}\n\n");
    out.push_str(&debug_impl(&format!("{ELEMENT}<'_>"), ELEMENT, "view"));
    Some(out)
}

fn debug_impl(ty: &str, name: &str, field: &str) -> String {
    let chain = layout::chain(
        2 * layout::INDENT,
        &[
            "formatter".to_owned(),
            format!("debug_tuple(\"{name}\")"),
            format!("field(&self.{field})"),
            "finish()".to_owned(),
        ],
    );
    format!(
        "impl fmt::Debug for {ty} {{\n    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {{\n{}    }}\n}}\n",
        layout::indented(0, &chain)
    )
}

#[derive(Template)]
#[template(path = "rust/crate/runtime.rs.j2", escape = "none")]
struct Runtime {
    library: String,
    prefix: String,
    strlen: String,
    imports: String,
    texts: bool,
    reads: bool,
    copies: bool,
    takes: bool,
    views: bool,
    slices: bool,
    closures: bool,
    handles: bool,
    unknown: bool,
    parts: Vec<PartImpl>,
}

fn import_block<S: Borrow<str>>(lines: &[S]) -> String {
    match lines.is_empty() {
        true => String::new(),
        false => format!("{}\n\n", lines.join("\n")),
    }
}

struct PartImpl {
    generics: String,
    tuple: String,
    position: usize,
}

impl Runtime {
    fn new(spelling: &Spelling, usage: &Usage) -> Self {
        let api = spelling.api;
        let parts = usage
            .arities
            .iter()
            .flat_map(|arity| {
                let types: Vec<String> = (0..*arity).map(|index| format!("T{index}")).collect();
                let generics = types.join(", ");
                let tuple = members::pack(&types);
                (0..*arity).map(move |position| PartImpl {
                    generics: generics.clone(),
                    tuple: tuple.clone(),
                    position,
                })
            })
            .collect();
        let ffi: Vec<&str> = [(usage.reads(), "CStr"), (usage.closures(), "c_void")]
            .into_iter()
            .filter_map(|(used, name)| used.then_some(name))
            .collect();
        let imports: Vec<String> = use_line("std::ffi", &ffi)
            .into_iter()
            .chain(usage.handles.then(|| "use std::ptr::NonNull;".to_owned()))
            .collect();
        Self {
            library: api.name.clone(),
            prefix: api.abi_prefix.clone(),
            strlen: spelling.c.macro_name("strlen"),
            imports: import_block(&imports),
            texts: usage.texts,
            reads: usage.reads(),
            copies: usage.copies,
            takes: usage.takes,
            views: usage.views,
            slices: usage.slices || usage.views,
            closures: usage.closures(),
            handles: usage.handles,
            unknown: !usage.received.is_empty(),
            parts,
        }
    }
}

#[derive(Template)]
#[template(path = "rust/crate/trampolines.rs.j2", escape = "none")]
struct TrampolineModule {
    library: String,
    imports: String,
    functions: String,
}

impl TrampolineModule {
    fn new(spelling: &Spelling, trampolines: Trampolines) -> Self {
        if trampolines.functions.is_empty() {
            return Self {
                library: spelling.api.name.clone(),
                imports: String::new(),
                functions: String::new(),
            };
        }
        let mut std = vec!["use std::ffi::c_void;".to_owned()];
        if trampolines.borrows {
            std.push("use std::mem::ManuallyDrop;".to_owned());
        }
        let mut local = vec![
            "use crate::runtime::{self, Part};".to_owned(),
            "use crate::sys;".to_owned(),
        ];
        let types: Vec<&str> = trampolines.imports.iter().map(String::as_str).collect();
        local.extend(use_line("crate", &types));
        Self {
            library: spelling.api.name.clone(),
            imports: format!("{}\n\n{}\n", std.join("\n"), local.join("\n")),
            functions: trampolines
                .functions
                .iter()
                .map(|function| format!("\n{function}"))
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }
}
