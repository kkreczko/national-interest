# Client (Godot 4.6, GDScript)

- `core/`: connection (`Net`), state and signals (`Game`), texts (`I18n`), look (`Look`). Change only by agreement.
- `map/`: scene `map.tscn` (Node3D): terrain, borders, cities, traffic, layers, camera, region picking. Knows nothing about panels.
- `ui/`: scene `ui.tscn` (CanvasLayer): menu, bars, panels, newspaper, conversations. Knows nothing about the map.
- The map and the panels talk only through `Game` signals: `select("region:40")`, `show_layer("price", {"good": "natural_gas"})`, `open_panel`.
- The client computes nothing on the server's behalf: it asks with the methods from `docs/PROTOCOL.md` and displays. Panels refresh on `Game.refreshed`, only while visible.
- Colours and typefaces only from `Look`, texts only from `i18n/{pl,en}/<part>.json`.
- Server errors arrive in English; `I18n.error` shows them in the interface language using `i18n/errors.json` and `i18n/errors/*.json` (pairs `[polish, english]` with `{}` wildcards, matched in both directions). The pattern with the most literal text wins, so the order of the pairs does not matter. An error placed inside an `ok` result (`blocked`, `problem`, `hurdles`) has to be passed through `I18n.error` by the panel that shows it.
- Run: `tools/bin/godot --path client`. Without a graphics card: `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.x86_64.json` (software rendering, slow but faithful).
- `NI_PORT=<port>` connects to a server that is already running, `NI_SERVER=<path>` points to the server binary.

## Borders during a game

- `Game` asks for `world.lands` on entering a game and whenever `status.date.borders` changes, replaces `defs.countries` and `defs.regions[].iso3`, then emits `borders_changed`.
- `map/store.gd: reassign` sets the new owners, adds new states and fits captions to the shape of the state (`_fit`). The coloured border glow (`glow_*`) is recalculated in a thread, only around the regions that changed (`aura`).
- A state without a flag file gets a stand-in with three stripes in its own colour (`widgets/flag.gd`).
- `ui/panels/land.gd`: ownership in the region panel and the "Borders" tab of the foreign panel.
- To try it: `NI_BORDERS='{"regions":["ESP-CT"],"state":"CAT"}'` in the scene `dev/shots.tscn`; `NI_AFTER` sets how many turns to play afterwards, `NI_FOCUS` where to look (`region:173`, `country:199`).

## Battle view and military map

- `ui/battle/view.gd`: full-screen view of one battle. Opened by `Game.open_panel.emit("battle", {"battle": id})`, from the Battles tab, from a marker on the map and from the `alert.gd` card. The 3D map is switched off while the view is open.
- `ui/battle/field.gd`: the whole field in one node drawn in `_draw`, with the terrain in `ground.gdshader`. Positions between steps are interpolated by `id`; the server is asked only after a step or an order.
- `symbols.gd` draws staff symbols, `summary.gd` the result card. Own troops are blue, the enemy red; in a preview the attacker is red.
- Orders and time buttons are visible only to the side commanding the battle. An observer, the editor and the commander's ally get the preview only. When own units are selected, only they receive the order (artillery: only the selected batteries).
- After the verdict the field stays on screen under the result card and can be inspected, also after reopening the battle.
- Keys: space runs or pauses the fight, 1–7 are orders, F shows the whole field, +/− changes scale, Esc cancels an order or closes the view.
- The log merges the server's `log` with a daily balance of losses and front movement, which the view computes from consecutive responses. Fire tracks, shelling, air raids, breakthroughs and retreats come from the server's `events`.
- `map/war_layer.gd`: the `war` layer with the front line, captured ground, formations by sector, arrows and battle markers. It takes region borders from `map/data/borders.json`; after changing `map.json` run `python3 tools/map_borders.py`.
- Texts are in `i18n/{pl,en}/battle.json`.
- Screenshots and trials: scene `dev/battle.tscn`. `NI_ONLY` picks parts (`alert,map,start,steps,order,end,hands,marker,pace`), and `NI_SHOTS`, `NI_MAP`, `NI_COUNTRY`, `NI_MODE`, `NI_LANG` and `NI_PREFIX` set the rest. `hands` clicks and presses keys like a player, `pace` measures frames.

## Crisis staff and rollouts

- `ui/crisis/view.gd`: the full-screen situation room. It is opened by `Game.open_panel.emit("crisis", {})`, by the `alert.gd` card under the top bar, and by the end of a turn if a crisis has just begun. It asks only for `crisis.current` and redraws the whole state after every action.
- `chart.gd` draws a staff map from `map/map.json` (coast, borders, roads, cities) around the region `place`; it reads the file once, in the background. `dial.gd` is the clock, `odds.gd` the bar showing the chance as a range.
- The rollout tab and the health and succession tab are in `ui/panels/cabinet.gd`. Texts: `i18n/{pl,en}/crisis.json`.
- Screenshots: `NI_MODE=editor NI_DO='[{"action":"crisis.launch","params":{"kind":"hostages"}}]' NI_ONLY=crisis` with the scene `dev/shots.tscn`. `NI_SIZE=1600x900` forces the window size, `NI_MAP=1` loads the map behind the panels, `NI_WAIT=3` waits that many seconds before each screenshot.
