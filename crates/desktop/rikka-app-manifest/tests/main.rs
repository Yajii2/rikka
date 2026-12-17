mod manifest;
#[cfg(unix)]
mod registration;

const NOTES: &str = r##"
id = "org.example.Notes"
name = { default = "Notes", ja = "ノート" }
summary = "Write quick notes"
icon = "edit_note"
color = "#3366ff"
categories = ["Utility"]
command = ["notes"]
uri_schemes = ["example-notes"]

[[settings]]
key = "font_size"
default = 14
summary = { default = "Text size", ja = "文字の大きさ" }
minimum = 8
maximum = 72

[[settings]]
key = "theme"
default = "system"
choices = ["system", "light", "dark"]

[[actions]]
id = "new-note"
name = { default = "New note", ja = "新しいノート" }
icon = "add"

[[file_types]]
mime_type = "text/x-example-note"
name = "Note"
extensions = ["note"]
"##;
