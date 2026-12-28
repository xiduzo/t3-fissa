// The app's side of the door into the Fissa node (crates/fissa-mobile).
// Every operation is a name and a JSON request, answered with JSON.

import { requireNativeModule } from "expo";

/** Must equal `ABI_VERSION` in crates/fissa-mobile/src/lib.rs. */
const ABI_VERSION = 1;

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
}

export interface Waiting {
  track: Track;
  /** The member who added it, as their key. */
  addedBy: string;
  addedByMe: boolean;
  score: number;
  myVote: Vote | null;
}

export interface Playing {
  track: Track;
  /** The player's clock when the track started, in ms since 1970. */
  startedAtMs: number;
  durationMs: number;
  skipped: boolean;
}

/** Everything a screen shows. `invite` is null outside a party. */
export interface View {
  version: number;
  me: string;
  signedIn: boolean;
  /** This device may become the player: its owner said so. */
  mayPlay: boolean;
  invite: string | null;
  isHost: boolean;
  points: number;
  player: string | null;
  iAmThePlayer: boolean;
  /** Why this device stopped playing, if it did. */
  playerStopped: string | null;
  nowPlaying: Playing | null;
  queue: Waiting[];
}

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

/** Starts a party with this device as its owner. Returns the invite. */
export function host(): Promise<string> {
  return call("host");
}

export function join(invite: string): Promise<null> {
  return call("join", { invite });
}

export function leave(): Promise<null> {
  return call("leave");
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

export function search(query: string): Promise<Track[]> {
  return call("search", { query });
}

export function add(track: Track): Promise<null> {
  return call("add", { track });
}

export function vote(track: string, vote: Vote): Promise<null> {
  return call("vote", { track, vote });
}

/** Skips what is playing. Counts only from a host. */
export function skip(): Promise<null> {
  return call("skip");
}
