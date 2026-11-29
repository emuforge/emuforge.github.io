//! Makes emuforge.org from the hub's `site.json`: `site SITE.JSON OUT`.
//!
//! OUT may already have the emulators' logos (`tools/logos.sh`).
//!
//! Every page is a file that works without scripts; the search and the
//! filters of a list need one. Names can come from strangers, so all text
//! is escaped, and no page allows a script but the site's own.
#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use forge_lab::api::{Detail, Entry, Everything};
use forge_lab::report::{Outcome, Stage};

/// What a title's state is called, the best first: the class, the name and
/// what it means.
const STATES: [(&str, &str, &str); 7] = [
    ("in-game", "In game", "It got to its game and answered the controls."),
    ("responds", "Responds", "It answers the controls. That can be in a menu."),
    (
        "starts",
        "Starts",
        "It showed a picture and was still running at the end of an automatic test. The test cannot tell how well it plays.",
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
    let [from, out] = &args[..] else {
        eprintln!("usage: site SITE.JSON OUT");
        return ExitCode::from(2);
    };
    let read = fs::read_to_string(from).map_err(|e| format!("{from}: {e}"));
    let made = read
        .and_then(|text| serde_json::from_str(&text).map_err(|e| format!("{from}: {e}")))
        .and_then(|all: Vec<Everything>| build(&all, Path::new(out)));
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

fn build(all: &[Everything], out: &Path) -> Result<usize, String> {
    let logos: BTreeSet<&str> = all
        .iter()
        .map(|e| e.summary.emulator.id.as_str())
        .filter(|id| out.join(format!("logos/{id}.png")).is_file())
        .collect();
    let mut pages = vec![(String::new(), home(all, &logos))];
    for e in all {
        let base = format!("emulators/{}/", e.summary.emulator.id);
        pages.push((base.clone(), overview(e, &logos)));
        pages.push((format!("{base}compatibility/"), list(e)));
        pages.push((format!("{base}compatibility/problems/"), problems(e)));
        for title in &e.titles {
            let id = &title.entry.id;
            pages.push((format!("{base}compatibility/{id}/"), detail(e, title)));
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
        false,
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

/// A page. `about` describes it to search engines; `script` is whether it
/// has a list to search.
fn page(title: &str, about: &str, main: &str, script: bool) -> String {
    let title =
        if title == "emuforge" { title.to_owned() } else { format!("{} | emuforge", esc(title)) };
    let about = if about.is_empty() {
        String::new()
    } else {
        format!("<meta name=\"description\" content=\"{}\">\n", esc(about))
    };
    let script = if script { "<script src=\"/assets/search.js\" defer></script>\n" } else { "" };
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src 'self'; style-src 'self'; script-src 'self'; base-uri 'none'; form-action 'none'\">\n\
         <title>{title}</title>\n{about}<link rel=\"icon\" href=\"/assets/emuforge-icon.svg\" type=\"image/svg+xml\">\n<link rel=\"icon\" href=\"/assets/emuforge-icon-32.png\" sizes=\"32x32\">\n<link rel=\"stylesheet\" href=\"/assets/site.css\">\n{script}\
         <header class=\"w top\"><a href=\"/\"><picture><source srcset=\"/assets/emuforge-text.svg\" media=\"(prefers-color-scheme: dark)\"><img src=\"/assets/emuforge-text-light.svg\" alt=\"emuforge\" width=\"160\" height=\"40\"></picture></a>\
         <nav aria-label=\"Site\"><a href=\"/\">Emulators</a><a href=\"https://github.com/emuforge\">GitHub</a><a href=\"/hub/api/v1/emulators.json\">API</a></nav></header>\n\
         <main class=\"w\">{main}</main>\n<footer><div class=\"w\">Results come from people who run the games on their own machines. The pictures show the games as emulated and belong to the games' owners.</div></footer>\n</html>\n"
    )
}

/// The index in [`STATES`] of a title's state.
fn state(e: &Entry) -> usize {
    let class = match (e.stage, e.outcome) {
        (None, _) => "untested",
        _ if e.broke => "broke",
        (Some(Stage::Nothing), _) => "none",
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

/// The links between an emulator's pages. `here` is the current one.
fn sub(e: &Everything, here: &str) -> String {
    let emulator = &e.summary.emulator;
    let base = format!("/emulators/{}/", emulator.id);
    let mut html = String::from("<nav class=\"sub\" aria-label=\"Emulator\">");
    for (name, to) in [
        (emulator.id.as_str(), base.clone()),
        ("Compatibility", format!("{base}compatibility/")),
        ("Problems", format!("{base}compatibility/problems/")),
        ("Documentation", emulator.docs.clone()),
        ("Source", format!("https://github.com/{}", emulator.source)),
    ] {
        let current = if to == here { " aria-current=\"page\"" } else { "" };
        let _ = write!(html, "<a href=\"{}\"{current}>{}</a>", esc(&to), esc(name));
    }
    html + "</nav>"
}

/// An emulator's logo, or its name when it has none.
fn logo(id: &str, logos: &BTreeSet<&str>) -> String {
    let name = esc(id);
    if logos.contains(id) {
        format!("<img class=\"logo\" src=\"/logos/{name}.png\" alt=\"{name}\">")
    } else {
        name
    }
}

fn home(all: &[Everything], logos: &BTreeSet<&str>) -> String {
    let mut main = String::from(
        "<h1>Emulators built and maintained with agents</h1><p>People and their AI agents work on these emulators together. The goals are games that run well on modest hardware, and updates that do not break them. Each emulator keeps a public record of what its games do.</p>",
    );
    for e in all {
        let s = &e.summary;
        let _ = write!(
            main,
            "<section class=\"box\"><h2><a href=\"/emulators/{id}/\">{logo}</a> <span class=\"dim\">{}</span></h2><p>{}</p><p><a href=\"/emulators/{id}/compatibility/\">{} games</a>, {} tested</p></section>",
            esc(&s.emulator.system_name),
            esc(&s.emulator.about),
            s.titles,
            s.tested,
            id = esc(&s.emulator.id),
            logo = logo(&s.emulator.id, logos),
        );
    }
    main.push_str("<h2>Add an emulator</h2><p>Every emulator here uses the same formats, tests and workflows. <a href=\"https://github.com/emuforge/forge#adding-an-emulator\">How to add one</a>.</p>");
    page(
        "emuforge",
        "Emulators built and maintained by people with AI agents, with a public record of what their games do.",
        &main,
        false,
    )
}

fn overview(e: &Everything, logos: &BTreeSet<&str>) -> String {
    let s = &e.summary;
    let id = esc(&s.emulator.id);
    let mut main = sub(e, &format!("/emulators/{}/", s.emulator.id));
    let _ = write!(
        main,
        "<h1>{}</h1><p>{}</p><p><a href=\"https://github.com/{source}/releases\">Download a build</a> or <a href=\"{}\">read the documentation</a>.</p><h2>Compatibility</h2>",
        logo(&s.emulator.id, logos),
        esc(&s.emulator.about),
        esc(&s.emulator.docs),
        source = esc(&s.emulator.source),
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
    let _ = write!(
        main,
        "<p><a href=\"/emulators/{id}/compatibility/\">Find a game</a> or see <a href=\"/emulators/{id}/compatibility/problems/\">what stops games</a>.</p>"
    );
    page(&s.emulator.id, &s.emulator.about, &main, false)
}

fn list(e: &Everything) -> String {
    let s = &e.summary;
    let base = format!("/emulators/{}/compatibility/", s.emulator.id);
    let mut main = sub(e, &base);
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
    let about = format!(
        "Which {} games run on {}, with pictures and test results.",
        s.emulator.system_name, s.emulator.id
    );
    page(&format!("{} compatibility", s.emulator.id), &about, &main, true)
}

fn problems(e: &Everything) -> String {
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
    let mut main = sub(e, &format!("{base}problems/"));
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
    page(&format!("What stops games on {}", e.summary.emulator.id), "", &main, false)
}

/// An outcome's name, as a key to group by.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Outcome2(&'static str);

fn detail(e: &Everything, title: &Detail) -> String {
    let t = &title.entry;
    let emulator = &e.summary.emulator;
    let name = esc(&t.name);
    let (class, label, about) = STATES[state(t)];
    let mut main = sub(e, "");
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
            let _ = write!(
                main,
                "<tr><td>{}<td><a href=\"https://github.com/{}/commit/{commit}\"><code>{commit}</code></a><td>{by}<td>{}<small>{picture}, ran for {:.0} s</small><td>{}<small>{} {}, {}</small></tr>",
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
    page(&format!("{} on {}", t.name, emulator.id), &about, &main, false)
}

#[cfg(test)]
mod tests {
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
        let broke = Entry { broke: true, ..entry(Some(Stage::InGame), running) };
        assert_eq!(name(&broke), "broke");
    }

    #[test]
    fn an_emulator_without_a_logo_has_its_name() {
        assert_eq!(logo("emu", &BTreeSet::new()), "emu");
        assert!(logo("emu", &BTreeSet::from(["emu"])).contains("alt=\"emu\""));
    }

    #[test]
    fn a_name_cannot_put_markup_in_a_page_or_an_address() {
        let text = serde_json::json!([{
            "summary": {
                "emulator": {"schema": 1, "id": "emu", "system": "console", "system_name": "Console",
                    "about": "About.", "source": "o/r", "docs": "/emu/", "media": "/m/"},
                "titles": 1, "tested": 0, "lasted": 0, "broke": 0, "batches": 0,
                "updated": null, "commit": null
            },
            "titles": [{"entry": entry(None, None), "pictures": [], "results": []}]
        }]);
        let all: Vec<Everything> = serde_json::from_value(text).unwrap();
        for html in [list(&all[0]), detail(&all[0], &all[0].titles[0]), problems(&all[0])] {
            assert!(!html.contains("<script>alert"));
        }
        assert!(list(&all[0]).contains("a&quot; b"));
        assert_eq!(query("a b&c"), "a%20b%26c");
    }
}
