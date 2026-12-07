//! **Playing games for a report:** what a person does to play their own games on a build, with
//! their agent or without one, and what is sent of it. emuforge has one page of it (`/play/`), and
//! each emulator its own (`/emulators/<id>/play/`), which says the same with its commands.
//! The harness's playbook is `guides/playbooks/play.md`.

use std::fmt::Write as _;

use crate::{CLONE, esc};

/// An emulator, as these pages name it: its id and its console's name.
pub struct Named<'a> {
    pub id: &'a str,
    pub console: &'a str,
}

/// What the page says, for one emulator or for all of them (`others` lists their pages).
pub fn main(one: Option<&Named>, others: &[Named]) -> String {
    let (title, games, ask, id, command) = match one {
        Some(e) => (
            format!("Play {} games on {}, and say how they run", esc(e.console), esc(e.id)),
            format!("one of your own {} games on a build of {}", esc(e.console), esc(e.id)),
            format!(
                "where your {} games are, the first time, and then which one you want to play",
                esc(e.console)
            ),
            esc(e.id),
            format!("/play {}", esc(e.id)),
        ),
        None => (
            "Play games, and say how they run".to_owned(),
            "one of your own games on a build of one of our emulators".to_owned(),
            "which console you want to play, where its games are, the first time, and then which game"
                .to_owned(),
            "EMULATOR".to_owned(),
            "/play".to_owned(),
        ),
    };
    let mut html = format!(
        r#"<h1>{title}</h1>
<p class="lead">You play {games}, and your agent turns what you saw into a result that everyone can see. A person who plays a game goes further than any automatic test, and finds what it cannot.</p>
<div class="intro"><article>
<h2>How it goes</h2>
<ol>
<li>Your agent asks where your games are, once, and fetches the newest build: <b>Nightly</b>, or <b>Stable</b> when there is one. Their files are checked against the sums that were published with them.
<li>You name a game. Only games that the emulator's database has are played, and your files are only read.
<li>The game starts in a window. Play as long as you like, then close it.
<li>Say how far you got: no picture, a picture, the controls answer, in the game, or to its end. The app kept a record of the session, which has to back it up: a picture of more than one colour, and buttons that you held.
<li>Say what was wrong, if anything was. Your agent writes it up as an issue, and shows it to you before it is posted.
<li>When you are done, your agent shows you what will be sent, and sends it when you agree: a pull request to the emulator's database, which a maintainer merges. An owner's goes in at once.
</ol>
<h2>What is sent</h2>
<p>For each game: which release it was, by what is in it and not by its file's name, the build, how long it ran, when its first picture came, whether it kept running, and how far you said it got, under your GitHub name. No file, picture, save, state or log, and nothing else from your machine.</p>
<p>What a person played is shown on the game's page, and counts until a newer build is seen to break it: when the game no longer shows a picture, or no longer keeps running.</p>
<h2>If you want to fix it</h2>
<p>When something goes wrong, your agent asks whether you want to try to fix it. Most of the time you just go on to the next game. If you do, save a state just before it goes wrong (F2), and your agent works on the emulator's code, builds it on your machine, and starts the game from that state after each change. What your own build does is not sent: the fix goes to the emulator as a pull request, and the next build is played again.</p>
<h2>Without an agent</h2>
<p>The harness does all of it, so any agent will do, and none is needed:</p>
<pre class="run"><code>./harness library {id} FOLDER
./harness play {id} "part of a game's name"
./harness played {id} RUN in-game
./harness send {id}</code></pre>
</article>
<section class="box" id="start">
<h2>Start</h2>
{CLONE}<p>Then run:</p>
<pre class="run"><code>{command}</code></pre>
<p>Nothing else is needed: your agent asks {ask}, and the harness does the rest. It remembers where your games are, on your machine, so you are asked only once.</p>
<p class="dim">You need Linux on x86-64, a GitHub account (<code>gh auth login</code>), and games of your own. Nobody here asks for a game, a BIOS or a key, or says where to get one.</p>
</section></div>
"#
    );
    if !others.is_empty() {
        html.push_str("<h2>Each emulator</h2><ul>");
        for e in others {
            let _ = write!(
                html,
                "<li><a href=\"/emulators/{0}/play/\">{0}</a>: {1}</li>",
                esc(e.id),
                esc(e.console)
            );
        }
        html.push_str("</ul>");
    }
    html
}
