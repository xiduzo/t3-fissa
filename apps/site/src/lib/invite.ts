// Reads the invite out of a join link and makes the link that opens the app.
//
// A join link is `/j#<invite>` or `/j#<invite>&at=<ip:port>`. The invite is
// after the `#`, which a browser keeps to itself: it is in no request.

/**
 * An invite as the app writes it (`Invite` in crates/fissa-node): the word
 * `fissa` with the app's protocol number, the party's topic and the starter's
 * key, each 32 bytes in hex. Any number is taken: the app that opens the link
 * says who has to update when the number is not its own.
 */
const INVITE = /^fissa\d{1,9}-[0-9a-f]{64}-[0-9a-f]{64}$/;

const IPV4 = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3}):(\d{1,5})$/;
const IPV6 = /^\[[0-9a-f:.]+\]:(\d{1,5})$/i;

export interface Join {
  invite: string;
  /** Where the host is, for networks where phones do not find each other. */
  at?: string;
}

/** `none`: the link carries no invite. `bad`: it carries something else. */
export type Read = { is: "invite"; join: Join } | { is: "none" } | { is: "bad" };

function decoded(text: string): string | undefined {
  try {
    return decodeURIComponent(text);
  } catch {
    return undefined;
  }
}

function port(text: string | undefined): boolean {
  const number = Number(text);
  return number >= 1 && number <= 65535;
}

/** One `ip:port` or `[ip]:port`, as Rust's `SocketAddr` reads it. */
function address(text: string): boolean {
  const four = IPV4.exec(text);
  if (four !== null) {
    return four.slice(1, 5).every((part) => Number(part) <= 255) && port(four[5]);
  }
  const six = IPV6.exec(text);
  if (six === null || !port(six[1])) {
    return false;
  }
  try {
    // The browser's own reading of an IPv6 address.
    new URL(`http://${text}`);
    return true;
  } catch {
    return false;
  }
}

/** The addresses in `at` that are addresses, or undefined when none is. */
function addresses(text: string | undefined): string | undefined {
  const good = (text ?? "").split(",").filter(address);
  return good.length === 0 ? undefined : good.join(",");
}

/** What the part after `#` holds. Takes it with or without the `#`. */
export function read(fragment: string): Read {
  const text = fragment.replace(/^#/, "").trim();
  if (text === "") {
    return { is: "none" };
  }
  const [first = "", ...rest] = text.split("&");
  const invite = decoded(first)?.trim().toLowerCase();
  if (invite === undefined || !INVITE.test(invite)) {
    return { is: "bad" };
  }
  const at = rest
    .map((pair) => /^at=(.*)$/.exec(pair)?.[1])
    .find((value) => value !== undefined);
  const where = addresses(at === undefined ? undefined : decoded(at));
  return { is: "invite", join: where === undefined ? { invite } : { invite, at: where } };
}

/** The link that opens the app on its join screen (`apps/native/src/app/join.tsx`). */
export function appLink({ invite, at }: Join): string {
  const link = `com.fissa://join?invite=${encodeURIComponent(invite)}`;
  return at === undefined ? link : `${link}&at=${encodeURIComponent(at)}`;
}

const THEMES = ["pinkey", "orangy", "greeny", "blueey", "sunny", "limey"] as const;

/** The party's theme, picked from its topic as the app does (`colorsFor` in theme.ts). */
export function themeOf(invite: string): (typeof THEMES)[number] {
  const pick = Number.parseInt(invite.split("-")[1]?.slice(0, 2) ?? "", 16);
  return THEMES[Number.isNaN(pick) ? 0 : pick % THEMES.length] ?? "pinkey";
}
