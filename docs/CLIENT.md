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

## Population
The tab "population" of the society panel (`ui/panels/society.gd`, texts in `client/i18n/<lang>/people.json`) shows the pyramid of men and women with schooling (`ui/widgets/pyramid.gd`), what moves births, deaths by cause, where people came from and went to, and a forecast for fifty years. Its figures open the cards `births_per_woman`, `median_age`, `old_burden` and `net_migration`.

## Borders during a game

- `Game` asks for `world.lands` on entering a game and whenever `status.date.borders` changes, replaces `defs.countries` and `defs.regions[].iso3`, then emits `borders_changed`.
- `map/store.gd: reassign` sets the new owners, adds new states and fits captions to the shape of the state (`_fit`). The coloured border glow (`glow_*`) is recalculated in a thread, only around the regions that changed (`aura`).
- A state without a flag file gets a stand-in with three stripes in its own colour (`widgets/flag.gd`).
- `ui/panels/land.gd`: ownership in the region panel and the "Borders" tab of the foreign panel.
- To try it: `NI_BORDERS='{"regions":["ESP-CT"],"state":"CAT"}'` in the scene `dev/shots.tscn`; `NI_AFTER` sets how many turns to play afterwards, `NI_FOCUS` where to look (`region:173`, `country:199`).

## Explanation cards

- `ui/cards/cards.gd` is the autoload `Cards`: one manager on its own layer. Every frame it looks at the control under the pointer and walks up to the first one with a topic, so nothing has to be connected. `card_view.gd` is one card, `card_body.gd` turns the answer of `explain.card` into controls and formats units, `rich_card.gd` shows text with `[[topic|words]]` links.
- To explain a control: `Cards.attach(control, topic, subject := "", params := {})`. It returns the control. `Kit.stat`, `Kit.meter`, `Kit.number`, `Kit.heading` and `PanelBase.section` take the topic as their last argument, `Kit.table` takes a list of topics for its headings, and `Kit.term(text, topic)` is a label with a card. `Kit.entity`, `Panels.act`, `Panels.country` and `Panels.party_tag` have cards by themselves.
- Without a subject the card is about the country in focus. `Cards.about(container, "region:40")` sets the subject for everything inside a container.
- `Cards.rich(text)` makes the same links work in a panel, the newspaper or the chronicle. `Cards.skip(control)` tells the check that a control needs no explanation (a page number, a sort button).
- A card appears after a delay (settings), stays while the pointer is on the control or on the card, and gets a brass frame after half a second of rest. Links work in a framed card. T keeps the open cards until Esc or a click elsewhere.
- To cover a panel: (1) add the concepts to `data/concepts.json` and their texts to `data/i18n/{pl,en}/`, (2) return their breakdown from `System::card` of the module that computes them, (3) pass topics in the panel, (4) add the panel to `PANELS` in `dev/cards.gd` and run the check until it is clean.
- The check: `NI_CARDS=POL:play,MNG:observer tools/bin/godot --headless --path client res://dev/cards.tscn`. It opens every tab, lists numbers, names and buttons without a topic, asks for every card found in both languages, and compares the number on the card with the number on screen. It also plays through hovering, framing, nesting and closing. Exit code 1 means that something is missing.
- Screenshots: `NI_HOVER='topic>topic>topic'` in the scene `dev/shots.tscn` hovers over the first control with that topic after opening `NI_ONLY`, then over links inside each card. A topic may contain `*`. `NI_PIN=1` frames the last card, `NI_NAME` names the file, and `NI_ONLY='country//iso=RUS'` opens a foreign state.

## Sound

- `sound/sound.gd` is the autoload `Sound`. Everything calls it by the name of a cue: `Sound.play("state.stamp")`. No scene plays a file. Buses: Master, Music, Effects, Interface, Ambience; volumes and the silence without focus are in `user://settings.cfg`, section `sound`. A slider at `v` gives a gain of `v²`.
- `sound/cues.json` holds the families (for the sound test), the cues (bus, number of variants, rank, shortest gap in seconds, pitch spread) and three tables: `panels` (what opening a panel sounds like), `actions` (a command that succeeded; patterns with `*`, the first match wins) and `events` (news about the player's country after a turn).
- **One frame, one sound.** Cues asked for in the same frame compete and the highest rank is heard, so a button that opens a panel does not click and rustle at once. `gap` keeps a cue from repeating too soon.
- Every button, tab, switch and list gets its press and hover sound when it enters the tree. `Sound.mark(button, "state.coins")` gives a button another cue, `""` makes it silent. Hover is heard only when the pointer has just moved, so a panel redrawn under a resting pointer stays quiet.
- After a turn `Sound` asks `world.events` for the news of importance 35 or more about the country in focus and plays at most two cues, the weightiest first. While time runs by itself the threshold is 60, there is one cue at a time, never more often than every 20 s, and the months do not tick.
- `map.gd` reports the height of the view and whether land is under it (`Sound.over`); the wind and the town follow from that.
- Files: `assets/sound/<group>/<cue>[_n].ogg`, made by `tools/sound/effects.py` (recipes) with `tools/sound/dsp.py` (synthesis, loudness, encoding). `python3 tools/sound/effects.py matter war.guns` renders only the cues that begin so; the same recipe always gives the same bytes. Levels per family are in `LEVELS`, in LUFS of the loudest 400 ms, because integrated loudness means little for a sound shorter than that.
- `python3 tools/sound/check.py sound` measures every file with ffmpeg (loudness, true peak), looks for offsets, open ends and clicks at the join of loops, and draws a spectrogram per family into `target/sound-check/`. Exit code 1 means that something is wrong.
- A new cue needs a recipe in `CUES` of `effects.py`, an entry and a family in `cues.json`, and a text `cue.<name>` in both languages (`i18n/{pl,en}/sound.json`).
- **Music.** `sound/music.gd` (`Sound.music`) is the director. After every refresh it asks `world.events`, `world.country`, `nations.wars` and `crisis.current`, and the pure function `judge(facts, mood, relief)` picks the mood and the reason. From the strongest: mourning (a leader's death, a lost war, an annexation, a nuclear strike), the crisis staff, a war (a front on our land, or our own war in its first three years), another shock or stability under 0.22, relief (for two turns after any of these, or after a peace), unease (a war far away, stability under 0.42, protests, an ultimatum), calm. The way out of a mood has its own threshold (0.28 and 0.48), and an observer without a state in focus hears only calm and unease.
- A mood is held for 45 s before a calmer one may follow and 8 s before a stronger one. The change itself is done by Godot's `AudioStreamInteractive`: it waits for the end of the bar and crossfades over eight beats. While a cue of rank 9 or more plays, the music steps back by about 5 dB.
- `sound/pieces.json` lists the pieces (mood, tempo, metre, length in beats, instruments) and is written by the renderer. The player's own files are in `user://music/<mood>/`; they replace the piece and follow one another by name.
- Pieces are scores in `tools/sound/scores/*.txt`: voices (instrument, level in LU against the others, pan, share sent to the hall), sections (chords, melodies as `note:beats`, patterns `block`, `bass`, `arp`, `chug`, `beat`) and the form. `compose.py` reads them and refuses a bar with the wrong number of beats, `instruments.py` has the instruments, `music.py` plays them (`python3 tools/sound/music.py calm war`; `--read` only checks the scores and lists held semitone clashes). Everything that rings past the end is folded back to the beginning, so a piece is a true loop. One piece takes one to two minutes to render, one process.
- `python3 tools/sound/check.py music` measures the pieces and draws their spectrograms with the sections marked. The pictures are drawn by the script itself: ffmpeg's `showspectrumpic` with a logarithmic scale paints bands of silence that are not there. For short sounds the script also measures how much loudness is left without everything below 200 Hz, as on a laptop; a loss of more than 7 LU is an error.
- `ui/sound/mixer.gd` and `ui/sound/audition.gd` are the tabs Sound and Sound test of the settings.
- Trial: the scene `dev/sound.tscn` (works with `--headless`, `NI_MAP=1` adds the ambience) checks files, texts, tables, a cue for every kind of matter, volumes, the player's own music (with a sound of the game as the file), the wiring and what comes out of the mixer, and prints `wrong: 0`. Set `XDG_DATA_HOME` to a folder of your own first, because it writes the settings. `dev/shots.tscn` is always silent.

## Battle view and military map

- `ui/battle/view.gd`: full-screen view of one battle. Opened by `Game.open_panel.emit("battle", {"battle": id})`, from the Battles tab, from a marker on the map and from the inbox. The 3D map is switched off while the view is open.
- `ui/battle/field.gd`: the whole field in one node drawn in `_draw`, with the terrain in `ground.gdshader`. Positions between steps are interpolated by `id`; the server is asked only after a step or an order.
- `symbols.gd` draws staff symbols, `summary.gd` the result card. Own troops are blue, the enemy red; in a preview the attacker is red.
- Orders and time buttons are visible only to the side commanding the battle. An observer, the editor and the commander's ally get the preview only. When own units are selected, only they receive the order (artillery: only the selected batteries).
- After the verdict the field stays on screen under the result card and can be inspected, also after reopening the battle.
- Keys: space runs or pauses the fight, 1–7 are orders, F shows the whole field, +/− changes scale, Esc cancels an order or closes the view.
- The log merges the server's `log` with a daily balance of losses and front movement, which the view computes from consecutive responses. Fire tracks, shelling, air raids, breakthroughs and retreats come from the server's `events`.
- `map/war_layer.gd`: the `war` layer with the front line, captured ground, formations by sector, arrows and battle markers. It takes region borders from `map/data/borders.json`; after changing `map.json` run `python3 tools/map_borders.py`.
- Texts are in `i18n/{pl,en}/battle.json`.
- Screenshots and trials: scene `dev/battle.tscn`. `NI_ONLY` picks parts (`alert,map,start,steps,order,end,hands,marker,pace`), and `NI_SHOTS`, `NI_MAP`, `NI_COUNTRY`, `NI_MODE`, `NI_LANG` and `NI_PREFIX` set the rest. `hands` clicks and presses keys like a player, `pace` measures frames.

## Who runs what

- `ui/panels/reins.gd`: three tabs of the cabinet panel. `reins` (fields, holders, settings, pins, priorities, instructions, capital kept back), `matters` (`ui/inbox/list.gd`), `report` (what each holder did in a month and why). Texts: `i18n/{pl,en}/cabinet.json`, errors `i18n/errors/cabinet.json`.
- Screenshots: `NI_TURNS=6 NI_ONLY=cabinet/reins,cabinet/matters,cabinet/report` with the scene `dev/shots.tscn`.

## The inbox

- `ui/inbox/inbox.gd` (`Inbox`, `hud.inbox`): asks for `cabinet.inbox` after every refresh, shows up to three corner notices and a tray line with the number of matters. `urgent()` is what opens a window after a turn, `pressing()` is what must be asked about before the next one.
- `window.gd` (`CallWindow`) goes through a list of matters one by one. "Decide later" puts a matter back in the corner until the turn is ended; if its deadline falls within that turn, the window returns and names what will happen without an answer.
- `sheet.gd` (`CallSheet`) draws one matter: who asks, why, the answers with their price, winners and losers, advice, the way to the person or the room, the deadline.
- `list.gd` (`CallList`) is the matters tab of the cabinet panel, with the setting of each class.
- Every way of ending a turn goes through `Game.open_panel.emit("end_turn", {})`. A single matter opens with `Game.open_panel.emit("inbox", {"call": id})`.
- Sound: a matter that has just come plays `matter.<class>`. Texts: `i18n/{pl,en}/inbox.json`.

## The majority

`Majority` (`ui/panels/majority.gd`, the tab `majority` of the cabinet) draws `politics.tenure`: what each partner weighs, how the chamber would vote on the government today, a majority that could do without it, the rules of this constitution, and past votes. A player whose party is out of power sees the same tab from the other side: the weight of the opposition, the motion, talks with other parties, a rally.

## Crisis staff and rollouts

- `ui/crisis/view.gd`: the full-screen situation room. It is opened by `Game.open_panel.emit("crisis", {})` and from the inbox. It asks only for `crisis.current` and redraws the whole state after every action.
- `chart.gd` draws a staff map from `map/map.json` (coast, borders, roads, cities) around the region `place`; it reads the file once, in the background. `dial.gd` is the clock, `odds.gd` the bar showing the chance as a range.
- The rollout tab and the health and succession tab are in `ui/panels/cabinet.gd`. Texts: `i18n/{pl,en}/crisis.json`.
- Screenshots: `NI_MODE=editor NI_DO='[{"action":"crisis.launch","params":{"kind":"hostages"}}]' NI_ONLY=crisis` with the scene `dev/shots.tscn`. `NI_SIZE=1600x900` forces the window size, `NI_MAP=1` loads the map behind the panels, `NI_WAIT=3` waits that many seconds before each screenshot.

## Information

- The Information tab is in `ui/panels/intel.gd` (`_information`): the pressure on moods, the stories in the country, the tools (defence, own message, control), our campaigns and a look at another country, where a story can be amplified. Data: `people.narratives` and `people.campaigns`. An observer sees every campaign, and the buttons are inactive.
- Texts: `i18n/{pl,en}/info.json`, errors: `i18n/errors/info.json`.
- Screenshots: `NI_ONLY='intel/information/click=×/scroll=900'` with the scene `dev/shots.tscn`: `click` closes the newspaper, `scroll` moves the panel down by that many pixels.

## Private ledger and skins

- `ui/panels/interest.gd`: tabs for the fortune, offers, deals, exposure and purchases, all from one answer of `people.purse`. Texts: `i18n/{pl,en}/interest.json`, errors: `i18n/errors/interest.json`.
- `I18n.money` shows amounts below one million of a currency in whole units, because private sums are small.
- A skin replaces the plate textures, not the layout or the colours of text. `Look.wear("marble")` swaps the texture of every live plate; the art is in `assets/ui/<skin>/` with the same file names as the default. Textures outside `Look.plate` must be hung with `Look.hang(style_box, "band")`, and nodes that draw by themselves take `Look.art(name)` and redraw on `Look.dressed`.
- The top bar asks `people.skin` on every refresh, so the skin follows the save and the leader. The menu always uses the default.
- The art comes from `tools/ui_art.py`; `python3 tools/ui_art.py skins` draws only the skins. A new skin needs an entry in `SKINS` there and in `Look.SKINS`, a `style_*` purchase in `data/people/interest.json` and texts.

## Interventions and experiments

- `ui/god/bar.gd` (`GodBar`) belongs to the HUD in observer and editor games: the strip at the bottom with time, the log and ten groups of powers, and the card of the chosen power on the right. The powers, their fields and ranges come from `god.powers`, so a new power needs no change here.
- **Brush**: while a power with `brush` is chosen, `Game.brush` points at the bar. `map.gd` then gives it left clicks and strokes (`paint(region, begin, state)`) instead of selecting, and the wheel and the other buttons move the map as usual. A stroke that starts on a marked region erases, Shift takes the whole state, and a field of type `place` has a switch that paints the destination.
- The bar asks `god.aim` and `action.preview` after every change and marks what will be hit: `call_group("map", "mark", hit, goal)`, red for the target and brass for the destination. `layers.gd` mixes the marks into the present map layer.
- `ui/god/field.gd` builds one field, `ui/god/plan.gd` (`GodPlan`) keeps the draft of an experiment and writes targets and settings in words, `ui/god/lab.gd` is the experiments tab.
- The tab "Prisons" of the society panel shows who the inmates are, the backlog of the courts, staff and rulings; a tilde marks figures that are not a record of the state or are more than three years away from the start. The figures of the amnesty table are the forecast of the first month, which `crates/ni-society/tests/prisons.rs` compares with the measured one.
- `NI_PANELS=tools` narrows the card check `dev/cards.tscn` to the named panels.
- The Tools panel holds countries, the log of interventions (states, regions, persons and firms named there are links with cards, through `RichCard`), time (pace, going back to an autosave), experiments, editing in the editor, and the comparison of the algorithm with a language model.
- Texts: `i18n/{pl,en}/god.json` for the interface, `data/i18n/{pl,en}/god.json` for the powers, `i18n/errors/god.json` for refusals.
- Screenshots: `NI_MODE=observer NI_MAP=1 NI_GOD='{"power":"god.weather","params":{"sky":"drought"},"states":["ESP"],"regions":[40]}'` with the scene `dev/shots.tscn` opens the card and marks the target before the screenshot, and `"drag":[[x,y],...]` paints with a real mouse stroke; `NI_ONLY=tools/deeds` shows the log.

## Rebellions and disputes

- The tab is in the Military panel (`ui/panels/conflicts.gd`, data `conflict.country` and `conflict.world`): the risk and its reasons, our strategy, movements in the country with possible offers, disputes with other states, the deadliest conflicts of the world.
- The `war` layer tints regions where movements operate in violet, the stronger the more ground they hold (`map/layers.gd: _camps`); the legend shows it through the new field `marks [[colour, text]]`.
- Texts: `i18n/{pl,en}/conflict.json`, errors: `i18n/errors/conflict.json`.

## Scenarios

- `ui/scenario/list.gd` (`ScenarioList`) is the page Scenarios of the main menu: the player's files, the library, party programmes; start, edit, share, remove. Editing opens an editor game with the steps already applied and the tab Scenario of the Tools panel.
- `ui/scenario/draft.gd` (`Draft`) keeps the scenario being edited and puts steps, moments and conditions in words; the group `draft` redraws when it changes. `Game.act` hands every executed command to `Draft.record`, which stores it while recording is on: at the start as a step, later as a moment after so many months.
- `ui/scenario/editor.gd` shows details, steps, moments and the report (`report.gd`). An intervention is added from the card of `GodBar` (button To the scenario) and edited there (`GodBar.edit`), an ordinary decision through `ActionForm.compose` in `step_form.gd`, a moment in `moment_form.gd`. `AimPicker` chooses states and groups.
- `ui/scenario/share.gd`: the clipboard, file dialogs and files dropped on the window (`.json` a scenario, `.nisave` a save). `sheet.gd` shows a received scenario before anything is kept.
- `ui/scenario/premise.gd` (`PremiseForm`): a scenario from a question. It sends the premise to `scenario.draft`, shows the model's reading, the steps, the choices it made (another answer drafts again) and what the game cannot do, and hands the file to the editor or the start screen. Without a model it says so and points to the settings.
- Texts: `i18n/{pl,en}/scenario_editor.json`, refusals `i18n/errors/scenario.json`.
- Screenshots: `NI_ONLY=scenarios` shows the list, `NI_DRAFT=<id of the library> NI_ONLY=tools/scenario` the editor with the report of a trial run.
- `NI_DRAFT` also takes the absolute path of a scenario file. `NI_PREMISE='What if…' NI_ONLY='premise//click=Draft the scenario' NI_WAIT=45` drafts one with the model set up in `NI_CONFIG`. `NI_ONLY='step//kind=power,step//kind=action,step//kind=law,moment//index=0'` shows the forms.
- Trial: the scene `dev/scenario.tscn` (works with `--headless`) records a power and a decision, saves, checks and shares the draft, takes a code and a dropped file, and refuses a file of a newer format. It prints `wrong: 0` when all is well. Set `NI_CONFIG` to a folder of your own first.

## Models in decisions

- `ui/minds/setup.gd` (`MindsSetup`) is the tab "Models in decisions" of the settings: every change is kept in a draft and followed by a new `minds.estimate` for that draft; `minds.set` is sent only by “Apply”, so the cost and the time are seen first. The estimate is asked as if the master switch were on. `ui/panels/minds.gd` is the panel "Who decided" (`Game.open_panel.emit("minds", {"country": id})`, without `country` for everyone, `{"decision": id}` for one decision), opened from that tab and from the panel of a state. A decision of another government shows only who took it. With the reach "those I name" the tab shows the list of states with an `EntityPicker`. The mark `minds.mark` stands under an event (`chronicle.gd`, a link to the decision when it may be seen), an article (`newspaper.gd`) and a change in an explanation card (`card_body.gd`). The page of a company (`economy.gd`) says at what pace its board invests when a model chose it.
- Texts: `i18n/{pl,en}/minds.json`, errors `i18n/errors/minds.json`.
- Screenshots: `NI_ONLY=settings/minds,minds` with the scene `dev/shots.tscn`.
- Without a key: `python3 tools/scripted_model.py 8099` answers like a provider with a fixed choice and one sentence of reason (`--spread` draws the choice from the text of the question, `--keep <file>` writes every question and answer to a file, one JSON object a line, `--faulty <n>` spoils every n-th answer in five ways in turn, `--delay <seconds>` makes every answer take that long). Point `NI_CONFIG` to an empty folder with this `models.json`: `{"providers":[{"id":"scripted","label":"Scripted","kind":"open_ai","base_url":"http://127.0.0.1:8099/v1","model":"scripted","price_in":1.0,"price_out":5.0,"needs_key":false}],"assign":{},"monthly_limit_usd":10.0,"local":{}}`. The settings and some months are played before the pictures with `NI_DO='[{"action":"cabinet.all","params":{"rein":"run"}},{"method":"minds.set","settings":{"on":true,"kinds":["state","cabinet","bank","firm"],"reach":"named","states":["CZE","DEU"],"every":{"state":1,"cabinet":1,"bank":1,"firm":1}}},{"method":"turn"},{"method":"turn"}]'`. The newspaper covers the first picture, so name another panel first; `press` opens it, and `NI_HOVER=<card>` with `NI_PIN=1` opens an explanation card.

## Lessons

- `ui/lesson/list.gd` (`LessonList`) is the page Lessons of the main menu. `ui/lesson/view.gd` covers the whole screen while a lesson is open: the narrator and the decision on the left, figures and comparisons on the right. The decision is made in the ordinary `ActionForm`, filled in with `suggest`.
- A lesson runs in editor mode, so the inbox, the crisis staff and the newspaper stay out of it, and the view keeps the keyboard to itself.
- `LineChart` draws series given only at some points as dashed lines (`guests`, `{name: [[month, value]]}`), takes colours by name (`paints`) and a logarithmic scale (`steep`).
- Texts: `i18n/{pl,en}/lessons.json`, refusals `i18n/errors/lessons.json`; the texts of a lesson come from the server.

## Texts written with a language model

The law panel shows the decisions a text asks for (`Programme.step`, shared with the programme panel) above the vote on the bill, and says in one dim line when the text was read by rules and why. The conversation adds a line for each agreement the simulation refused. The newspaper shows `rich` of an article, so the server puts links into articles written by a model as well. While a model is still at work (`writing` in the issue) a line under the title says so, and the page keeps its place when a part arrives; another line says that a model wrote the articles, a third why some stayed plain. A conversation led by rules says that rules do not hear promises. “Interpret” is closed while a text is being read. The texts are in `client/i18n/<lang>/voice.json`.

## The end of a game

- `core/net.gd` starts the server with `--alone 20 --child` and on quitting sends `game.leave`. The server finishes the save it is writing and goes with the client. `--child` also ends it within a second or two when the connection breaks or, on Linux and macOS, when the process that started it is gone, so a killed client leaves nothing behind (`crates/ni-server/tests/child.rs`).
- Under the native Wayland driver Godot 4.6.2 sometimes never finishes: after the window is closed the main thread waits for the thread that reads events of the compositor, and that one waits for an event (seen in about one quit in thirty under heavy load). Nothing is lost by then, but the process would stay for ever. The server therefore waits 15 seconds after `game.leave`, and ends the client if it is still there.

## Wide screens and the window

- **The zone.** `core/screen.gd` is the autoload `Screen`. `Screen.zone()` is the rectangle, in logical pixels, in which the interface lives: the whole view up to 21:9, and on anything wider a strip of 21:9 (or 16:9, or everything, by the setting) in the middle. It is never narrower than 1600 logical pixels when the view has them. `Screen.frame(control)` keeps a control on the zone, also after the window, the interface size or the setting changes; `Screen.changed` is emitted after such a change. A new part of the interface goes inside something framed (`Hud._zone`, a `Stage`) and never hangs from the edge of the view.
- The map always fills the whole view. The band of the top bar runs across it, its contents stay in the zone. `Game.covered` is the right end of the open panels in the view, and `map.gd: _visit` flies to the middle of what they leave free of the zone.
- **Panels side by side.** `ui/drawer.gd` (`Drawer`) is one open panel, `Hud` keeps a row of them. A new panel opens to the right; `Hud._settle` closes the oldest unpinned one while the row is longer than `Hud.room()` or than the setting. The room left for the map and the notices is 620 logical pixels, 460 when the map also shows beside the zone, always 620 with the bar of interventions, which stands above the map layers when little width is left. At 1600×900 that gives one panel, at 21:9 and 32:9 two, on the whole width of 32:9 three. A panel whose contents are wider (long Polish words, large sums) grows by up to 160 pixels. A panel opened again (another region, a link) is redrawn in its place. Esc closes the newest, the medal closes its own. The pin shows only where two panels fit.
- **Full-screen views** (battle, crisis staff, lesson) are put on a `Stage` (`ui/stage.gd`): at most 16:9 for a battle, 2:1 for the others, between two wings drawn from the texture of the rail, a graticule and a compass rose. A view fills its parent and knows nothing about the wings. Windows (`ui.gd: modal`) have fixed widths and stand in the middle; short messages find a free place for themselves (`ui/toasts.gd`).
- **Short messages** (`Toasts`). The same words said again renew the message that is already there. The place is the nearest one to the top centre of the zone that covers nothing in the group of the present layer: `Toasts.SOLID` (panels, corner notices, map layers, editor bar) on the map, `Toasts.WINDOW` over a window, `Toasts.STAGE` over a full-screen view. A new fixed part of the interface joins its group with `add_to_group`. When nothing is free the message narrows, and at last stands at the bottom centre. “The turn stopped” is said only when no matter opened by itself, and gives way when there is no room.
- **The map on a wide view.** `rig.gd: breadth()` says how many times wider than 16:9 the view is. Everything that gathers objects around the point of view multiplies its width by it (`ribbons`, `scenery`, `markers`, `captions`, the uniform `broad` of trees, buildings and traffic). A new layer that culls by `span` has to do the same, or it ends in an oval in the middle of a 32:9 screen. The farthest view is still one world wide, so at 32:9 it shows a little over half of its height.
- **Settings.** The tab Screen (`ui/screen/setup.gd`): the window (borderless, exclusive, windowed), the monitor, the size of the window, vertical sync, the most frames per second, the rest of the graphics card, the size and width of the interface, the number of panels, the quality and sharpness of the map, moving it at the edge of the screen. They are in `user://settings.cfg`, section `screen` (the interface size in `ui/scale`, the quality in `map/quality`), and are applied when the game starts. Full screen always has the resolution of the monitor; to lighten it lower the sharpness, which scales only the 3D map. Under the native Wayland driver the desktop chooses the monitor and exclusive full screen is the same as borderless; under X11, which Godot uses by default on Linux, both work.
- **The rest** (`Screen.rate`): 60 frames in the menu and after 1.5 s without input or a moving map, 30 without focus, otherwise the limit. `Screen.stir()` says that something moves.
- Texts: `i18n/{pl,en}/screen.json`.
- **Trial**: the scene `dev/screen.tscn` (works with `--headless`) checks the zone at seven window sizes, the number of panels, every tab of every panel and of the settings in both languages at 1920×1080, 3440×1440 and 5120×1440 (contents wider than the panel, cut words and labels, keys without a text), that a message covers nothing and is said once, the editor with a panel beside its tools, pinning, the rest and the saved settings, and prints `wrong: 0`. Set `XDG_DATA_HOME` to a folder of your own first, because it writes the settings. A dev scene with `NI_SIZE` set keeps its own window and ignores the window settings.
- **Screenshots of any size without a window on the desktop**: `NI_LANG=en NI_MAP=1 NI_ONLY=play,hud,economy tools/shots.sh 5120x1440 target/out/shots` starts a private `sway` without a screen, runs `dev/shots.tscn` in it (a third argument names another scene) and stops it. It needs `sway` and a built server; the variables of the dev scenes pass through, settings and saves stay in `target/out/shots-home` (`NI_HOME` moves them; put a `data/godot/app_userdata/National Interest/settings.cfg` there to try a setting). Stop it by stopping the script: it ends Godot before the compositor, because Godot aborts with a core dump when its screen disappears. A view of `NI_ONLY` also takes `wait=seconds`, `name=file`, `clear=1` (closes the open window first), `notice=words` (a short message), and for `talk` `office=finance` and `say=words`; the view `-` takes another picture of what is open (`-//wait=60/name=press`). `NI_ONLY` also takes `play` (the new game page) and `lessons`.

## Portraits of persons

The files under `assets/people` are made by `tools/portraits` from CC0 parts of MakeHuman and light from CC0 panoramas of Poly Haven (`data/SOURCES.md`). The portraits in `assets/people` are still the old ones; the signs in `assets/signs` are the new set and wait for the new look, so nothing shows them yet. The tools make two treatments of the same heads: 1, a photograph, for large sizes, and 3, a sign, for lists (2, a drawing, was tried and dropped).

- **Making them.** `tools/portraits/fetch.sh` downloads the parts to `data/raw/human`. `tools/portraits/all.sh <treatments> [folder] [samples|all]` renders and finishes: `all.sh 1,3` makes the twelve heads named under `samples` in `treatments.json`, `all.sh 1,3 <folder> all` the whole set of 1,140. `sheet.py <folder> <out.png> <colour,colour,…> [older folder of 1]` lays out a sheet for judging. Blender 5.3 or newer runs without a window (`BLENDER` names another binary), on the graphics card when there is one. The Python environment `tools/bin/venv` needs `numpy`, `opencv-python-headless` and `pillow`.
- **Files.** `people.py` lists who exists (looks, age, clothes), so every file name keeps its person. `human.py` shapes the head: features within a limit, unevenness of the two sides, an expression, a pose. `flesh.py` holds what is computed on the skin: furrows, colour, gloss, pores, the shape of the brows. `growth.py` makes eyes, lashes and strands that follow the hair pieces of MakeHuman. `render.py` is the Blender part and writes one `.npz` for each head. `style.py` turns that into a finished picture. Every setting is in `treatments.json`; everything random is seeded by the file name, so a head is the same each time, and what belongs to the person and not to the age (mood, room, unevenness) is the same at all three ages.
- **1, the photograph** (`rendered`, mode `photo`, settings `real` and `render`).
  - Skin: the head is divided to about 0.6 mm and moved along its normals by `flesh.furrows` (forehead, frown, corners of the eyes, under the eyes, nose to mouth, corners of the mouth, neck; depth grows with age) and `flesh.lumps` (jowls and chin). Zones of the face are written in the coordinates of the base mesh, so they lie right on every head. `tints` multiplies the stock skin: redness of cheeks, nose, ears and lids, darker lower lids, shadow of a shaved beard and of hair on the scalp, small vessels and age spots, moles and freckles. `gloss` sets the roughness. Pores and the fine net of the skin are relief in the material.
  - Eyes: an eyeball with a sunken iris under a separate cornea that refracts, a wet line on the lower lid, the inner corner, lashes grown from the rim of the lids, which is found by rays on each head. The gaze meets the camera.
  - Hair: brows, beard and short hair are strands with an uneven edge and grey mixed strand by strand. Long hair takes its flow from the texture of the MakeHuman piece (`growth.Sheet`), which stays underneath as a dark filling.
  - Cloth: headscarf, ghutra and turban are surfaces with computed folds and a thickness; clothes get a weave.
  - Light and lens: one of three rooms, white-balanced and mostly without colour, plus one soft lamp at about 36 degrees from the camera and a weak one from behind; a 100 mm lens at an aperture that softens ears and shoulders. `style.py` puts the same room behind the head, blurred, and finishes with a film curve, a little bloom and a trace of grain.
- **3, the sign** (`sign`, mode `drawn`): a round medallion without eyes or mouth, as a map of tones for the client to colour. The file is a lossless webp under the same name as the portrait, with the tone in red, green and blue alike and the cover in alpha. The tone runs through five inks at 0, 0.45, 0.55, 0.72 and 1: deep, shade, ground, between and bright; 0.55 is the colour of the ground itself, also used for the lines between the parts; a head covering that would come out within 0.2 of it is moved away (`apart`). `inks(colour)` in `style.py` is the reference for the five inks: they are computed in OKLab from the colour of the party or the post, whose lightness is first held between 0.27 and 0.82, so that a black, a white or a yellow party still gives a readable face; on dark grounds the shade is lighter than the ground instead of darker.
- **Badges of office.** `badges/star.webp` (head of state, head of government) and `badges/chevrons.webp` (chief of the army, chief of intelligence, ministers of defence and of the interior) are maps of the same kind. Only shapes that are still told apart at 40 pixels were made; the other offices have none.
- **Showing a sign.** `Portrait.sign(person, side, colour, office, ring)` returns a round `FaceSign` (`ui/widgets/face_sign.gd`) for the same dictionary as `Portrait.of`, with the same head turned the same way.
  - `colour` is that of the party or the post; without one the ground is a neutral grey.
  - `office` is the id of the office. Without it `person.office` is read, which gives a badge only where the server sends the id and not the name of the office.
  - `ring` is the colour of a thin line inside the rim, one fortieth of the side and never under one pixel. On the dark grounds of the night look it should always be Bone, `F1E7D3`: a black party on Umber cannot be told from the panel without it. On a light panel leave it out.
  - `face_sign.gdshader` turns tones into inks for every point of the file under a pixel and only then averages them. Averaging tones first, as mipmaps would, draws a false line of the ground's colour between a light and a dark part.
  - The trial `dev/signs.tscn` (works with `--headless`) checks that every portrait has its sign, that both widgets choose the same head and that badges go to the right offices, and prints `wrong: 0`. With `tools/shots.sh 1920x1660 <folder> res://dev/signs.tscn` it draws them on the grounds of the night look, with and without the ring.
- Under 56 pixels `Portrait` cuts the present files to the head. The signs are square and want no cut.
