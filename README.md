<div align="center">

<img src="app/icon/icon-1024.png" width="128" alt="Albion Gathering Companion icon">

# Albion Gathering Companion

**Gather smarter in Albion Online.**<br>
A quiet macOS companion that watches your own play and tells you where to gather,<br>
what your bag is worth, and whether to sell raw or refine with focus.

![macOS 15+](https://img.shields.io/badge/macOS-15%2B-3b2a19?style=flat-square&logo=apple&logoColor=white)
![Rust + SwiftUI](https://img.shields.io/badge/Rust%20%2B%20SwiftUI-855519?style=flat-square)
![Passive only](https://img.shields.io/badge/passive-no%20bot%20%C2%B7%20no%20overlay%20%C2%B7%20no%20radar-2e7532?style=flat-square)
![Non-commercial](https://img.shields.io/badge/licence-non--commercial-a98d64?style=flat-square)

```sh
curl -fsSL https://raw.githubusercontent.com/ozanberkpolat/albion-gathering-companion/main/install.sh | sh
```

<img src="screenshots/today.png" alt="Today: the daily checklist, where to gather and what to do next">

</div>

---

## Why

Gathering in Albion is a loop: go out, fill the bag, come back, decide what to do with it.
The decisions are where the silver is: *which zone, which tier, sell or refine, which city, is
the teleport worth it, is my focus being wasted?* This app answers them from **your own play**
and **live market prices**, in a window next to the game.

## What you get

| | |
|---|---|
| **Your profile** | Pick a resource (fiber, wood, hide, ore, stone), a style, your home city, server and whether you have premium. Everything below follows it. |
| **Where to gather** | Zones whose main resource is yours, within the risk you allow (blue and yellow by default, red if you opt in). Mark zones as chill (white) or danger (red, sorted last). |
| **Your bag, priced** | Each stack: sell raw here, sell where it pays most, or refine with focus. Taxes, listing fee, station fee and teleport costs included. |
| **Refining ladder** | Per tier, what a full 30,000 focus of buy, refine and sell needs and brings, from live prices. It marks the tier your wallet can afford. |
| **Daily checklist** | Built from your style and ticked by itself from the game: gathered, banked, sold, bonus-city visit, island. |
| **Your own map** | Where *you* harvested in this zone over all sessions, with the areas that paid best. Enchanted finds in their in-game colours. |
| **Earnings** | This session, today and this week: time, units, silver per hour, wallet change, fame. Plus a bank ledger. |
| **Route planner** | A world map drawn from the game's zone data (no game art). Click any zone: a safe (all blue) or fast route from where you stand, around zones you marked as danger. |
| **Focus budget** | Sized to the focus you have now: water your island first when it pays more per focus, then the exact buy list for the best refining run. Type the prices you see in game to replace the live ones. |
| **Bag and bank advice** | Every raw stack, in your bag or your bank, with what to do with it in one line: sell here, walk it to a better city, or refine it, and how much more that brings than selling here. Tell it you walk and city legs cost no teleport. |
| **Island** | Your plants and crop, silver a day, focus split between watering and refining, and how fast the next island level pays back. A notification when your crops are ready. |
| **Map filter** | Show the zones with a resource at a tier (say T5 fiber) and route to the nearest one. |
| **Is premium worth it?** | Premium's silver cost at today's gold price against what it brought you in the last 30 days. |
| **Labourer journals** | The most profitable journal tier for your resource, and what your gathering fame would have filled. |
| **Haul trips** | Kilograms in the bank and how many trips they take at your carry weight. |
| **Market** | A watchlist of prices in every royal city: sell, instant buy order, units per day. Prices you see in the game's market window show live; the rest come from the Albion Data Project with their age. |
| **Trade** | Flipper between markets, a Black Market list built from the buy orders you browse in game (what to buy in Caerleon with the silver you have), a farming advisor (sell raw or refine, with or without focus) and salvage & combine checks (artifacts to runes, souls and relics; dungeon maps to higher maps). Nothing is bought or sold for you. |
| **Routes** | On haul days, the walk from home to your resource's bonus city: safe (all blue) and, when shorter, fast (through yellow). Trade routes show both too. |

| Your own map | Your bag, priced |
|---|---|
| <img src="screenshots/zone.png" alt="Zone page: map of your own harvests with the best areas"> | <img src="screenshots/earnings.png" alt="Earnings: this week, the bank and what to do with each stack in the bag"> |

<img src="screenshots/guide.png" alt="Guide: the refining ladder for your resource">

### Styles

| Style | For players who… |
|---|---|
| **Gather and sell raw** | want the simplest loop: best zones, best city and price to sell. |
| **Refine with focus** | have premium: refine in the bonus city (53.9% return with focus) and sell the refined goods. |
| **Bank and haul** | gather near home, bank it, and walk it to the bonus city a couple of times a week. |
| **Chill** | gather with half an eye on the game: quiet blue zones and your own "chill zone" marks. |

## Plays fair

> **It is not a bot.** It never plays for you: no auto-gathering, no auto-farming, no walking,
> no clicks, no key presses, no macros. Every action in the game is yours.

- **Passive only.** It reads the game's own network traffic on UDP port 5056, like the
  [Albion Data Project](https://www.albion-online-data.com) client and damage meters do.
- **Nothing over the game.** No overlay, no game memory reading, no traffic changes. It lives in
  its own window.
- **No radar.** Never other players, never live node positions or counts. The map shows only
  where *you* harvested before.
- **No uploads.** Prices come from the public Albion Data Project API; your data stays on your Mac.

Sandbox Interactive tolerates passive tools of this kind but does not officially support or
approve any third-party software. Use it at your own risk. Not affiliated with Albion Online or
Sandbox Interactive GmbH.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/ozanberkpolat/albion-gathering-companion/main/install.sh | sh
```

The installer adds what is missing (Xcode Command Line Tools, Rust), builds the app from this
repo into `~/Applications`, then sets up the capture helper and asks for your password. Run it
again to update. Prefer to read it first? It is [install.sh](install.sh).

Then start Albion and change map once.

<details>
<summary><b>Install by hand</b></summary>

Requirements: macOS 15 or later, Xcode Command Line Tools (`xcode-select --install`), Rust
([rustup](https://rustup.rs)), Python 3.

```sh
git clone https://github.com/ozanberkpolat/albion-gathering-companion.git
cd albion-gathering-companion
sh scripts/fetch-data.sh            # game data (ao-bin-dumps) and world data (Albion Free Market)
sh scripts/mac-app.sh               # builds and installs ~/Applications/Albion Gathering Companion.app
sudo sh scripts/install-capture.sh  # the capture helper
```

</details>

<details>
<summary><b>The capture helper</b></summary>

A small root LaunchDaemon that captures only UDP port 5056 and hands the frames to a socket owned
by your user (0600). It parses nothing and makes no network connections. Remove it with
`sudo sh scripts/install-capture.sh --uninstall`. The app itself is ad-hoc signed on your Mac, so
Gatekeeper does not get involved.

</details>

## How it works

```
Albion client ──UDP 5056──▶ capture helper (root, read-only) ──socket──▶ agent (Rust)
                                                                          │  decodes Photon,
                                                Albion Data Project ◀─────┤  tracks your session,
                                                (public prices)           │  prices your options
                                                                          ▼
                                                            SwiftUI window (Today · Zone · Earnings · Guide)
```

## Credits

- Photon decoding and event codes are ported from
  [AFMDataClientCore](https://github.com/JPCodeCraft/AFMDataClientCore) by JPCodeCraft (see also
  [AlbionDataAvalonia](https://github.com/JPCodeCraft/AlbionDataAvalonia)).
- Game data: [ao-bin-dumps](https://github.com/ao-data/ao-bin-dumps); world locations:
  [Albion Free Market](https://albionfreemarket.com). Downloaded at build time, not included.
- Prices: [Albion Data Project](https://www.albion-online-data.com).
- Titles in [Cinzel](https://github.com/NDISCOVER/Cinzel) (SIL Open Font License 1.1,
  `app/fonts/OFL.txt`).

## Licence

Under the licence in [LICENSE](LICENSE), inherited from AFMDataClientCore: free to use, copy and
modify; **no commercial use or paid distribution**; redistributions must stay open source, keep
the licence unchanged and link back to the original repositories.
