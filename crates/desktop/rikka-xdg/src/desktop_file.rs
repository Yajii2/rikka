use std::fmt;

const RESERVED: &[char] = &[
    ' ', '\t', '\n', '"', '\'', '\\', '>', '<', '~', '|', '&', ';', '$', '*', '?', '#', '(', ')',
    '`',
];

const URIS_FIELD_CODE: &str = " %U";

#[derive(Clone, Debug)]
#[must_use]
pub struct DesktopFile {
    name: String,
    exec: String,
    fields: Vec<(String, String)>,
    actions: Vec<DesktopAction>,
}

#[derive(Clone, Debug)]
#[must_use]
pub struct DesktopAction {
    id: String,
    name: String,
    exec: String,
    fields: Vec<(String, String)>,
}

impl DesktopAction {
    pub fn new(id: impl Into<String>, name: impl Into<String>, argv: &[impl AsRef<str>]) -> Self {
        DesktopAction {
            id: id.into(),
            name: name.into(),
            exec: exec_line(argv),
            fields: Vec::new(),
        }
    }

    pub fn name_in(mut self, locale: &str, name: impl AsRef<str>) -> Self {
        set(
            &mut self.fields,
            format!("Name[{locale}]"),
            escape(name.as_ref()),
        );
        self
    }

    pub fn icon(mut self, icon: impl AsRef<str>) -> Self {
        set(&mut self.fields, "Icon".to_owned(), escape(icon.as_ref()));
        self
    }
}

impl DesktopFile {
    pub fn new(name: impl Into<String>, argv: &[impl AsRef<str>]) -> DesktopFile {
        DesktopFile {
            name: name.into(),
            exec: exec_line(argv),
            fields: Vec::new(),
            actions: Vec::new(),
        }
    }

    pub fn opens_uris(mut self) -> DesktopFile {
        if !self.exec.ends_with(URIS_FIELD_CODE) {
            self.exec.push_str(URIS_FIELD_CODE);
        }
        self
    }

    pub fn name_in(self, locale: &str, name: impl AsRef<str>) -> DesktopFile {
        self.string(format!("Name[{locale}]"), name.as_ref())
    }

    pub fn comment(self, comment: impl AsRef<str>) -> DesktopFile {
        self.string("Comment".to_owned(), comment.as_ref())
    }

    pub fn comment_in(self, locale: &str, comment: impl AsRef<str>) -> DesktopFile {
        self.string(format!("Comment[{locale}]"), comment.as_ref())
    }

    pub fn icon(self, icon: impl AsRef<str>) -> DesktopFile {
        self.string("Icon".to_owned(), icon.as_ref())
    }

    pub fn startup_wm_class(self, class: impl AsRef<str>) -> DesktopFile {
        self.string("StartupWMClass".to_owned(), class.as_ref())
    }

    pub fn categories(self, categories: &[impl AsRef<str>]) -> DesktopFile {
        self.list("Categories", categories)
    }

    pub fn keywords(self, keywords: &[impl AsRef<str>]) -> DesktopFile {
        self.list("Keywords", keywords)
    }

    pub fn mime_types(self, types: &[impl AsRef<str>]) -> DesktopFile {
        self.list("MimeType", types)
    }

    pub fn startup_notify(self, notify: bool) -> DesktopFile {
        self.raw("StartupNotify".to_owned(), boolean(notify).to_owned())
    }

    pub fn dbus_activatable(self, activatable: bool) -> DesktopFile {
        self.raw(
            "DBusActivatable".to_owned(),
            boolean(activatable).to_owned(),
        )
    }

    pub fn action(mut self, action: DesktopAction) -> DesktopFile {
        self.actions.retain(|known| known.id != action.id);
        self.actions.push(action);
        self
    }

    fn string(self, key: String, value: &str) -> DesktopFile {
        let escaped = escape(value);
        self.raw(key, escaped)
    }

    fn list(self, key: &'static str, items: &[impl AsRef<str>]) -> DesktopFile {
        let value = list_value(items.iter().map(AsRef::as_ref));
        self.raw(key.to_owned(), value)
    }

    fn raw(mut self, key: String, value: String) -> DesktopFile {
        set(&mut self.fields, key, value);
        self
    }
}

impl fmt::Display for DesktopFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "[Desktop Entry]")?;
        writeln!(formatter, "Type=Application")?;
        writeln!(formatter, "Version=1.5")?;
        writeln!(formatter, "Name={}", escape(&self.name))?;
        writeln!(formatter, "Exec={}", escape(&self.exec))?;
        for (key, value) in &self.fields {
            writeln!(formatter, "{key}={value}")?;
        }
        if !self.actions.is_empty() {
            let ids = list_value(self.actions.iter().map(|action| action.id.as_str()));
            writeln!(formatter, "Actions={ids}")?;
        }
        for action in &self.actions {
            writeln!(formatter)?;
            writeln!(formatter, "[Desktop Action {}]", action.id)?;
            writeln!(formatter, "Name={}", escape(&action.name))?;
            writeln!(formatter, "Exec={}", escape(&action.exec))?;
            for (key, value) in &action.fields {
                writeln!(formatter, "{key}={value}")?;
            }
        }
        Ok(())
    }
}

fn set(fields: &mut Vec<(String, String)>, key: String, value: String) {
    fields.retain(|(known, _)| *known != key);
    fields.push((key, value));
}

fn boolean(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn list_value<'a>(items: impl Iterator<Item = &'a str>) -> String {
    let mut value = String::new();
    for item in items {
        value.push_str(&escape(item).replace(';', "\\;"));
        value.push(';');
    }
    value
}

fn exec_line(argv: &[impl AsRef<str>]) -> String {
    let mut line = String::new();
    for (index, argument) in argv.iter().enumerate() {
        if index > 0 {
            line.push(' ');
        }
        let argument = argument.as_ref().replace('%', "%%");
        if !argument.is_empty() && !argument.contains(RESERVED) {
            line.push_str(&argument);
            continue;
        }
        line.push('"');
        for ch in argument.chars() {
            if matches!(ch, '"' | '`' | '$' | '\\') {
                line.push('\\');
            }
            line.push(ch);
        }
        line.push('"');
    }
    line
}

fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let last = value.chars().count().saturating_sub(1);
    for (index, ch) in value.chars().enumerate() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            ' ' if index == 0 || index == last => out.push_str("\\s"),
            ch => out.push(ch),
        }
    }
    out
}
