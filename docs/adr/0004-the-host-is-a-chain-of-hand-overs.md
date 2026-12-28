---
status: accepted
amends: 0002
---

# The host is a chain of hand-overs in the logs

The new design has one **host** at a time: only they skip, remove tracks and guests,
set the rules and end the party, and they can make someone else the host. The party
has to keep working when the first host goes home.

[ADR-0002](0002-the-party-is-a-fold-over-member-logs.md) said the roster would be an
input to the fold, taken from an access-control group (p2panda-auth). This replaces
that part. The fold now works the host out from the operations themselves:

- The member who started the party holds **host term 0**. The invite names them.
- A host hands over with one operation that names the next host. That member holds
  the next term. If a host wrote more than one hand-over for a term, the first in their
  own log counts.
- Every host action names the term it is done under. It counts only from the holder
  of that term, and only if it comes before their hand-over in their own log.

## Why

- **One line, no forks.** Each term has one holder and each holder has one log, so what
  hosts did is totally ordered: by term, then by position in the holder's log. "The
  latest rules" and "is this member removed" have one answer with no clock and no
  conflict rule. A group with several admins needs a rule for two admins removing each
  other at the same moment; one host at a time does not.
- **It is what the screens show.** "You're the host", "Make someone else host", "Mila
  made Noor the host".
- **Nothing to add.** No second library, no group state to sync next to the logs.

## What it costs

- **No co-hosts.** Two members cannot both run the party. If that is wanted later,
  this decision is the one to revisit.
- **A host who vanishes leaves the party without one.** The music carries on (the
  player lease is separate, see ADR-0002), but nobody can skip or end the party until
  that host comes back. A rule for claiming a host term that went quiet does not exist
  yet.
- **The party is not closed.** Anyone with the invite can join and write; removing a
  member only makes devices stop listening to them. That was already so.
- **A removed member's operations are ignored from the start**, including tracks that
  others voted on. What they did as a host still counts, or removing a former host
  would undo their hand-over.
