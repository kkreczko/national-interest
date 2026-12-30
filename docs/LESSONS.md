# Lessons

A lesson is a prepared world with a narrator: the player takes one real decision at a time, sees what it did, what would have happened without it, and what happened in history. Lessons are data. A new one needs no code.

- `data/lessons/<id>.json`: the lesson. `data/i18n/{pl,en}/lessons_<id>.json`: its texts. `data/lessons/history/<case>.json`: the record it is set beside. Shared names of figures and series: `data/i18n/{pl,en}/lessons.json`.
- Your own lessons go to the folder `lessons` next to `saves` in the game's data folder. They carry their texts in the field `words`, so one file is enough. A lesson that cannot be played is listed with the reason.
- Code: `crates/ni-server/src/lesson` (`format.rs` reads and checks, `desk.rs` plays), client `client/ui/lesson`.

## The file

| Field | Meaning |
|---|---|
| `format` | 1 |
| `order`, `minutes` | place on the shelf and the length shown there |
| `start`, `seed`, `country` | the year of the world (one of the starts of the game), the seed, the state the player runs |
| `awake` | the systems that run, for example `["economy", "market", "society", "politics"]`; the others sleep and no other state acts. Leave it out for a full world, which is slower and noisier |
| `setup` | steps that prepare the world: `{action, params, after, country?}`, `after` in months from the start. The action `law` takes `{"text": "…"}`, a law in plain words. God powers (`god.*`) are allowed here |
| `warm` | months played before the lesson opens |
| `tasks` | the steps of the lesson, one to eight |
| `limits`, `debates`, `sandbox` | how many texts of each kind the lesson has |
| `words` | texts by key, `{"name": {"pl": "…", "en": "…"}}`, for a lesson kept in one file |

A task:

| Field | Meaning |
|---|---|
| `id` | short name, used in the keys of its texts |
| `months`, `runs` | how long time runs after the decision (whole years, at most five) and how many times each branch is replayed. Three runs is the least that can show an effect |
| `choices` | one to four: `{id, action, fixed, given}`. The form of the action opens with `given` filled in and `fixed` hidden. Without an `action` the choice is to leave things as they are. A choice whose action the world refuses when the task opens (leaving a fixed rate that is already gone) is shown closed with the reason and left out of the replays, so give every task a choice without an action. A law is a choice with the action `politics.decree` and `{"ops": [...]}` in `fixed`; its title is the name of the choice |
| `figures` | what is drawn: `{key, unit, topic, by, log}`. `key` is a figure of the country (`inflation`, `fx`) of the probe (`core.prices`, `economy.housing.price`) or of one good (`good.<id>.price`, `good.<id>.import_share`); `unit` is `rate` (a share, shown in percent), `index` (drawn from 100 at the start, on a logarithmic scale as a multiple of the first value) or `level` (as it is, unless a line of the record is laid on it, then a multiple too); `topic` is the concept whose card explains it (`good.price/appliances` for a good); `by` says whether the effect is judged at the `end` or on the `average`; `log` draws a logarithmic scale |
| `path` | concepts from the decision to the result, shown as a chain; each opens its card |
| `beside` | `{case, months, lines: [{series, figure, from, label}]}`: series of the record drawn over a figure, with month `from` of history laid on the month of the decision. With a `label` the line is named by the text `line.<label>` of the lesson, so that one series can be shown from two dates |
| `limits`, `debates` | the numbers of the honesty texts shown after this task |

Texts of a lesson have keys `lesson.<id>.<key>`: `name`, `about`; per task `task.<task>.title`, `.text`, `.after`, and per choice `task.<task>.<choice>.name`, `.about`; `line.<label>`; `limit.<n>`; `debate.<n>.title`, `.one`, `.other`; `sandbox.<n>`. `text`, `after` and `sandbox` may contain links to cards: `[[inflation|prices]]`.

## The record

`{"id": …, "series": [{id, unit, from, every, values, source, address, code, fetched}]}`. `from` is a month (`1922-01`), `every` the step in months, a missing value is `null`. A `rate` is drawn as it is; an `index` or a `level` is divided by its first value in the window, like the figure of the simulation it is laid on. Every series names its source, and the screen shows it. The files of the game are written by `tools/lesson_history.py`; sources and dates are in `data/SOURCES.md`. A number that could not be checked against its source does not go in.

## With and without

- Before each task the world is packed. When the decision has been made, the same months are replayed from there: without the decision, with a placebo (a new national holiday), with the decision, and with the other choices of the task as they are suggested in the file. The replays are an ordinary experiment (`lab.rs`), kept among the experiments of the Tools panel.
- The branches that do not depend on the player (nothing, the placebo, the choices as suggested) are counted while the player is still reading. A choice made exactly as suggested then needs no further run; with other values only that one branch is added (`desk::finish`). If the early run was stopped, everything is counted after the decision.
- A difference counts as an effect only by the rule of the experiments: at least three runs, the same sign in all of them, and more than three times what the placebo changed. Otherwise the screen says that there is no clear effect in this run.
- Under each figure stand two sizes of doubt, each under its own name. The first is chance: how far the replays without a decision lie from one another, as the standard deviation over their seeds, taken at the end or on the average like the effect itself (`chance`). The second is what the harmless law moved, compared on the same seed (`noise`), which is the measure an effect has to beat. Chance may be larger than an effect that counts: the decision and its absence are compared on the same seed, so what differs between the seeds falls out of the difference.
- With the other systems asleep the placebo changes next to nothing, so almost any difference passes this test. It then says that the decision caused the difference inside the model, not that the model is right about its size. That is what the record is for.
- A lesson is not saved and is not stopped by events: while it is open the clock runs the whole span of the task, writes no autosave, and an error of the simulation ends the lesson instead of loading an older game.
- A step of a replay counts as the decision of a person (`lab::perform`), because an algorithm may not leave a fixed rate and its orders to the central bank last three months instead of twelve.
- A lesson never sets an outcome. If the simulation does not show what the lesson is about, the lesson is not built, and what is missing goes to `docs/PLAN.md`.

## Measuring before building

`tools/build.sh run --release -p ni-server --example trials -- <trial.json> <folder> [years] [runs]` prepares one world (`start`, `seed`, `warm`, `setup`), forks it by branch and seed and writes the report of the experiment. `plan` is the plan of `lab.start`, with `watch` (figures of the probe to record) and `awake`. The trials behind the lessons are in `crates/ni-server/examples/trials/`. The same cases with their records, tolerances and verdicts are run by the instrument of `docs/RECORDS.md`.
