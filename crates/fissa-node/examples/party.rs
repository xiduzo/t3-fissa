//! A party from the command line: a second device for trying the app
//! against, with no phone and no Spotify.
//!
//! ```sh
//! cargo run --example party -- host
//! cargo run --example party -- join fissa1-…
//! ```
//!
//! Then type commands: `add <id> <name>`, `up <id>`, `down <id>`, `clear
//! <id>`, `skip`, `quit`. The party is printed whenever it changes.

use std::io::BufRead;
use std::sync::Arc;
use std::time::Duration;

use fissa_core::{TrackId, Vote};
use fissa_node::app::{App, AppError, Settings};
use fissa_node::spotify::Track;

fn main() -> Result<(), AppError> {
    let mut args = std::env::args().skip(1);
    let app = Arc::new(App::start(Settings::for_the_app(None))?);
    match (args.next().as_deref(), args.next()) {
        (Some("host"), None) => println!("invite: {}", app.host()?),
        (Some("join"), Some(invite)) => app.join(&invite.parse()?)?,
        _ => {
            eprintln!("usage: party host | party join <invite>");
            return Ok(());
        }
    }

    let watching = Arc::clone(&app);
    std::thread::spawn(move || {
        let mut seen = None;
        loop {
            let version = watching.version();
            if seen != Some(version) {
                seen = Some(version);
                show(&watching);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    });

    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let mut words = line.split_whitespace();
        let done = match (words.next(), words.next()) {
            (Some("add"), Some(id)) => {
                let name = words.collect::<Vec<_>>().join(" ");
                app.add(Track {
                    id: TrackId(id.to_owned()),
                    name: if name.is_empty() { id.to_owned() } else { name },
                    artists: vec!["Command Line".to_owned()],
                    duration_ms: 180_000,
                    images: Vec::new(),
                })
            }
            (Some("up"), Some(id)) => app.vote(id, Vote::Up),
            (Some("down"), Some(id)) => app.vote(id, Vote::Down),
            (Some("clear"), Some(id)) => app.vote(id, Vote::Cleared),
            (Some("skip"), None) => app.skip(),
            (Some("quit"), None) => break,
            _ => {
                eprintln!("add <id> <name> | up <id> | down <id> | clear <id> | skip | quit");
                Ok(())
            }
        };
        if let Err(error) = done {
            eprintln!("refused: {error}");
        }
    }
    Ok(())
}

fn show(app: &App) {
    let view = app.view();
    println!("-- version {}, {} points", view.version, view.points);
    if let Some(playing) = &view.now_playing {
        println!("   playing: {}", playing.track.name);
    }
    for waiting in &view.queue {
        println!(
            "   {:>3}  {}  ({})",
            waiting.score, waiting.track.name, waiting.track.id
        );
    }
}
