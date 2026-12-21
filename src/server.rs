//! The `/server/` section of emuforge.org: how to run emuserver, what it looks like, a demo that plays
//! in the page, and its documentation.
//!
//! All of it is from emuserver's newest stable release (`tools/docs.sh`): the pictures, which its
//! `tools/capture-showcase.py` takes of a browser's window, and the demo, which its `tools/demo.py` makes.
//! The examples of how to run it are the guide's own. Without them there is no section and no link to one.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::docs::Docs;
use crate::frontend::{Shot, parse_shot, shot_of};
use crate::{CLONE, LOGO, Script, Shell, esc, site_nav};

/// Its folder under `docs/`.
const DIR_NAME: &str = "_server";
const DOCS_BASE: &str = "/server/docs/";
/// The tab has emuserver's icon, as an emulator's pages have theirs.
const OWN_ICON: &str = "<link rel=\"icon\" href=\"/server/icon.png\" sizes=\"64x64\">\n";
const SOURCE: &str = "emuforge/emuserver";

/// What the first page of the site says of it.
pub const TEASER: &str = r#"<section class="box srv-teaser"><h2><img class="srv-logo" src="/server/text.png" alt="emuserver" height="72"></h2>
<p>Your games in any browser: it is the same app from a server of your own: open a page and play, with your saves on every device. Discs start at once, as they are streamed.</p>
<p class="fe-actions"><a class="fe-btn fe-btn-main" href="/server/">Run your own</a></p></section>
"#;

/// emuserver's part of the site.
pub struct Server {
    docs: Docs,
    shots: Vec<Shot>,
    /// How to run it: with Compose, and with `docker run`.
    compose: String,
    run: String,
    demo: bool,
    /// Whether the guide has the streaming page and its picture, in dark and light.
    streaming: bool,
}

/// The first block of this language in a page of documentation.
fn example(text: &str, language: &str) -> Option<String> {
    let (_, from) = text.split_once(&format!("```{language}\n"))?;
    from.split_once("\n```").map(|(block, _)| block.to_owned())
}

impl Server {
    /// What was fetched of it, if all that the section needs is there.
    pub fn load(docs: &Path) -> Option<Self> {
        let from = docs.join(DIR_NAME);
        let manifest = fs::read_to_string(from.join("showcase/manifest.json")).ok()?;
        let manifest: Value = serde_json::from_str(&manifest)
            .map_err(|why| eprintln!("{DIR_NAME}: its pictures have no list: {why}"))
            .ok()?;
        let shots: Vec<Shot> =
            manifest["shots"].as_array()?.iter().filter_map(parse_shot).collect();
        let install = fs::read_to_string(from.join("docs/install.md")).ok()?;
        let (Some(compose), Some(run)) = (example(&install, "yaml"), example(&install, "bash"))
        else {
            eprintln!("{DIR_NAME}: install.md does not say how to run it");
            return None;
        };
        (!shots.is_empty()).then_some(())?;
        Some(Self {
            docs: Docs::of_at(DIR_NAME, DOCS_BASE, SOURCE, docs)?,
            shots,
            compose,
            run,
            demo: from.join("demo/index.html").is_file(),
            streaming: [
                "docs/streaming.md",
                "docs/pictures/streaming-dark.webp",
                "docs/pictures/streaming-light.webp",
            ]
            .iter()
            .all(|file| from.join(file).is_file()),
        })
    }

    /// Writes its pictures and the demo, and gives its pages.
    pub fn pages(&self, docs: &Path, out: &Path) -> Result<Vec<(String, String)>, String> {
        let from = docs.join(DIR_NAME);
        let to = out.join("server/showcase");
        fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
        for file in self.shots.iter().flat_map(|shot| [&shot.dark, &shot.light]) {
            fs::copy(from.join("showcase").join(file), to.join(file))
                .map_err(|e| format!("{file}: {e}"))?;
        }
        if self.demo {
            copy(&from.join("demo"), &out.join("server/demo"))?;
        }
        for logo in ["text.png", "icon.png"] {
            fs::copy(from.join(logo), out.join("server").join(logo))
                .map_err(|e| format!("{logo}: {e}"))?;
        }
        self.docs.write_at(DIR_NAME, DOCS_BASE, docs, out)?;
        if self.streaming {
            let to = out.join("server/docs/pictures");
            fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
            for mode in ["dark", "light"] {
                let file = format!("streaming-{mode}.webp");
                fs::copy(from.join("docs/pictures").join(&file), to.join(&file))
                    .map_err(|e| format!("{file}: {e}"))?;
            }
        }
        let mut all = vec![("server/".to_owned(), self.landing())];
        all.extend(self.docs.pages_at(DOCS_BASE, SOURCE, "emuserver documentation", |page| {
            self.html(
                page.here,
                page.title,
                "How to run emuserver, play on it, and how it works.",
                page.main,
                Script::Docs,
            )
        }));
        Ok(all)
    }

    fn html(&self, here: &str, title: &str, about: &str, main: &str, script: Script) -> String {
        let mut sub = String::new();
        for (name, href, show) in [
            ("Overview", "/server/", true),
            ("Try it", "/server/demo/", self.demo),
            ("Documentation", DOCS_BASE, true),
            ("GitHub", "https://github.com/emuforge/emuserver", true),
        ] {
            let current = if href == here {
                " aria-current=\"page\""
            } else if href == DOCS_BASE && here.starts_with(DOCS_BASE) {
                " aria-current=\"true\""
            } else {
                ""
            };
            if show {
                let _ = write!(sub, "<a href=\"{href}\"{current}>{name}</a>");
            }
        }
        let header = format!(
            "<header class=\"w top\"><a href=\"/\">{LOGO}</a>{}</header>\
             <div class=\"fe-subbar\"><div class=\"w fe-subbar-in\">\
             <a class=\"fe-crumb\" href=\"/server/\">emuserver</a>\
             <nav aria-label=\"Server\">{sub}</nav></div></div>",
            site_nav("/server/"),
        );
        let title = format!("{title} | emuforge");
        Shell { title: &title, about, head: OWN_ICON, header: &header, main, footer: "", script }
            .html()
    }

    /// How a device comes to the library: the key in a browser, and the app that has it.
    fn linked(&self) -> String {
        let shots: Vec<&Shot> =
            LINKED.iter().filter_map(|id| self.shots.iter().find(|shot| shot.id == *id)).collect();
        if shots.len() != LINKED.len() {
            return String::new();
        }
        let mut html = LINK.to_owned();
        for shot in shots {
            html.push_str(&shot_of("/server/showcase/", shot, false, ""));
        }
        html + "</div></section>"
    }

    fn landing(&self) -> String {
        let demo = if self.demo {
            "<a class=\"fe-btn fe-btn-main\" href=\"/server/demo/\">Try it now, here</a>"
        } else {
            ""
        };
        let mut main = format!(
            r#"<section class="fe-hero"><div class="fe-hero-copy">
<p><img class="srv-logo" src="/server/text.png" alt="emuserver" height="88"></p>
<p class="fe-eyebrow">alpha · self-hosted · x86-64 and arm64</p>
<h1>Your games, in any browser, from your own server</h1>
<p class="lead">Give it your game folders, open its address, and play. It is the emuforge app itself, running in the page, with your saves on every device.</p>
<p class="dim">One container. Your games are only read, and it needs no BIOS files. Free and open source, always. It is <a href="/server/docs/releases/#what-alpha-means">in alpha</a>: it works, and it is new.</p>
<div class="fe-actions">{demo}<a class="fe-btn" href="/server/docs/">Read the guide</a></div>
{FEATURES}{stream_feature}</div>
</div>
<div class="srv-run box" id="run"><h2>Run it</h2>
<div class="tabs">
<input type="radio" name="run" id="run-compose" checked><label for="run-compose">Compose</label>
<input type="radio" name="run" id="run-docker"><label for="run-docker">Docker run</label>
<div class="run tab-compose"><pre><code>{}</code></pre></div>
<div class="run tab-docker"><pre><code>{}</code></pre></div>
</div>
<ol class="srv-steps">
<li>Open <code>https://yourhost:8443</code>. It made its certificate itself, so your browser asks once.
<li>Get your key:<div class="run"><code>docker exec emuserver cat /config/root_key</code></div>
<li>Paste it, and your library is there. <a href="/server/docs/people/">A key for each device and person</a> comes from the settings, also as a QR code.
</ol></div></section>
"#,
            esc(&self.compose),
            esc(&self.run),
            stream_feature = if self.streaming { STREAM_FEATURE } else { "" },
        );
        if let Some(first) = self.shots.first() {
            let _ = write!(
                main,
                "<section class=\"fe-stage\" aria-label=\"The library in a browser\">\
                 <div class=\"fe-stage-bar\"><span class=\"dim\">A real browser window, taken from the newest release.</span>\
                 <div class=\"fe-mode-switch\" role=\"group\" aria-label=\"Pictures in dark or light\"><button type=\"button\" data-global-mode=\"dark\" aria-pressed=\"true\">Dark</button><button type=\"button\" data-global-mode=\"light\" aria-pressed=\"false\">Light</button></div></div>{}</section>",
                shot_of("/server/showcase/", first, true, "shot-hero")
            );
        }
        main.push_str(&self.linked());
        if self.streaming {
            let shot = Shot {
                id: "streaming".into(),
                category: None,
                title: "A game streamed from the server".into(),
                caption: "Apotris, with the stream's stats over it: encoded on the server's GPU, at the screen's size.".into(),
                kind: "desktop".into(),
                dark: "streaming-dark.webp".into(),
                light: "streaming-light.webp".into(),
                width: 1440,
                height: 900,
            };
            main.push_str(STREAMING);
            main.push_str(&shot_of(&format!("{DOCS_BASE}pictures/"), &shot, false, ""));
            main.push_str("</section>");
        }
        main.push_str("<section class=\"fe-section\" aria-labelledby=\"srv-seen\"><h2 id=\"srv-seen\" class=\"part\">What it looks like</h2><div class=\"shot-grid\">");
        for shot in self
            .shots
            .iter()
            .skip(1)
            .filter(|shot| !LINKED.contains(&shot.id.as_str()) && shot.id != "server")
        {
            main.push_str(&shot_of("/server/showcase/", shot, false, ""));
        }
        main.push_str("</div></section>");
        let next = if self.streaming { NEXT.replace(STREAMED_NEXT, "") } else { NEXT.to_owned() };
        let _ = write!(main, "{AGENTS}{CLONE}</section>{next}");
        self.html(
            "/server/",
            "emuserver: your games in any browser",
            "Run your own game library on your own server, and play it in any browser or in the emuforge app. One container, streamed discs, saves on every device. Free and open source.",
            &main,
            Script::Themes,
        )
    }
}

/// Beside the examples, where they are seen first.
const FEATURES: &str = r#"<h2 class="srv-feat-head">Features enabled by vertical integration</h2>
<div class="srv-feats">
<div class="fe-pillar"><h3><a href="/server/docs/discs/">Every disc is streamed</a></h3><p>Read as the game reads it, on every console with discs, and started at once.</p></div>
<div class="fe-pillar"><h3><a href="/server/docs/page/">The app itself, in a page</a></h3><p>The code, themes and menus of the desktop, and not a copy in JavaScript.</p></div>
<div class="fe-pillar"><h3><a href="/server/docs/page/#how-it-is-drawn">On your GPU, or without one</a></h3><p>The app's own shaders, with a way on the processor for all of it.</p></div>
<div class="fe-pillar"><h3><a href="/server/docs/why/">Browsers are no afterthought</a></h3><p>Baked into our cores and their releases. Performance is a top priority.</p></div>
<div class="fe-pillar"><h3><a href="/server/docs/sync/">Go on where you were</a></h3><p>Saves and savestates follow you, from the browser to the app and back.</p></div>
<div class="fe-pillar"><h3><a href="/server/docs/app/">Take games with you</a></h3><p>The app downloads games into its own library, to play without the server.</p></div>
"#;

/// The feature that streaming adds, where the guide has it.
const STREAM_FEATURE: &str = r#"<div class="fe-pillar"><h3><a href="/server/docs/streaming/">Stream from your server</a></h3><p>Xbox and N64 on a phone: the server's GPU runs and encodes the game, through Selkies.</p></div>
"#;

/// How a game streams from the server, and whose streaming it is.
const STREAMING: &str = r#"<section class="fe-section srv-stream" aria-labelledby="srv-stream"><h2 id="srv-stream" class="part">Streamed from your server</h2>
<p><b>Stream</b> runs a game on the server and sends you its picture and sound, for what a device cannot run itself: an Xbox or an N64 game on a phone, a TV, or an old laptop. The browser only shows a video and sends your buttons back.</p>
<ul class="points">
<li><b>On the GPU, without a copy.</b> A 3D emulator hands each frame to the encoder where it lies, as a Linux dmabuf. A 2D emulator's frame is uploaded once at its own size, and the GPU draws it at the stream's size, as a desktop draws a window. The GPU's own encoder (VA-API or NVENC) encodes it in place, and a server without one encodes on its CPU.</li>
<li><b>Settings that set themselves.</b> The stream is drawn at the size the game takes on your screen, with sharp pixels, and follows the window as it changes. A 3D game already rendered at that size is sent as it is. The bitrate follows the size, the frame rate and the codec, and a still screen costs nothing.</li>
<li><b>The same game, the same saves.</b> The emulator is the one the app runs, the menu is the app's, and savestates and saves are shared with the browser and the app.</li>
</ul>
<p class="srv-selkies"><a href="https://selkies.io/"><img src="/assets/selkies.svg" alt="Selkies" width="40" height="40"></a><span>The streaming is <a href="https://selkies.io/">Selkies</a>, open-source low-latency streaming, built into emuserver as a library: its encoders, its transport and its web player. <a href="/server/docs/streaming/">How it works</a>.</span></p>
"#;

/// The pictures that show a device being linked, in their order.
const LINKED: [&str; 2] = ["pairing", "phone"];

const LINK: &str = r#"<section class="fe-section" aria-labelledby="srv-link"><h2 id="srv-link" class="part">One library, on every device</h2>
<p class="dim">Make a key in the settings, and scan it. The <a href="/frontend/">emuforge app</a> has the server's library from then on, and plays it with its native emulators, the N64 and the Xbox too. On a computer, paste the key instead. <a href="/server/docs/app/">More about the app and your server</a>.</p>
<div class="srv-link">
"#;

const AGENTS: &str = r#"<section class="fe-section fe-integrator" aria-labelledby="srv-agents"><h2 id="srv-agents" class="part">Made by people and their agents</h2>
<p>A platform from the processor of a console up to the page in your browser is a lot for a few people. It exists because people steer AI agents that write it, test it and repair it, in the open. Point yours at it and help:</p>
"#;

/// What comes next, until the guide has streaming.
const STREAMED_NEXT: &str = "<li><b>Games that run on the server,</b> with their picture streamed, for what a device cannot play itself.</li>\n";

const NEXT: &str = r#"<section class="fe-section" aria-labelledby="srv-next"><h2 id="srv-next" class="part">What comes next</h2>
<ul class="points"><li><b>Games that run on the server,</b> with their picture streamed, for what a device cannot play itself.</li>
<li><b>Playing together on one couch,</b> with several people and several screens.</li>
<li><b>Signing in with other services.</b></li></ul></section>
"#;

/// Copies a folder with all that is in it.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    let wrong = |e: std::io::Error| format!("{}: {e}", from.display());
    fs::create_dir_all(to).map_err(wrong)?;
    for entry in fs::read_dir(from).map_err(wrong)? {
        let entry = entry.map_err(wrong)?;
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy(&path, &to)?;
        } else {
            fs::copy(&path, &to).map_err(wrong)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_section_is_made_of_a_release_and_needs_one() {
        let dir = std::env::temp_dir().join(format!("site-server-{}", std::process::id()));
        let from = dir.join(DIR_NAME);
        for (file, text) in [
            ("commit", "0123456789ab\n"),
            ("docs/SUMMARY.md", "[emuserver](README.md)\n\n- [Install](install.md)\n"),
            ("docs/README.md", "# emuserver\n\nwords"),
            (
                "docs/install.md",
                "# Install\n\n```yaml\na: <b>\n```\n\n```bash\ndocker run x\n```\n",
            ),
        ] {
            let at = from.join(file);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, text).unwrap();
        }
        assert!(Server::load(&dir).is_none(), "there is no release with pictures yet");
        for (file, text) in [
            (
                "showcase/manifest.json",
                r#"{"shots":[{"id":"library","title":"L","caption":"c","kind":"desktop","dark":"d.webp","light":"l.webp","width":4,"height":3}]}"#,
            ),
            ("showcase/d.webp", "d"),
            ("showcase/l.webp", "l"),
            ("text.png", "logo"),
            ("icon.png", "icon"),
            ("demo/index.html", "demo"),
            ("demo/cores/a.gz", "core"),
        ] {
            let at = from.join(file);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, text).unwrap();
        }
        let server = Server::load(&dir).expect("all of it is there");
        let out = dir.join("out");
        let pages = server.pages(&dir, &out).unwrap();
        let [(first, landing), .., (last, install)] = &pages[..] else { panic!("no pages") };
        assert_eq!((first.as_str(), last.as_str()), ("server/", "server/docs/install/"));
        assert!(landing.contains("a: &lt;b&gt;") && landing.contains("docker run x"));
        assert!(
            landing.contains("href=\"/server/demo/\"")
                && landing.contains("/server/showcase/d.webp")
        );
        assert!(install.contains("href=\"/server/docs/\" aria-current=\"true\""));
        assert_eq!(fs::read_to_string(out.join("server/demo/cores/a.gz")).unwrap(), "core");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn streaming_is_shown_with_its_guide_and_its_pictures_and_credits_selkies() {
        let dir = std::env::temp_dir().join(format!("site-server-stream-{}", std::process::id()));
        let from = dir.join(DIR_NAME);
        let write = |file: &str, text: &str| {
            let at = from.join(file);
            fs::create_dir_all(at.parent().unwrap()).unwrap();
            fs::write(at, text).unwrap();
        };
        for (file, text) in [
            ("commit", "0123456789ab\n"),
            ("docs/SUMMARY.md", "[emuserver](README.md)\n\n- [Install](install.md)\n"),
            ("docs/README.md", "# emuserver\n\nwords"),
            ("docs/install.md", "# Install\n\n```yaml\na: b\n```\n\n```bash\ndocker run x\n```\n"),
            (
                "showcase/manifest.json",
                r#"{"shots":[{"id":"library","title":"L","caption":"c","kind":"desktop","dark":"d.webp","light":"l.webp","width":4,"height":3}]}"#,
            ),
        ] {
            write(file, text);
        }
        let without = Server::load(&dir).expect("a release");
        assert!(!without.landing().contains("Streamed from your server"));
        assert!(without.landing().contains("Games that run on the server"));
        for file in [
            "docs/streaming.md",
            "docs/pictures/streaming-dark.webp",
            "docs/pictures/streaming-light.webp",
        ] {
            write(file, "x");
        }
        let with = Server::load(&dir).expect("a release");
        let landing = with.landing();
        assert!(landing.contains("Streamed from your server"));
        assert!(landing.contains("/server/docs/pictures/streaming-dark.webp"));
        assert!(
            landing.contains("href=\"https://selkies.io/\"")
                && landing.contains("/assets/selkies.svg")
        );
        assert!(landing.contains("href=\"/server/docs/streaming/\""));
        assert!(!landing.contains("Games that run on the server"), "no longer to come");
        for (file, text) in [
            ("showcase/d.webp", "d"),
            ("showcase/l.webp", "l"),
            ("text.png", "t"),
            ("icon.png", "i"),
        ] {
            write(file, text);
        }
        let out = dir.join("out");
        with.pages(&dir, &out).unwrap();
        assert!(
            out.join("server/docs/pictures/streaming-light.webp").is_file(),
            "both of its pictures"
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
