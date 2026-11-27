# Albion Gathering Companion

A macOS companion for gatherers in [Albion Online](https://albiononline.com). It watches your
own play, then tells you where to gather your resource, what your bag is worth, whether to sell
raw or refine with focus, and keeps a small daily checklist.

Pick a **resource** (fiber, wood, hide, ore, stone), a **style** and your **home city**:

| Style | What the app plans for you |
|---|---|
| Gather and sell raw | Best zones for your resource, best city and price to sell |
| Refine with focus | Your resource's bonus city (53.9% return with focus), a focus plan, a refining ladder by tier from live prices |
| Bank and haul | Bank T4+ at home, walk it to the bonus city on set days over an all-blue route, refine and sell there |
| Chill | Quiet blue zones for your resource; mark your own "chill zones" |

Also: a mini map of **your own** past harvests in the zone with the areas you harvested most,
session / today / week earnings, a bank ledger, a teleport-fee-aware bag advice, the zone's spawn
table from the game files.

## What it does and does not do

- **It is not a bot.** It never plays for you: no auto-gathering, no auto-farming, no walking,
  no clicks, no key presses, no macros. Every action in the game is yours; the app only reads
  and advises, in its own window.
- **Passive only.** It reads the game's own network traffic on UDP port 5056, like the
  [Albion Data Project](https://www.albion-online-data.com) client and damage meters do.
- It **never** reads game memory, sends input, automates play, modifies traffic, or draws over
  the game (no overlay). It runs in its own window.
- **No radar.** It never shows other players, nor live positions or counts of resource nodes.
  The map shows only where *you* harvested before.
- **No uploads.** Prices are read from the public Albion Data Project API. Your data stays on
  your Mac.

Sandbox Interactive tolerates passive tools of this kind but does not officially support or
approve any third-party software. Use it at your own risk. This project is not affiliated with
Albion Online or Sandbox Interactive GmbH.

## Install

One command (macOS 15 or later). It installs what is missing (Xcode Command Line Tools, Rust),
builds the app from this repo into `~/Applications`, then sets up the capture helper and asks for
your password. Run it again to update.

```sh
curl -fsSL https://raw.githubusercontent.com/ozanberkpolat/albion-gathering-companion/main/install.sh | sh
```

Prefer to read it first? `install.sh` is in this repo.

### By hand

Requirements: macOS 15 or later, Xcode Command Line Tools (`xcode-select --install`), Rust
([rustup](https://rustup.rs)), Python 3.

```sh
git clone <this repo> && cd albion-gathering-companion
sh scripts/fetch-data.sh            # game data from ao-bin-dumps, world data from Albion Free Market
sh scripts/mac-app.sh               # builds and installs ~/Applications/Albion Gathering Companion.app
sudo sh scripts/install-capture.sh  # the capture helper (see below)
```

Start Albion, change map once, and the app picks you up.

**The capture helper** is a small root LaunchDaemon that captures only UDP port 5056 and hands
the frames to a socket owned by your user (0600). It parses nothing and has no network access
of its own. Remove it with `sudo sh scripts/install-capture.sh --uninstall`.

The app is ad-hoc signed (built on your Mac), so Gatekeeper does not get involved.

## Credits

- Photon protocol decoding and event codes are ported from
  [AFMDataClientCore](https://github.com/JPCodeCraft/AFMDataClientCore) by JPCodeCraft
  (see [AlbionDataAvalonia](https://github.com/JPCodeCraft/AlbionDataAvalonia)); under its
  licence, this project is free for non-commercial use and stays open source.
- Game data: [ao-bin-dumps](https://github.com/ao-data/ao-bin-dumps), world locations:
  [Albion Free Market](https://albionfreemarket.com). Downloaded at build time, not included.
- Prices: [Albion Data Project](https://www.albion-online-data.com).
- Titles in [Cinzel](https://github.com/NDISCOVER/Cinzel) (SIL Open Font License 1.1, see
  `app/fonts/OFL.txt`).

## Licence

Distributed under the licence in [LICENSE](LICENSE) (inherited from AFMDataClientCore): free to
use, copy and modify; **no commercial use or paid distribution**; redistributions must stay open
source, keep the licence unchanged and link back to the original repositories.
