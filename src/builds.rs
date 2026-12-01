//! The builds of an emulator that can be downloaded (`tools/builds.sh`).

use serde_json::Value;

/// How a file's name says which platform it is for, and what that is called.
const PLATFORMS: [(&str, &str); 2] =
    [("-x86_64-linux-", "Linux (x86-64)"), ("-arm64-macos", "macOS (Apple silicon)")];

/// A release. All of it is text, and not HTML.
pub struct Build {
    pub tag: String,
    /// When its commit was made.
    pub date: String,
    files: Vec<String>,
}

/// An emulator's newest builds.
#[derive(Default)]
pub struct Builds {
    /// The pre-release of the newest commit that has one.
    pub nightly: Option<Build>,
    /// The newest version.
    pub stable: Option<Build>,
}

impl Builds {
    pub fn of(all: &Value) -> Self {
        Self { nightly: Build::of(&all["nightly"]), stable: Build::of(&all["stable"]) }
    }
}

impl Build {
    fn of(build: &Value) -> Option<Self> {
        let text = |name: &str| build[name].as_str().map(str::to_owned);
        let files = build["files"].as_array()?;
        Some(Self {
            tag: text("tag")?,
            date: text("date")?,
            files: files.iter().filter_map(|f| f.as_str().map(str::to_owned)).collect(),
        })
    }

    /// The platforms that its files are for, as the end of a sentence.
    pub fn platforms(&self) -> String {
        let names: Vec<_> = PLATFORMS
            .into_iter()
            .filter(|(part, _)| self.files.iter().any(|f| f.contains(part)))
            .map(|(_, name)| name)
            .collect();
        if names.is_empty() { String::new() } else { format!(", for {}", names.join(" and ")) }
    }
}
