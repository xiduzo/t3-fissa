// Spotify sign-in on the device: authorization code with PKCE, so there is
// no client secret and no server of ours. The tokens stay in secure storage
// and the access token is handed to the node.

import * as AuthSession from "expo-auth-session";
import Constants from "expo-constants";
import * as SecureStore from "expo-secure-store";
import * as WebBrowser from "expo-web-browser";
import * as fissa from "fissa-node";

import { look } from "./party";

WebBrowser.maybeCompleteAuthSession();

const discovery: AuthSession.DiscoveryDocument = {
  authorizationEndpoint: "https://accounts.spotify.com/authorize",
  tokenEndpoint: "https://accounts.spotify.com/api/token",
};

const clientId = (Constants.expoConfig?.extra as { spotifyClientId: string }).spotifyClientId;

/** Registered for the app in Spotify's developer dashboard. */
const redirectUri = "com.fissa://redirect";

/**
 * What the app asks of a Spotify account, all at one sign-in:
 * play on and read the member's speakers; read their name, picture and
 * whether they have Premium; read their playlists and what they play most,
 * to start a party from and to suggest tracks; and save a night as a
 * playlist or a track to their library.
 */
const scopes = [
  "user-modify-playback-state",
  "user-read-playback-state",
  "user-read-private",
  "playlist-read-private",
  "playlist-read-collaborative",
  "user-top-read",
  "playlist-modify-private",
  "user-library-modify",
];

const TOKENS = "fissa.spotify-tokens";

/** Refresh this long before the access token expires. */
const EARLY_MS = 5 * 60 * 1000;

interface Tokens {
  accessToken: string;
  refreshToken: string;
  /** In ms since 1970. */
  expiresAt: number;
  /** The member lets this device play the party's music. */
  play: boolean;
  /** The speaker the member chose. Absent: whichever Spotify has active. */
  device?: string;
}

let timer: ReturnType<typeof setTimeout> | undefined;

async function use(
  answer: AuthSession.TokenResponse,
  play: boolean,
  previous?: Tokens,
): Promise<void> {
  const tokens: Tokens = {
    accessToken: answer.accessToken,
    // Spotify may send a new refresh token. If it does not, the old one stays good.
    refreshToken: answer.refreshToken ?? previous?.refreshToken ?? "",
    expiresAt: Date.now() + (answer.expiresIn ?? 3600) * 1000,
    play,
    device: previous?.device,
  };
  await SecureStore.setItemAsync(TOKENS, JSON.stringify(tokens));
  await handOver(tokens);
}

async function handOver(tokens: Tokens): Promise<void> {
  await fissa.signIn(tokens.accessToken, {
    play: tokens.play,
    ...(tokens.device === undefined ? {} : { device: tokens.device }),
  });
  look();
  clearTimeout(timer);
  const wait = Math.max(tokens.expiresAt - EARLY_MS - Date.now(), 10_000);
  timer = setTimeout(() => void refresh(tokens), wait);
}

async function refresh(tokens: Tokens): Promise<boolean> {
  try {
    const answer = await AuthSession.refreshAsync(
      { clientId, refreshToken: tokens.refreshToken },
      discovery,
    );
    await use(answer, tokens.play, tokens);
    return true;
  } catch {
    // The refresh token is no longer good, or Spotify cannot be reached.
    // The member signs in again when they next need Spotify.
    return false;
  }
}

/**
 * Opens Spotify's sign-in page. Resolves to false when the member backs out.
 * `play` says whether this device may then play the party's music: yes for a
 * host, no for a guest who only wants to search.
 */
export async function signIn(play: boolean): Promise<boolean> {
  const request = new AuthSession.AuthRequest({
    clientId,
    scopes,
    redirectUri,
    usePKCE: true,
    responseType: AuthSession.ResponseType.Code,
  });
  const result = await request.promptAsync(discovery);
  if (result.type !== "success" || typeof result.params.code !== "string") {
    return false;
  }
  const answer = await AuthSession.exchangeCodeAsync(
    {
      clientId,
      code: result.params.code,
      redirectUri,
      extraParams: { code_verifier: request.codeVerifier ?? "" },
    },
    discovery,
  );
  await use(answer, play);
  await nameFromSpotify();
  return true;
}

/**
 * Shows the member under their Spotify name and picture, unless they already
 * said how they want to be shown.
 */
async function nameFromSpotify(): Promise<void> {
  try {
    if (fissa.view().profile !== null) {
      return;
    }
    const account = await fissa.account();
    if (account.name !== "") {
      await fissa.setProfile(account.name, account.image);
      look();
    }
  } catch {
    // Spotify could not be reached. The app asks for a name instead.
  }
}

/**
 * Makes this device the party's player on the chosen speaker, and remembers
 * the choice. Without a speaker it plays on whichever one Spotify has active.
 * The member has to be signed in.
 */
export async function playOn(device?: string): Promise<void> {
  const kept = await SecureStore.getItemAsync(TOKENS);
  if (kept !== null) {
    const tokens: Tokens = { ...(JSON.parse(kept) as Tokens), play: true, device };
    await SecureStore.setItemAsync(TOKENS, JSON.stringify(tokens));
  }
  await fissa.playOn(device);
  look();
}

/** Forgets the Spotify sign-in on this device. */
export async function signOut(): Promise<void> {
  clearTimeout(timer);
  await SecureStore.deleteItemAsync(TOKENS);
  await fissa.signOut();
  look();
}

/** Lets this device play the party's music, signing in first if needed. */
export async function playHere(): Promise<boolean> {
  const kept = await SecureStore.getItemAsync(TOKENS);
  if (kept === null) {
    return signIn(true);
  }
  const tokens: Tokens = { ...(JSON.parse(kept) as Tokens), play: true };
  await SecureStore.setItemAsync(TOKENS, JSON.stringify(tokens));
  if (tokens.expiresAt - EARLY_MS <= Date.now()) {
    return (await refresh(tokens)) || signIn(true);
  }
  await handOver(tokens);
  return true;
}

/** Signs in again from the kept tokens. Resolves to false when there are none. */
export async function restore(): Promise<boolean> {
  const kept = await SecureStore.getItemAsync(TOKENS);
  if (kept === null) {
    return false;
  }
  const tokens = JSON.parse(kept) as Tokens;
  if (tokens.expiresAt - EARLY_MS <= Date.now()) {
    return refresh(tokens);
  }
  await handOver(tokens);
  return true;
}
