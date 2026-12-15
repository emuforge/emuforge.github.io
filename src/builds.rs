//! The builds of an emulator (and the emuforge frontend) that can be downloaded (`tools/builds.sh`).

use serde_json::Value;

/// Which group a downloadable release file belongs to in the picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadKind {
    Frontend,
    Standalone,
    Core,
    RetroArch,
    Wasm,
    Other,
}

impl DownloadKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Frontend => "frontend",
            Self::Standalone => "standalone",
            Self::Core => "core",
            Self::RetroArch => "retroarch",
            Self::Wasm => "wasm",
            Self::Other => "other",
        }
    }
}

/// One downloadable file in a release's picker. All fields are plain text, not HTML.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Download {
    pub file: String,
    pub url: String,
    pub kind: DownloadKind,
    /// Platform key matched by browser detection in `assets/downloads.js`.
    pub platform: &'static str,
    /// RetroArch OS key (`linux`, `windows`, `macos`, `android`) for libretro core downloads.
    pub ra_os: Option<&'static str>,
    pub label: String,
    rank: u8,
}

/// A release. All of it is text, and not HTML.
#[derive(Clone, Debug, Default)]
pub struct Build {
    pub tag: String,
    /// When its commit was made.
    pub date: String,
    pub files: Vec<String>,
    /// For legacy frontend builds, the emulator IDs bundled into the build (unused now that
    /// emuforge frontend loads cores dynamically).
    #[allow(dead_code)]
    pub cores: Vec<String>,
}

/// An emulator's (or the frontend's) newest builds.
#[derive(Clone, Debug, Default)]
pub struct Builds {
    /// The pre-release of the newest commit that has one.
    pub nightly: Option<Build>,
    /// The newest version.
    pub stable: Option<Build>,
}

/// The emuforge frontend's builds, read from `_frontend` in `builds.json`.
#[derive(Clone, Debug, Default)]
pub struct FrontendBuilds {
    pub source: String,
    pub builds: Builds,
}

impl FrontendBuilds {
    pub fn of(all: &Value) -> Self {
        let node = &all["_frontend"];
        let source = node["source"].as_str().unwrap_or("emuforge/frontend").to_owned();
        Self { source, builds: Builds::of(node) }
    }

    /// The frontend build for `stable` (or `nightly`). Because emuforge frontend loads cores
    /// dynamically via `forge-c` from the hub manifest, any frontend release supports every
    /// emuforge emulator.
    pub fn for_emulator(&self, _emulator_id: &str, stable: bool) -> Option<&Build> {
        if stable { self.builds.stable.as_ref() } else { self.builds.nightly.as_ref() }
    }

    /// Returns `(stable, nightly)` builds for the homepage's dual download dropdowns.
    /// If only one channel has been published so far, both dropdowns point to that build so both
    /// Stable and Nightly download links are always shown.
    pub fn channels(&self) -> Option<(&Build, &Build)> {
        let stable = self.builds.stable.as_ref().or(self.builds.nightly.as_ref())?;
        let nightly = self.builds.nightly.as_ref().or(self.builds.stable.as_ref())?;
        Some((stable, nightly))
    }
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
        let cores = build["cores"]
            .as_array()
            .map(|arr| arr.iter().filter_map(|c| c.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();
        Some(Self {
            tag: text("tag")?,
            date: text("date")?,
            files: files.iter().filter_map(|f| f.as_str().map(str::to_owned)).collect(),
            cores,
        })
    }

    /// Downloadable player files in this release, classified and sorted for the dropdown.
    /// Excludes checksums (`SHA256SUMS`) and testing lab archives (`*-linux-lab.tar.gz`).
    pub fn downloads(&self, source: &str, is_frontend: bool) -> Vec<Download> {
        let mut out: Vec<Download> = self
            .files
            .iter()
            .filter_map(|file| classify(file, source, &self.tag, is_frontend))
            .collect();
        out.sort_by(|a, b| a.rank.cmp(&b.rank).then_with(|| a.file.cmp(&b.file)));
        out
    }
}

/// Percent-encodes a single URL path segment for GitHub release download links.
fn path_segment(text: &str) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn is_hidden_asset(file: &str) -> bool {
    file == "SHA256SUMS"
        || file == "ci-report.json"
        || file.ends_with(".sha256")
        || file.ends_with(".sig")
        || file.ends_with(".idsig")
        || file.ends_with(".asc")
        || file.ends_with("-linux-lab.tar.gz")
        || file.ends_with("-linux-musl-lab.tar.gz")
        || file.ends_with("-showcase.tar.gz")
}

fn classify(file: &str, source: &str, tag: &str, is_frontend: bool) -> Option<Download> {
    if is_hidden_asset(file) {
        return None;
    }
    let url = format!(
        "https://github.com/{source}/releases/download/{}/{}",
        path_segment(tag),
        path_segment(file)
    );
    let base_kind = if is_frontend { DownloadKind::Frontend } else { DownloadKind::Standalone };

    // Pure forge-c core zips (for live/GPU cores such as xbemu).
    if file.ends_with("-core.zip") {
        let (platform, label, rank) = if file.contains("-x86_64-windows-") {
            ("windows-x86_64", "Windows (x86-64, emuforge core zip)", 10)
        } else if file.contains("-arm64-windows-") {
            ("windows-arm64", "Windows (ARM64, emuforge core zip)", 11)
        } else if file.contains("-universal-macos-") {
            ("macos-universal", "macOS (Universal, emuforge core zip)", 20)
        } else if file.contains("-arm64-macos-") {
            ("macos-arm64", "macOS (Apple silicon, emuforge core zip)", 21)
        } else if file.contains("-x86_64-macos-") {
            ("macos-x86_64", "macOS (Intel, emuforge core zip)", 22)
        } else if file.contains("-x86_64-linux-musl") {
            ("linux-x86_64-musl", "Linux (x86-64 musl, emuforge core zip)", 32)
        } else if file.contains("-arm64-linux-musl") || file.contains("-aarch64-linux-musl") {
            ("linux-arm64-musl", "Linux (ARM64 musl, emuforge core zip)", 33)
        } else if file.contains("-x86_64-linux-") {
            ("linux-x86_64", "Linux (x86-64, emuforge core zip)", 30)
        } else if file.contains("-arm64-linux-") || file.contains("-aarch64-linux-") {
            ("linux-arm64", "Linux (ARM64, emuforge core zip)", 31)
        } else if file.contains("-arm64-android-") {
            ("android-arm64", "Android (ARM64, emuforge core zip)", 40)
        } else if file.contains("-arm64-ios-") {
            ("ios-arm64", "iOS (ARM64, emuforge core zip)", 45)
        } else {
            ("other", "emuforge core zip", 90)
        };
        return Some(Download {
            file: file.to_owned(),
            url,
            kind: DownloadKind::Core,
            platform,
            ra_os: None,
            label: label.to_owned(),
            rank,
        });
    }

    // RetroArch / libretro core zips (dual-export forge-c + libretro).
    if file.ends_with("-libretro.zip") {
        let (platform, ra_os, label, rank) = if file.contains("-x86_64-windows-") {
            ("windows-x86_64", "windows", "Windows (x86-64, RetroArch core zip)", 10)
        } else if file.contains("-arm64-windows-") {
            ("windows-arm64", "windows", "Windows (ARM64, RetroArch core zip)", 11)
        } else if file.contains("-universal-macos-") {
            ("macos-universal", "macos", "macOS (Universal, RetroArch core zip)", 20)
        } else if file.contains("-arm64-macos-") {
            ("macos-arm64", "macos", "macOS (Apple silicon, RetroArch core zip)", 21)
        } else if file.contains("-x86_64-macos-") {
            ("macos-x86_64", "macos", "macOS (Intel, RetroArch core zip)", 22)
        } else if file.contains("-x86_64-linux-musl") {
            ("linux-x86_64-musl", "linux", "Linux (x86-64 musl, RetroArch core zip)", 32)
        } else if file.contains("-arm64-linux-musl") || file.contains("-aarch64-linux-musl") {
            ("linux-arm64-musl", "linux", "Linux (ARM64 musl, RetroArch core zip)", 33)
        } else if file.contains("-x86_64-linux-") {
            ("linux-x86_64", "linux", "Linux (x86-64, RetroArch core zip)", 30)
        } else if file.contains("-arm64-linux-") || file.contains("-aarch64-linux-") {
            ("linux-arm64", "linux", "Linux (ARM64, RetroArch core zip)", 31)
        } else if file.contains("-arm64-android-") {
            ("android-arm64", "android", "Android (ARM64, RetroArch core zip)", 40)
        } else {
            return Some(Download {
                file: file.to_owned(),
                url,
                kind: DownloadKind::RetroArch,
                platform: "other",
                ra_os: None,
                label: format!("{file} (RetroArch core)"),
                rank: 90,
            });
        };
        return Some(Download {
            file: file.to_owned(),
            url,
            kind: DownloadKind::RetroArch,
            platform,
            ra_os: Some(ra_os),
            label: label.to_owned(),
            rank,
        });
    }

    // WebAssembly core zip.
    if file.ends_with("-wasm32.zip") {
        return Some(Download {
            file: file.to_owned(),
            url,
            kind: DownloadKind::Wasm,
            platform: "wasm",
            ra_os: None,
            label: "WebAssembly (wasm32, zip)".to_owned(),
            rank: 80,
        });
    }

    // Standalone emulator or emuforge frontend builds.
    let classified = if file.contains("-x86_64-windows") {
        Some(("windows-x86_64", "Windows (x86-64, zip)", 10))
    } else if file.contains("-arm64-windows") {
        Some(("windows-arm64", "Windows (ARM64, zip)", 11))
    } else if file.contains("-universal-macos") {
        Some(("macos-universal", "macOS (Universal, zip)", 20))
    } else if file.contains("-arm64-macos") {
        Some(("macos-arm64", "macOS (Apple silicon, zip)", 21))
    } else if file.contains("-x86_64-macos") {
        Some(("macos-x86_64", "macOS (Intel, zip)", 22))
    } else if file.contains("-x86_64-linux-musl") && file.ends_with(".AppImage") {
        Some(("linux-x86_64-musl", "Linux (x86-64 musl, AppImage)", 34))
    } else if file.contains("-x86_64-linux-musl") && file.ends_with(".tar.gz") {
        Some(("linux-x86_64-musl", "Linux (x86-64 musl, tar.gz)", 35))
    } else if (file.contains("-arm64-linux-musl") || file.contains("-aarch64-linux-musl"))
        && file.ends_with(".AppImage")
    {
        Some(("linux-arm64-musl", "Linux (ARM64 musl, AppImage)", 36))
    } else if (file.contains("-arm64-linux-musl") || file.contains("-aarch64-linux-musl"))
        && file.ends_with(".tar.gz")
    {
        Some(("linux-arm64-musl", "Linux (ARM64 musl, tar.gz)", 37))
    } else if file.contains("-x86_64-linux-") && file.ends_with(".AppImage") {
        Some(("linux-x86_64", "Linux (x86-64, AppImage)", 30))
    } else if file.contains("-x86_64-linux-") && file.ends_with(".tar.gz") {
        Some(("linux-x86_64", "Linux (x86-64, tar.gz)", 31))
    } else if (file.contains("-arm64-linux-") || file.contains("-aarch64-linux-"))
        && file.ends_with(".AppImage")
    {
        Some(("linux-arm64", "Linux (ARM64, AppImage)", 32))
    } else if (file.contains("-arm64-linux-") || file.contains("-aarch64-linux-"))
        && file.ends_with(".tar.gz")
    {
        Some(("linux-arm64", "Linux (ARM64, tar.gz)", 33))
    } else if file.contains("-arm64-android") && file.ends_with(".apk") {
        Some(("android-arm64", "Android (ARM64, APK)", 40))
    } else if file.contains("-arm64-ios") && file.ends_with(".ipa") {
        Some(("ios-arm64", "iOS (ARM64, IPA)", 45))
    } else {
        None
    };

    if let Some((platform, label, rank)) = classified {
        Some(Download {
            file: file.to_owned(),
            url,
            kind: base_kind,
            platform,
            ra_os: None,
            label: label.to_owned(),
            rank,
        })
    } else {
        Some(Download {
            file: file.to_owned(),
            url,
            kind: if is_frontend { DownloadKind::Frontend } else { DownloadKind::Other },
            platform: "other",
            ra_os: None,
            label: file.to_owned(),
            rank: 95,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_and_filters_release_files() {
        let build = Build::of(&serde_json::json!({
            "tag": "abc1234",
            "date": "2026-12-10",
            "files": [
                "SHA256SUMS",
                "ci-report.json",
                "nesemu-abc1234-arm64-android.apk.idsig",
                "nesemu-abc1234-x86_64-linux-lab.tar.gz",
                "nesemu-abc1234-x86_64-linux-glibc.tar.gz",
                "nesemu-abc1234-x86_64-linux-glibc.AppImage",
                "nesemu-abc1234-x86_64-windows.zip",
                "nesemu-abc1234-universal-macos.zip",
                "nesemu-abc1234-arm64-android.apk",
                "nesemu-abc1234-x86_64-linux-libretro.zip",
                "nesemu-abc1234-x86_64-windows-libretro.zip",
                "nesemu-abc1234-universal-macos-libretro.zip",
                "nesemu-abc1234-arm64-android-libretro.zip",
                "nesemu-abc1234-wasm32.zip"
            ]
        }))
        .unwrap();

        let items = build.downloads("emuforge/nesemu", false);
        assert!(!items.iter().any(|d| d.file == "SHA256SUMS"));
        assert!(!items.iter().any(|d| d.file.contains("-linux-lab")));
        assert_eq!(items.len(), 10);

        let standalone: Vec<_> =
            items.iter().filter(|d| d.kind == DownloadKind::Standalone).collect();
        assert_eq!(
            standalone.iter().map(|d| d.label.as_str()).collect::<Vec<_>>(),
            vec![
                "Windows (x86-64, zip)",
                "macOS (Universal, zip)",
                "Linux (x86-64, AppImage)",
                "Linux (x86-64, tar.gz)",
                "Android (ARM64, APK)",
            ]
        );

        let ra: Vec<_> = items.iter().filter(|d| d.kind == DownloadKind::RetroArch).collect();
        assert_eq!(ra.len(), 4);
        assert_eq!(ra[0].ra_os, Some("windows"));
        assert_eq!(ra[1].ra_os, Some("macos"));
        assert_eq!(ra[2].ra_os, Some("linux"));
        assert_eq!(ra[3].ra_os, Some("android"));

        let wasm: Vec<_> = items.iter().filter(|d| d.kind == DownloadKind::Wasm).collect();
        assert_eq!(wasm.len(), 1);
        assert_eq!(
            wasm[0].url,
            "https://github.com/emuforge/nesemu/releases/download/abc1234/nesemu-abc1234-wasm32.zip"
        );
    }

    #[test]
    fn frontend_builds_only_match_bundled_cores() {
        let json = serde_json::json!({
            "_frontend": {
                "source": "emuforge/frontend",
                "nightly": {
                    "tag": "4c865c9",
                    "date": "2026-12-08",
                    "files": [
                        "emuforge-4c865c9-x86_64-linux-glibc.AppImage",
                        "emuforge-4c865c9-arm64-android.apk",
                        "SHA256SUMS"
                    ],
                    "cores": ["nesemu", "snesemu"]
                },
                "stable": null
            }
        });
        let fb = FrontendBuilds::of(&json);
        let nes = fb.for_emulator("nesemu", false).unwrap();
        let items = nes.downloads(&fb.source, true);
        assert_eq!(items.len(), 2);
        assert!(items.iter().all(|d| d.kind == DownloadKind::Frontend));
        assert!(fb.for_emulator("gbaemu", false).is_some());
        assert!(fb.for_emulator("nesemu", true).is_none());
        assert_eq!(
            fb.channels().map(|(s, n)| (s.tag.as_str(), n.tag.as_str())),
            Some(("4c865c9", "4c865c9"))
        );
    }

    #[test]
    fn classifies_linux_arm64_and_musl_assets() {
        let build = Build::of(&serde_json::json!({
            "tag": "abc1234",
            "date": "2026-12-12",
            "files": [
                "nesemu-abc1234-aarch64-linux-lab.tar.gz",
                "nesemu-abc1234-x86_64-linux-musl-lab.tar.gz",
                "nesemu-abc1234-aarch64-linux-musl-lab.tar.gz",
                "nesemu-abc1234-aarch64-linux-glibc.AppImage",
                "nesemu-abc1234-aarch64-linux-glibc.tar.gz",
                "nesemu-abc1234-x86_64-linux-musl.AppImage",
                "nesemu-abc1234-x86_64-linux-musl.tar.gz",
                "nesemu-abc1234-aarch64-linux-musl.AppImage",
                "nesemu-abc1234-aarch64-linux-musl.tar.gz",
                "nesemu-abc1234-aarch64-linux-libretro.zip",
                "nesemu-abc1234-x86_64-linux-musl-libretro.zip",
                "nesemu-abc1234-aarch64-linux-musl-libretro.zip",
                "xbemu-abc1234-aarch64-linux-musl-core.zip"
            ]
        }))
        .unwrap();

        let items = build.downloads("emuforge/nesemu", false);
        assert!(!items.iter().any(|d| d.file.contains("-lab.tar.gz")));
        assert_eq!(items.len(), 10);

        let by_file = |f: &str| items.iter().find(|d| d.file == f).unwrap();
        assert_eq!(by_file("nesemu-abc1234-aarch64-linux-glibc.AppImage").platform, "linux-arm64");
        assert_eq!(
            by_file("nesemu-abc1234-x86_64-linux-musl.AppImage").platform,
            "linux-x86_64-musl"
        );
        assert_eq!(
            by_file("nesemu-abc1234-aarch64-linux-musl.tar.gz").platform,
            "linux-arm64-musl"
        );
        assert_eq!(by_file("nesemu-abc1234-aarch64-linux-libretro.zip").platform, "linux-arm64");
        assert_eq!(
            by_file("nesemu-abc1234-x86_64-linux-musl-libretro.zip").platform,
            "linux-x86_64-musl"
        );
        assert_eq!(
            by_file("nesemu-abc1234-aarch64-linux-musl-libretro.zip").platform,
            "linux-arm64-musl"
        );
        assert_eq!(
            by_file("xbemu-abc1234-aarch64-linux-musl-core.zip").platform,
            "linux-arm64-musl"
        );
    }

    #[test]
    fn classifies_ios_arm64_ipa_and_core_assets() {
        let build = Build::of(&serde_json::json!({
            "tag": "abc1234",
            "date": "2026-12-13",
            "files": [
                "nesemu-abc1234-arm64-ios.ipa",
                "nesemu-abc1234-arm64-ios-core.zip",
                "SHA256SUMS"
            ]
        }))
        .unwrap();

        let items = build.downloads("emuforge/nesemu", false);
        assert_eq!(items.len(), 2);
        let ipa = items.iter().find(|d| d.file.ends_with(".ipa")).unwrap();
        assert_eq!(ipa.platform, "ios-arm64");
        assert_eq!(ipa.kind, DownloadKind::Standalone);
        let core = items.iter().find(|d| d.file.ends_with("-core.zip")).unwrap();
        assert_eq!(core.platform, "ios-arm64");
        assert_eq!(core.kind, DownloadKind::Core);

        let fe = Build::of(&serde_json::json!({
            "tag": "abc1234",
            "date": "2026-12-13",
            "files": [
                "emuforge-abc1234-arm64-ios.ipa",
                "emuforge-showcase.tar.gz"
            ]
        }))
        .unwrap();
        let fe_items = fe.downloads("emuforge/frontend", true);
        assert_eq!(fe_items.len(), 1);
        assert_eq!(fe_items[0].platform, "ios-arm64");
        assert_eq!(fe_items[0].kind, DownloadKind::Frontend);
    }
}
