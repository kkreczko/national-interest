# Releases, installers and updates

## What a player gets

- `NationalInterest-Setup.exe`: the Windows installer (NSIS, per user, no administrator rights, `tools/installer/windows.nsi`).
- `install-linux.sh`: the Linux installer (`tools/installer/install-linux.sh`); it downloads the full archive, checks its SHA-256 and installs into `~/.local/share/national-interest`.
- `NationalInterest-<platform>-x86_64.zip`: the whole game as a plain archive.
- `NationalInterest-<platform>-<part>.zip`: the same game in five parts, used by the updater.
- `manifest.json` and `linux.txt`: what the newest build is.

## Layout of an installed game

```
<install>/
  national-interest(.exe)   the launcher (crates/ni-launch), the only thing shortcuts point at
  current                   the build in use
  previous                  the build used before, kept for going back
  pending                   a build that is staged and waits for the next start
  trial                     present until a newly adopted build has reached its main menu
  failed                    a build that did not start and is skipped from then on
  launcher.log
  versions/<build>/         one complete game: engine, NationalInterest.pck, map/data, ni-server, data, build.json, parts.json
```

Saves and settings are not here: they stay in the user's configuration directories, so no update touches them.

## The launcher

`crates/ni-launch` has no dependencies. On every start it: replaces itself with `national-interest.new` if the updater left one; adopts `pending` (the old `current` becomes `previous`, and `trial` is written); deletes every version other than `current` and `previous`; starts the game with `NI_INSTALL` and `NI_BUILD` in the environment and waits for it. If the game exits with code 75 it starts again (that is how "Restart and update" works). If a build on trial exits with an error within 25 seconds, the launcher writes its number to `failed`, goes back to `previous` and starts that.

## The updater in the game

`client/core/updater.gd` (autoload `Updater`) is active only in an installed game (`NI_INSTALL` set and a `build.json` next to the engine). It asks `<feed>/manifest.json`, where `feed` is baked into `build.json` (`NI_FEED` overrides it for trials). For a newer build it compares each part's `id` with the installed version's `parts.json`: parts with the same id are copied from the installed version, the others are downloaded, checked against their SHA-256 and unpacked into `versions/.partial`, which is renamed to `versions/<build>` only when complete. Then `pending` is written and the menu offers the restart. Modes: `auto` (download without asking), `ask`, `off`; the setting is in the settings panel. When the menu opens, the game deletes `trial`, which tells the launcher that the build works.

The map data (`client/map/data`) is not inside the `.pck`: it ships as plain files in `map/data` next to the engine, and `Updater.map_data` points at it. In the editor the same files are read from `res://map/data/`.

## Parts and the manifest

`tools/package_parts.py` sorts the files of a staged game into `engine` (the Godot binary), `client` (`NationalInterest.pck`), `map` (`map/data`), `server` (`ni-server` and the launcher) and `data` (everything else, including `build.json`, so this part changes with every build). A part's `id` is the SHA-256 over its file names and file hashes, so it does not depend on archive timestamps. `manifest.json`:

```json
{"build": 142, "commit": "2f7ee77", "date": "2026-12-24", "notes": ["…"],
 "files": {"linux": {"name": "…-linux-x86_64.zip", "sha256": "…", "size": 245345590,
   "parts": [{"part": "engine", "id": "…", "name": "…-linux-engine.zip", "sha256": "…", "size": 27873769}]}}}
```

## Building a release

`.github/workflows/release.yml` runs on every push to the branch `tested` that touches the game (not on documentation alone). `main` moves on the quick set of tests and `tested` only follows it to a commit on which the full set has passed (`docs/AGENTS.md`, "Tests in tiers"), so players get builds less often and only checked ones; a newer push cancels a run in progress. A Windows runner builds `ni-server.exe` and the launcher with a static C runtime; an Ubuntu runner builds the Linux binaries, exports the client for both systems with Godot and its export templates (cached), runs `tools/package.sh`, builds the Windows installer with `makensis`, and publishes the release `build-<run number>` marked as latest, with the commit subjects since the previous release as notes. Only the ten newest builds are kept.

By default releases go to the repository itself. To publish them to another (public) repository set the repository variable `RELEASES_REPO` (`owner/name`) and the secret `RELEASES_TOKEN` (a token allowed to create releases there); the update address baked into the game follows.

Locally: `tools/build.sh build --release -p ni-server -p ni-launch && FEED=http://127.0.0.1:8123 BUILD=1 tools/package.sh` writes the Linux files to `target/dist` (set `WINBINS` to a directory with the Windows binaries to build that side as well). Serving that directory with any web server and running `install-linux.sh` with `HOME` pointing at a scratch directory gives a full trial of installing and updating.
