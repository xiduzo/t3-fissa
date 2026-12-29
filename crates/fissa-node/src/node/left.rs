//! Where this device's own log ended in a party it deleted.
//!
//! A device that leaves a party deletes every entry it holds of it, its own
//! too: see [`super::Node::forget`]. The other devices still hold this
//! device's log. If it joined the party again and wrote from the start,
//! there would be two entries at one place in its log. The others would
//! keep the old one and drop every new one.
//!
//! So the device keeps one line for the party: how far its own log went.
//! When it joins that party again it writes nothing until the log is back,
//! and goes on from its end.
//!
//! A line does not name the party. It holds a hash of the party's topic,
//! which only someone who has the invite can match, and nothing a member
//! said or added.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::io;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use p2panda_core::{Hash, SeqNum, Topic};

/// The last entry of a log: its place and its id.
pub(crate) type End = (SeqNum, Hash);

/// The ends of this device's own logs in the parties it deleted.
pub(crate) struct Left {
    /// `None` keeps the ends in memory.
    file: Option<PathBuf>,
    ends: Mutex<BTreeMap<Hash, End>>,
}

impl Left {
    /// Reads the ends the device kept. A line that does not read is left
    /// out: the file is this device's own, and a broken one is not worth
    /// failing the start for.
    pub(crate) fn open(file: Option<PathBuf>) -> Self {
        let ends = file
            .as_ref()
            .and_then(|file| std::fs::read_to_string(file).ok())
            .map(|text| text.lines().filter_map(read).collect())
            .unwrap_or_default();
        Self {
            file,
            ends: Mutex::new(ends),
        }
    }

    /// Where this device's own log ended in a party it deleted.
    pub(crate) fn of(&self, party: &Topic) -> Option<End> {
        self.ends().get(&name(party)).copied()
    }

    /// Keeps the end of this device's own log in a party. An end that is
    /// kept already stays when it is further on: then the log came back
    /// only in part before the party was deleted again.
    ///
    /// # Errors
    ///
    /// When the file cannot be written. The end is not kept then.
    pub(crate) fn keep(&self, party: &Topic, end: End) -> io::Result<()> {
        let mut ends = self.ends();
        let name = name(party);
        if ends.get(&name).is_some_and(|kept| kept.0 >= end.0) {
            return Ok(());
        }
        let mut next = ends.clone();
        next.insert(name, end);
        self.write(&next)?;
        *ends = next;
        Ok(())
    }

    /// Forgets the end of a log that is back in the store. Best effort: a
    /// line that stays is dropped at the next join of that party.
    pub(crate) fn drop_for(&self, party: &Topic) {
        let mut ends = self.ends();
        if ends.remove(&name(party)).is_some() {
            let _ = self.write(&ends);
        }
    }

    fn ends(&self) -> std::sync::MutexGuard<'_, BTreeMap<Hash, End>> {
        self.ends.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes the whole file, next to the old one first: a write that stops
    /// halfway leaves the old file.
    fn write(&self, ends: &BTreeMap<Hash, End>) -> io::Result<()> {
        let Some(file) = &self.file else {
            return Ok(());
        };
        let mut text = String::new();
        for (party, (seq, hash)) in ends {
            let _ = writeln!(text, "{} {seq} {}", party.to_hex(), hash.to_hex());
        }
        let draft = file.with_extension("left-new");
        std::fs::write(&draft, text)?;
        std::fs::rename(draft, file)
    }
}

/// What a party is called in the file.
fn name(party: &Topic) -> Hash {
    Hash::digest([b"fissa/left".as_slice(), party.as_bytes().as_slice()].concat())
}

/// One line of the file: the party's name, and the place and the id of the
/// last entry.
fn read(line: &str) -> Option<(Hash, End)> {
    let mut words = line.split(' ');
    let party = words.next()?.parse().ok()?;
    let seq = words.next()?.parse().ok()?;
    let hash = words.next()?.parse().ok()?;
    Some((party, (seq, hash)))
}
