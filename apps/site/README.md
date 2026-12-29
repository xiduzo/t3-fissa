# Fissa's website

Static pages, built with [Astro](https://astro.build) and served by GitHub Pages.

| Page | What it is |
|---|---|
| `/` | What Fissa is, how a night works, what you need, the stores |
| `/j` | Where an invite link and an invite's QR code lead |
| `/terms` | The terms of use: the end-user agreement that Spotify's Developer Terms ask for |
| `/privacy` | The privacy policy, with the contact address |

## Working on it

From the root of the repository:

```sh
bun install
bun --filter site dev           # http://localhost:4321/t3-fissa/
bun --filter site check-types   # astro check
bun --filter site test          # the invite reader
bun --filter site build         # writes apps/site/dist
bun --filter site preview       # serves the build
```

The content security policy is only in a build, not in `dev`.

## Where the site lives

`astro.config.ts` reads two environment variables, and nothing else in the site knows the address:

| Variable | Default | |
|---|---|---|
| `SITE_URL` | `https://xiduzo.github.io` | The origin |
| `SITE_BASE` | `/t3-fissa` | The path under it. `/` for a domain of its own |

Every link to a page goes through `href()` in `src/lib/paths.ts`. Pictures and fonts are imported, so Astro puts the base in front of them.

`.github/workflows/pages.yml` builds the site on every push and pull request, and deploys it from `main`. On `main` it takes both values from GitHub Pages itself.

## The join page

An invite link is `<site>/j#<invite>`, or `<site>/j#<invite>&at=<ip:port>` when it says where the host is. The invite is after the `#`, which a browser sends to no server. The page reads it (`src/lib/invite.ts`), checks that it is an invite, and opens `com.fissa://join?invite=…`: by itself on a phone, and with the button "Open in Fissa" everywhere.

The app writes such links when `EXPO_PUBLIC_JOIN_PAGE` is the address of this page (`apps/native/src/components/start/words.ts`).

## The pages the app links to

The app opens `/terms` and `/privacy` from its welcome screen and from Settings. It takes the site's address from `EXPO_PUBLIC_SITE`, and without it uses `https://xiduzo.github.io/t3-fissa` (`apps/native/src/lib/site.ts`). Both pages say what the app stores and deletes: when the app changes there, change the page and its date.

## Words and pictures

- The store links, the contact address and the repository are in `src/lib/site.ts`.
- The colours and the type are the app's (`docs/steering/DESIGN.md`), in `src/styles/global.css`. The join page takes the party's theme from the invite, as the app does.
- The icon is the app's own, read from `apps/native/assets/images/icon.png`.
- `bun --filter site cards` draws the cards that a chat shows for a link (`src/assets/card*.png`). Run it when the icon or the words change, and commit the pictures.
