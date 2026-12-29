// What the pages say about Fissa in more than one place.

export const name = "Fissa";
export const tagline = "Everyone can be a DJ.";
export const description =
  "A shared Spotify queue for a party. Everyone in the room adds songs and votes, and the song with the highest score plays next.";

/** The store pages, as version 4's site linked them, without the campaign tags. */
export const stores = {
  apple: "https://apps.apple.com/us/app/fissa-houseparty/id1632218985",
  google: "https://play.google.com/store/apps/details?id=com.fissa",
} as const;

/** Who makes Fissa and how to reach them, as on version 4's site. */
export const maker = {
  name: "Xiduzo",
  url: "https://www.sanderboer.nl",
  email: "mail@sanderboer.nl",
} as const;

export const repository = "https://github.com/xiduzo/t3-fissa";

/** The app's default theme (docs/steering/DESIGN.md, Pinkey). */
export const background = "#150423";
