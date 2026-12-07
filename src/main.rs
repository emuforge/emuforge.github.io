//! Makes emuforge.org from the hub's `site.json`:
//! `site SITE.JSON BUILDS.JSON LOGOS DOCS OUT`.
//!
//! BUILDS.JSON has each emulator's newest builds (`tools/builds.sh`, and [`builds`]).
//! LOGOS has the emulators' logos as they were drawn, and OUT has them as
//! pictures (`tools/logos.sh`). DOCS has their documentation
//! (`tools/docs.sh`). An emulator's pages are its own site: they
//! have its logo, its icon and the colours of its logo ([`look`]).
//!
//! Every page is a file that works without scripts; the search and the
//! filters of a list need one. Names can come from strangers, so all text
//! is escaped, and no page allows a script but the site's own.
#![forbid(unsafe_code)]

mod builds;
mod docs;
mod look;
mod play;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use builds::{Build, Builds};
use docs::Docs;
use forge_lab::api::{Detail, Entry, Everything};
use forge_lab::report::{Outcome, Stage};
use look::Look;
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
        eprintln!("usage: site SITE.JSON BUILDS.JSON LOGOS DOCS OUT");
        return ExitCode::from(2);
    };
    let read = |file: &str| fs::read_to_string(file).map_err(|e| format!("{file}: {e}"));
    let made = read(from)
        .and_then(|text| serde_json::from_str(&text).map_err(|e| format!("{from}: {e}")))
        .and_then(|all: Vec<Everything>| {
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
}

impl Brand {
    fn of(e: &Everything, builds: &Value, logos: &Path, docs: &Path, out: &Path) -> Self {
        let emulator = &e.summary.emulator;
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
        }
    }
}

fn build(
    all: &[Everything],
    builds: &Value,
    logos: &Path,
    docs: &Path,
    out: &Path,
) -> Result<usize, String> {
    let brands: Vec<(&Everything, Brand)> =
        all.iter().map(|e| (e, Brand::of(e, builds, logos, docs, out))).collect();
    let mut pages = vec![(String::new(), home(&brands)), ("play/".to_owned(), play_all(all))];
    for (e, brand) in &brands {
        let id = &e.summary.emulator.id;
        if let Some(look) = &brand.look {
            let css = out.join(format!("logos/{id}.css"));
            fs::write(&css, look.css()).map_err(|e| format!("{}: {e}", css.display()))?;
        }
        if let Some(made) = &brand.docs {
            made.write(id, docs, out)?;
            pages.extend(made.pages(e, brand));
        }
        let base = format!("emulators/{id}/");
        pages.push((base.clone(), overview(e, brand)));
        pages.push((format!("{base}compatibility/"), list(e, brand)));
        pages.push((format!("{base}compatibility/problems/"), problems(e, brand)));
        pages.push((format!("{base}play/"), play_one(e, brand)));
        for title in &e.titles {
            let id = &title.entry.id;
            pages.push((format!("{base}compatibility/{id}/"), detail(e, brand, title)));
        }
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
enum Script {
    None,
    /// Searches a list of titles that is in the page.
    Titles,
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
        let (script, connect) = match self.script {
            Script::None => ("", ""),
            Script::Titles => ("<script src=\"/assets/search.js\" defer></script>\n", ""),
            Script::Docs => {
                ("<script src=\"/assets/docs.js\" defer></script>\n", " connect-src 'self';")
            }
        };
        format!(
            "<!doctype html>\n<html lang=\"en\">\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
             <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src 'self'; style-src 'self'; script-src 'self';{connect} base-uri 'none'; form-action 'none'\">\n\
             <title>{title}</title>\n{about}<link rel=\"stylesheet\" href=\"/assets/site.css\">\n{head}{script}\
             {header}\n<main class=\"w\">{main}</main>\n<footer><div class=\"w\">{footer}Results come from people who run the games on their own machines. The pictures show the games as emulated and belong to the games' owners.</div></footer>\n</html>\n"
        )
    }
}

/// emuforge's icon.
const ICON: &str = "<link rel=\"icon\" href=\"/assets/emuforge-icon.svg\" type=\"image/svg+xml\">\n<link rel=\"icon\" href=\"/assets/emuforge-icon-32.png\" sizes=\"32x32\">\n";

/// emuforge's logo, for a page that is light or dark as the system is.
const LOGO: &str = "<picture><source srcset=\"/assets/emuforge-text.svg\" media=\"(prefers-color-scheme: dark)\"><img src=\"/assets/emuforge-text-light.svg\" alt=\"emuforge\" width=\"160\" height=\"40\"></picture>";

/// emuforge's logo, for a page that is always dark.
const LOGO_DARK: &str =
    "<img src=\"/assets/emuforge-text.svg\" alt=\"emuforge\" width=\"160\" height=\"40\">";

/// One of emuforge's own pages.
fn page(title: &str, about: &str, main: &str) -> String {
    let title = if title == "emuforge" { title.to_owned() } else { format!("{title} | emuforge") };
    Shell {
        title: &title,
        about,
        head: ICON,
        header: &format!(
            "<header class=\"w top\"><a href=\"/\">{LOGO}</a>\
             <nav aria-label=\"Site\"><a href=\"/#start\">Get started</a><a href=\"/play/\">Play and report</a><a href=\"/#emulators\">Emulators</a><a href=\"https://github.com/emuforge\">GitHub</a><a href=\"/hub/api/v1/emulators.json\">API</a></nav></header>"
        ),
        main,
        footer: "",
        script: Script::None,
    }
    .html()
}

/// One of an emulator's pages. They all have the same header: its logo, its
/// links, and emuforge's logo at the end, which goes back to emuforge.
/// `here` is the page's address when the links have it.
struct Page<'a> {
    e: &'a Everything,
    brand: &'a Brand,
    here: &'a str,
    title: &'a str,
    about: &'a str,
    script: Script,
}

impl Page<'_> {
    fn html(&self, main: &str) -> String {
        let emulator = &self.e.summary.emulator;
        let id = esc(&emulator.id);
        let base = format!("/emulators/{}/", emulator.id);
        let mut head = if self.brand.icon {
            format!("<link rel=\"icon\" href=\"/logos/{id}-icon.png\" sizes=\"64x64\">\n")
        } else {
            ICON.to_owned()
        };
        if let Some(look) = &self.brand.look {
            let _ = write!(
                head,
                "<meta name=\"theme-color\" content=\"{}\">\n<link rel=\"stylesheet\" href=\"/logos/{id}.css\">\n",
                look.ground
            );
        }
        let logo = logo(&emulator.id, self.brand);
        let emuforge = if self.brand.look.is_some() { LOGO_DARK } else { LOGO };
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

/// The index in [`STATES`] of a title's state.
fn state(e: &Entry) -> usize {
    let class = match (e.stage, e.outcome) {
        (None, _) => "untested",
        _ if e.broke => "broke",
        (Some(Stage::Nothing), _) => "none",
        (Some(Stage::Playable), _) => "playable",
        (Some(Stage::InGame), _) => "in-game",
        (_, Some(outcome)) if outcome != Outcome::Running => "stops",
        (Some(Stage::Responds), _) => "responds",
        _ => "starts",
    };
    STATES.iter().position(|(c, ..)| *c == class).unwrap_or(STATES.len() - 1)
}

fn tag(e: &Entry) -> String {
    let (class, name, _) = STATES[state(e)];
    format!("<span class=\"s {class}\">{name}</span>")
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
const CLONE: &str = r#"<p>Clone the harness, which has the project's guides and tools, and start your agent in it:</p>
<pre class="run"><code>git clone https://github.com/emuforge/harness
cd harness
claude</code></pre>
<p class="dim">That starts Claude Code. Any agent that reads <code>AGENTS.md</code> works.</p>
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

/// The top of the first page: what emuforge is, and how to start.
fn intro() -> String {
    format!(
        r#"<div class="intro"><div>
<h1>Emulators built and maintained with agents</h1>
<p class="lead">emuforge is a family of open source emulators in Rust. People and their AI agents build, test and maintain them together.</p>
{WHY}
<ul class="points">
{POINTS}</ul>
</div>
<section class="box" id="start">
<h2>Get started</h2>
{CLONE}<p>Then ask it anything about emuforge, or say what to work on:</p>
<ul class="say">
<li>What is emuforge, and how can I help?
<li>What needs doing?
<li><code>/play</code> to playtest your games, and report how they run.
<li>Run my games and tell me what broke.
<li>Fix what stops the most games.
<li>Start an emulator for another console.
</ul>
{DOCTOR}</section></div>
"#
    )
}

fn home(all: &[(&Everything, Brand)]) -> String {
    let mut main = intro();
    main.push_str("<h2 class=\"part\" id=\"emulators\">Emulators</h2><ul class=\"cards\">\n");
    for (e, brand) in all {
        main.push_str(&card(e, brand));
    }
    main.push_str("</ul>");
    page(
        "emuforge",
        "Open source emulators in Rust, built and maintained by people and their AI agents. Clone the harness, start your agent, and ask or build.",
        &main,
    )
}

/// An emulator on the first page. All of the card goes to its site, except
/// for the link to its games.
fn card(e: &Everything, brand: &Brand) -> String {
    let s = &e.summary;
    let id = esc(&s.emulator.id);
    let games = if s.tested == 0 {
        "<span class=\"dim\">No results yet</span>".to_owned()
    } else {
        let of = if s.tested == s.titles { String::new() } else { format!(" of {}", s.titles) };
        let games = if s.titles == 1 { "game" } else { "games" };
        format!("<a href=\"/emulators/{id}/compatibility/\">{}{of} {games} tested</a>", s.tested)
    };
    format!(
        "<li><a class=\"to\" href=\"/emulators/{id}/\">{}</a><h3>{}</h3><p>{}</p><p class=\"games\">{games}</p></li>\n",
        logo(&s.emulator.id, brand),
        esc(&s.emulator.system_name),
        esc(&s.emulator.about),
    )
}

/// The buttons for an emulator's builds. One that there is no build for is
/// grey, and cannot be used.
fn downloads(source: &str, builds: &Builds) -> String {
    // The build to take, when there is one, stands out.
    let best = builds.stable.as_ref().or(builds.nightly.as_ref());
    let mut html = "<div class=\"go\">".to_owned();
    let mut about = String::new();
    for (name, build, what) in [
        ("Nightly", &builds.nightly, "the newest build that passed its checks"),
        ("Stable", &builds.stable, "the newest version"),
    ] {
        let Some(build) = build else {
            let _ = write!(html, "<span aria-disabled=\"true\">{name}</span>");
            let _ = write!(about, "<p class=\"dim\">{name}: there is none yet.</p>");
            continue;
        };
        let main =
            if best.is_some_and(|b| std::ptr::eq(b, build)) { " class=\"main\"" } else { "" };
        let to = format!("https://github.com/{}/releases/tag/{}", esc(source), query(&build.tag));
        let Build { tag, date, .. } = build;
        let _ = write!(html, "<a{main} href=\"{to}\">{name}</a>");
        let _ = write!(
            about,
            "<p class=\"dim\">{name}: <code>{}</code>, {what}, from {}{}.</p>",
            esc(tag),
            esc(date),
            build.platforms(),
        );
    }
    html + "</div>" + &about
}

/// How to start working on an emulator with the harness.
fn start(e: &Everything) -> String {
    let id = esc(&e.summary.emulator.id);
    let system = esc(&e.summary.emulator.system_name);
    let fix = if e.summary.tested == 0 {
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
fn named(e: &Everything) -> play::Named<'_> {
    let emulator = &e.summary.emulator;
    play::Named { id: &emulator.id, console: &emulator.system_name }
}

/// emuforge's page about playing games for a report, with a link to each emulator's.
fn play_all(all: &[Everything]) -> String {
    let others: Vec<play::Named> = all.iter().map(named).collect();
    page(
        "Play and report",
        "Play your own games on emuforge's emulators, and your agent reports how far they got.",
        &play::main(None, &others),
    )
}

/// An emulator's page about playing games for a report.
fn play_one(e: &Everything, brand: &Brand) -> String {
    let id = &e.summary.emulator.id;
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

fn overview(e: &Everything, brand: &Brand) -> String {
    let s = &e.summary;
    let id = esc(&s.emulator.id);
    let words = brand.docs.as_ref().and_then(Docs::overview);
    let title = words.map_or("", |page| &page.title);
    let mut main = String::new();
    let _ = write!(
        main,
        "<h1>{}</h1><p class=\"lead\">{}</p>{}<div class=\"intro\"><article>{}</article>{}</div><h2>Compatibility</h2>",
        esc(if title.is_empty() { &s.emulator.system_name } else { title }),
        esc(&s.emulator.about),
        downloads(&s.emulator.source, &brand.builds),
        words.map_or("", |page| &page.html),
        start(e),
    );
    match (&s.updated, &s.commit) {
        (Some(updated), Some(commit)) => {
            let commit = esc(commit);
            let _ = write!(
                main,
                "<div class=\"facts\"><div><b>{}</b>games listed</div><div><b>{}</b>tested</div><div><b>{}</b>showed a picture and kept running</div><div><b>{}</b>may have broken</div></div><p class=\"dim\">Last results: {}, build <a href=\"https://github.com/{}/commit/{commit}\"><code>{commit}</code></a>.</p>",
                s.titles,
                s.tested,
                s.lasted,
                s.broke,
                esc(updated),
                esc(&s.emulator.source),
            );
        }
        _ => main.push_str("<p>No results yet.</p>"),
    }
    if !e.titles.is_empty() {
        let _ = write!(
            main,
            "<p><a href=\"/emulators/{id}/compatibility/\">Find a game</a> or see <a href=\"/emulators/{id}/compatibility/problems/\">what stops games</a>.</p>"
        );
    }
    main.push_str(&vision(&id));
    Page {
        e,
        brand,
        here: &format!("/emulators/{}/", s.emulator.id),
        title: &s.emulator.id,
        about: &s.emulator.about,
        script: Script::None,
    }
    .html(&main)
}

fn list(e: &Everything, brand: &Brand) -> String {
    let s = &e.summary;
    let base = format!("/emulators/{}/compatibility/", s.emulator.id);
    let about = format!(
        "Which {} games run on {}, with pictures and test results.",
        s.emulator.system_name, s.emulator.id
    );
    let title = format!("{} compatibility", s.emulator.id);
    // Nothing to search yet
    if e.titles.is_empty() {
        let main = "<h1>Does your game run?</h1><p>No results yet. They come from people who run their own games, and the <a href=\"https://github.com/emuforge/harness\">harness</a> says how.</p>";
        return Page { e, brand, here: &base, title: &title, about: &about, script: Script::None }
            .html(main);
    }
    let mut main = String::new();
    main.push_str("<h1>Does your game run?</h1><div id=\"find\" hidden><input id=\"q\" type=\"search\" placeholder=\"Name, initials or title ID\" aria-label=\"Find a game\" autocomplete=\"off\"><div class=\"bar\">");
    for (class, name, about) in STATES {
        let _ = write!(
            main,
            "<button type=\"button\" data-filter=\"{class}\" aria-pressed=\"false\" title=\"{}\"><span class=\"s {class}\">{name}</span> <b></b></button>",
            esc(about)
        );
    }
    main.push_str("</div><select id=\"publisher\" aria-label=\"Publisher\"><option value=\"\">All publishers</option>");
    let publishers: BTreeSet<&str> =
        e.titles.iter().map(|t| t.entry.publisher.as_str()).filter(|p| !p.is_empty()).collect();
    for publisher in publishers {
        let _ = write!(main, "<option>{}</option>", esc(publisher));
    }
    main.push_str("</select><p id=\"count\" class=\"dim\" role=\"status\"></p></div><ul class=\"list\" id=\"list\">\n");
    for title in &e.titles {
        let t = &title.entry;
        let names = std::iter::once(&t.name).chain(&t.aliases).map(|n| n.replace('|', " "));
        let picture = t.picture.as_ref().map_or_else(
            || "<i></i>".to_owned(),
            |p| {
                format!(
                    "<img src=\"{}.webp\" alt=\"\" width=\"96\" height=\"72\" loading=\"lazy\">",
                    esc(p)
                )
            },
        );
        let _ = writeln!(
            main,
            "<li data-id=\"{id}\" data-status=\"{}\" data-publisher=\"{publisher}\" data-names=\"{}\"><a href=\"{id}/\">{picture}<span><b>{}</b><small>{publisher}</small></span>{}</a>",
            STATES[state(t)].0,
            esc(&names.collect::<Vec<_>>().join("|")),
            esc(&t.name),
            tag(t),
            id = esc(&t.id),
            publisher = esc(&t.publisher),
        );
    }
    main.push_str("</ul><h2>What the states mean</h2><dl>");
    for (class, name, about) in STATES {
        let _ = write!(main, "<dt><span class=\"s {class}\">{name}</span><dd>{about}");
    }
    main.push_str("</dl>");
    Page { e, brand, here: &base, title: &title, about: &about, script: Script::Titles }.html(&main)
}

fn problems(e: &Everything, brand: &Brand) -> String {
    let base = format!("/emulators/{}/compatibility/", e.summary.emulator.id);
    let mut groups: BTreeMap<(Outcome2, &str), Vec<&Entry>> = BTreeMap::new();
    for t in e.titles.iter().map(|t| &t.entry) {
        if let Some(outcome) = t.outcome.filter(|o| *o != Outcome::Running) {
            groups.entry((Outcome2(outcome.name()), t.reason.as_str())).or_default().push(t);
        }
    }
    let silent: Vec<&Entry> = e
        .titles
        .iter()
        .map(|t| &t.entry)
        .filter(|t| t.stage == Some(Stage::Nothing) && t.outcome == Some(Outcome::Running))
        .collect();
    let mut groups: Vec<(String, &str, Vec<&Entry>)> = groups
        .into_iter()
        .map(|((name, reason), titles)| {
            let outcome = Outcome::ALL.into_iter().find(|o| o.name() == name.0);
            (outcome.map_or("", ended).to_owned(), reason, titles)
        })
        .collect();
    if !silent.is_empty() {
        groups.push(("Keeps running without a picture".into(), "", silent));
    }
    groups.sort_by_key(|(_, _, titles)| std::cmp::Reverse(titles.len()));
    let mut main = String::new();
    let _ = write!(
        main,
        "<h1>What stops games</h1><p>From each game's newest result. The cause that stops the most games comes first. Games with the same error can still have different causes.</p>"
    );
    if groups.is_empty() {
        main.push_str("<p>Nothing has stopped a game yet.</p>");
    }
    for (name, reason, titles) in groups {
        let n = titles.len();
        let _ = write!(main, "<h2>{name}: {n} {}</h2>", if n == 1 { "game" } else { "games" });
        if !reason.is_empty() {
            let _ = write!(main, "<p><code>{}</code></p>", esc(reason));
        }
        main.push_str("<ul class=\"titles\">");
        for t in titles {
            let _ = write!(main, "<li><a href=\"{base}{}/\">{}</a>", esc(&t.id), esc(&t.name));
        }
        main.push_str("</ul>");
    }
    let here = format!("{base}problems/");
    let title = format!("What stops games on {}", e.summary.emulator.id);
    Page { e, brand, here: &here, title: &title, about: "", script: Script::None }.html(&main)
}

/// An outcome's name, as a key to group by.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Outcome2(&'static str);

fn detail(e: &Everything, brand: &Brand, title: &Detail) -> String {
    let t = &title.entry;
    let emulator = &e.summary.emulator;
    let name = esc(&t.name);
    let (class, label, about) = STATES[state(t)];
    let mut main = String::new();
    let _ = write!(
        main,
        "<h1>{name}</h1><p class=\"dim\">{}</p><div class=\"box\"><p><b class=\"s {class}\">{label}</b></p><p>{about}</p>",
        esc(&t.publisher)
    );
    if let Some(outcome) = t.outcome.filter(|o| *o != Outcome::Running) {
        let _ = write!(
            main,
            "<p>{}. <a href=\"../problems/\">Games with the same problem</a></p>",
            ended(outcome)
        );
    }
    if !t.reason.is_empty() {
        let _ = write!(main, "<p><code>{}</code></p>", esc(&t.reason));
    }
    main.push_str("</div>");
    if !title.known.is_empty() {
        main.push_str("<h2>Known problems</h2><ul>");
        for known in &title.known {
            let _ = write!(main, "<li>{}", known.problem.words());
            if !known.release.is_empty() {
                let _ = write!(main, " (<code>{}</code>)", esc(&known.release));
            }
            main.push_str("</li>");
        }
        main.push_str("</ul>");
    }
    if !title.pictures.is_empty() {
        main.push_str("<ul class=\"shots\">");
        for (n, picture) in title.pictures.iter().enumerate() {
            let p = esc(picture);
            let _ = write!(
                main,
                "<li><a href=\"{p}.webp\"><img src=\"{p}.webp\" alt=\"{name}, picture {}\" width=\"320\" height=\"240\" loading=\"lazy\"></a>",
                n + 1
            );
        }
        main.push_str("</ul>");
    }
    if !title.results.is_empty() {
        main.push_str("<h2>Results</h2><div class=\"wide\"><table><tr><th>Date<th>Build<th>Run by<th>What happened<th>Machine</tr>");
        for r in &title.results {
            let picture = r.run.first_picture.map_or_else(
                || "No picture".to_owned(),
                |s| format!("First picture after {s:.1} s"),
            );
            let by = match r.run.method.name() {
                "unattended" => "Automatic test",
                "agent" => "Agent",
                _ => "Person",
            };
            let commit = esc(&r.commit);
            let movie = r.run.movie.as_ref().map_or_else(String::new, |m| {
                format!(
                    "<small>Run to its end by <a href=\"{}\">a movie</a> by {} (<a href=\"{}\">{}</a>)</small>",
                    esc(&m.source),
                    esc(&m.authors.join(", ")),
                    m.license.link(),
                    m.license.name(),
                )
            });
            let _ = write!(
                main,
                "<tr><td>{}<td><a href=\"https://github.com/{}/commit/{commit}\"><code>{commit}</code></a><td>{by}<td>{}<small>{picture}, ran for {:.0} s</small>{movie}<td>{}<small>{} {}, {}</small></tr>",
                esc(&r.date),
                esc(&emulator.source),
                ended(r.run.outcome),
                r.run.seconds,
                esc(&r.host.cpu),
                esc(&r.host.os),
                esc(&r.host.arch),
                esc(&r.run.backend),
            );
        }
        main.push_str("</table></div>");
    }
    let issue = query(&format!("{} ({})", t.name, t.id));
    let _ = write!(
        main,
        "<h2>About this game</h2><p>Title ID <code>{}</code>{}</p><p><a href=\"https://github.com/{source}/issues?q={issue_id}\">Known issues</a> or <a href=\"https://github.com/{source}/issues/new?title={issue}\">report a problem</a>.</p>",
        esc(&t.id),
        if t.aliases.is_empty() {
            String::new()
        } else {
            format!(". Also known as {}", esc(&t.aliases.join(", ")))
        },
        source = esc(&emulator.source),
        issue_id = query(&format!("is:issue {}", t.id)),
    );
    let about = format!("{} on {}: {label}. {about}", t.name, emulator.id);
    let title = format!("{} on {}", t.name, emulator.id);
    Page { e, brand, here: "", title: &title, about: &about, script: Script::None }.html(&main)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    fn entry(stage: Option<Stage>, outcome: Option<Outcome>) -> Entry {
        Entry {
            id: "1".into(),
            name: "<script>alert('x')</script>".into(),
            aliases: vec!["a\"|b".into()],
            publisher: String::new(),
            stage,
            outcome,
            reason: String::new(),
            broke: false,
            picture: None,
            pictures: true,
            date: None,
        }
    }

    fn name(e: &Entry) -> &'static str {
        STATES[state(e)].0
    }

    #[test]
    fn a_state_says_what_a_reader_needs_first() {
        let running = Some(Outcome::Running);
        assert_eq!(name(&entry(None, None)), "untested");
        assert_eq!(name(&entry(Some(Stage::Picture), running)), "starts");
        assert_eq!(name(&entry(Some(Stage::Picture), Some(Outcome::Fatal))), "stops");
        assert_eq!(name(&entry(Some(Stage::Nothing), Some(Outcome::Fatal))), "none");
        assert_eq!(name(&entry(Some(Stage::Playable), running)), "playable");
        assert_eq!(name(&entry(Some(Stage::Responds), running)), "responds");
        let broke = Entry { broke: true, ..entry(Some(Stage::InGame), running) };
        assert_eq!(name(&broke), "broke");
    }

    #[test]
    fn an_emulator_without_a_logo_has_its_name() {
        assert_eq!(logo("emu", &Brand::default()), "emu");
        let brand = Brand { logo: true, ..Brand::default() };
        assert!(logo("emu", &brand).contains("alt=\"emu\""));
    }

    pub fn emulator() -> Everything {
        let text = serde_json::json!({
            "summary": {
                "emulator": {"schema": 1, "id": "emu", "system": "console", "system_name": "Console",
                    "about": "About.", "source": "o/r", "docs": "/emu/", "media": "/m/"},
                "titles": 1, "tested": 0, "lasted": 0, "broke": 0, "batches": 0,
                "updated": null, "commit": null
            },
            "titles": [{"entry": entry(None, None), "pictures": [], "results": []}]
        });
        serde_json::from_value(text).unwrap()
    }

    fn pages(e: &Everything, brand: &Brand) -> [String; 5] {
        [
            overview(e, brand),
            list(e, brand),
            problems(e, brand),
            detail(e, brand, &e.titles[0]),
            play_one(e, brand),
        ]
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
        assert!(
            overview(&e, &Brand::default())
                .contains("<code>/play emu</code> to playtest your Console games on emu")
        );
        assert!(html.contains("<code>/play emu</code></pre>\n<p>Nothing else is needed: your agent asks where your Console games are, the first time"));
        assert!(html.contains("./harness library emu FOLDER"));
        let all = play_all(&[e]);
        assert!(all.contains("<h1>Play games, and say how they run</h1>"));
        assert!(all.contains("<a href=\"/emulators/emu/play/\">emu</a>: Console"));
        assert!(all.contains("<a href=\"/play/\">Play and report</a>"));
        assert!(all.contains("<code>/play</code></pre>\n<p>Nothing else is needed: your agent asks which console you want to play"));
        assert!(home(&[]).contains("<code>/play</code> to playtest your games"));
    }

    #[test]
    fn what_is_known_to_be_wrong_is_on_the_games_page() {
        let mut e = emulator();
        let brand = Brand::default();
        assert!(!detail(&e, &brand, &e.titles[0]).contains("Known problems"));
        let known = r#"[{"problem": "garbled"}, {"problem": "no-picture", "release": "usa-1<"}]"#;
        e.titles[0].known = serde_json::from_str(known).unwrap();
        let html = detail(&e, &brand, &e.titles[0]);
        assert!(html.contains("<li>Some graphics are scrambled or missing</li>"));
        assert!(html.contains("Shows no picture, or almost none (<code>usa-1&lt;</code>)"));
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
            assert!(html.contains(&format!("<a class=\"home\" href=\"/\">{LOGO_DARK}</a>")));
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
    fn an_emulator_without_games_has_nothing_to_search() {
        let mut e = emulator();
        assert!(list(&e, &Brand::default()).contains("/assets/search.js"));
        assert!(overview(&e, &Brand::default()).contains("Find a game"));
        e.titles.clear();
        let html = list(&e, &Brand::default());
        assert!(html.contains("No results yet."));
        assert!(!html.contains("/assets/search.js") && !html.contains("id=\"find\""));
        assert!(!overview(&e, &Brand::default()).contains("Find a game"));
    }

    #[test]
    fn the_first_page_says_how_to_start_and_then_has_a_card_for_each_emulator() {
        let e = emulator();
        let html = home(&[(&e, Brand::default()), (&e, Brand::default())]);
        let start = html.find("git clone https://github.com/emuforge/harness").unwrap();
        assert!(start < html.find("class=\"cards\"").unwrap());
        assert_eq!(html.matches("<a class=\"to\" href=\"/emulators/emu/\">").count(), 2);
        for part in ["start", "emulators"] {
            assert!(html.contains(&format!("href=\"/#{part}\"")));
            assert!(html.contains(&format!("id=\"{part}\"")));
        }
    }

    #[test]
    fn a_button_is_for_the_newest_build_and_grey_when_there_is_none() {
        let mut e = emulator();
        let mut brand = Brand::default();
        let html = overview(&e, &brand);
        for name in ["Nightly", "Stable"] {
            assert!(html.contains(&format!("<span aria-disabled=\"true\">{name}</span>")));
        }
        let build = |tag: &str| serde_json::json!({"tag": tag, "date": "2026-12-01", "files": ["emu-x86_64-linux-glibc.AppImage"]});
        brand.builds = Builds::of(&serde_json::json!({"nightly": build("abc1234")}));
        let html = overview(&e, &brand);
        let nightly = "href=\"https://github.com/o/r/releases/tag/abc1234\">Nightly</a>";
        assert!(html.contains(&format!("<a class=\"main\" {nightly}")));
        assert!(html.contains("<span aria-disabled=\"true\">Stable</span>"));
        assert!(html.contains("from 2026-12-01, for Linux (x86-64)."));

        brand.builds = Builds::of(
            &serde_json::json!({"nightly": build("abc1234"), "stable": build("\"><script>")}),
        );
        let html = overview(&e, &brand);
        assert!(html.contains(&format!("<a {nightly}")) && !html.contains("aria-disabled"));
        assert!(html.contains("<a class=\"main\" href=\"https://github.com/o/r/releases/tag/%22%3E%3Cscript%3E\">Stable"));
        assert!(!html.contains("<script>"));

        // The first page that a reader sees says how to start on this emulator.
        assert!(html.contains("What needs doing on emu?") && html.contains("my Console games"));
        assert!(!html.contains("what stops the most games on emu"));
        e.summary.tested = 1;
        assert!(overview(&e, &brand).contains("what stops the most games on emu"));
        assert!(html.contains("Part of emuforge"));
        assert!(html.contains(">GitHub</a>") && !html.contains(">Source</a>"));
    }

    #[test]
    fn a_card_says_how_many_games_were_tested() {
        let mut e = emulator();
        assert!(card(&e, &Brand::default()).contains("No results yet"));
        for (titles, tested, says) in
            [(1, 1, ">1 game tested<"), (9, 9, ">9 games tested<"), (9, 4, ">4 of 9 games tested<")]
        {
            (e.summary.titles, e.summary.tested) = (titles, tested);
            assert!(card(&e, &Brand::default()).contains(says), "{says}");
        }
    }

    #[test]
    fn a_card_cannot_have_markup_from_an_emulator() {
        let mut e = emulator();
        e.summary.emulator.system_name = "<script>".into();
        e.summary.emulator.about = "<img>".into();
        let html = card(&e, &Brand::default());
        assert!(html.contains("&lt;script&gt;") && html.contains("&lt;img&gt;"));
    }

    #[test]
    fn a_name_cannot_put_markup_in_a_page_or_an_address() {
        let e = emulator();
        for html in pages(&e, &Brand::default()) {
            assert!(!html.contains("<script>alert"));
        }
        assert!(list(&e, &Brand::default()).contains("a&quot; b"));
        assert_eq!(query("a b&c"), "a%20b%26c");
    }
}
