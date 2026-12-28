// The app's side of the door into the Fissa node (crates/fissa-mobile).
// Every operation is a name and a JSON request, answered with JSON.

import { requireNativeModule } from "expo";

/** Must equal `ABI_VERSION` in crates/fissa-mobile/src/lib.rs. */
const ABI_VERSION = 2;

interface Native {
  abiVersion(): number;
  call(op: string, request: string | null): Promise<string>;
  callSync(op: string, request: string | null): string;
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
  nowPlaying: { name: string; artists: string[]; image: string | null } | null;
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
  /** Parties this device can join without an invite. */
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
}

/** The Spotify account this device is signed in to. */
export interface Account {
  name: string;
  image: string | null;
  /** Only a Premium account can play. */
  premium: boolean;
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

async function call<T>(op: string, request?: object): Promise<T> {
  const sent = request === undefined ? null : JSON.stringify(request);
  return unwrap<T>(await door().call(op, sent));
}

/**
 * Starts the node, or says who this device is when it already runs. Keep the
 * returned secret in secure storage and pass it back on the next launch, so
 * the device stays the same member.
 *
 * `dataDir` is a folder of the app's own, as a plain path. The node keeps the
 * party there, so the device is still in it after a restart.
 */
export function start(
  secret: string | null,
  dataDir: string,
): Promise<{ me: string; secret: string }> {
  return call("start", secret === null ? { dataDir } : { secret, dataDir });
}

/** Moves whenever `view()` may show something new. Cheap: poll it. */
export function version(): number {
  return unwrap<number>(door().callSync("version", null));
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

/** Leaves the party. With `keepTracks` false, this member's tracks go too. */
export function leave(keepTracks = true): Promise<null> {
  return call("leave", { keepTracks });
}

/**
 * Hands the node a Spotify access token. Call again after a refresh.
 * `play` says whether this device may become the player; leave it out to
 * keep that as it was. It starts as no.
 */
export function signIn(
  accessToken: string,
  options: { device?: string; play?: boolean } = {},
): Promise<null> {
  return call("signIn", { accessToken, ...options });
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
 * Tells the node where a member is (`ip:port`), for networks where devices
 * cannot find each other by themselves.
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
