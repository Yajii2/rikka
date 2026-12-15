use crate::bottle::Bottle;

const LOG: &str = "winetricks.log";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    Runtimes,
    DotNet,
    Media,
    Fonts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Dependency {
    pub verb: &'static str,
    pub title: &'static str,
    pub category: Category,
}

const fn dependency(verb: &'static str, title: &'static str, category: Category) -> Dependency {
    Dependency {
        verb,
        title,
        category,
    }
}

pub const DEPENDENCIES: &[Dependency] = &[
    dependency("vcrun2022", "Visual C++ 2015–2022", Category::Runtimes),
    dependency("vcrun2013", "Visual C++ 2013", Category::Runtimes),
    dependency("vcrun2012", "Visual C++ 2012", Category::Runtimes),
    dependency("vcrun2010", "Visual C++ 2010", Category::Runtimes),
    dependency("vcrun2008", "Visual C++ 2008", Category::Runtimes),
    dependency("physx", "NVIDIA PhysX", Category::Runtimes),
    dependency("xna40", "XNA Framework 4.0", Category::Runtimes),
    dependency("openal", "OpenAL", Category::Runtimes),
    dependency("dotnetdesktop8", ".NET Desktop Runtime 8", Category::DotNet),
    dependency("dotnetdesktop6", ".NET Desktop Runtime 6", Category::DotNet),
    dependency("dotnet48", ".NET Framework 4.8", Category::DotNet),
    dependency("dotnet40", ".NET Framework 4.0", Category::DotNet),
    dependency("webview2", "WebView2 Runtime", Category::DotNet),
    dependency("xact", "XACT audio", Category::Media),
    dependency("xinput", "XInput", Category::Media),
    dependency("quartz", "DirectShow (quartz)", Category::Media),
    dependency("wmp11", "Windows Media Player 11", Category::Media),
    dependency("corefonts", "Microsoft core fonts", Category::Fonts),
    dependency("cjkfonts", "CJK fonts", Category::Fonts),
    dependency("tahoma", "Tahoma", Category::Fonts),
];

impl Bottle {
    #[must_use]
    pub fn installed_verbs(&self) -> Vec<String> {
        let Ok(text) = std::fs::read_to_string(self.prefix().join(LOG)) else {
            return Vec::new();
        };
        let mut verbs: Vec<String> = Vec::new();
        for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
            if let Some(verb) = line.strip_prefix("uninstall ") {
                verbs.retain(|known| known != verb.trim());
            } else if !verbs.iter().any(|known| known == line) {
                verbs.push(line.to_owned());
            }
        }
        verbs
    }
}
