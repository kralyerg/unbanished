# Fork plan: OpenBA's features in Un-Banished

Status: draft, 2026-11-29. This page is for the `kralyerg/unbanished` fork. The upstream project
(tanepiper/unbanished) is not taking changes at the moment, so the fork does not follow its
contribution rules where they would block this plan. The licences (MIT or Apache-2.0) and their
notices stay.

## Goal

Un-Banished gets everything OpenBA offers, and as a result reads both retail saves and OpenBA
saves. Save loading is the end result, not the first step.

OpenBA ([fran-cap/OpenBA](https://github.com/fran-cap/OpenBA)) is a C++ port of the retail
program with about 80 optional extensions and 37 bug fixes. Un-Banished is a separate Rust engine.
The fork takes OpenBA's features as the specification and writes them again in Rust.

## Rules for the fork

1. **Write from behavior, not from source.** Un-Banished contains no code from the original game.
   OpenBA's C++ is a port of the original program, so it is not copied or translated line by line,
   and its retail addresses are not reused. Each feature is built from its written description
   (OpenBA's `docs/extensions/handins/*.md`, `docs/retail_bugs.md`) and from what the Un-Banished
   port already does. (Open question: confirm the OpenBA licence terms before reusing any text.)
2. **The core stays exact where it can.** The simulation keeps matching 1.0.7. A change is a
   marked `Deviation:` in `docs/DEVIATIONS.md`, as before.
3. **`--vanilla` still means the original game.** It turns the fork's fixes and built-in changes
   off for that run, so the compatibility and replay suites keep passing against the original.
4. **Player-driven features add state, never change an untouched game.** A town that never uses
   them is saved exactly as retail saves it.

## Three kinds of OpenBA feature

OpenBA has about 80 extensions, but only a few change a game by being on. Sorting them is what
keeps the work small.

| Kind | What it is | How the fork handles it |
|---|---|---|
| Built in | Bug fixes, and the few extensions that change play with no player action | Core code, on by default, off in a `--vanilla` run. No switch, no Options row |
| Player-driven | A window, a page, a view or a setting the player must open to change anything | Added as features. State goes in the save tail. A town that never uses it is unchanged |
| Not needed | Rendering and performance work that is tied to OpenBA's own renderer and threading | Skipped, or redesigned for Un-Banished's own renderer if wanted |

### Built in: the extensions that change play by default

| OpenBA row | Effect | Notes |
|---|---|---|
| `walk_on_ice` (class C) | Citizens and animals cross a lake while it is frozen in winter. Rivers stay a barrier | Also needs the ice itself (`winter_ice`, a drawing feature) and its saved state |
| `recipe_skip` (B) | A workshop that makes several recipes keeps working on the others when one is at its limit | |
| `boat_lane` (B) | Trade boats sail a smooth lane down the middle of the water | |
| `river_channel` (B, off by default) | On a new map a river thinner than two tiles gets a two-tile channel. The same seed gives a different map | Offer as a new-game option, or leave out |

### Per-town flags (a small lock set)

OpenBA saves record which of these were on when the town started. To load such a town faithfully
(a town saved with `walk_on_ice` off must not start to freeze over for walkers), the fork keeps a
few per-town booleans for the built-in changes above: on in a new game, read from the save when
one says otherwise, written back on save. There is no Options page and no registry of rows for
them yet. A fuller framework is added only if per-town switches are wanted later.

### Perf-only rows (class B): not needed

`fast_paths`, `path_workers`, `anim_batch`, `walk_batch_grid`, `spread_warmth`, `drain_split`.
They diverge a replay by timing or tie-breaking but are not meant to change balance. Un-Banished
has its own simulation and renderer, so none are ported.

## The 37 fixes

Each is a built-in change in the core, with a `Deviation:` entry, a test, and a `--vanilla` path
back to retail. Before each one, the port is checked for the bug: Un-Banished is 1:1 with retail
and probably has it, but a fix is only written for a bug the port actually shows. Section numbers
are OpenBA's `docs/retail_bugs.md`.

**Changes simulation results (do first, these matter for play)**

| § | Bug |
|---|---|
| 3 | A tavern visit can count the wrong good as consumed (**not in the port**: `people/happiness.rs` takes the material before subtracting) |
| 6 | The employment allocator rates a never-measured commute as free (**done**: `behaviour/commute/jobs.rs`; unit-tested only) |
| 11 | A crop field stays in the planting state when its last slots cannot be planted (**done for slots with no walkable neighbor**: `production/farm/planting.rs`; the all-done trigger and a slot only some farmers cannot reach are not handled; unit-tested only) |
| 14 | Ties in the job and house allocators follow memory addresses (**not in the port**: the allocator keys its sets by index, in `BTreeSet`/`BTreeMap`) |
| 17 | A building with no absorb component, placed over resources, never finishes while storage is full (**done**: `town/storage.rs`, `town/clearing.rs`; a citizen carries a pile no store takes out of a site whose footprint holds only piles; unit-tested at the decision level only, the full scenario was not run) |
| 18 | A synchronous path query waits for every citizen search queued before it (**not in the port**: no pathfinder thread or command queue) |
| 19 | A citizen who reaches another land zone over water or mountain cannot walk back, and starves (**done**: `behaviour/stranded.rs`, `behaviour/agents/thinking.rs`, `path/src/pathfind.rs`; trigger and anchor as OpenBA rules them; unit-tested only, no stranded citizen was run) |
| 20 | The Firefighter achievement asks for 20 wells and is awarded at 40 (**done**: `crates/sim/src/achievements.rs`) |
| 21 | Selecting a crop field, orchard or pasture crashes when the town names a crop it cannot find (**not in the port**: start and load both skip an entry that does not resolve) |
| 22 | Nomads whose walk to the town hall fails count as arrived and become citizens where they are stuck (**done**: `people/immigration/nomads.rs`; unit-tested only) |
| 24 | A trading post on auto-trade gives the merchant whole stacks of goods he does not buy (**done**: `commerce/trade/deals.rs`; unit-tested only) |
| 25 | A production worker hauls an input to a nearly full workplace, is refused, and carries it back (**done**: `work/produce/cycle.rs`, asks for what the workplace has room for; several workers fetching at once can still overfill; unit-tested only) |
| 26 | A cancelled building site loses most of its delivered materials (**done**, checked only by unit test of the ring geometry: no game data on this machine to run a cancelled site) |
| 34 | "Increase priority" ranks behind earlier priorities after a save is loaded (**not in the port**: the index is rebuilt from each job's key; pinned by a test) |
| 36 | Who acts first, and some choices between equals, follow memory addresses (off by default in OpenBA) (**mostly not in the port**: entities run by index. Open: the temperature noise is seeded from the clock on a new game and a load, deliberately as the original does, `nature/environment.rs`; the follow-speed, leisure and cleanup picks were not read) |

**Notices, saves and mods**

| § | Bug |
|---|---|
| 9 | A mod package larger than 2 GiB crashes the content load (see the 31-bit offsets in `crates/formats/src/pkg.rs`) |
| 23 | A Mods change is lost after a crash, and a change made in a game is undone at the next menu |
| 27 | A save that cannot be written fails silently, and a failed overwrite destroys the previous save |
| 28 | A trading post whose dock boats cannot reach never trades, and nothing says why |
| 29 | The debug panel's "spawn citizens" button freezes a town whose storage has no use node |
| 30 | Hostile saves, packages, resources and settings: unbounded input |

**Interface and drawing (low risk)**

| § | Bug |
|---|---|
| 1 | Status icons slide in from the map origin for one tick |
| 2 | The residence panel's "go to" button reads past a storage component |
| 4 | The starter storage barn floats above the ground |
| 5 | Open dialogs flash to a corner when the UI scale is applied |
| 7 | Rocks on a slope float on their downhill side |
| 8 | "Red squares": cells that turn unbuildable and stay that way |
| 10 | A graphics device lost before the main menu crashes the recovery |
| 12 | A dragged slider snaps back when the pointer strays off it |
| 13 | A panel at the screen's edge jumps for one frame when it is moved |
| 16 | A selected entity's outline shows one frame before its panel |
| 31 | The minimap's camera outline loses a side when a corner lies off the map |
| 32 | A terrain decal under the water level keeps its dark underwater tint through the fog |
| 33 | Shadows pulse while the camera zooms |
| 35 | A tall hill across the water is missing from the reflection while the camera is low |
| 37 | The camera slides up and to the left while the game window has no focus |

§15 (the sprite capture utility) does not apply. Several drawing and interface bugs belong to
OpenBA's own renderer and may not exist in Un-Banished at all.

## Saves

- **Retail saves** load and are written back byte for byte.
- **OpenBA's save tail** (the `EXTS` chunk after the last retail record in block 1, see
  Banished-Interop-Spec `docs/saves/save-tail-v2.md`) is read, checked (length and CRC-32) and kept
  with the loaded state (`GameState::tail`, `crates/formats/src/save_tail.rs`). Stage 1 is built.
- **What happens to each extension on load and save** is decided by `crates/sim/src/save_tail.rs`:

| Disposition | Which extensions | On loading | On saving |
|---|---|---|---|
| Keep | Only hold what the player set: restricted foods, item priority, item limits, trader request, storage filter, tool names, family tree, map overlays | No question | The record is written back as it was (inert until the feature is built) |
| Ignore | No effect on play here: pathfinding and animation speed work, camera, higher limits, river channels, terrain editor, screenshots, renamed mods | No question | Left out |
| Warn | Changes how the town plays and is not built yet (walk on ice, recipe skip, boat lane), or is not known (such as extra flags and limits) | The original's "mods missing" question for that entry | Left out, so the save does not claim rules the game did not apply |

  Host records (the toolbar window and so on) travel beside any kept record. A save that keeps
  nothing is written exactly as the original writes it. When a feature is built, its id moves to
  Keep (or leaves the list, as a built-in change needs no record).
- **Deviation from the interop spec:** a reader that does not know an extension must refuse the
  town. Here the player is asked, as for a missing mod, and may go on.
- **Checked on a real OpenBA autosave:** 25 extension records in a 937 KB tail, read, and written
  back byte for byte. Retail saves are unchanged.

## Order of work

0. **This page, and a shared list of what the fork keeps.** (done: this draft)
1. **Save tail: read, keep, write.** Done (see Saves).
2. **The 15 simulation fixes** in the table above, one at a time, each with a test.
   Switch: `unbanished_sim::fixes::retail()`, set by `--vanilla`; a fix reads it and keeps the original's result when it is on.
3. **The built-in changes** (`walk_on_ice`, `recipe_skip`, `boat_lane`) and the small per-town flag set.
4. **Notices, saves and mods fixes.**
5. **Player-driven features**, most visible first: storage filter, item priority, restricted
   foods, trader request, item limits, then the windows and views (building finder, storage
   metrics, dynamic professions, family tree, map overlays, and so on). They need the UI
   framework and the save tail.
6. **Interface and drawing fixes**, as the bugs show up.
7. **Only if wanted:** a full extension framework (registry, Options page, lock for the game's
   lifetime), and OpenBA's visual extensions (water, trees, clouds, depth of field).

## Open questions

- Does a new embedded dialog load without changing how packages are read? (Not verified.)
- Does the full save-writing path keep unknown bytes after the last record? (The decoder skips them;
  the writer was not read.)
- OpenBA's licence terms for reusing its written descriptions.
- Whether a "game rules" list on the New Game screen is wanted for the built-in changes.
