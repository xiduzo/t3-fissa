// Draws the cards that a chat or a feed shows for a link to the site:
// `src/assets/card.png` and `src/assets/card-join.png`. Run it by hand
// (`bun run cards`) when the icon, the colours or the words change, and
// commit what it writes. The build only reads the files.

import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

import opentype from "opentype.js";
import sharp from "sharp";

const require = createRequire(import.meta.url);
const here = (path) => fileURLToPath(new URL(path, import.meta.url));

const WIDTH = 1200;
const HEIGHT = 630;
const ICON = 300;
const MARGIN = 88;
const GAP = 64;

// Pinkey, the app's default theme (docs/steering/DESIGN.md).
const background = "#150423";
const accent = "#FF5FE5";
const light = "#FFCAF7";

const icon = here("../../native/assets/images/icon.png");

// The app's own Inter, drawn as outlines: sharp finds no font file by itself
// on every system.
function font(file) {
  const bytes = readFileSync(require.resolve(`@expo-google-fonts/inter/${file}`));
  return opentype.parse(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength));
}
const bold = font("700Bold/Inter_700Bold.ttf");
const medium = font("500Medium/Inter_500Medium.ttf");

/** `words` broken into lines at most `width` wide. */
function lines(words, { face, size, tracking, width }) {
  const fits = (line) => face.getAdvanceWidth(line, size, { letterSpacing: tracking }) <= width;
  const out = [];
  for (const word of words.split(" ")) {
    const last = out.at(-1);
    if (last !== undefined && fits(`${last} ${word}`)) {
      out[out.length - 1] = `${last} ${word}`;
    } else {
      out.push(word);
    }
  }
  return out;
}

/** A block of text as SVG paths, its top at `top`. Gives the paths and where it ends. */
function block(words, top, { face, size, tracking = 0, leading, colour, left, width }) {
  const paths = lines(words, { face, size, tracking, width }).map((line, at) => {
    const baseline = top + size * 0.82 + at * size * leading;
    const path = face.getPath(line, left, baseline, size, { letterSpacing: tracking });
    return `<path fill="${colour}" d="${path.toPathData(1)}"/>`;
  });
  return { paths: paths.join(""), bottom: top + paths.length * size * leading };
}

async function card(to, { title, size, line }) {
  const left = MARGIN + ICON + GAP;
  const width = WIDTH - left - MARGIN;
  const head = { face: bold, size, tracking: -0.035, leading: 1.06, colour: light, left, width };
  const sub = { face: medium, size: 36, tracking: -0.01, leading: 1.36, colour: "#FFFFFF", left, width };
  const between = 24;

  // Laid out once from the top to learn the height, then again in the middle.
  const tall = block(line, block(title, 0, head).bottom + between, sub).bottom;
  const top = (HEIGHT - tall) / 2;
  const first = block(title, top, head);
  const second = block(line, first.bottom + between, sub);

  const picture = Buffer.from(`
    <svg xmlns="http://www.w3.org/2000/svg" width="${WIDTH}" height="${HEIGHT}">
      <defs>
        <radialGradient id="glow" cx="80%" cy="-10%" r="95%">
          <stop offset="0" stop-color="${accent}" stop-opacity="0.4"/>
          <stop offset="1" stop-color="${accent}" stop-opacity="0"/>
        </radialGradient>
      </defs>
      <rect width="100%" height="100%" fill="${background}"/>
      <rect width="100%" height="100%" fill="url(#glow)"/>
      ${first.paths}
      <g opacity="0.72">${second.paths}</g>
    </svg>`);

  const corners = Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${ICON}" height="${ICON}"><rect width="${ICON}" height="${ICON}" rx="${ICON * 0.225}"/></svg>`,
  );
  const logo = await sharp(icon)
    .resize(ICON, ICON)
    .composite([{ input: corners, blend: "dest-in" }])
    .png()
    .toBuffer();

  await sharp(picture)
    .composite([{ input: logo, left: MARGIN, top: Math.round((HEIGHT - ICON) / 2) }])
    .png({ compressionLevel: 9 })
    .toFile(to);
  console.log(to);
}

await card(here("../src/assets/card.png"), {
  title: "Fissa",
  size: 168,
  line: "A shared Spotify queue for your party. Everyone adds songs and votes.",
});

await card(here("../src/assets/card-join.png"), {
  title: "You're invited to a fissa",
  size: 92,
  line: "Open it in the Fissa app. You need to be in the room.",
});
