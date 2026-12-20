//! An emulator's documentation: a section of its site, made from the
//! Markdown in its repository (`tools/docs.sh`, and forge's `forge-docs`).

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use forge_docs::{Book, Item, Source};
use forge_lab::api::Summary;

use crate::frontend;
use crate::{Brand, Page, Script, esc};

/// An emulator's documentation, and the commit it is from.
pub struct Docs {
    book: Book,
    commit: String,
}

/// Where an emulator's documentation is.
pub fn base(id: &str) -> String {
    format!("/emulators/{id}/docs/")
}

/// A page of documentation, for the section that it is in.
pub struct Inner<'a> {
    pub here: &'a str,
    pub title: &'a str,
    pub main: &'a str,
}

impl Docs {
    /// What was fetched to `dir` for an emulator, if it has any. What is
    /// wrong with it is said, and does not stop the site.
    pub fn of(id: &str, repository: &str, dir: &Path) -> Option<Self> {
        Self::of_at(id, &base(id), repository, dir)
    }

    /// Loads documentation from `dir/<dir_name>/docs` for any section rooted at `base_url`.
    pub fn of_at(dir_name: &str, base_url: &str, repository: &str, dir: &Path) -> Option<Self> {
        let commit = fs::read_to_string(dir.join(dir_name).join("commit")).ok()?.trim().to_owned();
        let source = Source { base: base_url, repository, commit: &commit };
        match Book::load(&dir.join(dir_name).join("docs"), &source) {
            Ok(book) => {
                // As a quoted string, which is always one line.
                // Only an emulator has a page that its overview.md is for.
                book.problems
                    .iter()
                    .filter(|line| dir_name != "_server" || !line.starts_with("docs/overview.md"))
                    .for_each(|line| eprintln!("{dir_name}: {line:?}"));
                Some(Self { book, commit })
            }
            Err(why) => {
                eprintln!("{dir_name}: no documentation: {why:?}");
                None
            }
        }
    }

    /// What its own page says.
    pub const fn overview(&self) -> Option<&forge_docs::Page> {
        self.book.overview.as_ref()
    }

    /// Writes what is not a page: the pictures, and what the search looks in.
    pub fn write(&self, id: &str, from: &Path, out: &Path) -> Result<(), String> {
        self.write_at(id, &base(id), from, out)
    }

    /// Writes pictures and `search.json` for a docs book rooted at `base_url`.
    pub fn write_at(
        &self,
        dir_name: &str,
        base_url: &str,
        from: &Path,
        out: &Path,
    ) -> Result<(), String> {
        let to = out.join(base_url.trim_start_matches('/'));
        for picture in &self.book.pictures {
            let file = to.join(picture);
            file.parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::copy(from.join(dir_name).join("docs").join(picture), &file))
                .map_err(|e| format!("{}: {e}", file.display()))?;
        }
        let file = to.join("search.json");
        fs::create_dir_all(&to)
            .and_then(|()| fs::write(&file, self.index_at(base_url)))
            .map_err(|e| format!("{}: {e}", file.display()))
    }

    /// Every heading, with its text.
    fn index_at(&self, base_url: &str) -> String {
        let all: Vec<_> = self
            .book
            .pages
            .iter()
            .flat_map(|page| page.sections.iter().map(move |s| (page, s)))
            .map(|(page, s)| {
                serde_json::json!({
                    "page": page.title, "title": s.title, "text": s.text,
                    "url": format!("{base_url}{}#{}", page.path, s.id),
                })
            })
            .collect();
        serde_json::Value::from(all).to_string()
    }

    /// Renders the shared docs sidebar, search container, article, prev/next, and edit footer.
    fn render_main(&self, base_url: &str, source_esc: &str, n: usize) -> String {
        let pages = &self.book.pages;
        let page = &pages[n];
        let mut turn = String::new();
        for (rel, name, other) in [
            ("prev", "Previous", n.checked_sub(1).and_then(|i| pages.get(i))),
            ("next", "Next", pages.get(n + 1)),
        ] {
            if let Some(other) = other {
                let _ = write!(
                    turn,
                    "<a class=\"{rel}\" rel=\"{rel}\" href=\"{base_url}{}\"><small>{name}</small>{}</a>",
                    esc(&other.path),
                    esc(&other.title)
                );
            }
        }
        let commit = esc(&self.commit);
        format!(
            "<div class=\"docs\"><aside><div id=\"find\" data-index=\"{base_url}search.json\" hidden><input id=\"q\" type=\"search\" placeholder=\"Search\" aria-label=\"Search the documentation\" autocomplete=\"off\"><p id=\"count\" class=\"dim\" role=\"status\"></p></div>\
             <details><summary>Contents</summary><nav aria-label=\"Documentation\">{}</nav></details></aside>\
             <div><ul id=\"hits\" hidden></ul><div id=\"article\"><article>{}</article><nav class=\"turn\" aria-label=\"Previous and next page\">{turn}</nav>\
             <p class=\"dim\">From commit <a href=\"https://github.com/{source_esc}/commit/{commit}\"><code>{commit}</code></a>. <a href=\"https://github.com/{source_esc}/edit/main/docs/{}\">Edit this page</a></p></div></div></div>",
            self.contents(base_url, n),
            page.html,
            esc(&page.file),
        )
    }

    /// Its pages: where each one is, and its HTML.
    pub fn pages(&self, e: &Summary, brand: &Brand) -> Vec<(String, String)> {
        let emulator = &e.emulator;
        let (base, source) = (base(&emulator.id), esc(&emulator.source));
        let mut all = Vec::new();
        for (n, page) in self.book.pages.iter().enumerate() {
            let here = format!("{base}{}", page.path);
            let main = self.render_main(&base, &source, n);
            let title = if n == 0 {
                format!("{} documentation", emulator.id)
            } else {
                format!("{} | {} documentation", page.title, emulator.id)
            };
            let html =
                Page { e, brand, here: &here, title: &title, about: "", script: Script::Docs }
                    .html(&main);
            all.push((here.trim_start_matches('/').to_owned(), html));
        }
        all
    }

    /// Renders `/frontend/docs/**` pages inside the shared frontend shell.
    pub fn frontend_pages(&self, repository: &str, has_showcase: bool) -> Vec<(String, String)> {
        self.pages_at(frontend::DOCS_BASE, repository, "emuforge app documentation", |page| {
            frontend::FrontendPage {
                here: page.here,
                title: page.title,
                about: "User guide, architecture, and forge-c integration reference for the emuforge app.",
                script: Script::Docs,
                source: repository,
                has_showcase,
                has_docs: true,
            }
            .html(page.main)
        })
    }

    /// Every page in a section of the site that is at `base`, as `html` puts the section around it.
    pub fn pages_at(
        &self,
        base: &str,
        repository: &str,
        name: &str,
        html: impl Fn(&Inner<'_>) -> String,
    ) -> Vec<(String, String)> {
        let source_esc = esc(repository);
        let mut all = Vec::new();
        for (n, page) in self.book.pages.iter().enumerate() {
            let here = format!("{base}{}", page.path);
            let main = self.render_main(base, &source_esc, n);
            let title = if n == 0 { name.to_owned() } else { format!("{} | {name}", page.title) };
            let html = html(&Inner { here: &here, title: &title, main: &main });
            all.push((here.trim_start_matches('/').to_owned(), html));
        }
        all
    }

    /// The links to every page. `here` is the current one.
    fn contents(&self, base: &str, here: usize) -> String {
        let mut html = String::new();
        let mut open = false;
        for item in &self.book.contents {
            match item {
                Item::Part(name) => {
                    html.push_str(if open { "</ul>" } else { "" });
                    open = false;
                    let _ = write!(html, "<h2>{}</h2>", esc(name));
                }
                Item::Page { index, depth } => {
                    html.push_str(if open { "" } else { "<ul>" });
                    open = true;
                    let page = &self.book.pages[*index];
                    let current = if *index == here { " aria-current=\"page\"" } else { "" };
                    let under = if *depth > 0 { " class=\"under\"" } else { "" };
                    let _ = write!(
                        html,
                        "<li{under}><a href=\"{base}{}\"{current}>{}</a>",
                        esc(&page.path),
                        esc(&page.title)
                    );
                }
            }
        }
        html + if open { "</ul>" } else { "" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_documentation_is_a_section_of_the_emulators_site() {
        let dir = std::env::temp_dir().join(format!("site-docs-{}", std::process::id()));
        let docs = dir.join("emu/docs");
        fs::create_dir_all(docs.join("hw")).unwrap();
        for (file, text) in [
            ("docs/SUMMARY.md", "[emu](README.md)\n\n# A & B\n\n- [<b>CPU](hw/cpu.md)\n"),
            ("docs/README.md", "# emu\n\n[CPU](hw/cpu.md) ![x](a.png)"),
            ("docs/hw/cpu.md", "# CPU\n\nwords\n\n<script>alert(1)</script>"),
            ("docs/a.png", "png"),
            ("docs/overview.md", "# One & all\n\n[status](hw/cpu.md) <script>"),
            ("commit", "0123456789ab\n"),
        ] {
            fs::write(dir.join("emu").join(file), text).unwrap();
        }
        let e = crate::tests::emulator();
        assert!(Docs::of("other", "o/r", &dir).is_none());
        let made = Docs::of("emu", "o/r", &dir).unwrap();
        made.write("emu", &dir, &dir.join("out")).unwrap();
        let brand = Brand { docs: Some(made), ..Brand::default() };
        let pages = brand.docs.as_ref().unwrap().pages(&e, &brand);
        let fe = crate::builds::FrontendBuilds::default();
        let first = crate::overview(&e, &brand, &fe);
        let out = dir.join("out/emulators/emu/docs");
        let index = fs::read_to_string(out.join("search.json")).unwrap();
        let picture = out.join("a.png").is_file();
        fs::remove_dir_all(&dir).unwrap();

        assert!(picture);
        assert!(first.contains("<h1>One &amp; all</h1>") && !first.contains("<script>"));
        assert!(first.contains("<a href=\"/emulators/emu/docs/hw/cpu/\">status</a>"));
        assert!(index.contains("\"url\":\"/emulators/emu/docs/hw/cpu/#cpu\""));
        let paths: Vec<_> = pages.iter().map(|(path, _)| &**path).collect();
        assert_eq!(paths, ["emulators/emu/docs/", "emulators/emu/docs/hw/cpu/"]);
        for (_, html) in &pages {
            assert_eq!(
                crate::tests::header(html),
                crate::tests::header(&crate::overview(&e, &brand, &fe))
            );
            assert!(html.contains("<a href=\"/emulators/emu/docs/\" aria-current="));
            assert!(html.contains("<h2>A &amp; B</h2>"));
            assert!(html.contains("connect-src 'self'"));
            assert!(html.contains("o/r/commit/0123456789ab"));
            assert!(!html.contains("<script>") && !html.contains("<b>CPU"));
        }
        assert!(pages[0].1.contains("rel=\"next\" href=\"/emulators/emu/docs/hw/cpu/\""));
        assert!(pages[1].1.contains("o/r/edit/main/docs/hw/cpu.md"));
    }

    #[test]
    fn frontend_docs_render_under_frontend_docs_with_search_and_subnav() {
        let dir = std::env::temp_dir().join(format!("site-fe-docs-{}", std::process::id()));
        let docs = dir.join("_frontend/docs");
        fs::create_dir_all(&docs).unwrap();
        for (file, text) in [
            ("docs/SUMMARY.md", "[emuforge app](README.md)\n\n# Guide\n\n- [Using](using.md)\n"),
            ("docs/README.md", "# emuforge app\n\n[Using](using.md)"),
            ("docs/using.md", "# Using\n\nPoint at your ROM folder."),
            ("commit", "abcdef123456\n"),
        ] {
            fs::write(dir.join("_frontend").join(file), text).unwrap();
        }
        let made = crate::frontend::load_docs(&dir, "emuforge/frontend").unwrap();
        made.write_at("_frontend", "/frontend/docs/", &dir, &dir.join("out")).unwrap();
        let pages = made.frontend_pages("emuforge/frontend", true);
        let index = fs::read_to_string(dir.join("out/frontend/docs/search.json")).unwrap();
        let _ = fs::remove_dir_all(&dir);

        let paths: Vec<_> = pages.iter().map(|(path, _)| &**path).collect();
        assert_eq!(paths, ["frontend/docs/", "frontend/docs/using/"]);
        assert!(index.contains("\"url\":\"/frontend/docs/using/#using\""));
        assert!(pages[0].1.contains("href=\"/frontend/themes/\""));
        assert!(pages[0].1.contains("href=\"/frontend/docs/\" aria-current=\"page\""));
        assert!(pages[1].1.contains("href=\"/frontend/docs/\" aria-current=\"true\""));
        assert!(pages[1].1.contains("emuforge/frontend/edit/main/docs/using.md"));
        assert!(pages[1].1.contains("data-index=\"/frontend/docs/search.json\""));
    }
}
