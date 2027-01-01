# Records: the economy beside history

`records` replays recorded cases and prints the model beside the record, with the source of the record and a verdict. It is run before and after a change to the economy. It never tunes anything.

## Use

All commands go through `tools/build.sh run --release -p ni-server --example records --`:

| Command | What it does |
|---|---|
| `run <folder> <all or cases> [seconds] [asleep or whole] [threads] [any]` | plays the pieces that are missing in the folder or were made by another build. It starts no piece that would not end within the seconds (270 if not given) and says how many are left; the same command goes on from there. A five-minute run finishes two or three cases |
| `table <folder> [all or cases]` | the table, with every verdict that differs from the one kept in the repository marked |
| `accept <folder> [all or cases]` | writes the verdicts to `crates/ni-server/records/verdicts.json`, and `table.md` beside them when all cases are named |
| `paths <folder> [all or cases]` | the effect of every branch on the figures listed in `paths` of the case, by quarter |
| `worlds <folder> [all or cases]` | the fingerprint of every prepared world, to see whether two folders began alike |
| `sources` | where every record comes from, how it was read, and the reason of every tolerance |

After a change to the economy: `run target/records/new argentina`, then `table target/records/new argentina`. A folder belongs to one build of the program; `any` accepts pieces of another build, for work on the verdicts alone, and the table says when builds are mixed. `NI_RECORDS` points to another folder with `cases/` and `verdicts.json`, for a copied program that is run while the tree changes.

A piece is one replay: one case, one branch, one seed. Up to four are played side by side, each on one thread, because the simulation gains little from more threads. Measured on 26.12.2026 with four side by side: 29 s for two years of a sleeping world, 42 s for two years of the whole one, 78 s for five sleeping years, at most 1.7 GB of memory in all. One case of two years with three branches and two seeds takes about a minute and a quarter with the preparation of its world, the five years of Argentina under three minutes. Prepared worlds are kept in `worlds/` of the folder. Cases with different starts of the game are played by separate processes, which `run` starts by itself: `ni-tech` and `ni-climate` build their tables once per process from the first start that is loaded, and those of `ni-tech` hold country numbers, which differ between starts. Measured on 26.12.2026: a world of 2027 prepared after one of 2000 gives the atomic bomb to New Zealand, Papua New Guinea, Qatar and Ukraine.

## A case

`crates/ni-server/records/cases/<id>.json`:

| Field | Meaning |
|---|---|
| `id`, `about` | the name of the file and one sentence |
| `start`, `seed`, `warm`, `setup` | the prepared world: the start of the game, the seed, the months played before the case, and the orders that prepare it, `after` counted from the start |
| `months`, `seeds`, `states` | length, number of seeds, states in which the case is played at the same time |
| `settings` | `asleep`: only the economy, the exchange, society and politics take steps and nobody decides; `whole`: every system is awake and governments act. A case may be measured in both |
| `branches` | the first is `plain` without steps, one is `placebo` (a new national holiday); the others are the treatments, `{id, name, steps}` |
| `lines` | what is compared |

An order is `{action, params, after, every, times, states, scale, add, force}`: an ordinary command, a decree or a god power, repeated `times` times every `every` months, in all `states` of the case unless it names its own. `"$state"` in the parameters becomes the state. `scale` and `add` change the present value of a policy (`god.policy`) or of the policy rate (`economy.set_rate`) instead of naming a new one. `force` carries out an order to the central bank although the bank is independent. The action `records.house_prices` with `{"change": -0.2}` is not in the game: the instrument multiplies the price of homes in every region once and leaves everything else to the model.

`paths` is a list of figures whose difference from the plain branch is printed by quarter.

A line is `{id, about, branch, against, states, figure, unit, take, over, per_gdp, record, tolerance, steady}`:

| Field | Meaning |
|---|---|
| `figure` | a figure of the state (`inflation`, `fx`), of the probe (`core.real_gdp`, `economy.housing.real_index`), of one good (`good.<id>.price`, `.import_share`, `.unmet`) or a world price (`world.price.<good>`) |
| `take` | `{how, from, to}` in months: `change`, `rise` (to the highest), `fall` (to the lowest), `at`, `mean`, `highest`, `lowest` |
| `unit` | `points` for shares, `percent` for a relative change, `times` for a ratio, `level` as it is |
| `against` | takes the figure of the difference from another branch, month by month, so that `lowest` is the trough of the effect. The record of an episode is a before and after, so most lines have none |
| `over` | `{figure, unit, take}`: divides the difference by that of another figure, for a multiplier or a pass-through |
| `per_gdp` | divides the difference by this share of a year's GDP at the start. A gift of 1% of GDP and spending measured as a yearly rate over a quarter give 0.04 |
| `record` | either `past`: a window of a stored series (`data/lessons/history`), measured in the same way as the model, or typed bounds `low` and `high` with `source`, `address`, `fetched` and `read`: `source` (read there), `summary` (read in somebody else's text) or `memory` |
| `tolerance` | `times` or `points`, and always `why` |
| `steady` | the record does not claim that the decision caused the movement, so the verdict does not ask for it |

## The verdict

The model's figure is the median over states and seeds. The band is the record widened by the tolerance. "Due to the decision" is the same figure less the same figure without the decision; where the line asks for a peak or a trough it is the largest difference the decision makes in any month of the window, up or down.

- **passes**: the median is in the band and, unless the line is `steady`, the difference from the plain branch has the sign of the record and is more than three times what the placebo changed.
- **fails**: anything else that can be judged.
- **cannot be judged**: the record was not read at its source, an order was refused, or the edge of the band is nearer than three times the placebo.

Tolerances follow one rule for all episodes, half to double the record, and are not chosen line by line. Where a record is near zero the tolerance is in points and comes from the spread of the same series in calm years. A pass therefore means "the right direction and a comparable size", not a match.

`crates/ni-server/tests/records.rs` replays the cheapest cases and compares the verdicts with `verdicts.json`. A line that is known to fail stands there as failing; when a repair makes it pass, the test fails until the new verdict is accepted.

**Withdrawn, 31.12.2026: `oil/jobs/asleep`.** The table said that the wells of the Gulf shut for two years raise unemployment by 4.0 points (two seeds), within the band that begins at 2.2. Measured again on six seeds it is 2.1, and the verdict is "fails". Two seeds alone give 2.3 and one gives 1.9: the figure stands at the edge, so the row was judged on six. The row of the whole world was not measured again. What the shock itself adds is 1.5 points against 1.6 in the old table; the rest of the old figure was the rise that comes without it. Just before the opening of mines was held to the record the shock added 1.8 points and made crude 1.89 times as dear after a year, just after it 1.3 points and 1.66 times (two seeds; 1.75 times now). The United States then dug 0.29 of the world's crude against 0.16 before and 0.20 on record, because states that keep to their record take over what others cannot dig. That surplus is not mended; when it is, the row is to be measured again.

**Accepted, 2.01.2027: `oil/crude/asleep` and `oil/inflation/asleep`; `oil/jobs/asleep` is not.** Since trade starts between the states the customs record names and debts and interest are booked by who holds them, the same shock costs more. The list was judged on six runs of the chance that nobody had played (6 to 11; the test plays run 0), each by itself, and a line was accepted only if it passed on every one of them, with the median of the six as its figure. Crude after a year: 2.18, 2.21, 2.21, 2.24, 2.20 and 2.23 times, band from 1.95. Inflation: 2.6, 2.6, 2.6, 3.3, 2.8 and 3.4 points, band from 2.3; outside the judgement run 3 fails with 1.7 and run 1, 2.3, cannot be told from the edge, so this line stands less firmly than crude. Unemployment: 2.6, 1.9, 3.1, 3.2, 2.3 and 2.8 points, band from 2.2; run 7 fails, run 10 cannot be judged, and the row stays "fails" with its old figure. Run 0 gives 2.0 and agrees with the list today, but another change of the economy may carry it over the edge either way. The rows of the whole world were not measured again.

## What the table does not say

- Most cases are transplanted: the world of 2027 with one feature of the case prepared. The states of the table are not the state of the record.
- In a sleeping world chance is near zero, so a difference there is always caused by the decision. That says nothing about the size being right.
- The holiday of the placebo moves almost nothing in two years, also in the whole world (0.01 points of unemployment), while another seed moves the same figure by up to three points. The placebo answers whether the decision caused a difference; how sure the size is must be read from the lowest and highest value.
- States of one case are played in one world, so they feel each other through trade.
