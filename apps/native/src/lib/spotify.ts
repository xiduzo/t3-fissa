// Spotify sign-in on the device: authorization code with PKCE, so there is
// no client secret and no server of ours. The tokens stay in secure storage
// and the access token is handed to the node.

import * as AuthSession from "expo-auth-session";
import Constants from "expo-constants";
import * as SecureStore from "expo-secure-store";
import * as WebBrowser from "expo-web-browser";
import * as fissa from "fissa-node";
import { AppState } from "react-native";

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
/**
 * The name the app took from the member's Spotify profile, while they go by
 * it. Absent: the member typed their name, or has none.
 */
const NAME = "fissa.spotify-name";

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

/** Try a refresh again this long after Spotify could not be reached. */
const RETRY_MS = 30 * 1000;

async function kept(): Promise<Tokens | null> {
  const stored = await SecureStore.getItemAsync(TOKENS);
  return stored === null ? null : (JSON.parse(stored) as Tokens);
}

function keep(tokens: Tokens): Promise<void> {
  return SecureStore.setItemAsync(TOKENS, JSON.stringify(tokens));
}

/**
 * Keeps what Spotify answered and hands the access token to the node. `was`
 * is what the device kept until now: a refresh carries its choices over.
 */
async function use(
  answer: AuthSession.TokenResponse,
  play: boolean,
  was?: Tokens,
): Promise<void> {
  const tokens: Tokens = {
    accessToken: answer.accessToken,
    // When Spotify sends a new refresh token the old one stops working. When
    // it sends none, the old one stays good.
    refreshToken: answer.refreshToken ?? was?.refreshToken ?? "",
    expiresAt: Date.now() + (answer.expiresIn ?? 3600) * 1000,
    play,
    device: was?.device,
  };
  await keep(tokens);
  await handOver(tokens);
}

async function handOver(tokens: Tokens): Promise<void> {
  await fissa.signIn(tokens.accessToken, {
    play: tokens.play,
    ...(tokens.device === undefined ? {} : { device: tokens.device }),
  });
  look();
  later(Math.max(tokens.expiresAt - EARLY_MS - Date.now(), 10_000));
}

function later(wait: number): void {
  clearTimeout(timer);
  timer = setTimeout(() => void refresh(), wait);
}

/**
 * `fresh`: there is a new access token. `signed-out`: the member has to sign
 * in again. `later`: Spotify could not be reached, the sign-in is still good.
 */
type Refreshed = "fresh" | "signed-out" | "later";

let refreshing: Promise<Refreshed> | undefined;

/**
 * Trades the refresh token for a new access token. One at a time: Spotify
 * replaces the refresh token, so a second request with the old one would be
 * refused and look like a sign-out.
 */
function refresh(): Promise<Refreshed> {
  refreshing ??= trade().finally(() => {
    refreshing = undefined;
  });
  return refreshing;
}

async function trade(): Promise<Refreshed> {
  const tokens = await kept();
  if (tokens === null) {
    return "signed-out";
  }
  let answer: AuthSession.TokenResponse;
  try {
    answer = await AuthSession.refreshAsync(
      { clientId, refreshToken: tokens.refreshToken },
      discovery,
    );
  } catch (error) {
    // The refresh token expired (Spotify's last 180 days), the member took
    // the app's access away, or it was already replaced. Only a new sign-in
    // helps, so the dead tokens go.
    if (error instanceof AuthSession.TokenError && error.code === "invalid_grant") {
      await forget();
      return "signed-out";
    }
    // Spotify could not be reached, or asks to wait. The refresh token is
    // still good: keep it and try again, so a party does not lose its music
    // to a moment without internet.
    later(RETRY_MS);
    return "later";
  }
  // Read again what the device keeps: the member may have chosen a speaker,
  // or signed out, while Spotify answered.
  const now = await kept();
  if (now === null) {
    return "signed-out";
  }
  await use(answer, now.play, now);
  return "fresh";
}

async function forget(): Promise<void> {
  clearTimeout(timer);
  await SecureStore.deleteItemAsync(TOKENS);
  await fissa.signOut();
  await dropFromSpotify();
  look();
}

/**
 * Takes off what the app took from the member's Spotify profile: the picture,
 * and the name when the member did not type one. Spotify's Developer Terms
 * ask the app to delete what it has of an account when the member disconnects
 * it, or takes the app's access away at Spotify. A picture only ever comes
 * from Spotify. A typed name stays. A member without a name is "Someone" to
 * the others, and the app asks for a name where it needs one.
 */
async function dropFromSpotify(): Promise<void> {
  try {
    const taken = await SecureStore.getItemAsync(NAME);
    try {
      const profile = fissa.view().profile;
      if (profile !== null) {
        const name = profile.name === taken ? "" : profile.name;
        if (name !== profile.name || profile.image !== null) {
          await fissa.setProfile(name, null);
        }
      }
    } finally {
      await SecureStore.deleteItemAsync(NAME);
    }
  } catch {
    // The party could not store it. The sign-out itself went through.
  }
}

/**
 * The member saved this name on the name screen. A name that is not the one
 * from Spotify is their own from now on: a sign-out leaves it.
 */
export async function typedName(name: string): Promise<void> {
  try {
    if ((await SecureStore.getItemAsync(NAME)) !== name) {
      await SecureStore.deleteItemAsync(NAME);
    }
  } catch {
    // Secure storage failed. The name then counts as typed or not as before.
  }
}

// Timers do not run while the app is in the background, so the moment to
// refresh can pass unnoticed. Look again when the app comes back.
AppState.addEventListener("change", (state) => {
  if (state === "active") {
    void kept().then((tokens) => {
      if (tokens !== null && tokens.expiresAt - EARLY_MS <= Date.now()) {
        void refresh();
      }
    });
  }
});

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
 * Shows the member under their Spotify name and picture. A member who
 * already said their name keeps it and gets the picture only: a sign-out
 * took the picture away. A name taken from Spotify is remembered as such, so
 * that a sign-out takes it away too.
 */
async function nameFromSpotify(): Promise<void> {
  try {
    const profile = fissa.view().profile;
    const name = profile?.name ?? "";
    if (name !== "" && profile?.image != null) {
      return;
    }
    const account = await fissa.account();
    if (name !== "") {
      if (account.image !== null) {
        await fissa.setProfile(name, account.image);
        look();
      }
    } else if (account.name !== "") {
      await fissa.setProfile(account.name, account.image);
      // As the node keeps it: trimmed and cut to length.
      await SecureStore.setItemAsync(NAME, fissa.view().profile?.name ?? account.name);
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
  const tokens = await kept();
  if (tokens !== null) {
    await keep({ ...tokens, play: true, device });
  }
  await fissa.playOn(device);
  look();
}

/**
 * Disconnects Spotify from this device: the tokens are deleted, the node
 * forgets the account, and the member's Spotify picture goes, and their name
 * if it came from Spotify. What stays is a name they typed, and what they
 * already shared in a fissa.
 */
export function signOut(): Promise<void> {
  return forget();
}

/**
 * Lets this device play the party's music, signing in first if needed.
 *
 * This is also what "try again" does after Spotify turned the player away,
 * so it asks for a new access token first: Spotify's advice for a 401 is to
 * refresh once, and to send the member to the sign-in page only when that
 * does not help.
 */
export async function playHere(): Promise<boolean> {
  const tokens = await kept();
  if (tokens === null) {
    return signIn(true);
  }
  await keep({ ...tokens, play: true });
  switch (await refresh()) {
    case "fresh":
      return true;
    case "signed-out":
      return signIn(true);
    case "later":
      // No answer from Spotify. The access token may still be good.
      if (tokens.expiresAt > Date.now()) {
        await handOver({ ...tokens, play: true });
        return true;
      }
      return false;
  }
}

/**
 * Signs in again from the kept tokens. Resolves to false when there are
 * none, or when they could not be made to work now.
 */
export async function restore(): Promise<boolean> {
  const tokens = await kept();
  if (tokens === null) {
    return false;
  }
  if (tokens.expiresAt - EARLY_MS <= Date.now()) {
    return (await refresh()) === "fresh";
  }
  await handOver(tokens);
  return true;
}
