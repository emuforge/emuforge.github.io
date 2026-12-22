//! Makes emuforge.org from the hub's list of emulators (`emulators.json`):
//! `site EMULATORS.JSON BUILDS.JSON LOGOS DOCS OUT`.
//!
//! BUILDS.JSON has each emulator's newest builds (`tools/builds.sh`, and [`builds`]).
//! LOGOS has the emulators' logos as they were drawn, and OUT has them as
//! pictures (`tools/logos.sh`). DOCS has their documentation
//! (`tools/docs.sh`). An emulator's pages are its own site: they
//! have its logo, its icon and the colours of its logo ([`look`]).
//!
//! **What games do is not in the pages.** The pages of compatibility, an emulator's numbers and
//! the cards' are filled in the browser from the hub's API (`assets/compat.js`), so they are as new
//! as the hub, and that data is made once. The rest of a page works without scripts. Names can
//! come from strangers, so all text is escaped, or set as text, and no page allows a script but the
//! site's own.
#![forbid(unsafe_code)]

mod builds;
mod docs;
mod frontend;
mod play;
mod server;

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};

use builds::{Build, Builds, Download, DownloadKind, FrontendBuilds};
use docs::Docs;
use forge_lab::api::Summary;
use forge_lab::data::{License, Problem};
use forge_lab::report::{Outcome, Who};
use forge_theme::Look;
use serde_json::Value;

/// What a title's state is called, the best first: the class, the name and
/// what it means.
const STATES: [(&str, &str, &str); 8] = [
    (
        "playable",
        "Playable",
        "It was run to its end: by a movie whose ending was seen, or by somebody who played it. It can still have faults.",
    ),
    ("in-game", "In game", "It got to its game and answered the controls."),
    ("responds", "Responds", "It answers the controls. That can be in a menu."),
    (
        "starts",
        "Starts",
        "It showed a picture and was still running at the end of an automatic test, which did not show that it answers the controls.",
    ),
    ("stops", "Stops early", "It showed a picture, then stopped before the end of the test."),
    ("none", "No picture", "It showed no picture."),
    (
        "broke",
        "May have broken",
        "It did better on an earlier build. It has to be run again to be sure.",
    ),
    ("untested", "Untested", "Nobody has sent a result yet."),
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [from, builds, logos, docs, out] = &args[..] else {
        eprintln!("usage: site EMULATORS.JSON BUILDS.JSON LOGOS DOCS OUT");
        return ExitCode::from(2);
    };
    let read = |file: &str| fs::read_to_string(file).map_err(|e| format!("{file}: {e}"));
    let made = read(from)
        .and_then(|text| serde_json::from_str(&text).map_err(|e| format!("{from}: {e}")))
        .and_then(|all: Vec<Summary>| {
            let text = read(builds)?;
            let builds = serde_json::from_str(&text).map_err(|e| format!("{builds}: {e}"))?;
            build(&all, &builds, Path::new(logos), Path::new(docs), Path::new(out))
        });
    match made {
        Ok(pages) => {
            println!("{pages} pages");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// WebAssembly core facts for an emulator's in-browser demo (`site/wasm/<id>/`).
#[derive(Clone, Debug, Default)]
struct WasmDemo {
    /// Accepted file extensions from `<id>.json`'s `emulator.files`, lowercase ASCII alphanumeric.
    files: Vec<String>,
    /// Release tag or commit from `<id>.json`'s `wasm.commit`.
    commit: String,
    /// Raw `.wasm` size in bytes.
    bytes: u64,
}

impl WasmDemo {
    fn of(id: &str, out: &Path) -> Option<Self> {
        let wasm_path = out.join(format!("wasm/{id}/{id}.wasm"));
        let bytes = fs::metadata(&wasm_path).ok()?.len();
        let meta: Option<Value> = fs::read_to_string(out.join(format!("wasm/{id}/{id}.json")))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        let mut files = Vec::new();
        if let Some(arr) = meta.as_ref().and_then(|m| m["emulator"]["files"].as_array()) {
            for item in arr {
                let Some(ext) = item.as_str() else { continue };
                let ext = ext.trim_start_matches('.').to_ascii_lowercase();
                if !ext.is_empty()
                    && ext.len() <= 12
                    && ext.bytes().all(|b| b.is_ascii_alphanumeric())
                    && !files.contains(&ext)
                {
                    files.push(ext);
                }
            }
        }
        let commit = meta
            .as_ref()
            .and_then(|m| m["wasm"]["commit"].as_str().or_else(|| m["emulator"]["commit"].as_str()))
            .unwrap_or("")
            .to_owned();
        Some(Self { files, commit, bytes })
    }
}

/// What an emulator's pages have from its own repository.
#[derive(Default)]
struct Brand {
    /// `/logos/<emulator>.png`.
    logo: bool,
    /// `/logos/<emulator>-icon.png`.
    icon: bool,
    /// Its colours, which are in `/logos/<emulator>.css`.
    look: Option<Look>,
    /// Its documentation.
    docs: Option<Docs>,
    /// Its builds that can be downloaded.
    builds: Builds,
    /// Its published WebAssembly core, when available in `out/wasm/<id>/`.
    wasm: Option<WasmDemo>,
}

impl Brand {
    fn of(e: &Summary, builds: &Value, logos: &Path, docs: &Path, out: &Path) -> Self {
        let emulator = &e.emulator;
        let id = &emulator.id;
        let logo = out.join(format!("logos/{id}.png")).is_file();
        let look = fs::read_to_string(logos.join(format!("{id}-text.svg")))
            .ok()
            .and_then(|svg| Look::of(&svg));
        if logo && look.is_none() {
            eprintln!("{id}: its logo is not drawn to the standard, so its pages have no colours");
        }
        Self {
            logo,
            icon: out.join(format!("logos/{id}-icon.png")).is_file(),
            look: look.filter(|_| logo),
            docs: Docs::of(id, &emulator.source, docs),
            builds: Builds::of(&builds[id.as_str()]),
            wasm: WasmDemo::of(id, out),
        }
    }
}

fn build(
    all: &[Summary],
    builds: &Value,
    logos: &Path,
    docs: &Path,
    out: &Path,
) -> Result<usize, String> {
    let frontend_builds = FrontendBuilds::of(builds);
    let brands: Vec<(&Summary, Brand)> =
        all.iter().map(|e| (e, Brand::of(e, builds, logos, docs, out))).collect();
    let fe_showcase = frontend::Showcase::load(docs);
    let fe_docs = frontend::load_docs(docs, &frontend_builds.source);
    let server = server::Server::load(docs);
    HAS_SERVER.store(server.is_some(), Ordering::Relaxed);
    let mut pages = vec![
        (String::new(), home(&brands, &frontend_builds)),
        ("play/".to_owned(), play_all(all)),
        (
            "frontend/".to_owned(),
            frontend::landing(
                &brands,
                &frontend_builds,
                fe_showcase.as_ref(),
                fe_docs.is_some(),
                server.as_ref().is_some_and(server::Server::coop),
            ),
        ),
    ];
    if let Some(sc) = &fe_showcase {
        sc.write(docs, out)?;
        pages.push((
            "frontend/themes/".to_owned(),
            frontend::themes_page(sc, &frontend_builds.source, fe_docs.is_some()),
        ));
    }
    if let Some(made) = &fe_docs {
        made.write_at(frontend::DIR_NAME, frontend::DOCS_BASE, docs, out)?;
        pages.extend(made.frontend_pages(&frontend_builds.source, fe_showcase.is_some()));
    }
    if let Some(server) = &server {
        pages.extend(server.pages(docs, out)?);
    }
    for (e, brand) in &brands {
        let id = &e.emulator.id;
        if let Some(look) = &brand.look {
            let css = out.join(format!("logos/{id}.css"));
            fs::write(&css, look.css()).map_err(|e| format!("{}: {e}", css.display()))?;
        }
        if let Some(made) = &brand.docs {
            made.write(id, docs, out)?;
            pages.extend(made.pages(e, brand));
        }
        let base = format!("emulators/{id}/");
        pages.push((base.clone(), overview(e, brand, &frontend_builds)));
        pages.push((format!("{base}compatibility/"), list(e, brand)));
        pages.push((format!("{base}compatibility/problems/"), problems(e, brand)));
        pages.push((format!("{base}play/"), play_one(e, brand)));
    }
    let count = pages.len();
    for (path, html) in pages {
        let dir = out.join(path);
        fs::create_dir_all(&dir)
            .and_then(|()| fs::write(dir.join("index.html"), html))
            .map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let missing = page(
        "Not found",
        "",
        "<h1>There is no page here</h1><p><a href=\"/\">All emulators</a></p>",
    );
    fs::write(out.join("404.html"), missing).map_err(|e| e.to_string())?;
    Ok(count)
}

/// Text made safe inside an element or a quoted attribute.
fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Text made safe as a part of an address's query.
fn query(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

/// The script that a page has.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Script {
    None,
    /// Homepage: compatibility counts (`assets/compat.js`) and frontend hero download picker (`assets/downloads.js`).
    Home,
    /// Frontend landing page: compatibility counts, downloads, and interactive showcase/lightbox.
    Frontend,
    /// Frontend themes & features gallery: interactive Dark/Light toggle and full-res lightbox.
    Themes,
    /// Fills in what games do from the hub's API (`assets/compat.js`), with the site's words for it.
    Compat,
    /// An emulator's overview page: compatibility facts (`assets/compat.js`), the download picker
    /// (`assets/downloads.js`), and optionally the in-browser Wasm demo (`assets/wasm-demo.js`).
    Overview {
        wasm: bool,
    },
    /// Searches the documentation, in a file that it fetches.
    Docs,
}

/// What every page has around its own part.
struct Shell<'a> {
    title: &'a str,
    /// Describes it to search engines.
    about: &'a str,
    /// Its icon and colours, made safe.
    head: &'a str,
    /// Made safe.
    header: &'a str,
    /// Made safe.
    main: &'a str,
    /// Made safe. Comes before what every footer says.
    footer: &'a str,
    script: Script,
}

impl Shell<'_> {
    fn html(&self) -> String {
        let Self { head, header, main, footer, .. } = self;
        let title = esc(self.title);
        let about = if self.about.is_empty() {
            String::new()
        } else {
            format!("<meta name=\"description\" content=\"{}\">\n", esc(self.about))
        };
        let (script, csp_extra) = match self.script {
            Script::None => (String::new(), "script-src 'self';"),
            Script::Home => (
                format!(
                    "<script type=\"application/json\" id=\"compat-words\">{}</script>\n<script src=\"/assets/compat.js\" defer></script>\n<script src=\"/assets/downloads.js\" defer></script>\n",
                    compat_words()
                ),
                "script-src 'self'; connect-src 'self';",
            ),
            Script::Frontend => (
                format!(
                    "<script type=\"application/json\" id=\"compat-words\">{}</script>\n<script src=\"/assets/compat.js\" defer></script>\n<script src=\"/assets/downloads.js\" defer></script>\n<script src=\"/assets/showcase.js\" defer></script>\n",
                    compat_words()
                ),
                "script-src 'self'; connect-src 'self';",
            ),
            Script::Themes => (
                "<script src=\"/assets/showcase.js\" defer></script>\n".to_owned(),
                "script-src 'self';",
            ),
            Script::Compat => (
                format!(
                    "<script type=\"application/json\" id=\"compat-words\">{}</script>\n<script src=\"/assets/compat.js\" defer></script>\n",
                    compat_words()
                ),
                "script-src 'self'; connect-src 'self';",
            ),
            Script::Overview { wasm: false } => (
                format!(
                    "<script type=\"application/json\" id=\"compat-words\">{}</script>\n<script src=\"/assets/compat.js\" defer></script>\n<script src=\"/assets/downloads.js\" defer></script>\n",
                    compat_words()
                ),
                "script-src 'self'; connect-src 'self';",
            ),
            Script::Overview { wasm: true } => (
                format!(
                    "<script type=\"application/json\" id=\"compat-words\">{}</script>\n<script src=\"/assets/compat.js\" defer></script>\n<script src=\"/assets/downloads.js\" defer></script>\n<script src=\"/assets/wasm-demo.js\" defer></script>\n",
                    compat_words()
                ),
                "script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self';",
            ),
            Script::Docs => (
                "<script src=\"/assets/docs.js\" defer></script>\n".to_owned(),
                "script-src 'self'; connect-src 'self';",
            ),
        };
        format!(
            "<!doctype html>\n<html lang=\"en\">\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
             <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src 'self'; style-src 'self'; {csp_extra} base-uri 'none'; form-action 'none'\">\n\
             <title>{title}</title>\n{about}<link rel=\"stylesheet\" href=\"/assets/site.css\">\n{head}{script}\
             {header}\n<main class=\"w\">{main}</main>\n<footer><div class=\"w\">{footer}Results come from people who run the games on their own machines. The pictures show the games as emulated and belong to the games' owners.</div></footer>\n</html>\n"
        )
    }
}

/// emuforge's icon.
const ICON: &str = "<link rel=\"icon\" href=\"/assets/emuforge-icon.svg\" type=\"image/svg+xml\">\n<link rel=\"icon\" href=\"/assets/emuforge-icon-32.png\" sizes=\"32x32\">\n";

/// emuforge's logo, for a page that is light or dark as the system is.
const LOGO: &str = "<picture><source srcset=\"/assets/emuforge-text.svg\" media=\"(prefers-color-scheme: dark)\"><img src=\"/assets/emuforge-text-light.svg\" alt=\"emuforge\" width=\"160\" height=\"40\"></picture>";

/// emuforge's Discord server invite link.
const DISCORD_URL: &str = "https://discord.gg/hC8Cc9KpP";

/// Official Discord logo button (unmodified Clyde + wordmark lockup) in Light Blurple (`#E0E3FF`)
/// on Blurple (`#5865F2`), swapping to Blurple on Light Blurple on hover per Discord's brand guide.
fn discord_logo_button(class: &str, width: u32, height: u32) -> String {
    format!(
        "<a class=\"discord-btn {class}\" href=\"{DISCORD_URL}\" aria-label=\"Join the emuforge Discord server\">\
         <span class=\"discord-mark\">\
         <img class=\"discord-rest\" src=\"/assets/discord-logo-light.svg\" alt=\"Discord\" width=\"{width}\" height=\"{height}\">\
         <img class=\"discord-hover\" src=\"/assets/discord-logo-blurple.svg\" alt=\"\" width=\"{width}\" height=\"{height}\" aria-hidden=\"true\">\
         </span></a>"
    )
}

/// Whether emuserver has its pages. The site has none of it before there is a release with its pictures.
static HAS_SERVER: AtomicBool = AtomicBool::new(false);

/// The links at the top of emuforge's own pages. `here` is the section that the page is in.
fn site_nav(here: &str) -> String {
    let server = HAS_SERVER.load(Ordering::Relaxed).then_some(("/server/", "Server"));
    let mut html = "<nav aria-label=\"Site\">".to_owned();
    for (href, name) in [Some(("/frontend/", "Frontend")), server].into_iter().flatten().chain([
        ("/#start", "Get started"),
        ("/play/", "Play and report"),
        ("/#emulators", "Emulators"),
        ("https://github.com/emuforge", "GitHub"),
        ("/hub/", "Hub API"),
    ]) {
        let current = if href == here { " aria-current=\"true\"" } else { "" };
        let _ = write!(html, "<a href=\"{href}\"{current}>{name}</a>");
    }
    html + "</nav>"
}

/// One of emuforge's own pages.
fn page(title: &str, about: &str, main: &str) -> String {
    page_with(title, about, main, Script::None)
}

/// One of emuforge's own pages, with a script.
fn page_with(title: &str, about: &str, main: &str, script: Script) -> String {
    let title = if title == "emuforge" { title.to_owned() } else { format!("{title} | emuforge") };
    Shell {
        title: &title,
        about,
        head: ICON,
        header: &format!(
            "<header class=\"w top\"><a href=\"/\">{LOGO}</a>\
             {}</header>",
            site_nav("")
        ),
        main,
        footer: "",
        script,
    }
    .html()
}

/// One of an emulator's pages. They all have the same header: its logo, its
/// links, and emuforge's logo at the end, which goes back to emuforge.
/// `here` is the page's address when the links have it.
struct Page<'a> {
    e: &'a Summary,
    brand: &'a Brand,
    here: &'a str,
    title: &'a str,
    about: &'a str,
    script: Script,
}

impl Page<'_> {
    fn html(&self, main: &str) -> String {
        let emulator = &self.e.emulator;
        let id = esc(&emulator.id);
        let base = format!("/emulators/{}/", emulator.id);
        let mut head = if self.brand.icon {
            format!("<link rel=\"icon\" href=\"/logos/{id}-icon.png\" sizes=\"64x64\">\n")
        } else {
            ICON.to_owned()
        };
        if let Some(look) = &self.brand.look {
            let light = look.palette(false);
            let dark = look.palette(true);
            let _ = write!(
                head,
                "<meta name=\"theme-color\" content=\"{}\" media=\"(prefers-color-scheme: light)\">\n\
                 <meta name=\"theme-color\" content=\"{}\" media=\"(prefers-color-scheme: dark)\">\n\
                 <link rel=\"stylesheet\" href=\"/logos/{id}.css\">\n",
                light.background, dark.background
            );
        }
        let logo = logo(&emulator.id, self.brand);
        let emuforge = LOGO;
        let mut links = String::new();
        let docs = docs::base(&emulator.id);
        for (name, to) in [
            ("Overview", base.clone()),
            ("Compatibility", format!("{base}compatibility/")),
            ("Problems", format!("{base}compatibility/problems/")),
            ("Play and report", format!("{base}play/")),
            ("Documentation", docs.clone()),
            ("GitHub", format!("https://github.com/{}", emulator.source)),
        ] {
            if to == docs && self.brand.docs.is_none() {
                continue;
            }
            let current = if to == self.here {
                " aria-current=\"page\""
            } else if to == docs && self.here.starts_with(&docs) {
                " aria-current=\"true\""
            } else {
                ""
            };
            let _ = write!(links, "<a href=\"{}\"{current}>{}</a>", esc(&to), esc(name));
        }
        Shell {
            title: self.title,
            about: self.about,
            head: &head,
            header: &format!(
                "<header class=\"brand\"><div class=\"w\"><a class=\"name\" href=\"/emulators/{id}/\">{logo}</a><nav aria-label=\"{id}\">{links}</nav><a class=\"home\" href=\"/\">{emuforge}</a></div></header>"
            ),
            main,
            footer: &format!("{id} is one of <a href=\"/\">emuforge's emulators</a>. "),
            script: self.script,
        }
        .html()
    }
}

/// An emulator's logo, or its name when it has none.
fn logo(id: &str, brand: &Brand) -> String {
    let name = esc(id);
    if brand.logo {
        format!("<img class=\"logo\" src=\"/logos/{name}.png\" alt=\"{name}\">")
    } else {
        name
    }
}

/// How to get the harness. The harness answers everything else, so this has
/// no more than what gets people there.
const CLONE: &str = r#"<p>Clone the harness, which has the project's guides and tools, and start any agent in it:</p>
<pre class="run"><code>git clone https://github.com/emuforge/harness
cd harness
&lt;your agent here&gt;</code></pre>
<p class="dim">Any agent that reads <code>AGENTS.md</code> works.</p>
"#;

/// What comes after what to ask for.
const DOCTOR: &str = r#"<p class="dim">To ask questions, that is all you need. To work on something, run <code>./harness doctor</code> to see what else to install. <a href="https://github.com/emuforge/harness#readme">More about the harness</a>, which also works without an agent.</p>
"#;

/// Why emuforge is here.
const WHY: &str = "<p>emuforge is here to show, with working emulators, that this is a good way to make software and belongs in open source.</p>";

/// What all emulators go by.
const POINTS: &str = r#"<li><b>Games keep running.</b> A change that breaks a game is the worst kind of bug. Test results are public, for each game.</li>
<li><b>Modest hardware is enough.</b> Speed is measured, not assumed.</li>
<li><b>Credit comes with the code.</b> We port established emulators where their license allows it, and credit their authors.</li>
"#;

/// One channel row (Stable or Nightly) inside the homepage's frontend download hero.
fn frontend_hero_channel(
    source: &str,
    channel: &str,
    label: &str,
    blurb: &str,
    build: &Build,
    primary_btn: bool,
) -> String {
    let items = build.downloads(source, true);
    let refs: Vec<&Download> = items.iter().collect();
    let release_url =
        format!("https://github.com/{}/releases/tag/{}", esc(source), query(&build.tag));
    let groups = optgroup(&format!("emuforge ({label})"), &refs, Some(&build.tag));
    let btn_class = if primary_btn { "dl-btn main" } else { "dl-btn" };
    let select_id = format!("dl-frontend-{channel}");
    format!(
        "<div class=\"dl-channel\" data-dl-box data-emulator=\"emuforge\" data-channel=\"{channel}\" data-release-url=\"{release_url}\">\
         <div class=\"dl-channel-head\"><h3>{label}</h3><span class=\"dl-meta\"><code>{}</code> · {} · {blurb}</span></div>\
         <div class=\"dl-row\">\
         <label class=\"sr-only\" for=\"{select_id}\">Choose a {label} download for emuforge</label>\
         <select id=\"{select_id}\" class=\"dl-select\" data-dl-select>{groups}</select>\
         <a class=\"{btn_class}\" data-dl-btn href=\"{release_url}\">Download {label}</a>\
         </div>\
         <p class=\"dl-foot dim\"><span data-dl-note></span><a href=\"{release_url}\">All files and SHA256SUMS on GitHub</a></p>\
         </div>",
        esc(&build.tag),
        esc(&build.date),
    )
}

/// Primary frontend hero download box with both Stable and Nightly dropdowns.
/// When `with_explore_links` is true (on the main `/` homepage), includes quick links to `/frontend/`,
/// `/frontend/themes/`, and `/frontend/docs/`.
pub fn frontend_hero_box(frontend: &FrontendBuilds, with_explore_links: bool) -> String {
    let explore = if with_explore_links {
        "<p class=\"dl-explore\"><a href=\"/frontend/\">About the app</a> · <a href=\"/frontend/themes/\">Themes &amp; screenshots</a> · <a href=\"/frontend/docs/\">Documentation</a></p>"
    } else {
        ""
    };
    let foot = if with_explore_links {
        "<p class=\"dl-foot dim\">Standalone emulators and RetroArch cores are on each emulator's page below.</p>"
    } else {
        "<p class=\"dl-foot dim\">Need a standalone core or RetroArch binary instead? Pick any system below.</p>"
    };
    let Some((stable, nightly)) = frontend.channels() else {
        let url = format!("https://github.com/{}/releases", esc(&frontend.source));
        return format!(
            "<section class=\"box dl dl-primary\" id=\"download\">\
             <div class=\"dl-head\"><h2>Download emuforge</h2><span class=\"dl-meta\">All-in-one app</span></div>\
             <p class=\"dim\">One slim app for every emuforge emulator. Point it at your ROM collection and it automatically downloads and updates fast Rust cores for your games.</p>\
             <div class=\"dl-row\"><a class=\"dl-btn main\" href=\"{url}\">Download on GitHub</a></div>\
             {explore}\
             </section>"
        );
    };
    let stable_row =
        frontend_hero_channel(&frontend.source, "stable", "Stable", "Tagged release", stable, true);
    let nightly_row = frontend_hero_channel(
        &frontend.source,
        "nightly",
        "Nightly",
        "Latest development build",
        nightly,
        false,
    );
    format!(
        "<section class=\"box dl dl-primary\" id=\"download\">\
         <div class=\"dl-head\"><h2>Download emuforge</h2><span class=\"dl-meta\">All-in-one app</span></div>\
         <p class=\"dim\">One slim app for every emuforge emulator. Point it at your ROM collection and it automatically downloads and updates fast Rust cores for your games.</p>\
         <div class=\"dl-channels\">{stable_row}{nightly_row}</div>\
         {explore}\
         {foot}\
         <noscript><p class=\"dim\">Without JavaScript, Download opens all files on GitHub.</p></noscript>\
         </section>"
    )
}

fn frontend_hero(frontend: &FrontendBuilds) -> String {
    frontend_hero_box(frontend, true)
}

/// Community card with the official Discord button, shown on the main landing page and each emulator's landing page.
fn discord_box(id: Option<&str>) -> String {
    let text = match id {
        Some(name) => format!(
            "Chat about {}, share test results, and follow live build updates on our Discord server.",
            esc(name)
        ),
        None => "Chat with contributors, share test results, and follow live build updates on our Discord server.".to_owned(),
    };
    let button = discord_logo_button("discord-btn-lg", 151, 22);
    format!(
        "<section class=\"box community\" id=\"discord\">\n\
         <h2>Join our Discord server</h2>\n\
         <p class=\"dim\">{text}</p>\n\
         {button}\n\
         </section>"
    )
}

/// The top of the first page: what emuforge is, the frontend download CTA, and how to contribute.
fn intro(frontend: &FrontendBuilds) -> String {
    let mut hero = frontend_hero(frontend);
    if HAS_SERVER.load(Ordering::Relaxed) {
        hero.push_str(server::TEASER);
    }
    let community = discord_box(None);
    format!(
        r#"<div class="intro"><div>
<h1>Emulators built and maintained with agents</h1>
<p class="lead">emuforge is a family of open source emulators in Rust. People and their AI agents build, test and maintain them together.</p>
{WHY}
{hero}
<ul class="points">
{POINTS}</ul>
</div>
<div class="side">
<section class="box" id="start">
<h2>Contribute with your agent</h2>
{CLONE}<p>Then ask it anything about emuforge, or say what to work on:</p>
<ul class="say">
<li>What is emuforge, and how can I help?
<li>What needs doing?
<li><code>/play</code> to playtest your games, and report how they run.
<li>Run my games and tell me what broke.
<li>Fix what stops the most games.
<li>Start an emulator for another console.
</ul>
{DOCTOR}</section>
{community}
</div></div>
"#
    )
}

fn home(all: &[(&Summary, Brand)], frontend: &FrontendBuilds) -> String {
    let mut main = intro(frontend);
    main.push_str("<h2 class=\"part\" id=\"emulators\">Emulators</h2><ul class=\"cards\">\n");
    for (e, brand) in all {
        main.push_str(&card(e, brand));
    }
    main.push_str("</ul>");
    // The cards' numbers come from the hub
    page_with(
        "emuforge",
        "Open source emulators in Rust, built and maintained by people and their AI agents. Download the emuforge app, point it at your games, or contribute with your agent.",
        &main,
        Script::Home,
    )
}

/// An emulator on the first page. All of the card goes to its site, except
/// for the link to its games.
fn card(e: &Summary, brand: &Brand) -> String {
    let id = esc(&e.emulator.id);
    // How many of its games were tested is filled in from the hub
    format!(
        "<li><a class=\"to\" href=\"/emulators/{id}/\">{}</a><h3>{}</h3><p>{}</p><p class=\"games\" data-tested=\"{id}\"></p></li>\n",
        logo(&e.emulator.id, brand),
        esc(&e.emulator.system_name),
        esc(&e.emulator.about),
    )
}

/// Renders an `<optgroup>` of downloadable files when non-empty.
fn optgroup(label: &str, items: &[&Download], extra_tag: Option<&str>) -> String {
    if items.is_empty() {
        return String::new();
    }
    let mut html = format!("<optgroup label=\"{}\">", esc(label));
    for item in items {
        let ra = item.ra_os.map_or_else(String::new, |os| format!(" data-ra-os=\"{}\"", esc(os)));
        let tag = extra_tag.map_or_else(String::new, |t| format!(" data-tag=\"{}\"", esc(t)));
        let _ = write!(
            html,
            "<option value=\"{}\" data-kind=\"{}\" data-platform=\"{}\" data-file=\"{}\"{ra}{tag}>{}</option>",
            esc(&item.url),
            item.kind.as_str(),
            esc(item.platform),
            esc(&item.file),
            esc(&item.label),
        );
    }
    html.push_str("</optgroup>");
    html
}

/// One download box (Stable or Nightly) for an emulator's landing page.
#[allow(clippy::too_many_arguments)]
fn download_box(
    id: &str,
    source: &str,
    channel: &str,
    name: &str,
    what: &str,
    build: Option<&Build>,
    frontend: Option<(&str, &Build)>,
    primary: bool,
    empty_hint: &str,
) -> String {
    let Some(build) = build else {
        return format!(
            "<div class=\"box dl dl-empty\" data-channel=\"{channel}\">\
             <div class=\"dl-head\"><h2>{name}</h2><span class=\"dl-meta\">None yet</span></div>\
             <p class=\"dim\">{empty_hint}</p></div>"
        );
    };

    let release_url =
        format!("https://github.com/{}/releases/tag/{}", esc(source), query(&build.tag));
    let emu_items = build.downloads(source, false);
    let fe_items: Vec<Download> = frontend
        .map(|(fe_source, fe_build)| fe_build.downloads(fe_source, true))
        .unwrap_or_default();

    let standalone: Vec<&Download> =
        emu_items.iter().filter(|d| d.kind == DownloadKind::Standalone).collect();
    let fe_refs: Vec<&Download> = fe_items.iter().collect();
    let core_items: Vec<&Download> =
        emu_items.iter().filter(|d| d.kind == DownloadKind::Core).collect();
    let retroarch: Vec<&Download> =
        emu_items.iter().filter(|d| d.kind == DownloadKind::RetroArch).collect();
    let wasm: Vec<&Download> = emu_items.iter().filter(|d| d.kind == DownloadKind::Wasm).collect();
    let other: Vec<&Download> =
        emu_items.iter().filter(|d| d.kind == DownloadKind::Other).collect();

    let mut groups = String::new();
    if let Some((_, fb)) = frontend {
        groups.push_str(&optgroup(
            &format!("emuforge app (recommended, all-in-one, {})", fb.tag),
            &fe_refs,
            Some(&fb.tag),
        ));
    }
    groups.push_str(&optgroup(&format!("Standalone ({id})"), &standalone, None));
    groups.push_str(&optgroup("emuforge core (forge-c)", &core_items, None));
    groups.push_str(&optgroup("RetroArch / emuforge core (libretro + forge-c)", &retroarch, None));
    groups.push_str(&optgroup("WebAssembly", &wasm, None));
    groups.push_str(&optgroup("Other files", &other, None));

    let box_class = if primary { "box dl dl-primary" } else { "box dl" };
    let btn_class = if primary { "dl-btn main" } else { "dl-btn" };
    let select_id = format!("dl-{channel}");
    let fe_link = frontend.map_or_else(String::new, |(fe_source, fb)| {
        let fe_url =
            format!("https://github.com/{}/releases/tag/{}", esc(fe_source), query(&fb.tag));
        format!(" · <a href=\"{fe_url}\">Frontend release (<code>{}</code>)</a>", esc(&fb.tag))
    });

    if groups.is_empty() {
        return format!(
            "<div class=\"{box_class}\" data-channel=\"{channel}\">\
             <div class=\"dl-head\"><h2>{name}</h2><span class=\"dl-meta\"><code>{}</code> · {}</span></div>\
             <p class=\"dim\">{what}.</p>\
             <div class=\"dl-row\"><a class=\"{btn_class}\" href=\"{release_url}\">Download on GitHub</a></div></div>",
            esc(&build.tag),
            esc(&build.date),
        );
    }

    format!(
        "<div class=\"{box_class}\" data-dl-box data-emulator=\"{}\" data-channel=\"{channel}\" data-release-url=\"{release_url}\">\
         <div class=\"dl-head\"><h2>{name}</h2><span class=\"dl-meta\"><code>{}</code> · {}</span></div>\
         <p class=\"dim\">{what}.</p>\
         <div class=\"dl-row\">\
         <label class=\"sr-only\" for=\"{select_id}\">Choose a download for {} ({name})</label>\
         <select id=\"{select_id}\" class=\"dl-select\" data-dl-select>{groups}</select>\
         <a class=\"{btn_class}\" data-dl-btn href=\"{release_url}\">Download</a>\
         </div>\
         <p class=\"dl-foot dim\"><span data-dl-note></span><a href=\"{release_url}\">All files and SHA256SUMS on GitHub</a>{fe_link}</p>\
         <noscript><p class=\"dim\">Without JavaScript, Download opens all files on GitHub.</p></noscript>\
         <div class=\"dl-ra\" data-dl-ra hidden></div>\
         </div>",
        esc(id),
        esc(&build.tag),
        esc(&build.date),
        esc(id),
    )
}

/// The download boxes for an emulator's builds: Stable on top, Nightly below.
fn downloads(id: &str, source: &str, builds: &Builds, frontend: &FrontendBuilds) -> String {
    let stable_primary = builds.stable.is_some();
    let nightly_primary = !stable_primary && builds.nightly.is_some();
    let stable_empty = if builds.nightly.is_some() {
        format!("No stable release yet. Use the Nightly build below to try {}.", esc(id))
    } else {
        "No stable release yet.".to_owned()
    };
    let stable_fe = frontend.for_emulator(id, true).map(|b| (frontend.source.as_str(), b));
    let nightly_fe = frontend.for_emulator(id, false).map(|b| (frontend.source.as_str(), b));

    let stable = download_box(
        id,
        source,
        "stable",
        "Stable",
        "Newest versioned release",
        builds.stable.as_ref(),
        stable_fe,
        stable_primary,
        &stable_empty,
    );
    let nightly = download_box(
        id,
        source,
        "nightly",
        "Nightly",
        "Newest development build that passed its checks",
        builds.nightly.as_ref(),
        nightly_fe,
        nightly_primary,
        "No nightly build yet.",
    );
    format!("<section class=\"downloads\" aria-label=\"Downloads\">{stable}{nightly}</section>")
}

/// How to start working on an emulator with the harness.
fn start(e: &Summary) -> String {
    let id = esc(&e.emulator.id);
    let system = esc(&e.emulator.system_name);
    let fix = if e.tested == 0 {
        String::new()
    } else {
        format!("<li>Fix what stops the most games on {id}.\n")
    };
    format!(
        "<section class=\"box\" id=\"start\">\n<h2>Work on {id}</h2>\n{CLONE}<p>Then ask it about {id}, or say what to work on:</p>\n\
         <ul class=\"say\">\n<li>How does {id} work, and how can I help?\n<li>What needs doing on {id}?\n\
         <li><code>/play {id}</code> to playtest your {system} games on {id}, and report how they run.\n<li>Run my {system} games on {id} and tell me what broke.\n{fix}<li>I found a bug in {id}. Help me report it.\n</ul>\n{DOCTOR}</section>"
    )
}

/// How an emulator is named on the pages about playing games for a report.
fn named(e: &Summary) -> play::Named<'_> {
    let emulator = &e.emulator;
    play::Named { id: &emulator.id, console: &emulator.system_name }
}

/// emuforge's page about playing games for a report, with a link to each emulator's.
fn play_all(all: &[Summary]) -> String {
    let others: Vec<play::Named> = all.iter().map(named).collect();
    page(
        "Play and report",
        "Play your own games on emuforge's emulators, and your agent reports how far they got.",
        &play::main(None, &others),
    )
}

/// An emulator's page about playing games for a report.
fn play_one(e: &Summary, brand: &Brand) -> String {
    let id = &e.emulator.id;
    Page {
        e,
        brand,
        here: &format!("/emulators/{id}/play/"),
        title: &format!("Play and report on {id}"),
        about: &format!("Play your own games on {id}, and your agent reports how far they got."),
        script: Script::None,
    }
    .html(&play::main(Some(&named(e)), &[]))
}

/// What an emulator has from being one of emuforge's.
fn vision(id: &str) -> String {
    format!(
        "<h2>Part of emuforge</h2><p>{id} is one of <a href=\"/\">emuforge's emulators</a>. People and their AI agents build, test and maintain them together.</p>{WHY}\
         <ul class=\"points row\">\n{POINTS}<li><b>Your game is all you need.</b> Where a console has a BIOS or other code of its own, we write our own, from what the original is seen to do and never from its code.</li>\n\
         <li><b>One core, for any front end.</b> The goal is one file for each platform, which runs on its own or inside other front ends.</li>\n</ul>\
         <p>All of this is written down as <a href=\"https://github.com/emuforge/harness/blob/main/guides/commandments.md\">ten commandments</a>. Each emulator's status page says which of them it does not keep yet.</p>"
    )
}

/// Sidebar box that lets a visitor try a Wasm-enabled emulator in their browser.
fn try_browser(e: &Summary, wasm: &WasmDemo) -> String {
    let id = esc(&e.emulator.id);
    let system = esc(&e.emulator.system_name);
    let accept = if wasm.files.is_empty() {
        String::new()
    } else {
        let exts = wasm.files.iter().map(|ext| format!(".{ext}")).collect::<Vec<_>>().join(",");
        format!(" accept=\"{}\"", esc(&exts))
    };
    let commit = esc(&wasm.commit);
    let bytes = wasm.bytes;
    format!(
        "<section class=\"box try\" id=\"try-browser\" aria-label=\"Try {id} in your browser\" \
         data-wasm-demo data-wasm-url=\"/wasm/{id}/{id}.wasm\" data-wasm-commit=\"{commit}\" \
         data-wasm-bytes=\"{bytes}\" data-emulator=\"{id}\">\n\
         <input type=\"file\" id=\"try-rom\"{accept} hidden>\n\
         <div id=\"try-collapsed\">\n\
         <div class=\"try-head\"><h2>Try {id} in your browser</h2><span class=\"try-meta\">WebAssembly</span></div>\n\
         <p class=\"dim\">Pick a {system} file from your device to play it here. Nothing is uploaded.</p>\n\
         <div class=\"try-pick\"><button type=\"button\" class=\"dl-btn try-btn\" data-try-open>Open a game…</button><span class=\"dim try-hint\">or drop a file here</span></div>\n\
         <noscript><p class=\"dim\">The in-browser demo needs JavaScript.</p></noscript>\n\
         </div>\n\
         <div id=\"try-expanded\" hidden>\n\
         <div class=\"try-active-head\"><span class=\"try-file\" id=\"try-file-name\"></span><button type=\"button\" class=\"try-close\" id=\"try-close\">Close</button></div>\n\
         <div class=\"try-stage\" id=\"try-stage\"><canvas id=\"try-screen\" width=\"256\" height=\"224\" tabindex=\"0\"></canvas><button type=\"button\" class=\"try-audio-hint\" id=\"try-audio-hint\" hidden>Click or press a key for audio</button></div>\n\
         <div class=\"try-bar\"><button type=\"button\" data-try-open>Open another…</button><button type=\"button\" id=\"try-reset\">Reset</button><button type=\"button\" id=\"try-mute\" aria-pressed=\"false\">Mute</button><button type=\"button\" id=\"try-full\">Fullscreen</button></div>\n\
         <div class=\"try-perf\" aria-label=\"Emulator performance\">\n\
         <div class=\"try-stat\"><span class=\"try-stat-k\">Speed</span><span class=\"try-stat-v\" id=\"p-fps\">—</span><span class=\"try-stat-s\" id=\"p-frame\">—</span></div>\n\
         <div class=\"try-stat\"><span class=\"try-stat-k\">Memory</span><span class=\"try-stat-v\" id=\"p-mem\">—</span><span class=\"try-stat-s\">Wasm linear memory</span></div>\n\
         <div class=\"try-stat\"><span class=\"try-stat-k\">Core</span><span class=\"try-stat-v\" id=\"p-core\">—</span><span class=\"try-stat-s\" id=\"p-core-sub\">—</span></div>\n\
         <div class=\"try-stat\"><span class=\"try-stat-k\">Output</span><span class=\"try-stat-v\" id=\"p-video\">—</span><span class=\"try-stat-s\" id=\"p-audio\">—</span></div>\n\
         </div>\n\
         <p class=\"try-keys\" id=\"try-keys\"><span id=\"try-keys-list\"></span><span class=\"try-gp\" id=\"try-gp\">Gamepad: none</span></p>\n\
         </div>\n\
         <p class=\"try-err\" id=\"try-err\" hidden></p>\n\
         </section>"
    )
}

fn overview(e: &Summary, brand: &Brand, frontend: &FrontendBuilds) -> String {
    let s = e;
    let id = esc(&s.emulator.id);
    let words = brand.docs.as_ref().and_then(Docs::overview);
    let title = words.map_or("", |page| &page.title);
    let mut main = String::new();
    let article = words.map_or("", |page| &page.html);
    let article =
        if article.is_empty() { String::new() } else { format!("<article>{article}</article>") };
    let community = discord_box(Some(&s.emulator.id));
    let sidebar = match &brand.wasm {
        Some(wasm) => {
            format!("<div class=\"side\">{}{}{}</div>", try_browser(e, wasm), start(e), community)
        }
        None => format!("<div class=\"side\">{}{}</div>", start(e), community),
    };
    let _ = write!(
        main,
        "<div class=\"intro\"><div><h1>{}</h1><p class=\"lead\">{}</p>{}{article}</div>{sidebar}</div><h2>Compatibility</h2>",
        esc(if title.is_empty() { &s.emulator.system_name } else { title }),
        esc(&s.emulator.about),
        downloads(&s.emulator.id, &s.emulator.source, &brand.builds, frontend),
    );
    // How its games do is filled in from the hub
    let _ = write!(
        main,
        "<div data-facts=\"{id}\" data-source=\"{}\"><p class=\"dim\">Getting the newest results from the hub…</p></div>",
        esc(&s.emulator.source)
    );
    main.push_str(&vision(&id));
    Page {
        e,
        brand,
        here: &format!("/emulators/{}/", s.emulator.id),
        title: &s.emulator.id,
        about: &s.emulator.about,
        script: Script::Overview { wasm: brand.wasm.is_some() },
    }
    .html(&main)
}

/// Where compat.js puts a view of an emulator's games: `list`, which is also one game's with
/// `?game=ID`, or `problems`. Without scripts, it says where the data is.
fn compat(e: &Summary, view: &str) -> String {
    let id = esc(&e.emulator.id);
    format!(
        "<div id=\"compat\" data-view=\"{view}\" data-emulator=\"{id}\" data-source=\"{}\" data-console=\"{}\">\
         <p class=\"dim\">Getting the newest results from the hub…</p>\
         <noscript><p>This page shows the newest results from <a href=\"/hub/\">the hub's API</a> with JavaScript. \
         Without it, they are in <a href=\"/hub/api/v1/{id}/titles.json\">{id}'s titles.json</a>.</p></noscript></div>",
        esc(&e.emulator.source),
        esc(&e.emulator.system_name),
    )
}

fn list(e: &Summary, brand: &Brand) -> String {
    let s = e;
    let base = format!("/emulators/{}/compatibility/", s.emulator.id);
    let about = format!(
        "Which {} games run on {}, with pictures and test results.",
        s.emulator.system_name, s.emulator.id
    );
    let title = format!("{} compatibility", s.emulator.id);
    Page { e, brand, here: &base, title: &title, about: &about, script: Script::Compat }
        .html(&compat(e, "list"))
}

fn problems(e: &Summary, brand: &Brand) -> String {
    let here = format!("/emulators/{}/compatibility/problems/", e.emulator.id);
    let title = format!("What stops games on {}", e.emulator.id);
    Page { e, brand, here: &here, title: &title, about: "", script: Script::Compat }
        .html(&compat(e, "problems"))
}

/// How a session ended, in words.
const fn ended(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Running => "Still running at the end",
        Outcome::Relaunched => "The game restarts itself, which is not supported yet",
        Outcome::Exited => "The game ended by itself",
        Outcome::Fatal => "The emulator stopped the game",
        Outcome::BootError => "The game could not be started",
        Outcome::Crashed => "The emulator crashed",
        Outcome::Hung => "The emulator stopped responding",
    }
}

/// Who ran a session, in words.
const fn run_by(who: Who) -> &'static str {
    match who {
        Who::Unattended => "Automatic test",
        Who::Agent => "Agent",
        Who::Person => "Person",
    }
}

/// The site's words for what the hub's data says, which compat.js shows: the states, how a
/// session ended, who ran it, what is known to be wrong and a movie's license, by their names in
/// the data. Every value of each is here, as the matches say. Made safe inside `<script>`.
fn compat_words() -> String {
    use serde_json::{Map, Value, json};
    let states: Vec<Value> = STATES.iter().map(|(c, n, a)| json!([c, n, a])).collect();
    let ended: Map<String, Value> =
        Outcome::ALL.iter().map(|o| (o.name().to_owned(), json!(ended(*o)))).collect();
    let who = [Who::Unattended, Who::Agent, Who::Person];
    let by: Map<String, Value> =
        who.iter().map(|w| (w.name().to_owned(), json!(run_by(*w)))).collect();
    let problems: Map<String, Value> =
        every_problem().iter().map(|p| (in_files(p), json!(p.words()))).collect();
    let licenses: Map<String, Value> =
        every_license().iter().map(|l| (in_files(l), json!([l.name(), l.link()]))).collect();
    json!({"states": states, "ended": ended, "by": by, "problems": problems, "licenses": licenses})
        .to_string()
        .replace("</", "<\\/")
}

/// A value of the data's, by its name in the files.
fn in_files(value: &impl serde::Serialize) -> String {
    serde_json::to_value(value).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

/// Every problem that a title can be known to have. The match fails to build when there is another.
fn every_problem() -> [Problem; 5] {
    let all =
        [Problem::NoPicture, Problem::Garbled, Problem::Stops, Problem::Crashes, Problem::NoSound];
    for p in all {
        match p {
            Problem::NoPicture
            | Problem::Garbled
            | Problem::Stops
            | Problem::Crashes
            | Problem::NoSound => {}
        }
    }
    all
}

/// Every license that a movie can have. The match fails to build when there is another.
fn every_license() -> [License; 2] {
    let all = [License::CcBy2, License::CcBy4];
    for l in all {
        match l {
            License::CcBy2 | License::CcBy4 => {}
        }
    }
    all
}

#[cfg(test)]
pub mod tests {
    use super::*;

    #[test]
    fn an_emulator_without_a_logo_has_its_name() {
        assert_eq!(logo("emu", &Brand::default()), "emu");
        let brand = Brand { logo: true, ..Brand::default() };
        assert!(logo("emu", &brand).contains("alt=\"emu\""));
    }

    pub fn emulator() -> Summary {
        let text = serde_json::json!({
            "emulator": {"schema": 1, "id": "emu", "system": "console", "system_name": "Console",
                "about": "About.", "source": "o/r", "docs": "/emu/", "media": "/m/"},
            "titles": 1, "tested": 0, "lasted": 0, "broke": 0, "batches": 0,
            "updated": null, "commit": null
        });
        serde_json::from_value(text).unwrap()
    }

    fn pages(e: &Summary, brand: &Brand) -> [String; 4] {
        let fe = FrontendBuilds::default();
        [overview(e, brand, &fe), list(e, brand), problems(e, brand), play_one(e, brand)]
    }

    #[test]
    fn what_games_do_is_filled_in_from_the_hub_with_the_sites_words() {
        let e = emulator();
        let brand = Brand::default();
        for (html, view) in [(list(&e, &brand), "list"), (problems(&e, &brand), "problems")] {
            assert!(html.contains(&format!("<div id=\"compat\" data-view=\"{view}\" data-emulator=\"emu\" data-source=\"o/r\" data-console=\"Console\">")));
            assert!(html.contains("<script src=\"/assets/compat.js\" defer></script>"));
            assert!(html.contains("connect-src 'self'"), "it may fetch from the hub");
            assert!(
                html.contains("<a href=\"/hub/api/v1/emu/titles.json\">"),
                "without scripts, where the data is"
            );
        }
        let fe = FrontendBuilds::default();
        assert!(overview(&e, &brand, &fe).contains("<div data-facts=\"emu\" data-source=\"o/r\">"));
        assert!(
            home(&[(&e, brand)], &FrontendBuilds::default())
                .contains("<p class=\"games\" data-tested=\"emu\"></p>")
        );
        let words: serde_json::Value = serde_json::from_str(&compat_words()).unwrap();
        assert_eq!(words["states"].as_array().unwrap().len(), STATES.len());
        assert_eq!(words["ended"]["fatal"], "The emulator stopped the game");
        assert_eq!(words["by"]["person"], "Person");
        assert_eq!(words["problems"]["garbled"], "Some graphics are scrambled or missing");
        assert_eq!(words["licenses"]["cc-by-4.0"][0], "CC BY 4.0");
        assert!(!compat_words().contains("</"), "nothing can end the script element");
    }

    #[test]
    fn every_emulator_has_a_page_about_playing_games_for_a_report_and_so_does_emuforge() {
        let e = emulator();
        let html = play_one(&e, &Brand::default());
        assert!(html.contains("<h1>Play Console games on emu, and say how they run</h1>"));
        assert!(html.contains("./harness play emu "));
        assert!(html.contains(
            "<a href=\"/emulators/emu/play/\" aria-current=\"page\">Play and report</a>"
        ));
        let fe = FrontendBuilds::default();
        assert!(
            overview(&e, &Brand::default(), &fe)
                .contains("<code>/play emu</code> to playtest your Console games on emu")
        );
        assert!(html.contains("<code>/play emu</code></pre>\n<p>Nothing else is needed: your agent asks where your Console games are, the first time"));
        assert!(html.contains("./harness library emu FOLDER"));
        let all = play_all(&[e]);
        assert!(all.contains("<h1>Play games, and say how they run</h1>"));
        assert!(all.contains("<a href=\"/emulators/emu/play/\">emu</a>: Console"));
        assert!(all.contains("<a href=\"/play/\">Play and report</a>"));
        assert!(all.contains("<code>/play</code></pre>\n<p>Nothing else is needed: your agent asks which console you want to play"));
        assert!(
            home(&[], &FrontendBuilds::default())
                .contains("<code>/play</code> to playtest your games")
        );
    }

    #[test]
    fn an_emulators_pages_are_its_own_and_link_to_emuforge() {
        let svg = "<rect fill=\"#050705\"/><path fill=\"#8CE61C\" d=\"M0\"/><path fill=\"#EEF5E8\" d=\"M135.36 79.44L135.36 54.91L144.01 46.17\"/>";
        let brand = Brand { logo: true, icon: true, look: Look::of(svg), ..Brand::default() };
        assert!(brand.look.is_some());
        for html in pages(&emulator(), &brand) {
            assert!(html.contains("<header class=\"brand"));
            assert!(html.contains("src=\"/logos/emu.png\""));
            assert!(html.contains("href=\"/logos/emu-icon.png\""));
            assert!(html.find("/assets/site.css") < html.find("/logos/emu.css"));
            assert!(html.contains(&format!("<a class=\"home\" href=\"/\">{LOGO}</a>")));
            assert!(html.contains("media=\"(prefers-color-scheme: light)\""));
            assert!(html.contains("media=\"(prefers-color-scheme: dark)\""));
            assert!(html.find("/logos/emu.png") < html.find("/assets/emuforge-text.svg"));
            assert!(!html.contains("/assets/emuforge-icon"));
            assert!(!html.contains("| emuforge</title>"));
        }
    }

    /// A page's header, without the mark on the current link.
    pub fn header(html: &str) -> String {
        let (_, rest) = html.split_once("<header").unwrap();
        let (header, _) = rest.split_once("</header>").unwrap();
        header.replace(" aria-current=\"page\"", "").replace(" aria-current=\"true\"", "")
    }

    #[test]
    fn the_header_is_the_same_on_all_of_an_emulators_pages() {
        let [first, rest @ ..] = pages(&emulator(), &Brand::default());
        for html in rest {
            assert_eq!(header(&html), header(&first));
        }
    }

    #[test]
    fn an_emulator_without_a_look_still_comes_first() {
        for html in pages(&emulator(), &Brand::default()) {
            assert!(html.contains("<header class=\"brand"));
            assert!(!html.contains("/logos/"));
            assert!(html.find("class=\"name\"") < html.find("/assets/emuforge-text"));
        }
    }

    #[test]
    fn the_first_page_says_how_to_start_and_then_has_a_card_for_each_emulator() {
        let e = emulator();
        let html =
            home(&[(&e, Brand::default()), (&e, Brand::default())], &FrontendBuilds::default());
        let start = html.find("git clone https://github.com/emuforge/harness").unwrap();
        assert!(html.contains("cd harness\n&lt;your agent here&gt;</code>"));
        assert!(start < html.find("class=\"cards\"").unwrap());
        assert_eq!(html.matches("<a class=\"to\" href=\"/emulators/emu/\">").count(), 2);
        for part in ["start", "emulators"] {
            assert!(html.contains(&format!("href=\"/#{part}\"")));
            assert!(html.contains(&format!("id=\"{part}\"")));
        }
    }

    #[test]
    fn download_boxes_put_stable_on_top_and_nightly_below_with_grouped_options() {
        let mut e = emulator();
        let mut brand = Brand::default();
        let fe_empty = FrontendBuilds::default();
        let html = overview(&e, &brand, &fe_empty);
        let stable_pos = html.find("<h2>Stable</h2>").unwrap();
        let nightly_pos = html.find("<h2>Nightly</h2>").unwrap();
        assert!(stable_pos < nightly_pos, "Stable box comes before Nightly");
        assert!(html.contains("<script src=\"/assets/downloads.js\" defer></script>"));
        assert!(html.contains("No stable release yet."));
        assert!(html.contains("No nightly build yet."));

        let build = |tag: &str| {
            serde_json::json!({
                "tag": tag,
                "date": "2026-12-01",
                "files": [
                    "SHA256SUMS",
                    "emu-abc1234-x86_64-linux-lab.tar.gz",
                    "emu-abc1234-x86_64-linux-glibc.AppImage",
                    "emu-abc1234-x86_64-windows.zip",
                    "emu-abc1234-x86_64-linux-libretro.zip",
                    "emu-abc1234-wasm32.zip"
                ]
            })
        };
        let frontend = FrontendBuilds::of(&serde_json::json!({
            "_frontend": {
                "source": "emuforge/frontend",
                "nightly": {
                    "tag": "4c865c9",
                    "date": "2026-12-08",
                    "files": ["emuforge-4c865c9-x86_64-linux-glibc.AppImage", "SHA256SUMS"],
                    "cores": ["emu"]
                },
                "stable": null
            }
        }));
        brand.builds = Builds::of(&serde_json::json!({"nightly": build("abc1234")}));
        let html = overview(&e, &brand, &frontend);
        assert!(html.contains("Use the Nightly build below to try emu."));
        assert!(html.contains(
            "class=\"box dl dl-primary\" data-dl-box data-emulator=\"emu\" data-channel=\"nightly\""
        ));
        assert!(html.contains("<optgroup label=\"Standalone (emu)\">"));
        assert!(
            html.contains("<optgroup label=\"emuforge app (recommended, all-in-one, 4c865c9)\">")
        );
        assert!(
            html.contains("<optgroup label=\"RetroArch / emuforge core (libretro + forge-c)\">")
        );
        assert!(html.contains("<optgroup label=\"WebAssembly\">"));
        assert!(html.contains("data-ra-os=\"linux\""));
        assert!(!html.contains("linux-lab.tar.gz"));
        assert!(html.contains("All files and SHA256SUMS on GitHub"));

        // An emulator not in frontend/cores does not get the frontend optgroup.
        let mut other = emulator();
        other.emulator.id = "otheremu".into();
        let other_html = overview(&other, &brand, &frontend);
        assert!(!other_html.contains("emuforge frontend (all-in-one"));

        // When Stable exists, it becomes the primary box and escapes unsafe tag characters.
        brand.builds = Builds::of(
            &serde_json::json!({"nightly": build("abc1234"), "stable": build("\"><script>")}),
        );
        let html = overview(&e, &brand, &frontend);
        assert!(html.contains(
            "class=\"box dl dl-primary\" data-dl-box data-emulator=\"emu\" data-channel=\"stable\""
        ));
        assert!(html.contains("https://github.com/o/r/releases/tag/%22%3E%3Cscript%3E"));
        assert!(!html.contains("<script>"));

        // The first page that a reader sees says how to start on this emulator.
        assert!(html.contains("What needs doing on emu?") && html.contains("my Console games"));
        assert!(!html.contains("what stops the most games on emu"));
        e.tested = 1;
        assert!(overview(&e, &brand, &frontend).contains("what stops the most games on emu"));
        assert!(html.contains("Part of emuforge"));
        assert!(html.contains(">GitHub</a>") && !html.contains(">Source</a>"));
    }

    #[test]
    fn a_card_cannot_have_markup_from_an_emulator() {
        let mut e = emulator();
        e.emulator.system_name = "<script>".into();
        e.emulator.about = "<img>".into();
        let html = card(&e, &Brand::default());
        assert!(html.contains("&lt;script&gt;") && html.contains("&lt;img&gt;"));
    }

    #[test]
    fn a_name_cannot_put_markup_in_a_page_or_an_address() {
        let e = emulator();
        let mut e = e;
        e.emulator.system_name = "<b>\"x".into();
        assert!(list(&e, &Brand::default()).contains("data-console=\"&lt;b&gt;&quot;x\""));
        assert_eq!(query("a b&c"), "a%20b%26c");
    }

    #[test]
    fn overview_adds_wasm_demo_box_and_csp_only_when_wasm_core_exists() {
        let e = emulator();
        let fe = FrontendBuilds::default();

        let without = overview(&e, &Brand::default(), &fe);
        assert!(!without.contains("id=\"try-browser\""));
        assert!(!without.contains("/assets/wasm-demo.js"));
        assert!(!without.contains("wasm-unsafe-eval"));

        let brand = Brand {
            wasm: Some(WasmDemo {
                files: vec!["sfc".into(), "smc".into(), "zip".into()],
                commit: "1ccb84f".into(),
                bytes: 1_393_501,
            }),
            ..Brand::default()
        };
        let with = overview(&e, &brand, &fe);
        let try_pos = with.find("id=\"try-browser\"").expect("try-browser box");
        let start_pos = with.find("id=\"start\"").expect("start box");
        assert!(try_pos < start_pos, "browser demo box sits above Work on box");
        assert!(with.contains("<div class=\"side\">"));
        assert!(with.contains("data-wasm-url=\"/wasm/emu/emu.wasm\""));
        assert!(with.contains("data-wasm-commit=\"1ccb84f\""));
        assert!(with.contains("data-wasm-bytes=\"1393501\""));
        assert!(with.contains("accept=\".sfc,.smc,.zip\""));
        assert!(with.contains("or drop a file here"));
        assert!(with.contains("<script src=\"/assets/wasm-demo.js\" defer></script>"));
        assert!(with.contains("script-src 'self' 'wasm-unsafe-eval'; worker-src 'self';"));
    }

    #[test]
    fn wasm_demo_reads_manifest_and_filters_unsafe_extensions() {
        let dir = std::env::temp_dir().join(format!("emuforge-site-wasm-{}", std::process::id()));
        let wasm_dir = dir.join("wasm/emu");
        fs::create_dir_all(&wasm_dir).unwrap();
        fs::write(wasm_dir.join("emu.wasm"), b"\0asm\x01\0\0\0").unwrap();
        fs::write(
            wasm_dir.join("emu.json"),
            r#"{"emulator":{"files":[".SFC","smc","zip","../bad","smc","a\"b"]},"wasm":{"commit":"abc1234"}}"#,
        )
        .unwrap();

        let demo = WasmDemo::of("emu", &dir).expect("reads wasm demo");
        assert_eq!(demo.files, vec!["sfc", "smc", "zip"]);
        assert_eq!(demo.commit, "abc1234");
        assert_eq!(demo.bytes, 8);
        assert!(WasmDemo::of("missing", &dir).is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn homepage_hero_shows_both_stable_and_nightly_dropdowns() {
        let json = serde_json::json!({
            "_frontend": {
                "source": "emuforge/frontend",
                "stable": {
                    "tag": "0.0.2",
                    "date": "2026-12-12",
                    "files": [
                        "emuforge-0.0.2-x86_64-linux-glibc.AppImage",
                        "emuforge-0.0.2-x86_64-windows.zip"
                    ]
                },
                "nightly": {
                    "tag": "051eb9a",
                    "date": "2026-12-12",
                    "files": [
                        "emuforge-051eb9a-x86_64-linux-glibc.AppImage",
                        "emuforge-051eb9a-x86_64-windows.zip"
                    ]
                }
            }
        });
        let html = home(&[], &FrontendBuilds::of(&json));
        assert!(html.contains("data-channel=\"stable\""));
        assert!(html.contains("id=\"dl-frontend-stable\""));
        assert!(html.contains(">Download Stable</a>"));
        assert!(html.contains("data-channel=\"nightly\""));
        assert!(html.contains("id=\"dl-frontend-nightly\""));
        assert!(html.contains(">Download Nightly</a>"));
        assert!(html.contains("emuforge-0.0.2-x86_64-linux-glibc.AppImage"));
        assert!(html.contains("emuforge-051eb9a-x86_64-linux-glibc.AppImage"));

        // Even when only one channel exists, both dropdowns render with working links.
        let one = serde_json::json!({
            "_frontend": {
                "source": "emuforge/frontend",
                "stable": {
                    "tag": "0.0.2",
                    "date": "2026-12-12",
                    "files": ["emuforge-0.0.2-x86_64-linux-glibc.AppImage"]
                },
                "nightly": null
            }
        });
        let html_one = home(&[], &FrontendBuilds::of(&one));
        assert!(html_one.contains("id=\"dl-frontend-stable\""));
        assert!(html_one.contains("id=\"dl-frontend-nightly\""));
    }

    #[test]
    fn landing_and_emulator_landings_show_discord_button() {
        let e = emulator();
        let fe = FrontendBuilds::default();
        let landing = home(&[(&e, Brand::default())], &fe);
        assert!(!header(&landing).contains(DISCORD_URL));
        assert!(landing.contains("src=\"/assets/discord-logo-light.svg\""));
        assert!(landing.contains("src=\"/assets/discord-logo-blurple.svg\""));
        assert!(landing.contains(&format!(
            "<a class=\"discord-btn discord-btn-lg\" href=\"{DISCORD_URL}\" aria-label=\"Join the emuforge Discord server\">"
        )));
        assert!(landing.find("id=\"start\"").unwrap() < landing.find("id=\"discord\"").unwrap());

        let emu_landing = overview(&e, &Brand::default(), &fe);
        assert!(!header(&emu_landing).contains(DISCORD_URL));
        assert!(emu_landing.contains(&format!(
            "<a class=\"discord-btn discord-btn-lg\" href=\"{DISCORD_URL}\" aria-label=\"Join the emuforge Discord server\">"
        )));
        assert!(emu_landing.contains("Chat about emu,"));
        assert!(
            emu_landing.find("id=\"start\"").unwrap() < emu_landing.find("id=\"discord\"").unwrap(),
            "Discord card sits below Work on box just like the landing page"
        );
    }
}
