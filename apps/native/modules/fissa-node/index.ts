// The app's side of the door into the Fissa node (crates/fissa-mobile).
// Every operation is a name and a JSON request, answered with JSON. What
// changes is pushed: see `onView` and `onGlance`.

import { type EventSubscription, NativeModule, requireNativeModule } from "expo";

/** Must equal `ABI_VERSION` in crates/fissa-mobile/src/lib.rs. */
const ABI_VERSION = 2;

type Pushed = {
  view: (event: { json: string }) => void;
  glance: (event: { json: string }) => void;
};

declare class Native extends NativeModule<Pushed> {
  abiVersion(): number;
  call(op: string, request: string | null): Promise<string>;
  callSync(op: string, request: string | null): string;
  /**
   * Announces this device to the network with the platform's own discovery
   * (Bonjour, NSD) and tells the node of every other device it finds.
   * Absent in a build whose native module is older.
   */
  findRoom?(id: string, port: number): void;
  /** Stops what `findRoom` started. */
  leaveRoom?(): void;
}

export type Vote = "up" | "down" | "cleared";

export interface Track {
  id: string;
  name: string;
  artists: string[];
  image: string | null;
  durationMs: number;
  /** Spotify marks the track as explicit. */
  explicit: boolean;
}

/** How this member is shown, here and in every party. */
export interface Profile {
  name: string;
  image: string | null;
}

/** A member, as a screen shows them. */
export interface Person {
  /** Their key. Pass it to `handOver` and `remove`. */
  id: string;
  /** Empty for a member who did not say their name. */
  name: string;
  image: string | null;
  isMe: boolean;
  isHost: boolean;
  /** False once they went home. */
  here: boolean;
  joinedAtMs: number;
  /** How many of their tracks wait in the queue. */
  tracks: number;
  points: number;
}

export interface Waiting {
  track: Track;
  /** The member who added it, as their key. */
  addedBy: string;
  /** Empty for a member who did not say their name. */
  addedByName: string;
  addedByMe: boolean;
  score: number;
  myVote: Vote | null;
  /** When it starts if nothing changes, in ms since 1970. */
  startsAtMs: number;
  /** The part of `score` that was bought with boosts: 3 for each. */
  boost: number;
  /** What a row shows besides the score, in a fixed order. */
  tags: Tag[];
  /** Until when the party cannot vote it out, in ms since 1970. */
  shieldedUntilMs: number | null;
  /**
   * The player handed it to its speaker: it plays next, whatever the votes do
   * from here. Only the first track of the queue can be, and only in about the
   * last 20 seconds of the track that plays. Nothing can be bought for it.
   * The node always sends it. It is optional here so that a hand-made row
   * need not name it.
   */
  linedUp?: boolean;
}

/**
 * What happened to a waiting track:
 * - "cutTheLine": its owner paid to have it play next.
 * - "duelWinner": it won a duel and plays next.
 * - "boosted": part of its score was bought (see `Waiting.boost`).
 * - "duelCalled": its owner bought a duel for it that has not started.
 * - "inDuel": it is in the duel that is open.
 * - "shielded": it cannot be voted out now.
 */
export type Tag = "cutTheLine" | "duelWinner" | "boosted" | "duelCalled" | "inDuel" | "shielded";

/**
 * What points buy. All but "extraSpot" are for one of this member's own
 * waiting tracks.
 * - "boost": 3 extra score for the track. It moves up; its owner earns nothing.
 * - "cutTheLine": the track plays right after this one. Once an hour.
 * - "duel": a duel between the track and the one after it in the queue.
 * - "extraSpot": one more add, for an hour.
 * - "shield": the track cannot be voted out for 30 minutes. Only for the
 *   three members with the most points.
 */
export type Buy = "boost" | "cutTheLine" | "duel" | "extraSpot" | "shield";

/** One side of a duel. */
export interface Contender {
  track: Track;
  addedByName: string;
  addedByMe: boolean;
  /** Open duel: the picks so far. Decided duel: the picks that counted. */
  votes: number;
  /** Its share, 0 to 100. Both sides are 0 without votes, else they add up to 100. */
  percent: number;
}

/**
 * Two waiting tracks, ten seconds, one pick each. The winner plays next. The
 * player's device opens and closes it, so the times are on that clock.
 */
export interface Duel {
  /** Pass it to `duelVote`. */
  id: string;
  /** The track that was ahead in the queue. */
  a: Contender;
  b: Contender;
  openedAtMs: number;
  /** When votes stop counting, in ms since 1970. Count down to this. */
  closesAtMs: number;
  /** The member who bought the duel. Null for one by the rules. */
  calledByName: string | null;
  /** The id of the track this member picked. */
  myPick: string | null;
  /** False while it takes votes. */
  decided: boolean;
  /**
   * The id of the track that won. Null while open, and for a decided duel
   * that was a tie or lost a track before the end: then nothing changes.
   */
  winner: string | null;
  closedAtMs: number | null;
}

export interface Duels {
  /** The duel that takes votes now. Show the duel screen while it is set. */
  open: Duel | null;
  /**
   * The next duel, for the banner. Null while one is open, while the party
   * is ending, and when nobody bought one and the rules switch duels off or
   * fewer than two tracks wait that could meet in one.
   * `afterTracks` is how many more tracks start before it: at 0 it opens in
   * the last 25 seconds of the track that plays now.
   */
  coming: { afterTracks: number; calledByName: string | null } | null;
  /** The latest duel that was decided, for "the room picked". */
  last: Duel | null;
  /** How many duels in a row this member picked the winner of. */
  streak: number;
}

/** One thing points buy, and whether this member can buy it now. */
export interface Offer {
  what: Buy;
  price: number;
  /** For "extraSpot": can be bought. For the others: `tracks` is not empty. */
  available: boolean;
  /** The ids of this member's waiting tracks it can be bought for now. */
  tracks: string[];
  /**
   * Why not, when not available: an error code of `spend`, or "no-track"
   * when none of this member's tracks waits.
   */
  whyNot: string | null;
  /** With "cut-used": when this member may cut the line again, in ms since 1970. */
  againAtMs: number | null;
}

/** A spend the player accepted. Everyone sees these. */
export interface Spend {
  /** Names the spend, so a screen can remember which ones it showed. */
  id: string;
  /** The member who paid, as their key. */
  by: string;
  byName: string;
  byMe: boolean;
  what: Buy;
  price: number;
  /** The track it was for. Null for an extra spot. */
  track: Track | null;
  atMs: number;
}

export interface Shop {
  /** Everything points buy, always in this order: boost, cutTheLine, duel, extraSpot, shield. */
  offers: Offer[];
  /** What members bought, newest first, at most 20. */
  spends: Spend[];
  /**
   * This member's spends that wait for the player's answer. The points are
   * still in `View.points`, but count as promised. A spend the player
   * refuses leaves this list without showing in `spends`.
   */
  pending: { id: string; what: Buy; price: number; track: string | null }[];
}

export interface Playing {
  track: Track;
  /** The player's clock when the track started, in ms since 1970. */
  startedAtMs: number;
  durationMs: number;
  skipped: boolean;
  addedByName: string;
  addedByMe: boolean;
}

/** What the host decides for everyone. */
export interface Rules {
  /** What the Fissa is called. Empty until the host names it. */
  name: string;
  /** How many tracks one member may add in an hour. 0 is no limit. */
  spotsPerHour: number;
  /** A waiting track with this score or lower is dropped. 0 drops nothing. */
  skipAt: number;
  /** A duel after every so many plays. Null is no duels. */
  duelEvery: number | null;
  /** Whether tracks Spotify marks as explicit may be added. */
  explicit: boolean;
}

export interface Spots {
  used: number;
  /** 0 is no limit. */
  limit: number;
  /** When a member who is out of spots gets one back, in ms since 1970. */
  freesAtMs: number | null;
}

/** How the host is ending the party. */
export type Ending =
  | { how: "lastTrack" }
  | { how: "windDown"; untilMs: number }
  | { how: "now" };

/** A party on the same network that this device is not in. */
export interface Nearby {
  invite: string;
  name: string;
  hostName: string;
  people: number;
  nowPlaying: {
    name: string;
    artists: string[];
    image: string | null;
    /** Spotify marks the track as explicit. */
    explicit: boolean;
  } | null;
  /**
   * The party's protocol number against this app's. Only "same" can be
   * joined: `join` refuses the others.
   * - "newer": the party runs a newer app. This member has to update.
   * - "older": the party runs an older app. Its members have to update.
   */
  protocol: "same" | "newer" | "older";
}

/** A track of this member that the party voted out. */
export interface VotedOut {
  /** Names the drop, so a screen can remember which ones it showed. */
  id: string;
  track: Track;
  atMs: number;
}

/** The night in numbers. */
export interface Recap {
  tracks: number;
  people: number;
  votes: number;
  /** The tracks that played with the highest score, best first. */
  top: { track: Track; score: number; addedByName: string }[];
}

/** Everything a screen shows. `invite` is null outside a party. */
export interface View {
  version: number;
  me: string;
  /** Null until the member said their name. */
  profile: Profile | null;
  signedIn: boolean;
  /** This device may become the player: its owner said so. */
  mayPlay: boolean;
  /**
   * Parties this device hears on its network. The ones it can join come
   * first (see `Nearby.protocol`), and of those the fullest.
   */
  nearby: Nearby[];
  invite: string | null;
  /** What the host called the party. Empty until they do. */
  name: string;
  host: Person | null;
  /** Set when the host is not the member who started the party. */
  handedOver: { byName: string; atMs: number } | null;
  isHost: boolean;
  rules: Rules | null;
  /** Everyone who said hello, first to arrive first. */
  members: Person[];
  points: number;
  spots: Spots;
  player: string | null;
  iAmThePlayer: boolean;
  /** Why this device stopped playing, if it did. */
  playerStopped: string | null;
  nowPlaying: Playing | null;
  queue: Waiting[];
  ending: Ending | null;
  /** The party has ended. */
  over: boolean;
  /** This member's tracks that the party voted out, oldest first. */
  votedOut: VotedOut[];
  recap: Recap;
  duels: Duels;
  shop: Shop;
}

/** The Spotify account this device is signed in to. */
export interface Account {
  name: string;
  image: string | null;
  /** Only a Premium account can play. `null` when Spotify does not say which kind this is. */
  premium: boolean | null;
}

/** A speaker Spotify can play on. */
export interface Speaker {
  /** Null for a speaker that cannot be chosen. */
  id: string | null;
  name: string;
  isActive: boolean;
  /** What Spotify calls it: "Speaker", "TV", "Smartphone", "Computer". */
  kind: string;
}

export interface Playlist {
  id: string;
  name: string;
  image: string | null;
  tracks: number;
}

/**
 * The codes a refused call can carry, besides the ones for a broken build:
 * "not-in-a-party", "not-signed-in", "spotify-signed-out", "spotify-failed",
 * "bad-invite", "nothing-playing", "not-the-host", "not-queued",
 * "already-queued", "closing", "explicit", "out-of-spots", "not-a-member".
 *
 * From `join`, for an invite of an app with another protocol number:
 * "party-is-newer" (this member has to update the app) and "party-is-older"
 * (the members of that party have to).
 *
 * From anything a member does in a party they left and joined again, for the
 * moment in which the phone gets its own earlier entries back from the others:
 * "not-back-yet". The same call works a moment later.
 *
 * From `search` without a sign-in: "search-unanswered", "search-too-fast".
 *
 * From `spend`: "no-track", "not-queued", "not-your-track",
 * "not-enough-points", "cut-used", "not-top-three", "no-spot-limit",
 * "duels-off", "nothing-after", "duel-already-called", "duel-too-late",
 * "lined-up" (the track is fixed as the next one and plays as it is).
 * From `duelVote`: "duel-closed", "not-in-the-duel".
 */
/** A call the node refused. `code` is stable; `message` is for people. */
export class FissaError extends Error {
  constructor(
    readonly code: string,
    message: string,
  ) {
    super(message);
    this.name = "FissaError";
  }
}

let native: Native | null | undefined;

function door(): Native {
  if (native === undefined) {
    try {
      const found = requireNativeModule<Native>("FissaNode");
      // A library built for another contract answers plausible nonsense.
      native = found.abiVersion() === ABI_VERSION ? found : null;
    } catch {
      native = null;
    }
  }
  if (native === null) {
    throw new FissaError("no-node", "This build of the app has no Fissa node.");
  }
  return native;
}

function unwrap<T>(answer: string): T {
  const read = JSON.parse(answer) as { value?: T; error?: string; code?: string };
  if (read.error !== undefined) {
    throw new FissaError(read.code ?? "failed", read.error);
  }
  return read.value as T;
}

/** How long a call waits for a member who is getting back into a party. */
const BACK_WITHIN_MS = 8000;
const BACK_AGAIN_MS = 400;

/**
 * A member who left a party and joined it again cannot act until the phone
 * has its own earlier entries back (ADR-0012). That takes a moment, so the
 * call is tried again here and no screen has to show that refusal. After
 * eight seconds the refusal goes to the screen as it is.
 */
async function call<T>(op: string, request?: object): Promise<T> {
  const sent = request === undefined ? null : JSON.stringify(request);
  const until = Date.now() + BACK_WITHIN_MS;
  for (;;) {
    try {
      return unwrap<T>(await door().call(op, sent));
    } catch (error) {
      const waiting = error instanceof FissaError && error.code === "not-back-yet";
      if (!waiting || Date.now() >= until) {
        throw error;
      }
      await new Promise((done) => setTimeout(done, BACK_AGAIN_MS));
    }
  }
}

/** What `start` answers. */
export interface Started {
  /** This device's key: the member it is in every party. */
  me: string;
  secret: string;
  /** The UDP port the node listens on over IPv4. Null if it has none. */
  port: number | null;
}

/**
 * Starts the node, or says who this device is when it already runs. Keep the
 * returned secret in secure storage and pass it back on the next launch, so
 * the device stays the same member.
 *
 * `dataDir` is a folder of the app's own, as a plain path. The node keeps the
 * party there, so the device is still in it after a restart.
 *
 * Once the node runs, the native module is told to look for other devices
 * with the platform's own discovery, under this device's key and port.
 */
export async function start(
  secret: string | null,
  dataDir: string,
): Promise<Started> {
  const started = await call<Started>("start", secret === null ? { dataDir } : { secret, dataDir });
  const native = door();
  if (started.port !== null && typeof native.findRoom === "function") {
    native.findRoom(started.me, started.port);
  }
  return started;
}

/**
 * Hears every new view, for as long as the app is on the screen. Rust pushes
 * it: nothing asks on a timer. A view is everything a screen shows, so one
 * that was missed costs nothing. What came before the listener does not come
 * again: read `view()` once after this.
 */
export function onView(listener: (view: View) => void): EventSubscription {
  return door().addListener("view", ({ json }) => listener(JSON.parse(json) as View));
}

/** A track, as it is shown outside the app. */
export interface GlanceTrack {
  id: string;
  name: string;
  artists: string[];
  image: string | null;
  explicit: boolean;
}

/** The party in one look, for a Live Activity or a notification. */
export interface Glance {
  /** Null when this device is not in a party. */
  party: {
    name: string;
    /** How many members are here. */
    people: number;
    over: boolean;
    playing: (GlanceTrack & { startedAtMs: number; endsAtMs: number }) | null;
    next: GlanceTrack | null;
    /** How many tracks wait. */
    waiting: number;
    iAmThePlayer: boolean;
    /**
     * Until when the music goes on without the player's phone: what plays,
     * and what its speaker already holds.
     */
    musicUntilMs: number | null;
  } | null;
  /** Moves when the Spotify tokens to keep changed: read `keys()`. */
  signIn: number;
}

/** Hears every new glance, also while the app is off the screen. */
export function onGlance(listener: (glance: Glance) => void): EventSubscription {
  return door().addListener("glance", ({ json }) => listener(JSON.parse(json) as Glance));
}

export function view(): View {
  return unwrap<View>(door().callSync("view", null));
}

/** Says how this member is shown, here and in every party from now on. */
export function setProfile(name: string, image: string | null = null): Promise<null> {
  return call("setProfile", { name, image });
}

/** Starts a party with this device as its host. Returns the invite. */
export function host(name?: string): Promise<string> {
  return call("host", name === undefined ? {} : { name });
}

export function join(invite: string): Promise<null> {
  return call("join", { invite });
}

/**
 * Leaves the party, and deletes what this phone held of it: the songs, the
 * names and the pictures. The recap goes with it. With `keepTracks` false,
 * this member's tracks leave the queue too.
 *
 * The phone also leaves by itself, when the app starts 30 days or more after
 * the last thing happened in the party.
 */
export function leave(keepTracks = true): Promise<null> {
  return call("leave", { keepTracks });
}

/** A Spotify sign-in, as the node uses it and the app keeps it. */
export interface Keys {
  clientId: string;
  accessToken: string;
  refreshToken: string;
  /** When the access token expires, in ms since 1970. */
  expiresAtMs: number;
}

/**
 * Signs the node in to Spotify. From here on the node keeps the sign-in good
 * by itself, also while no JavaScript runs. When that changes the tokens,
 * `Glance.signIn` moves: keep what `keys()` then says.
 *
 * `play` says whether this device may become the player; leave it out to
 * keep that as it was. It starts as no.
 */
export function signIn(
  keys: Keys,
  options: { device?: string; play?: boolean } = {},
): Promise<null> {
  return call("signIn", { ...keys, ...options });
}

/** The tokens as they are now. Null when nobody is signed in, or Spotify ended the sign-in. */
export function keys(): Keys | null {
  return unwrap<Keys | null>(door().callSync("keys", null));
}

/**
 * Asks Spotify for a new access token now. `signedOut`: the member has to
 * sign in again. `later`: Spotify could not be reached, the sign-in is good.
 */
export function renew(): Promise<"fresh" | "signedOut" | "later"> {
  return call("renew");
}

/** Forgets the Spotify sign-in. The device stops being a player. */
export function signOut(): Promise<null> {
  return call("signOut");
}

/** Who is signed in to Spotify on this device. */
export function account(): Promise<Account> {
  return call("account");
}

/** The speakers this device's Spotify account can play on. */
export function speakers(): Promise<Speaker[]> {
  return call("devices");
}

/**
 * Makes this device a player, on the chosen speaker. Without a speaker it
 * plays on whichever one Spotify has active.
 */
export function playOn(device?: string): Promise<null> {
  return call("playOn", device === undefined ? {} : { device });
}

/**
 * Searches Spotify for tracks.
 *
 * A device that is signed in searches itself. One that is not asks the party
 * it is in, and a member who is signed in searches for it: the same tracks, a
 * moment later. Nothing of it is kept.
 *
 * Fails with a `FissaError`. Without a sign-in its `code` is one of:
 * - `not-signed-in`: there is nobody to ask. The device is in no party, or
 *   nobody else is here.
 * - `search-unanswered`: nobody answered within five seconds. No member who
 *   is here is signed in, or the network lost them. Asking again can work.
 * - `search-too-fast`: the member who answered had enough of this device's
 *   searches for now (20 in 30 seconds). Ask again a little later.
 */
export function search(query: string): Promise<Track[]> {
  return call("search", { query });
}

/** Tracks this member plays a lot, without what already waits in the queue. */
export function suggestions(): Promise<Track[]> {
  return call("suggestions");
}

export function playlists(): Promise<Playlist[]> {
  return call("playlists");
}

/** Adds a playlist's tracks as far as the rules allow. Says how many. */
export function addPlaylist(playlist: string): Promise<number> {
  return call("addPlaylist", { playlist });
}

export function add(track: Track): Promise<null> {
  return call("add", { track });
}

/** Takes a waiting track out: one's own, or as the host anyone's. */
export function takeBack(track: string): Promise<null> {
  return call("takeBack", { track });
}

export function vote(track: string, vote: Vote): Promise<null> {
  return call("vote", { track, vote });
}

/**
 * Tells the node where a member is (`ip:port`, or `[ip]:port` for IPv6), for
 * networks where devices cannot find each other by themselves. It replaces
 * what the node knew of that member: pass every address they have.
 */
export function know(peer: string, addresses: string[]): Promise<null> {
  return call("know", { peer, addresses });
}

/** Skips what is playing. Only the host can. */
export function skip(): Promise<null> {
  return call("skip");
}

/** Sets the rules, the party's name included. Only the host can. */
export function setRules(rules: Rules): Promise<null> {
  return call("setRules", rules);
}

/** Makes another member the host. Only the host can. */
export function handOver(member: string): Promise<null> {
  return call("handOver", { member });
}

/** Removes a member; their tracks and votes go with them. Only the host can. */
export function remove(member: string): Promise<null> {
  return call("remove", { member });
}

/**
 * Starts the end of the party, or with null calls it off. Only the host can.
 * `minutes` is for a wind-down: how long the queue may still play.
 */
export function end(how: Ending["how"] | null, minutes?: number): Promise<null> {
  return call("end", minutes === undefined ? { how } : { how, minutes });
}

/**
 * Asks to spend points. `track` is the id of one of this member's waiting
 * tracks; "extraSpot" needs none. See `View.shop.offers` for what can be
 * bought now.
 *
 * The call returns when the spend is sent. The points go, and the purchase
 * counts, once the player's device says yes: until then it is in
 * `View.shop.pending`, after that in `View.shop.spends`. Nothing is refunded.
 */
export function spend(what: Buy, track?: string): Promise<null> {
  return call("spend", track === undefined ? { what } : { what, track });
}

/**
 * Picks a track in the open duel: `duel` is `View.duels.open.id`, `pick` the
 * id of one of its two tracks. A later pick replaces an earlier one. A pick
 * that reaches the player after `closesAtMs` does not count for the result.
 */
export function duelVote(duel: string, pick: string): Promise<null> {
  return call("duelVote", { duel, pick });
}
