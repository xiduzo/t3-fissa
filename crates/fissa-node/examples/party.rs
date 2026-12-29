//! A party from the command line: a second device for trying the app
//! against, with no phone and no Spotify.
//!
//! ```sh
//! cargo run --example party -- host "Mila's kitchen"
//! cargo run --example party -- join fissa1-…
//! cargo run --example party
//! ```
//!
//! With no arguments it joins nothing and lists the parties it hears on the
//! network, as the app's home screen does.
//!
//! Then type commands: `name <name>`, `add <id> <name>`, `up <id>`, `down
//! <id>`, `clear <id>`, `take <id>`, `join <number>` (a nearby party, by its
//! number in the list), `skip`, `host <number>` (hand over to a
//! member, by their number in the list), `remove <number>`, `end`, `quit`.
//! `know <node id> <ip:port>` tells it where another device is, as the app's
//! room finder does.
//! Points are spent with `boost <id>`, `cut <id>`, `duel <id>`, `shield <id>`
//! and `spot`, and `pick <id>` votes in the duel that is open. Nobody plays
//! from the command line, so a spend waits for a device that does.
//! The party is printed whenever it changes.
//!
//! `FISSA_MDNS=off` turns the node's own discovery off, so nothing finds it
//! but the app's room finder (ADR-0009). Announce it by hand with the id and
//! the port it prints:
//!
//! ```sh
//! dns-sd -R party _fissa._udp local <port> id=<id>
//! ```

use std::io::BufRead;
use std::sync::Arc;
use std::time::Duration;

use fissa_core::{Ending, TrackId, Vote};
use fissa_node::app::{App, AppError, Buy, DuelView, Settings};
use fissa_node::spotify::Track;

fn main() -> Result<(), AppError> {
    let mut args = std::env::args().skip(1);
    let mut settings = Settings::for_the_app(None);
    settings.mdns = std::env::var("FISSA_MDNS").as_deref() != Ok("off");
    let app = Arc::new(App::start(settings)?);
    match app.port() {
        Some(port) => println!("node: {} on UDP port {port}", app.me().to_hex()),
        None => println!("node: {}", app.me().to_hex()),
    }
    match (args.next().as_deref(), args.next()) {
        (Some("host"), name) => println!("invite: {}", app.host(name.as_deref())?),
        (Some("join"), Some(invite)) => app.join(&invite.parse()?)?,
        (None, _) => println!("listening for parties on this network"),
        _ => {
            eprintln!("usage: party | party host [name] | party join <invite>");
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
                    explicit: false,
                })
            }
            (Some("name"), Some(first)) => {
                let name = std::iter::once(first)
                    .chain(words)
                    .collect::<Vec<_>>()
                    .join(" ");
                app.set_profile(&name, None)
            }
            (Some("take"), Some(id)) => app.take_back(id),
            (Some("join"), Some(number)) => {
                heard(&app, number).and_then(|invite| app.join(&invite))
            }
            (Some("host"), Some(number)) => {
                numbered(&app, number).and_then(|id| app.hand_over(&id))
            }
            (Some("remove"), Some(number)) => numbered(&app, number).and_then(|id| app.remove(&id)),
            (Some("end"), None) => app.end(Some(Ending::Now)),
            (Some("up"), Some(id)) => app.vote(id, Vote::Up),
            (Some("down"), Some(id)) => app.vote(id, Vote::Down),
            (Some("clear"), Some(id)) => app.vote(id, Vote::Cleared),
            (Some("skip"), None) => app.skip(),
            (Some(command @ ("boost" | "cut" | "duel" | "shield" | "spot" | "pick")), id) => {
                market(&app, command, id)
            }
            (Some("know"), Some(id)) => {
                let (Ok(peer), Some(Ok(at))) = (id.parse(), words.next().map(str::parse)) else {
                    eprintln!("know <node id> <ip:port>");
                    continue;
                };
                app.know(peer, [at])
            }
            (Some("quit"), None) => break,
            _ => {
                eprintln!(
                    "name <name> | add <id> <name> | up <id> | down <id> | clear <id> | take <id> \
                     | skip | host <number> | remove <number> | end | boost <id> | cut <id> \
                     | duel <id> | shield <id> | spot | pick <id> | know <node id> <ip:port> \
                     | quit"
                );
                Ok(())
            }
        };
        if let Err(error) = done {
            eprintln!("refused: {error}");
        }
    }
    Ok(())
}

/// Spends points, or picks a track in the duel that is open.
fn market(app: &App, command: &str, id: Option<&str>) -> Result<(), AppError> {
    let what = match command {
        "boost" => Buy::Boost,
        "cut" => Buy::CutTheLine,
        "duel" => Buy::Duel,
        "shield" => Buy::Shield,
        "spot" => Buy::ExtraSpot,
        _ => {
            let open = app.view().duels.open.ok_or(AppError::DuelClosed)?;
            return app.duel_vote(&open.id, id.unwrap_or_default());
        }
    };
    app.spend(what, id)
}

fn show_duel(label: &str, duel: &DuelView) {
    println!(
        "   {label}: {} ({}) {}% against {} ({}) {}%{}",
        duel.a.track.name,
        duel.a.track.id,
        duel.a.percent,
        duel.b.track.name,
        duel.b.track.id,
        duel.b.percent,
        match &duel.winner {
            Some(winner) => format!(" · {winner} won"),
            None if duel.decided => " · no winner".to_owned(),
            None => String::new(),
        }
    );
}

/// The invite of a nearby party, by its number in the list that is printed.
fn heard(app: &App, number: &str) -> Result<fissa_node::app::Invite, AppError> {
    number
        .parse::<usize>()
        .ok()
        .and_then(|number| app.view().nearby.get(number.checked_sub(1)?).cloned())
        .ok_or(AppError::BadInvite)?
        .invite
        .parse()
}

/// The id of a member, by their number in the list that is printed.
fn numbered(app: &App, number: &str) -> Result<String, AppError> {
    number
        .parse::<usize>()
        .ok()
        .and_then(|number| app.view().members.get(number.checked_sub(1)?).cloned())
        .map(|person| person.id)
        .ok_or(AppError::NotAMember)
}

fn show(app: &App) {
    let view = app.view();
    if view.invite.is_none() {
        println!("-- {} nearby", view.nearby.len());
        for (number, party) in view.nearby.iter().enumerate() {
            let playing = party
                .now_playing
                .as_ref()
                .map_or(String::new(), |track| format!(" · playing {}", track.name));
            println!(
                "   {}. {} · hosted by {} · {} here{playing}\n      {}",
                number + 1,
                if party.name.is_empty() {
                    "a fissa"
                } else {
                    &party.name
                },
                if party.host_name.is_empty() {
                    "someone"
                } else {
                    &party.host_name
                },
                party.people,
                party.invite
            );
        }
        return;
    }
    println!(
        "-- {} · version {}, {} points{}",
        if view.name.is_empty() {
            "a fissa"
        } else {
            &view.name
        },
        view.version,
        view.points,
        if view.over { " · over" } else { "" }
    );
    for (number, person) in view.members.iter().enumerate() {
        println!(
            "   {}. {}{}{}{}",
            number + 1,
            if person.name.is_empty() {
                "someone"
            } else {
                &person.name
            },
            if person.is_host { " (host)" } else { "" },
            if person.is_me { " (me)" } else { "" },
            if person.here { "" } else { " (went home)" }
        );
    }
    if let Some(playing) = &view.now_playing {
        println!("   playing: {}", playing.track.name);
    }
    for waiting in &view.queue {
        println!(
            "   {:>3}  {}  ({}) by {}",
            waiting.score, waiting.track.name, waiting.track.id, waiting.added_by_name
        );
        if !waiting.tags.is_empty() {
            println!("        {:?}", waiting.tags);
        }
    }
    if let Some(duel) = &view.duels.open {
        show_duel("duel", duel);
    } else if let Some(coming) = &view.duels.coming {
        println!("   a duel in {} more tracks", coming.after_tracks);
    }
    if let Some(duel) = &view.duels.last {
        show_duel("last duel", duel);
    }
    for pending in &view.shop.pending {
        println!("   waiting for the player: {:?}", pending.what);
    }
    for spend in view.shop.spends.iter().take(3) {
        println!(
            "   {} spent {} points: {:?}",
            spend.by_name, spend.price, spend.what
        );
    }
}
