# Fissa design system

Last updated: 2026-12-29

The designs are on the page "New design" of `fissa.pen`. The code is in `apps/native/src/lib/theme.ts` and `apps/native/src/components/`. The route `/gallery` (`com.fissa://gallery`) shows every component in its states: open it after you change one.

## Principles

1. **One dark room per party.** The screen is the party theme's darkest colour. The theme's bright colour marks what the member can do and what is theirs.
2. **The queue is the screen.** What plays now and what comes next are always in view. Other things come as a sheet or a banner on top.
3. **One loud thing per screen.** One primary button, at the bottom. The others are outline, quiet or text.
4. **Light means "look here".** A light card, sheet or bar (the theme's lightest colour) is for a moment that needs an answer: arrivals, leaving, "added".
5. **Say who.** A song shows who added it. A count shows whose votes.
6. **The platform's own parts first.** A control or a piece of navigation that iOS and Android already have is theirs, not ours. See "Native first".

## Native first

`fissa.pen` sets the layout, the words and the colours. What a control looks like and how it moves belongs to the platform: SwiftUI on iOS, Material on Android, through Expo UI (`@expo/ui`) and the native navigators of `expo-router`. A drawn copy of a platform control is not accepted in review.

| Part | What it is on the device | Where |
|---|---|---|
| The party's tabs | `NativeTabs`: the system tab bar with Queue, Add and Settings. Who's here is not a tab: it opens from the faces above the queue | `app/(party)/_layout.tsx` |
| Header, back, close | The native stack header. iOS modals get a `Stack.Toolbar` Close button; Android has its back arrow | `app/_layout.tsx`, `CloseButton` |
| Search | The header's search bar (`Stack.SearchBar`). The list under it is the screen's one scroll view, so iOS can move it under the header | `app/(party)/add/` |
| Settings | The system's grouped list: `FieldGroup` with `ListItem` rows (a SwiftUI form, a Material connected list) | `app/(party)/rules.tsx` |
| A question | `ask`, `askThen` and `tell`: the system alert on iOS, a Material 3 dialog on Android (`Asker`, in the root layout) | `lib/ask.ts` |
| What to do with one thing | A system menu on the thing itself (`MenuView`), such as a face in "Who's here" | `PersonTile` |
| `Button` | SwiftUI `Button` (prominent, bordered, borderless), Compose `Button`, `OutlinedButton`, `FilledTonalButton`, `TextButton` | `Button.ios.tsx`, `Button.android.tsx` |
| `Toggle` | The system switch | `Toggle.tsx` |
| `Stepper` | A number in the system menu (`MenuView`) | `Stepper.tsx` |
| `Segmented` | The system segmented control; Material segmented buttons on Android | `Segmented.tsx`, `Segmented.android.tsx` |
| `Sheet` | The system bottom sheet. Its content is React Native inside an `RNHostView`: without that host it is drawn but does not answer a touch | `Sheet.tsx` |
| `Icon`, `Glyph` | SF Symbols on iOS, Material Symbols on Android. `Icon` in a React Native view, `Glyph` inside a platform control | `Icon.tsx`, `Glyph.tsx` |

Rules for a native part:

- A platform part goes inside `Native` (the Expo UI `Host`), which passes the party's colour as the seed.
- Text on the accent is `onAccent`, also where the platform would write white: the accents are too bright for white.
- If the platform has no colour option that can be read, the part keeps the system's colours (the iOS segmented control).
- `Button.tsx` is the drawn fallback for the web. Do not use it as the model for new work.
- A sheet is for a choice with content (a list of people, a text field, a switch). A plain yes or no is `ask`.
- The root layout sets a dark navigation theme. Without it iOS draws the header's glass, buttons and search field for a light screen.
- In a platform list, a React Native control at the end of a row needs an `RNHostView` on Android (iOS adds it). The shared `Picker` and a `Switch` with a `label` take the whole row on Android: use `Stepper` and a `Switch` without label.

Ours, and drawn by us, is what only Fissa has: what plays now, queue rows and votes, the duel, covers, faces, pills, banners and cards.

Not native yet: the wrap-up screen's choices (drawn radio rows), the rows of the name, speaker and points screens (`Row`), and the progress bar. The Queue tab and the Who's here screen keep a drawn title; Add has the header's.

## Colour

A party has one of six themes. The invite picks it (`colorsFor(invite)`); without a party the app uses Pinkey. Components read colours with `useColors()` and never hold a theme colour themselves.

| Theme | 900 `background` | 500 `accent` | 100 `text`, `light` | Gradient end |
|---|---|---|---|---|
| Pinkey | `#150423` | `#FF5FE5` | `#FFCAF7` | `#FF5F72` |
| Orangy | `#1C0A00` | `#FF5F5F` | `#FFC9C9` | `#FF995F` |
| Greeny | `#021600` | `#5FFF95` | `#CBFFE3` | `#5FFFEC` |
| Blueey | `#001428` | `#5FB2FF` | `#CBF9FF` | `#18FFF1` |
| Sunny | `#241800` | `#FFAD33` | `#FFC9C9` | `#DFFF5F` |
| Limey | `#0B1A00` | `#CCFF5F` | `#FFFED9` | `#BCFF4E` |

Tokens on `Colors`:

| Token | Value | Use |
|---|---|---|
| `background` | theme 900 | The screen |
| `surface` | white 4% | Cards, rule lists |
| `raised` | white 8% | Fields, quiet buttons, the active tab |
| `line` | white 8% | Borders and dividers on dark |
| `bar` | 900 mixed with 9% of 500 | The tab bar, dark sheets |
| `text` | theme 100 | Text on dark |
| `muted` / `faint` | white 56% / 44% | Second lines / section labels |
| `accent` / `onAccent` | theme 500 / theme 900 | Primary fills / text on them |
| `tint` / `tintLine` | accent 12% / 38% | The member's own row or card |
| `light` / `onLight` / `onLightMuted` / `lineOnLight` | theme 100 / 900 / 900 69% / 900 13% | Light cards and sheets |
| `gradient` | 500 to gradient end, 135° | Cover and face placeholders, the host card |
| `problem` (+ `problemTint`, `problemLine`) | `#FF5F72` | Something is wrong and the member can fix it |
| `warning` | `#FFAD33` | Waiting: reconnecting, points, boosts |
| `ok` | `#5FFF95` | Done |
| `scrim` | black 63% | Behind a sheet |

Text inside a light card or sheet turns dark by itself: `Card kind="light"`, `Sheet` and `Banner` wrap their children in `OnLight`, and `Text`, `Button`, `Row`, `Toggle` read it with `useOnLight()`.

## Type

Inter, four weights, loaded in `app/_layout.tsx`. Android does not pick a custom font by weight: use `font.regular`, `font.medium`, `font.semibold`, `font.bold`, or a `Text` variant. Do not set `fontWeight`.

| Variant | Size / line | Weight | Use |
|---|---|---|---|
| `display` | 28 / 34 | bold | Screen and sheet titles |
| `title` | 26 / 31 | bold | The room's name |
| `headline` | 22 / 27 | bold | The song that plays |
| `heading` | 20 / 24 | bold | "Up next" |
| `subhead` | 18 / 22 | bold | Card and empty-state titles |
| `button` | 17 / 21 | bold | Large buttons |
| `item` | 15 / 18 | bold | A song's name |
| `label` | 15 / 18 | medium | Rule and option rows |
| `body` | 15 / 20 | regular | Running text |
| `strong` | 14 / 17 | bold | Scores, tab labels, banner titles |
| `small` | 13 / 17 | regular | Hints under titles |
| `caption` / `captionStrong` | 12 / 15 | regular / bold | Second lines, small buttons |
| `overline` | 11 / 13 | bold, capitals | Section labels |

## Space, radius, shadow

- `space`: `xs` 4, `s` 8, `m` 16, `l` 24, `xl` 40. A screen has 24 at the sides and 24 between sections.
- `radius`: `s` 10 (covers), `m` 14 (fields), `l` 16 (rows, banners), `xl` 20, `xxl` 24 (cards), `sheet` 32, `pill` 999 (buttons, chips, tabs).
- Shadow only under things that float: the now-playing cover and the tab bar.
- Gradients are the `backgroundImage` style (`gradient(color)`), not a library.
- Content is one column of at most `COLUMN` (560). See "Layout".

## Icons

The platform's symbols, through `Icon` (`<Icon name="arrow-up" size={20} />`). A name is the app's own (`IconName`); `symbols` in `Icon.tsx` gives each its SF Symbol and its Material Symbol, and a new icon is a new line there. iOS has the symbols in the system. Android draws them from the Material Symbols font that `expo-symbols` brings; a Compose control (a button, a list row) needs a drawable from `@expo/material-symbols`, listed in `drawables.android.ts`. Sizes: 14 in small buttons and steppers, 16 in vote arrows, 18 in rows, 20 in buttons. No emoji as icon.

## Components

| Component | What it is |
|---|---|
| `Screen` | Safe area, background, side padding, optional scroll and a fixed `footer`; `bar` for news on the light colour, edge to edge at the bottom, right above the tab bar ("2 songs added"); `tabbed` in a party tab, `headed` under a native header. It keeps the content, the footer and the bar to one column in the middle of a wide window; `wide` lets the Queue tab grow to two |
| `Text`, `Title` | Type variants and tones |
| `Button` | `primary`, `outline`, `quiet`, `ghost`; `large` (57 high, full width) or `small` (31 high pill, such as "Add" and "Vote"); `busy`, `disabled`; `tone="problem"` |
| `IconButton` | Round: `plain`, `filled`, `outline`, `soft` |
| `Cover` | Album art, or the theme gradient without one |
| `Avatar`, `AvatarStack` | A face or an initial; a stack with "+9" |
| `Card` | `plain`, `outline`, `dashed`, `tint`, `light`, `gradient` |
| `Pill`, `Badge` | A status word; a count |
| `Banner` | `light` (arrivals), `strip` (one line), `problem` (with an action), `pending` (reconnecting) |
| `Sheet` | The system sheet, `light` or `dark` |
| `Row` | Icon, label, hint, and a value, control or chevron at the right |
| `Stepper`, `Toggle` | A number menu and a switch for the right of a `Row` |
| `Segmented` | The segmented control under the search bar and on the points screen |
| `ProgressBar`, `Skeleton` | Progress, also in segments; a loading placeholder |
| `EmptyState` | Icon, title, body, one or two actions; `boxed` for a dashed card |
| `NowPlaying` | The card with what plays; a dashed card when nothing does |
| `QueueRow` | Cover, name, "artist · adder", up, score, down |
| `SongName`, `Explicit` | A song's title with the explicit mark after it: "E", and Spotify's "19" badge in South Korea |
| `SpotifyLink` | Spotify's full logo and "OPEN SPOTIFY", or "GET SPOTIFY FREE" on a phone without the Spotify app |
| `SongSheet` | A closer look at a song or playlist from a list: the whole title and the link to it on Spotify |
| `Legal` | One line and two links, to the terms of use and the privacy policy |

Rules:

- The member's own vote fills its arrow with the accent. Pressing it again takes the vote back.
- The member's own song has the tint fill and border. Its second line can say when it plays: "yours · in about 5 min".
- A score has its sign: "+5", "0", "−2".
- Touch targets are at least 44 high; small controls get the rest from `hitSlop`.
- Each control has an accessibility label that says what it does to what ("Vote Levitating up").
- A song's title is drawn with `SongName`, never with a bare `Text`: it carries the explicit mark.
- Where a cover or a title from Spotify shows, a `SpotifyLink` shows too: with the one song that plays or is looked at, and once above each list. It is Spotify's white logo, so it stands on a dark surface only, at least 70 wide, with 11 clear around it.

## States

Every screen has these, and a component for each:

| State | Component |
|---|---|
| Loading | `Skeleton` in the shape of what comes; `Button busy` |
| Empty | `EmptyState` with what to do next |
| Wrong, and the member can fix it | `Banner kind="problem"` with an action |
| Waiting (offline, reconnecting) | `Banner kind="pending"`; say what is kept |
| Done | The thing itself changes (a filled arrow, a check); the light `Screen bar` at the bottom for "added" |

## Copy

- The app says **room** and **song** ("For this room", "3 songs · 9 min"). The party itself is a **fissa** ("Leave fissa"). Code and logs keep `track` and `party`.
- Speak to the member as a friend in the room: "Heading home?", "The dancefloor is empty", "Stay a bit longer".
- Say what happens and what is kept: "The party goes on. Your 3 songs stay in the queue."
- When something stops, say who can fix it: "Only Mila can start it again."
- Buttons are a verb and its object, one to four words: "Find songs that fit", "Ping Mila".
- Sentence case. No exclamation marks, no "successfully", no "please wait", no "an error occurred".
- Times are rough and human: "in about 5 min".

## Layout

- Phone first, portrait, 390 wide in the designs. One build serves the phone, the tablet and, as the iPad app, the Mac.
- A screen is one column of at most 560 (`COLUMN`), in the middle of a larger window. `Screen` does this for its content, its footer and its bar. A screen does not set a width of its own.
- A window of at least 700 wide and 600 high is wide (`useWide`): a tablet upright or on its side, a Mac window. A phone on its side is not: it keeps the one column.
- In a wide window the Queue tab has two columns, at most 900 (`WIDE`) together: what plays at the left, 320 wide, with `NowPlaying` in the `stack` layout and a cover of 260; the queue beside it. It is the only screen that sets `Screen wide`.
- On an iPad or a Mac, in a wide window, a modal screen with a header (the speaker, the invite) is the platform's form sheet: a panel in the middle. On a phone it is a page that slides up. The wrap-up has no header and stays a page everywhere: in a form sheet its scrolling content does not show (react-native-screens 4.31). Android keeps the page too: its form sheet is a bottom sheet and was not looked at.
- The platform places its own parts. On an iPad the tab bar is at the top, a `Sheet` is a panel in the middle, and the search field of the Add tab is as wide as the window.
- The tab bar and the primary button stay above the home indicator (`Screen footer`). On a tall tablet the button is far below a short form: the rule holds there too.
