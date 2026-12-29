//! The phone's radio, as the node sees it.
//!
//! The node does not touch Bluetooth. The app's native side does: it
//! announces, it looks for other phones, it connects, and it carries bytes.
//! It decides nothing. The node tells it what to do in [`Command`]s that
//! the native side fetches, and the native side tells the node what
//! happened in [`RadioEvent`]s.
//!
//! A phone in a party announces a tag: eight bytes that name the party and
//! four that name the member, both hashes, so that neither reads back to
//! the invite or the key. A phone that sees the tag of its own party asks
//! for a connection, unless it reaches that member already. On the
//! connection the two run a link (see [`crate::link`]), and from there on
//! the link itself decides whether it stays.
//!
//! Both phones may ask at once. Then two links come up, and the link ends
//! one of them.

use std::collections::{BTreeMap, VecDeque};
use std::fmt::Write as _;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use p2panda_core::{Hash, Topic, VerifyingKey};
use serde::{Deserialize, Serialize};
use tokio::runtime::Runtime;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::locked;
use crate::link::{self, Limits, Link, Why};
use crate::node::Fissa;

/// What the tags are hashed with, so they are no hash of anything else.
const TAGGED_AS: &[u8] = b"fissa/radio/1";

/// How many bytes of a tag name the party. The rest names the member.
const PARTY: usize = 8;
const MEMBER: usize = 4;

/// How many commands wait for the native side. It fetches them as they
/// come: more than this means it stopped, and the oldest go.
const COMMANDS: usize = 64;

/// The longest name of a phone the node takes from the native side. A
/// system's own names are far shorter, and a command has to fit the buffer
/// the native side fetches it with.
const DEVICE_LENGTH: usize = 128;

/// How long the native side may take to open a connection it was asked
/// for, before the node asks again.
const OPENS_WITHIN: Duration = Duration::from_secs(30);

/// What the native side tells the node. It arrives as JSON with the kind
/// in `event`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase")]
pub enum RadioEvent {
    /// Whether Bluetooth can be used. The native side says `true` when the
    /// node starts, unless it knows better by then. It has not touched the
    /// radio at that point: the phone asks its owner for Bluetooth when the
    /// node first asks for the radio, and not at launch. When the radio
    /// then is off, refused or not there, `false` follows. `false` also
    /// comes when the app leaves the screen, and `true` when it is back.
    State { on: bool },
    /// Another phone announces this tag. `device` is whatever the phone's
    /// system calls the other phone: the node only hands it back.
    Seen { device: String, tag: String },
    /// A connection to another phone is open, and bytes can go both ways.
    /// The native side picks `link`, a number no other open connection
    /// has. `dialed` says whether this phone opened the connection.
    Opened {
        link: u64,
        device: String,
        dialed: bool,
    },
    /// The connection is gone. It comes once for every connection that
    /// was reported open, also when the node ended the link itself.
    Closed { link: u64 },
    /// A connection the node asked for could not be opened.
    Failed { device: String },
}

/// What the node asks of the native side. It leaves as JSON with the kind
/// in `do`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "do", rename_all = "camelCase")]
pub enum Command {
    /// Announce this tag, and take the connections other phones open.
    Advertise { tag: String },
    /// Look for phones whose tag starts with this, and report each one.
    Scan { party: String },
    /// Stop announcing and looking, and close every connection.
    Quiet,
    /// Open a connection to a phone that was seen.
    Open { device: String },
}

/// What came of asking a link for bytes to send.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pulled {
    /// This many bytes were written.
    Bytes(usize),
    /// The link has nothing to send right now.
    Nothing,
    /// The link is over: close the connection.
    Over,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    })
}

/// The part of a tag that every member of a party announces.
fn party_tag(party: &Topic) -> String {
    let named = Hash::digest([TAGGED_AS, party.as_bytes().as_slice()].concat());
    hex(&named.as_bytes()[..PARTY])
}

/// The part of a tag that is a member's own.
fn member_tag(party: &Topic, member: &VerifyingKey) -> String {
    let named = Hash::digest(
        [
            TAGGED_AS,
            party.as_bytes().as_slice(),
            member.as_bytes().as_slice(),
        ]
        .concat(),
    );
    hex(&named.as_bytes()[..MEMBER])
}

/// How long a phone is left alone after a link to it ended.
const fn rest(why: Why) -> Duration {
    match why {
        // The connection broke. The phone may still be in the room.
        Why::Closed | Why::Stalled | Why::Slow | Why::Other => Duration::from_secs(5),
        // There is another way to the member, or the phone has no room.
        Why::Duplicate | Why::OnNetwork | Why::Full | Why::Broken => Duration::from_secs(60),
        // Asking again changes nothing.
        Why::Version | Why::OtherParty | Why::Proof | Why::Removed => Duration::from_secs(600),
    }
}

/// Which phones the node asks a connection to, and which it leaves alone
/// for now.
#[derive(Default)]
struct Dials {
    /// The phones a connection was asked for, and when.
    opening: BTreeMap<String, Instant>,
    /// The phones that are left alone, and until when.
    resting: BTreeMap<String, Instant>,
}

impl Dials {
    /// Whether to ask for a connection to a phone that was seen. `open` is
    /// how many connections there are, and `most` how many there may be.
    fn wants(&mut self, device: &str, open: usize, most: usize, now: Instant) -> bool {
        self.opening
            .retain(|_, since| now.saturating_duration_since(*since) < OPENS_WITHIN);
        self.resting.retain(|_, until| *until > now);
        if self.opening.contains_key(device) || self.resting.contains_key(device) {
            return false;
        }
        if open + self.opening.len() >= most {
            return false;
        }
        self.opening.insert(device.to_owned(), now);
        true
    }

    fn opened(&mut self, device: &str) {
        self.opening.remove(device);
    }

    fn failed(&mut self, device: &str, now: Instant) {
        self.opening.remove(device);
        self.rests(device, Why::Closed, now);
    }

    fn rests(&mut self, device: &str, why: Why, now: Instant) {
        self.resting.insert(device.to_owned(), now + rest(why));
    }
}

/// The bytes a link has for the other phone.
struct Say {
    from: mpsc::Receiver<Vec<u8>>,
    /// What did not fit in the buffer the native side brought last time.
    rest: VecDeque<u8>,
}

/// One connection that the native side holds open.
struct Open {
    device: String,
    hear: mpsc::Sender<Vec<u8>>,
    say: Arc<Mutex<Say>>,
    link: Link,
    /// Waits for the link to end, to note how.
    watcher: JoinHandle<()>,
}

#[derive(Default)]
struct State {
    on: bool,
    /// The party the radio works for.
    party: Option<Topic>,
    open: BTreeMap<u64, Open>,
    dials: Dials,
}

impl State {
    fn close_all(&mut self) {
        for (_, open) in std::mem::take(&mut self.open) {
            open.link.close();
            open.watcher.abort();
        }
        self.dials = Dials::default();
    }
}

#[derive(Default)]
struct Commands {
    waiting: Mutex<VecDeque<Command>>,
    came: Condvar,
}

impl Commands {
    fn push(&self, command: Command) {
        let mut waiting = locked(&self.waiting);
        if waiting.len() == COMMANDS {
            waiting.pop_front();
        }
        waiting.push_back(command);
        drop(waiting);
        self.came.notify_one();
    }
}

pub(super) struct Radio {
    me: VerifyingKey,
    limits: Limits,
    state: Arc<Mutex<State>>,
    commands: Commands,
}

impl Radio {
    pub(super) fn new(me: VerifyingKey, limits: Limits) -> Self {
        Self {
            me,
            limits,
            state: Arc::default(),
            commands: Commands::default(),
        }
    }

    /// Asks the native side to announce and look for the party, if there is
    /// one and the radio can be used.
    fn work(&self, state: &State) {
        let (true, Some(party)) = (state.on, &state.party) else {
            return;
        };
        let party_tag = party_tag(party);
        self.commands.push(Command::Advertise {
            tag: format!("{party_tag}{}", member_tag(party, &self.me)),
        });
        self.commands.push(Command::Scan { party: party_tag });
    }

    /// The device is in this party now, or in none.
    pub(super) fn work_for(&self, party: Option<Topic>) {
        let mut state = locked(&self.state);
        // The links were the old party's, also when it is joined again.
        state.close_all();
        if state.party == party {
            return;
        }
        if state.on && state.party.is_some() {
            self.commands.push(Command::Quiet);
        }
        state.party = party;
        self.work(&state);
    }

    pub(super) fn turned(&self, on: bool) {
        let mut state = locked(&self.state);
        if state.on == on {
            return;
        }
        state.on = on;
        if !on {
            // The connections went with the radio.
            state.close_all();
        }
        self.work(&state);
    }

    /// Asks for a connection to a phone that announces the party, unless
    /// the member it names is reached already.
    pub(super) fn seen(&self, fissa: &Fissa, device: &str, tag: &str) {
        if device.len() > DEVICE_LENGTH {
            return;
        }
        let mut state = locked(&self.state);
        let (true, Some(party)) = (state.on, state.party) else {
            return;
        };
        let Some(member) = tag.strip_prefix(&party_tag(&party)) else {
            return;
        };
        if member == member_tag(&party, &self.me) {
            return;
        }
        let named = |key: &VerifyingKey| member_tag(&party, key) == member;
        if fissa.linked().iter().any(named) {
            return;
        }
        let on_network = fissa
            .party()
            .members
            .iter()
            .any(|known| named(&known.key) && fissa.on_network(&known.key));
        if on_network || state.open.values().any(|open| open.device == device) {
            return;
        }
        let open = state.open.len();
        if state
            .dials
            .wants(device, open, self.limits.most, Instant::now())
        {
            self.commands.push(Command::Open {
                device: device.to_owned(),
            });
        }
    }

    /// A connection is open: the party runs a link on it.
    pub(super) fn opened(
        &self,
        runtime: &Runtime,
        fissa: &Fissa,
        id: u64,
        device: String,
        dialed: bool,
    ) {
        let (bytes, radio) = link::line();
        let side = if dialed {
            link::Side::Dialed
        } else {
            link::Side::Answered
        };
        // The link's task starts on the node's runtime.
        let within = runtime.enter();
        let link = fissa.link(bytes, side);
        let watcher = tokio::spawn({
            let mut link = link.clone();
            let state = Arc::clone(&self.state);
            let device = device.clone();
            async move {
                let ended = link.ended().await;
                locked(&state)
                    .dials
                    .rests(&device, ended.why, Instant::now());
            }
        });
        drop(within);

        let (hear, from) = radio.split();
        let say = Arc::new(Mutex::new(Say {
            from,
            rest: VecDeque::new(),
        }));
        let mut state = locked(&self.state);
        state.dials.opened(&device);
        let open = Open {
            device,
            hear,
            say,
            link,
            watcher,
        };
        // The native side gives each connection a number of its own. One it
        // uses twice means the first connection is gone.
        if let Some(before) = state.open.insert(id, open) {
            before.link.close();
        }
    }

    /// The connection is gone. The link ends when it has read what came
    /// before, and its watcher notes how.
    pub(super) fn closed(&self, id: u64) {
        drop(locked(&self.state).open.remove(&id));
    }

    pub(super) fn failed(&self, device: &str) {
        locked(&self.state).dials.failed(device, Instant::now());
    }

    /// Where the bytes that arrived on a connection go.
    pub(super) fn hears(&self, id: u64) -> Option<mpsc::Sender<Vec<u8>>> {
        let state = locked(&self.state);
        state.open.get(&id).map(|open| open.hear.clone())
    }

    /// Writes the next bytes a link has for the other phone into `into`,
    /// and waits up to `wait` for some.
    pub(super) fn next(
        &self,
        runtime: &Runtime,
        id: u64,
        into: &mut [u8],
        wait: Duration,
    ) -> Pulled {
        let say = locked(&self.state)
            .open
            .get(&id)
            .map(|open| Arc::clone(&open.say));
        let Some(say) = say else {
            return Pulled::Over;
        };
        if into.is_empty() {
            return Pulled::Nothing;
        }
        // Held while waiting: one thread at a time fetches a link's bytes.
        let mut say = locked(&say);
        if say.rest.is_empty() {
            // The timer needs the runtime, so it is made inside.
            let next =
                runtime.block_on(async { tokio::time::timeout(wait, say.from.recv()).await });
            match next {
                Ok(Some(bytes)) => say.rest = bytes.into(),
                Ok(None) => return Pulled::Over,
                Err(_) => return Pulled::Nothing,
            }
        }
        let count = into.len().min(say.rest.len());
        for (slot, byte) in into.iter_mut().zip(say.rest.drain(..count)) {
            *slot = byte;
        }
        Pulled::Bytes(count)
    }

    /// The next thing the native side is asked to do. Waits up to `wait`
    /// for one.
    pub(super) fn next_command(&self, wait: Duration) -> Option<Command> {
        let waiting = locked(&self.commands.waiting);
        let (mut waiting, _) = self
            .commands
            .came
            .wait_timeout_while(waiting, wait, |waiting| waiting.is_empty())
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        waiting.pop_front()
    }
}

#[cfg(test)]
pub(super) mod tests;
