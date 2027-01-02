# National Interest: plan

A turn-based strategy in which you run a real state with fictional people. Economy, politics and people matter equally, and everything acts on everything else by mechanisms that can be shown to the player. The world is computed by a server in Rust; a client in Godot displays it and sends decisions.

**How to read this document.** Section 1 holds what the game is and the rules that bind every piece of work. Section 2 is the road of versions and the queue. Section 3 holds the smaller debts, by field. Section 4 describes the features the owner asked for on 31.12.2026. Section 5 keeps the designs of work that is not finished, each with its status. Section 6 is the record of what is done.

An open item stands in one place only: in the queue, or among the debts. Each carries its state: `open` (nothing of it is built), `partly` (what is missing is said), `in work`, or `not checked` (once reported, and nobody has looked since; the first step is to look). An item that is done leaves its place and gets a line in section 6. A mechanism is described in `docs/SPEC.md`, an order or a view in `docs/PROTOCOL.md`, a source in `data/SOURCES.md`, the state of branches in `docs/HANDOVER.md`; none of that is repeated here.

## 1. The game and the rules that bind the work

### Rules of the game

- **World:** about 55 playable states: all of Europe, the USA, China, India, Japan, South Korea, Canada, Brazil, Turkey, Israel, Iran and the Gulf states. The rest of the world are simplified markets. Start: January 2027.
- **Turn:** a month, a quarter, half a year or a year, changeable during the game. You can hand domains over to ministers and set how important an event must be to interrupt the turn.
- **Limit on actions:** the budget, political capital and separate resources of the services for covert actions.
- **End:** you play a state, so after losing power you take over the next government with its programme and constraints. The assessment covers every government and the whole game.
- **Observer mode:** the AI runs all states and you only watch: pause, speed control, full insight into covert actions too, charts and the history of events.
- **Editor mode:** at any moment you change the data of any state, firm and character, trigger events, make or undo AI decisions and take over any state. You can go back to an earlier moment and compare two runs. Such games are marked and get no final assessment.

**How it stands on 31.12.2026.** The world has grown past the first line: 197 states, all playable, 59 of them with full politics, firms and persons; 641 regions, 101 goods. Besides January 2027 there are starts in 2000, 2008, 2014 and 2022. Losing power no longer has to mean the next government: a party can be led in opposition and return, and the owner asked for more of that (section 4, feature 1).

### Three pillars

- **Economy:** about 80 goods, 500 regions and a few thousand firms (private, listed, state-owned). Plus banks, debt, currencies, inflation, the budget and trade.
- **Real country profiles:** firms and industries follow from the real structure of the economy, education, infrastructure and institutions. So Afghanistan does not get great IT firms, but can get there through years of investment. This also applies to simplified states.
- **Shadow economy:** drugs, smuggling, illegal arms, undeclared work and money laundering have their own production, routes, prices and criminal groups. In some states it is a significant part of the whole economy, and the profits buy politicians, police and media. You can fight it, tolerate it, legalise it or quietly use it.
- **Cryptocurrencies:** fictional currencies with a price that depends on demand and trust, exchanges, mines that consume electricity, and regulation. They also serve to evade sanctions and launder money, and states and criminal groups can steal them with cyberattacks.
- **Logistics:** roads, rail, ports, pipelines and the power grid have capacity. You order investments in a region and they are visible on the map.
- **Self-balancing:** no hidden brakes. Prices, interest rates, bankruptcies and migration correct crises, and the "why?" button shows the causes.
- **Population:** groups by age, education, occupation and income; health, mood and programmes such as "girls into technical universities". Every group also has political views (economic, social, attitude to authority and to the outside world) that change under the influence of living conditions, the press and propaganda and decide votes and protests.
- **Politics:** democracies, monarchies, one-party states, theocracies and juntas. There are also elections, coalitions, protests and coups.
- **Laws:** you write them in your own words, a model turns them into changes the game knows, and you approve the draft and negotiate votes. What the game cannot do, it says outright.
- **People:** politicians, officers, executives and journalists have political views, goals, memory, loyalty, family and secrets. You can watch them, bribe them, blackmail them, discredit them or kill them. Their views affect whom they support, what they take to the press and what can persuade them.
- **Network of interests:** characters, firms, parties, media, services, social groups and foreign states are linked by ties: ownership, jobs, money, debts, family, friendship, leverage. Ties form and break during the game, and some are hidden until intelligence uncovers them.
- **Effects of decisions on people:** every law, action and event has real winners and losers, computed from the simulation. Example: tax audits hit a large firm's profit, so an MP who depends on it starts working against you.
- **Reactions:** depending on losses, views, character and influence someone lobbies, votes against, funds the opposition, takes matters to the press, moves capital, organises a strike or conspires. Those who gain support you, and people remember wrongs and favours for years.
- **Legibility:** every character shows the reasons for their attitude that you know of, and before a decision you see a forecast of whom it will hurt. Hidden ties can surprise you.
- **Brutality:** threats and violence are fully described in text, also in your own words. My limits: no sexual violence and no graphic descriptions of harm to children.
- **Press:** the newspaper writes only what is public or has been revealed, depending on press freedom.
- **Insiders:** you choose whom you tell about a secret plan. They are ordinary characters with an attitude to you, views and contacts, and before approval the game shows whom the execution requires.
- **Leaks:** no fixed percentage per person. Someone talks to the press because they have a reason (a grudge, opposition to the plan, money, blackmail) and access to a journalist; a loyal person without a reason stays silent.
- **Finding the source:** if one person knew, you know at once who talked. With a larger group you can give everyone a different version and see which one reaches the newspaper. The game marks a foreign intelligence wiretap separately, so that it does not incriminate the innocent.
- **War in v1:** the result is computed every month from potential, supply and morale, with damage in regions. It is a replaceable module for later fronts and battles.

Fronts, battles, air forces, navies and nuclear weapons have since replaced the monthly war of the first version (section 6).

### Nothing without a cause, and code that can be read (asked for on 29.12.2026)

**Status:** in force for all work. The numbers of technology, people, conflict, the exchange, god mode, the cabinet and the bodies of the state are out of the code, those of politics and nations in part; what is left stands in Q-1 and 1.5-35. The second half, code that can be read, has not begun (1.5-37).

The owner read the theft of technology (`crates/ni-tech/src/theft.rs`) and found eight numbers with no origin: how much of a stolen lead an uneducated state can absorb (0.3 to 1.0), how much a lead in cyber defence protects (up to 35% over 15 years), the curve of the gain (0.6 times the gap to the power 0.6), its caps (half the gap, 2.5 years) and the progress of a stolen project (0.25). The shape is sensible; the numbers were written because they looked right. He has said this several times and it is the philosophy of the game.

**The principle, which every later piece of work is held to.**

1. Nothing is pulled out of thin air. Every number and every rule has a cause: it was read at a source, fitted to a named record, follows from physics, or follows from a mechanism the game simulates. One line naming the source or the reasoning is enough; an epic proof is not asked for.
2. A number without a cause is not forbidden, it is a debt: it lives in data marked `estimate`, it is counted by `python3 tools/census.py`, and the count is meant to fall. An estimate that moves the outcome is the first to be sourced or fitted.
3. Realism goes before balance. Nothing is adjusted so that states are evenly matched, so that a game stays close or so that a mechanic "feels" right. If the record is lopsided, the game is lopsided.
4. Where the truth cannot be known, the game still allows the full simulation: the mechanism exists and its inputs are data that a scenario or the player can change, instead of an outcome written in.
5. Dice are for variation that is real, with a distribution that has a source, and they are seeded so that a game repeats. A random draw never stands in for a mechanism that could be simulated, and a probability written by hand is an estimate like any other.
6. Behaviour comes out of simulated causes (stocks, prices, people, capacities, time), not out of a multiplier applied to an outcome.

**Where the code stands against it (counted on 29.12.2026 on 6360c4e4).** About 19,800 decimal literals other than the trivial ones stand in the code: economy 3,612, politics 3,464, people 2,835, society 2,631, nations 1,820, military 1,560, climate 903, conflict 818, core 695, technology 502, market 414. Random draws: people 309, politics 110, society 99, conflict 86, economy 64, military 55. The densest files: `ni-people/src/make.rs` (480 in 490 lines), `ni-society/src/body.rs` (470 in 345), `ni-society/src/plague.rs` (423), `ni-economy/src/act.rs` (404), `ni-economy/src/state.rs` (364). Work begun since 27.12.2026 keeps its numbers in marked data (about 6,900 marked numbers, 1,420 of them estimates); the move of the old code, planned crate by crate, had not started.

**The order of work.**

1. `ni-tech` is the pattern (branch `techreg`, begun on 29.12.2026): an inventory of every choice, the move into `data/tech/rules.json` with honest marks and an identical fingerprint of the world before and after, then on paper what the record says about theft, the odds and setbacks of projects and cost overruns, and a list of every random draw with what it stands for. No value changes without a source or a recorded fit.
2. Then one crate at a time, in this order: economy, people, politics, society, nations, military, the rest. Each pass has the same four steps. This goes before new systems.
3. After each move, the screening of the plan above ("Which estimates matter"): the estimates that move a yardstick are sourced or fitted first; the inert ones are marked as inert.
4. A hand-over that adds a literal choice to code, or changes a value because a result looked wrong, is sent back.

**Code that can be read (for later, after the numbers; asked for on the same day).** Many files are hard to read: lines of several hundred characters, functions of several hundred lines, names of one letter, tuples in place of named fields. The project has no comments by rule, so names and structure have to carry the meaning. To be done crate by crate, in the same pass order as the numbers and after them: functions cut by what they do, names that say what a value is, structs in place of tuples, a line length and a formatter decided by the owner, dead code removed. A refactoring commit changes no behaviour and proves it with an identical fingerprint; it never rides along with a change of a rule or a value.

### Other standing rules

- **A power is not an edit of a number.** Interventions of god mode go through the same models as everything else, so their consequences come out of the simulation.
- **The player is always in command.** Ministers take the wheel only where the player has let go of it, and only to spare the player the routine; they never overrule. What the player sets by hand is pinned: no minister changes or undoes it, they plan around it, and it stays until the player changes it or gives it back. A minister who disagrees can say so, warn of the cost, ask to be relieved, resign or talk to the press; none of that alters the decision.
- **Nothing comes from a deck of random events.** Each matter that reaches the player is raised by a simulated person or body with its own motive, at the moment the simulation gives them a reason, and would exist if the player never looked. Ignoring it is a decision with a default outcome and a date. States run by the computer face the same matters and answer by the same rules.
- **An organ of power enters the game only if it can say "no" and something can be done about it.** Regimes are not levelled by force.
- **An honest boundary.** Before the vote a law shows which of its parts work in the simulation and which are only symbolic. What the game cannot do, it says outright.
- **A language model may speak and read; the mechanism decides.** A model chooses only among allowed moves and sees only what its state or person knows. Without a model the whole game works. How far models reach into decisions is the player's setting, off by default.
- **A chart shows what the simulation computed.** A correlation is shown as a correlation, with its number of cases, and beside it stands "test it". Figures of other states are what the player's services know.
- **Claims are measured.** A comparison of two worlds has a placebo beside it, is written down before the run and judged on seeds not looked at. An effect counts when it has the same sign on every seed and stands well clear of the placebo. A repair that makes one case pass by a rule written for that case is refused.
- **Every new kind of covert support is built together with its defence** and with its use by the other states.
- **Persons, firms and parties are fictional,** also in the historical starts. No sexual violence, no graphic descriptions of harm to children.
- **Only data free for commercial use ships with the game.** Other records serve as yardsticks outside the repository, and their figures are not quoted in its documents.
- **Polish and English** are always both complete.

### Architecture and models

- **A server in Rust** computes the simulation without a window; **a client in Godot 4.6** only displays the state and sends decisions. The same server will later handle multiplayer with simultaneous turns.
- **Extensibility:** every system is a separate module with a shared interface. States, goods, regimes, actions and the map are in data files, which leaves room for an editor and random maps.
- **Simulation step:** market and transport every week, the rest every month, on many threads.
- **Determinism:** a random seed and a record of all decisions, including model answers, so every game can be replayed.
- **Performance:** the goal is 60 frames on the map and a year in up to 10 s without waiting for a model. The interface never freezes; features take priority over further optimisation.

- For every state you choose the rules or a language model. A comparison mode plays the same games with both.
- **API from the first launch:** you pick a provider from a list, paste a key, click "Test" and play, without downloading a local model. Another provider is added by an address, a key and a model name. Several can be used at once and assigned to tasks or states; the game shows usage, enforces a spending limit and moves to the next one on failure. Keys stay outside the repository and the saves.
- A local model through `llama.cpp` is started and stopped by the game; the player chooses the model.
- When the cloud refuses a brutal scene, a local model or a template takes over.

## 2. The road of versions and the queue

**The road, said by the owner on 31.12.2026.**

| Version | What it holds |
|---|---|
| 1.2.0 (1.01.2027) | what is in work now and the small mends that are ready |
| 1.3 (2.01.2027) | as much of the plan as could be done by then, and the first of the new features |
| 1.3.1 | not released on its own: on 2.01.2027 the owner moved all his remarks into 1.4 (he does not play the day after). Its entries keep their numbers and are the first part of 1.4 |
| 1.4 | the owner's remarks from his playtests of 2.01.2027 (entries 1.3.1-1 to 1.3.1-14), the mends of what the audits of 1.3 found, and part of the new features; what does not fit goes to 1.5 |
| 1.5 | the whole plan is done |
| 1.6 | the final version with the last corrections; the owner sends it to people to play |
| 1.7 | their remarks and suggestions; the version that is released |

Inside a version the order follows how soon a player meets the thing. "→" points to the section that describes it at length. The debts of section 3 belong to 1.3 unless a line there says 1.5.

### 1.2.0

Frozen on 1.01.2027 as the batch `powers7` (130 commits on `powers6`) and laid on `main`. What it holds is in section 6; what it left is in 1.3 below.

- **1.2.0-1. A dug-in defender.** `done` in part (indirect fire told from direct, roofs, prepared positions); the rest is 1.3-12.
- **1.2.0-2. What a government pays for its debt and what it aims at.** `partly`: the yield fitted to the record and the Union's procedure are in; the aim is 1.3-42.
- **1.2.0-3. Coalition talks led by the player.** `done`; what it left is 1.3-4.
- **1.2.0-4. The small mends that were ready.** `done`: courts, stability, resignations, emergencies, ages of firms, names on the map, the six red tests of 1.1.

### 1.3

Frozen on 2.01.2027 as the batch `powers8` (107 commits on `powers7`), laid on `main` and released as Build 61 on the owner's word that night, on the quick set (477 passed, 0 failed). Entries below that are not `done` carry over; what the audits found and did not reach that build is in 1.3.1.

**What a player meets in the first months of a game.**

- **1.3-1. A "why" for every figure.** `partly` → 4, feature 3
- **1.3-2. The first game explained: tutorial, compendium, summary of the turn, preview of effects** (approved on 24.12.2026). `partly`: nested cards, the desk with what waits and the check that every figure has a card exist; a tutorial, a searchable compendium with links from laws and events, a summary of the turn, one preview of effects before every decision and a setting for the delay of cards do not. → 5.1
- **1.3-3. A wall of pinned charts for a wide screen.** `open` → 4, feature 4
- **1.3-4. After the coalition talks:** laws promised to supporters outside the cabinet are still chosen by the game; the reason "at odds with the government" often makes every set of partners fail in the first month; whether the others should wait until the first task fails is a rule for the owner to decide. `open`
- **1.3-5. The player rules the state through every change of government** (the owner's wording of 31.12.2026, in place of "play in opposition"). `partly` → 4, feature 1
- **1.3-6. An election campaign by region, debates and election night, and the ways of those in power to influence the result** (private money given anonymously, the budget, media, the date, the electoral law, the services). `partly` → 4, feature 2
- **1.3-7. The weight `stray`** (what a party pays with its voters for whom it sits with) is an estimate and now shapes who governs with whom. `open`. Beside it, from the reading of the first two years: two small parties cross to the main rival within a month, only one party that refuses is told so, and scandals crowd into the second month of a game.
- **1.3-8. Offices after a resignation.** `partly` (a minister who resigned leaves his post, 8b677463). A minister who resigned may return a month later in another ministry; heads of government and of state who resign keep their posts; states invaded later declare no emergency.
- **1.3-9. A law pays what it says.** `not checked`. A tripled child benefit raised spending on children by 65%, not 200%, probably through the budget's own restraint. If money is short the player is told and chooses: borrow, cut elsewhere, or amend the law.
- **1.3-10. Two overlaps of names on the map** (Berlin, northern Albania). `open`

**War and diplomacy: found on 31.12.2026, with the branches that wait.**

- **1.3-11. The war in Ukraine ends in 2027 in every world.** `partly` (the will of a people and the stake of a ruler are weighed, 1a2cfe6e). The exhaustion of both sides at the start (0.42 and 0.50) is set by hand; the stake of a ruler has no sourced weight and does not ask who began the war. Since 1.01.2027 the exhaustion of both sides at the start is computed from the start's own records through the function the game uses in play (Russia 0.106, Ukraine 0.168, where 0.42 and 0.50 were typed), and peace comes in months 19 to 29 on three seeds; what is left of this entry is the ruler's stake and why Ukraine's output falls by a third in a war that goes on.
- **1.3-12. After the dug-in defender,** by weight: the gap in firepower between two sides, breakthroughs that go 20 to 55 km, bombs that read no cover, the weight of drones against the record, and two numbers without a source (the rate of attrition between battles, the exposure of the advancing side). `open` Two ignored tests of `ni-military --test strategic` state the measures not met: the attacker in Ukraine loses 268 thousand men a year where the start records 360 to 408 thousand (`losses_go_on_at_the_pace_the_start_records`), and a year of strikes puts out 0.449 of the power where the record has 0.406 to 0.429 (0.404 before the repairs of the start were counted) (`a_year_of_strikes_puts_out_as_much_power_as_a_wave_on_record`).
- **1.3-13. Peace closes the talks it came from:** a month after a peace is signed Russia can still "break off talks". `open`
- **1.3-14. A protector who comes.** `partly` (branches `protector`, `nations11-mends`). No treaty ally would come (0 of 1,058), since the game has no worth for a great power's word to its other allies or for troops already on the spot. Without a protector and with the mends of threats Taiwan gives way in the first month, so six mends of threats wait for the third form of this one. What yielding invites later belongs here too.
- **1.3-15. Pressure on the patron of rebels.** `partly`. A ready-made demand with a fixed worth is gone. Missing: third states that press a patron, a refusal that counts as a ground for action, embargoes that end with their demand, sanctions on a patron without a demand first. A victim cannot frighten its patron (Congo and Rwanda: pressure 0.04 against a price of 0.64 to 0.75).
- **1.3-16. Relations between states.** `open`. Inside a group they are one number set by hand (the Union +62, the West +48), and what a service knows of near allies is capped at one level (42%). Those of the United States and China fall to −75 to −100 in two years, because half of every blow of exposed spying stays for good: a recorded rate of forgetting is needed.
- **1.3-17. Trade treaties.** `partly` (talks and ratification 0716f900, 427 treaties in force 4cf14fdf). Missing: a list of talks in the client, the treaties in force in the older starts, treaties signed by a union itself, the present candidates of the Union; the lower house of the United States votes yes more readily than its record.
- **1.3-18. Acts no state would commit:** the president of the United States can be exposed as a foreign spy; the Vatican and Andorra enlarge armies they do not have; the Vatican reports a shortage of food; Transnistria proclaims independence in every world read. `open`
- **1.3-19. A court never reads its own independence** when it strikes a ruler's decree (`court.rs::opinion`); Russia's court (0.1) strikes the Kremlin's. `open`
- **1.3-20. Stability triggers almost nothing by itself** and carries a wartime constant that never fades: after the peace Russia shows 12% with approval of 55%, a loyal army and no unrest. `open`. Needs a record of the indicator before and after wars.
- **1.3-21. The rate of new conflicts** stands at about 3.6 a year against 5.6 on record. `partly`. A refit of the one free number would triple the count of small movements, so the size of a movement at its birth (branch `homewar`) is joined first and both are fitted together.
- **1.3-22. Help for a losing government is now rare** (Mali and Sudan lose alone); excluded groups by region are missing from the data, and jihadists and cartels are not limited by region. `partly`
- **1.3-23. Wars at home by region, beginning with Sudan.** `partly` (the tool and step 1 are on `main`; six regions of Sudan wait on branch `regions`, the rules for wars on `homewar`). The other states of the list are 1.5-26. → 5.4
- **1.3-24. Strong services, the stages that are left** (asked for on 30.12.2026). `partly` (branch `services`: support for movements abroad by capacity, expected answers). → 5.3
- **1.3-25. North Korea as a full state.** `partly` (branch `korea`). Needed for 1.5-28.
- **1.3-26. Refugees who are there on the first day.** `partly` (a table waits on branch `door`): Poland hosts 31 thousand Ukrainians in January 2027.

**Economy: found on 31.12.2026, with the branches that wait.**

- **1.3-27. A currency passes too strongly into prices** (Canada: nearly four of 8.5 points of inflation after a fall of 21%). `open`. Needs a figure, read at a source, of how far exporters price in the buyer's money.
- **1.3-28. No firm goes public anywhere until March 2028,** then one in each of 67 states in the same month: a debut asks for 24 months of profits and the opening gives every firm nine. `open`. Firms at a start need histories of their own length.
- **1.3-29. New shares of listed firms** are not held to the room for capital from abroad; only debuts are. `open` (the test `foreigners_buy_no_more_of_new_shares` is red for it).
- **1.3-30. The budget pays itself:** public services are state firms that the budget pays more than they cost, and the surplus returns as dividends. `partly` (hidden from the list of firms, not mended in the books).
- **1.3-31. The cost of a refugee** after the first year, in camps and in poor hosts, is an estimate, and donors who pay for poor hosts do not exist. `partly` (the first year is sourced, de1d3d2f).
- **1.3-32. Ukraine's economy after the peace.** `open`. Output at the end of 2028 is 73 to 94% of January 2027 across three worlds; the cause is not traced.
- **1.3-33. Energy use held to the record.** `partly` (branches `use11`, `fuels`, `mines`, `power`). The demand for a fuel is derived from money output and not from recorded use: Ukraine burns about a twentieth of its recorded gas in 2000; Germany, France, Italy and Poland come out nearly independent of imported gas; every state that burns gas exports 12% of it as liquefied gas, plant or no plant; the United States dig a third more of the world's crude than on record, for which the verdict that an oil shock costs jobs as in 1973 was withdrawn. The start takes recorded use, output, imports and exports by fuel, and producers for whom no price closes the accounts are named with what gives.
- **1.3-34. Recorded pairs of trade.** `partly` (branch `pairs`). A quarter of world goods trade sits on the wrong pair. A table of pairs for each start, goods exports held to the customs record apart from services, profits of foreign firms as income and not exports.
- **1.3-35. Long contracts of supply and a supplier's pressure.** `partly` (the order `nations.contract` exists). States do not make or break them by themselves, arrears are not kept, and the rule of pressure asks for open hostility where the record shows cuts between friends in support of a demand; a buyer's loss for a whole dependence waits for 1.3-33.
- **1.3-36. Hours of work, the calm baseline and the cycle.** `partly` (branch `hours`). Rich economies (Japan, Korea, Canada) swing by themselves with a period of about four years, unemployment moves two to three times too fast, and firms have no cut in hours on the way down. → 5.6
- **1.3-37. Prices of storable goods that look ahead.** `open`. Oil and grain answer a closed strait when stocks run low and not at once; the ignored test `a_closed_strait_moves_oil_as_in_2026` states the measure. 1.4-8 in 1.4 stands on it. → 5.6
- **1.3-38. Public debt as somebody's wealth** (asked for on 29.12.2026). `partly` (branch `balances`). → 5.5

**Persons and society: found on 31.12.2026.**

- **1.3-39. Names.** 59 states (most of Europe, the United States, Russia, China, India) still draw names from a hand list of 90; peoples inside a state are not told apart. `partly` (pools for 141 states, 16a86d80).
- **1.3-40. Vaccines.** Research, factories and hoarding still carry a fixed worth whatever the disease does; the first sick at the source are not counted as cases. `partly` (f633d6ce)

**Found while version 1.2 was gathered (31.12.2026 and 1.01.2027).**

- **1.3-41. Who owns the firms of the world on the first day.** `done` in the batch `powers8` (note `state/owners.md`): holdings follow the record of direct investment by pair of states, a parent must be able to own what it is given, and the lesson `leaving_a_rate…` is green again. The claim "no state further from its record than before" failed for the Netherlands by 0.3. Left: Ireland's income of foreign owners (a twentieth of the record), Hungary, Britain and Switzerland further off than the rest; the fade of 1/400 in `ni-economy/src/money.rs` has no source.
- **1.3-42. Governments return to a balance they can carry.** `done` in the batch (branches `slack` and `fiscal3`, note `state/fiscal.md`): three faults of the opening mended, then a primary balance fitted to the record. The claims about Poland's deficit failed (4.9, 5.7, 5.2% of output against 5.7, 6.1, 4.9 expected) and the mechanism was not changed after the look. Left: Poland still loses 0.9 to 1.3 points of capacity use over three years; 151 levels of the aim are estimates.
- **1.3-43. Money of allies has one payer.** `done` in the batch (branch `aid`, note `state/peace.md`): the allies' part is paid by named donors out of their budgets at the recorded pace. Left: leavers from Ukraine are 1075 thousand where the record has 760; its output in December 2028 is .72 to .84 of the start; its balance opens at -2.2% because support counts as revenue; loans of the Ukraine Facility add no debt; 13.8 bn a year of the transfer has no payer.
- **1.3-44. Recorded pairs of trade, second stage.** `done` in the batch with four tests red (branch `pairs2`, note `state/pairs2.md`): trade starts between the states the customs record names, goods on a wrong pair fall from .262 to .159 on the first day and from .27 to .17 to .18 in year 3, Poland buys no gas from Iran or Malaysia, stores are no longer emptied and filled before the first day. Worse: the twenty largest pairs are 3.7 to 5.0 points off the record in year 3 (2.1 to 2.2 before), and China and Japan stop trading by year 3 under either rule. Red, bounds untouched, in work on the branch `pairs3`: three tests of `borders` (a shut crossing, a landlocked state, a provoked supplier) and `ni-market` going public. Left: China buys 2.5% of traded coal against 24.5% on record; two oil lines of `records` pass and are not accepted until judged on six seeds.
- **1.3-45. The first game explained.** `done` in the batch (branch `guide`, note `state/guide.md`): the summary of the turn, the preview of effects measured for 59 states and 115 policies, fourteen first tasks read from the state of the country, the compendium. Left: previews are measured from January 2027 only, so after a change of budgets or policies `levers` (about 50 minutes) and `tools/build_yields.py` are run again; a tutorial that leads by the hand is not built. See 1.3-2.
- **1.3-46. What the "why" left.** "What this law changed" is `done` in the batch (branch `lawdid`): the same world without the law is played in the background (3 to 4 minutes for a law of a year) and the difference is shown under laws in force and in the last turn; a tax gives .97 of the arithmetic, a benefit 1.01. A claim failed: a law that sets VAT at its present rate moved 33 of 191 figures, because the decree takes taxes out of the cabinet's hands. Left: wages leave 2.2% of their change unexplained in a usual month and 9.6% in the worst; the packed save grew by 13% where 10% was claimed; a waterfall pinned to the wall was not clicked through.
- **1.3-47. What the election night and the campaign left:** the range of seats is too narrow in the middle of the count (84 to 85% covered where 90% is claimed); nine exit polls in ten lie within 2.9 points, not 2.5; audiences of debates and the share of promises kept are second hand; a night abroad was not looked at; offers of support from outside the cabinet were never seen in Poland; Poland's higher threshold for a coalition's joint list (8%) is not modelled; the rule that lets a regional list in is read from the law in 13 states and only assumed in 8.
- **1.3-48. Cards on the new pages.** `done` in the batch for the six pages (trade treaties, talks, the mandate, "why", the campaign, the election night). Left: the parts of the cards `covert_gain` and `disaster_deaths_year` do not sum; three texts on the page of bills lack cards; the marks that remain are listed with reasons in `state/lawdid.md`, section 4.
- **1.3-49. Energy after gas:** oil and coal still follow output in money and not the record; liquefied gas is about a quarter short of the world's record; `gas_margin` and the closing year of Kuwait's floating terminals are estimates; tonnes of gas per unit are the same at every start.
- **1.3-50. Refugees after the first day:** Syrians leave Turkey at 5% a year where the record has about 19%; that Turkey's count leaves them out rests on a second-hand source; hosts whose guests never grow show strain the claim said they would not (Chad).
- **1.3-51. Small faults seen and not mended:** income is counted twice in approval (`ni-economy/src/effects.rs`); Russia's ruler and president are two persons of one name; Britain's head of government becomes head of state when the monarch goes; Transnistria needs an unrecognised state at the start; San Marino may still plan forces; `tools/signs.py` lacks the sign `plane`; at 1920 an open page hides the wall; orders to state media leave no trail; a shadow cabinet has no mechanism; Japan's premium swings with output; the literal 0.04 in `firms::other_income`; 94 estimates in `data/politics/finance.json`; the ruler's stake in a war has no source.
- **1.3-52. The full set on the batch of 1.2.** `done`: run on `main` at e38f959be on 1.01.2027, 1048 passed, 3 failed, 11 ignored, no crash. All three are mended in the batch: the lesson about leaving a rate (1.3-41); people lost from the count (half of a plague's dead, those killed by war and hunger, refugees on the way); a parliament that sold the police a month after doubling its money. Found on the way: a crate built alone read its data with other settings of the JSON reader than the whole game, so single-crate results before 1.01.2027 may differ in the last digits. Slow and not on the list of slow tests: `ni-economy` `gas` (64 s) and `routes` (34 s).
- **1.3-53. Strong services, what is in and what is left** → 5.3. In the batch (branches `services2`, `services3`): kept network accesses, help to protests and strikes, attribution with a delay, attacks that stop work, cases to publish, close or play back, protection, expulsions, the services' report, a counterintelligence page, one file per person, budgets of twelve services. Claims that failed are in the commits (published cyberattacks 4 to 18 a year against 31 to 124 on record; about 900 approaches to 235 persons in ten years). In work (branch `services4`): approaches to posts and not only to named persons, the service as an institution with oversight and stations, early warning as a product, then opposition figures and press abroad, and tampering with a count. The strength of help to protests is an estimate: the data set that would give it could not be downloaded.
- **1.3-54. The front and the regions of a war.** The pace of a front is `done` in the batch (4.7, 3.4, 4.9 thousand km² a year on fresh seeds against 27.8 to 46.5 before; the first claim failed and the rule was changed before those seeds). Damage to regions is `done` in the batch (branch `grind`, note `state/grind.md`): a line, a battle and a bomb harm by the rounds fired and a strike by its load, fitted to records of events and of damage, and repair costs money. Civilians killed fall from about 7100 to about 2550 a year; damage weighted by people grows by 1.0 to 3.3% a year where 2 to 10 was claimed (22 to 24 before), and the dead by region are farther from the record than before, since the start gives Russia the whole of Donetsk. Left: soldiers' pace in contact, drones and bombs on people without cover, deaths under occupation, plants counted twice.
- **1.3-55. Public debt as somebody's wealth** → 5.5. `done` in the batch (branch `balances2`, note `state/balances2.md`): every state's books close by sector (state, households, firms, banks, central bank, abroad) and the three balances sum to zero; holders of the debt on the first day come from the record and each is paid, and loses in a default or to inflation, by what it holds; the central bank has its own account and returns its profit; interest and remittances sent abroad reach the states they go to (0.78% and 0.73% of world output a year had no other side before); the finance page shows it. A claim failed: the balances of the first year miss the record in 4 of 12 cases, the balance with abroad most (Germany -0.5 against -3.9, Japan 0.2 against -4.5, Greece in 2008 6.0 against 14.8). Left: exporters are paid 0.32% of world output more than importers pay, since late bills are not kept as trade credit; no record of the bonds held by the central banks of Britain, Australia, Korea and China; four settings in `debt.json` and `currency.json` and the usual split of holders are estimates.
- **1.3-56. Three audits before the owner plays 1.3.** Realism: three worlds without a player read for ten years on seeds 137 to 139 (`done`, `state/watch13.md`; what it found is 1.3-57). Links: every mechanism of 1.2 and 1.3 asked whether it reaches a budget, people, markets and other states' decisions (`state/wired.md`), small dead ends mended. Correctness: the full set on the frozen batch before the release, not after.
- **1.3-57. What the reading of 1.01.2027 found** (batch at 901e134e7, each in 3 worlds of 3, in the order a player of Poland meets it; months, sizes and the rules read are in `state/watch13.md`).
  - News floods the player: 500 to 560 world events in each of the first two months, the same lines repeated ("Order completed" a hundred times in ten years). `done` in Build 61 (branch `news`): 114 entries in the first month where there were over 500, nothing leaves the record.
  - Members of the European Union pass what Union law takes out of their hands (an own tariff in 19 to 22 members, capital controls in 9 to 11, forced conversion of export earnings in 7 to 10), and every rich democracy passes the same nationalist laws in the same order, since a party's agenda asks neither whether a matter is the state's to decide nor whether it is an issue there; a law passes twice in one month. In the batch of 1.3.1 (1.3.1-7).
  - China's ultimatums always end in an embargo on everything that is never lifted: trade with Japan falls from 240 bn USD a year to about 1 (`ni-nations/src/diplomacy.rs`: a threat carried out always takes the widest scope; relations must pass -25 to lift). `partly` in Build 61: sanctions carry a weighed scope and recorded grounds and end with them (7 lifted where 1 was), but every threat carried out still stops all trade; two estimates decide it (`trade`, `shame.other`).
  - Poland's deficit stays at 6 to 7% of output to 2030 and its debt reaches 94 to 98% by 2036; the government closes about 15% of the gap to its own wish a year (a fitted slope). No fine under the Union's procedure, which is as on record. `open`: look at the aim, not at the fine.
  - The whole world booms and slumps in step, in waves of four to five years, harder than any record without a pandemic (Japan -6.1, -8.1, +7.7, +11.1% in four years; inflation over 7% in 32 to 55 state-years of rich and large states). The gravest of the findings. First cause found and mended in the batch of 1.3.1 (1.3.1-7).
  - The war in Ukraine ends in 2029 by a peace called "everyone keeps what they hold" that hands back the 47 to 57 thousand km² held in regions not held whole; all allied money stops in one month, January 2030; Ukraine then falls apart (unemployment 28 to 35% in 2036, debt over 200%, a coup), with no rebuilding money; elections stay postponed after the peace. In the batch of 1.3.1 (1.3.1-7).
  - Nobody applies to, joins or leaves a bloc in ten years; no sanctions of the United Nations; no troops sent into another state's insurgency. `open`, middling.
  - The vote of October 2027 in Poland has the same winner in every world and small partners cross to the rival within a month (see 1.3-7); the two main rivals later sit in one cabinet.
  - Smaller: states sanction far away for no visible reason (Finland on Brazil and India); talks "broken off" years after a peace; Ukraine's army loses 198 to 240 thousand in 2027, high against the record; debt falls with no visible cause in Canada, Turkey and Saudi Arabia; Yemen and Haiti lose 11 to 17% of output in 2027; 79 to 88 plans to enlarge forces in the first year; India's trade with the United States more than doubles.
  - Sound now: energy and food prices, populations, defaults (one in ten years), few wars between states, coups only in weak states, laws rarely undone, hosts of refugees and returns, allies' money by payer, the front's pace, Poland's gas by seller, the volume of the services' work.
- **1.3-58. Red on the batch, bounds untouched.** `ni-server --test homefront` `fewer_hands…` (the second state has 66.5 thousand fewer people where the test's count of causes gives 74.1; it came with the mends of the count of people, and the mend of regional damage takes it farther); two tests of `borders` were red on the batch before the recorded pairs (see 1.3-44); `ni-server --test content` `a_law_is_still_read…` since the recorded pairs (6000 PLN is .682 of Poland's average wage of the first day where .70 to .76 is asked: the opening's wage moved, in work on `pairs3`); `ni-server --test records` since the recorded pairs (two lines of the oil lesson pass where the list says they fail; judged on six seeds on the branch `reds15`); `ni-economy` `big_economies_start_near_potential` for India alone (growth 5.0, trend 5.9, jobs 4.5% over the first day; branch `reds15`); the two ignored tests of `strategic` stand at 263 and 142 thousand and .495.
- **1.3-59. What the audit of links found** (every mechanism of 1.2 and 1.3 asked whether it reaches a budget, people, markets and other states' decisions; table in `state/wired.md`). Mended in the batch: money that allies pay by treaty took nothing off war weariness; taking a foreign firm without pay changed nothing between the states; fines and held funds of the Union reached nobody; an attack on government offices stopped nobody's work; the price shown for taking in refugees was not the bill. `open`, large: a state that plans sanctions, a break or a war weighs trade and not what it owns there, and dividends cross between states at war; no state weighs its dependence on gas and energy apart from the share of trade. `open`, smaller: people displaced inside a state have no payer; renewal of support reads neither the donor's purse nor its voters; a threat to end aid hurts the same whatever the sum; a peace does not weigh the refugees who would return; governments without a player never pay benefits ahead.

**The debts of section 3** that are not marked 1.5.

### 1.3.1 (joined to 1.4 on the owner's word of 2.01.2027)

**Where the owner set the aim, after playing Build 61:** this is to be "a very complex and realistic simulation in which very much can be done, and that very much is closely connected"; and "for now the game has buried quite deep how strongly it is connected and how much it really simulates". So the work of 1.4 has one measure above the rest: what the simulation already does must be seen and be reachable, and what the player can do must be wide and joined to everything else. A mechanism that works and cannot be seen or acted on counts as not delivered. Entries 1.3.1-3, -4, -5, -11, -13 and -14 are the heart of it. There is no separate build of 1.3.1: the batch `powers9` becomes the batch of 1.4, built whole, with the usual care.


The batch `powers9`, on `powers8`. The standing order of its builders is `target/briefs/v131.md`.

**The owner's first playtest (night of 1 to 2.01.2027, on Build 60).** His words: it is not clear what to do; the first turn holds no decision at all; in the large strategy games a player is showered with things to do; it is not clear where things are; pages mix information with action; the interface sometimes hangs; a card opened by hovering sometimes stays frozen; scrolling a page sometimes scrolls the map; the sound of scrolling the map is frustrating; his key for a model provider did not work; model names should be a list. He likes the music and the look.

**His decisions, asked the same night; they bind every later page and mechanism.**
1. Things to do come from four places, all from the state of the simulation, none scripted: ministers who bring concrete proposals every turn; the government's programme as goals, picked at the start from the coalition's pledges, with progress and dates; alerts at the top of the screen that lead to the decision; situations with two to four answers whose effects are shown before the choice.
2. The first turn starts with a briefing (the five largest problems of the state with figures), then priorities and first decisions, and only then the turn ends.
3. Pages separate reading from acting: data on the left, always the same panel "What you can do" on the right; one page of all decisions; a search of commands under a shortcut.
4. The map is the main screen, with alerts at the top and the desk of decisions at the right; panels slide in and do not cover everything.

- **1.3.1-1. Keys and models.** `in work` (branch `keys`). What reached the key file was not a key of the provider by its shape, and a provider picked from the list starts with an empty model name, so no request could work. A key is tested at once and the provider's answer told in plain words; models are a list asked of the provider, with a dated list in data behind it. On 2.01.2027 the owner said his key works: so a key is never refused by its shape, only by the provider's own answer, and the fault to mend is the empty model name and the silence about what went wrong.
- **1.3.1-2. Faults of input.** `in work` (branch `input`): frozen cards, the wheel reaching the map, hangs (every frame over 100 ms found and listed), no sound on mere movement of the pointer or the wheel.
- **1.3.1-3. The briefing, the programme as goals, alerts.** `in work` (branch `briefing`); the server methods `guide.alerts` and `guide.actions`.
- **1.3.1-4. Ministers' proposals and situations with a choice.** `in work` (branch `matters`): each minister puts before the player what he would do if the state had no player, as an order with its figure, reason and previewed effect; a situation unanswered by its date is decided by the minister.
- **1.3.1-5. The frame of the client.** `in work` (branch `layout`), handed over in parts: the map as the main screen and the row of alerts; the action panel on the pages of the first hour; the page of all decisions and the search; the names and groups of the menu.
- **1.3.1-6. Names of states in Polish cases.** `partly`, in the batch: seventeen Polish texts that stood a name of a state, a bloc or a buyer after a preposition are reworded so that its basic form is right. A table of cases for names is not built; texts about persons were not looked at.
- **1.3.1-7. Mends of the reading (1.3-57) that came back after Build 61**, in the batch: a frozen line outlives the peace, pledges fade, defence follows the army, the emergency ends with the war (`afterwar`; rebuilding money is designed and not built; the claim on defence outlays failed, .187 to .191 of output against .19); central banks read growth, fitted on 1381 quarters (`cycle`; three of four claims failed, the spread of growth fell from 1.42 to 1.08 and states move less in step, .74 to .59; household saving is next); matters handed to a union by treaty are barred to its members, with the article, and a party weighs a matter by its own state's worries (`union`; the claim "no law in more than five rich states" failed on three worlds of six for caps on retail margins; no price for breaking a treaty yet; `data/politics/issues.json` is all estimates).
- **1.3.1-8. Red tests.** Closed in the batch (`pairs3`): the shut crossing (cargo refused the cheapest way for lack of room was never offered the next one: mended), and four claims withdrawn and restated in the open (the landlocked state, the provoked supplier, the company going public, the minimum wage against an opening wage that no record fixes). Closed in the batch (`reds15`): people in a war (the game counted rightly; the test's list of causes lacked ordinary deaths and those who left for work, and the claim that the whole fall is the war's own is withdrawn); the oil lesson judged on six runs (crude and inflation accepted, jobs stays at the edge); India's opening (banks sent their owners' ordinary profit abroad: mended; India has no record of who holds its debt). `open`: `links` (prohibition, 7.7% against 8; decriminalising drugs moves no drug inmates in Poland), `minds` `a_war_wakes…` and `a_board_takes…`, `minds_told` `a_year_of_questions`, `answers` `a_customs_union_answers_as_one`, `wars` `an_order_placed…`.
- **1.3.1-9. A wage of the first day from the record.** `open`: the opening's average wage follows the mix of industries the solver settles on; Poland's moved by 5.9% with the recorded pairs of trade. Proposal in `state/pairs3.md`.
- **1.3.1-10. Tests owed.** On 2.01.2027 the owner set the order of things: a simulation that works, is realistic and can be played comes first, built at a good level; the polishing of tests comes later. What was skipped for that is owed and listed here, and each builder's note carries its own list under "Owed". The full set on Build 61 and on the batch of 1.3.1; `lessons` after the mend of banks' profits; the peace and after it on the combined tip (`lessons`, `starts`, `war_hunger`, a played month; `minds` `a_board_takes…` is red with it); the Union's law on the tip (`ni-cabinet`, `ni-god`, `ni-climate`, `lessons`; `minds_told` `a_year_of_questions` is red and its own); the central bank's rule on seeds 157 to 159 on the final tip; the restated trade tests on the final tip (`content`, `lessons`, `starts`, `ni-market`, `ni-economy`); `minds` after the services; the mends of links after their rebase (`links`, `tally`, `starts`, `guide`, `ni-nations`).
- **1.3.1-11. What the services find can be handed on** (the owner's remark of 2.01.2027, from play). He ran secret surveillance of an opposition figure, it brought findings and links, he spoke of them with the minister of justice, the minister asked for the files, and there was no way to give them once the operation was over. Wanted: that, "and other such hand-overs of information, even deeper ones".
  - **A finding is a thing the state holds.** Every operation that learns something leaves a file: whom it concerns, what was found (links, money, deeds), how strong the proof is, how it was got (with a court's warrant or without: the oversight of the services is in the batch of 1.3), who knows of it. Files stay after the operation and are listed on a page of the services.
  - **A file can be given,** each with what follows by mechanisms the game has: to the minister of justice or the prosecutor (charges; material got without a warrant may be thrown out by an independent court and the way it was got may come out); to the press, openly or by a leak (a scandal for the person, and for the government if the source is traced); to a party or a partner in a coalition; to a committee of parliament; to the person himself as pressure; to an ally's service or government, or to a rival as a trade; to an international body.
  - **In a talk with a person,** a file or any other thing the state knows (a service's warning, a report, the "why" of a figure, a draft law, a forecast) can be put before him, so that he answers knowing it, with or without a model. What a person asks for in a talk must be something the player can do: a request that no order can meet is a fault of the list of things a person may ask, or an order that is missing, and each such case found in play is mended one way or the other.
  - **Deeper:** shared intelligence as a standing arrangement between states with what each side gains and risks; evidence shown in negotiations and before international bodies; what the state knows about its own people as a lever in coalition talks and votes, with the price when it comes out.
- **1.3.1-12. The newspaper does not show when a model writes it** (the owner, 2.01.2027, on Build 61, with a working key). `open`, first thing of the day. The path: `ni-server/src/ai.rs`, `newspaper` serves the issue written by rules at once with a count of sheets still being written, one thread per sheet asks the model, `editorial::take` rewrites the articles in place and the client is told to load again (`client/ui/newspaper.gd`, `_load`). To look at with a stand-in for the model: several reloads arriving while one is still drawing; an article whose fields the page reads directly after a rewrite; a model's answer that is slow, empty or refused; the joined news that came in the same build. A paper must show the rules' text at once and never go blank whatever the model does.
- **1.3.1-13. What lies on the desk says what it is about** (the owner, 2.01.2027, on Build 61). `open`. A card such as "Koalicjant stawia żądanie" or "Minister prosi o decyzję" names a kind of thing and tells nothing. Each card is to say in its title and two lines: who (the person and the party or office, by name), what exactly (the law by its title and its main effect in figures, the sum, the region, the state), why now (the cause in the simulation that brought it), what hangs on it (what the person will do if refused, with the figure the game already holds: seats, support, days), and by when. All of it read from the state, none of it written by hand for a case. The titles of every class in `data/i18n/*/cabinet_calls.json` and the events that reach the desk are gone through one by one.
- **1.3.1-14. Goods, what makes them and where they come from, shown as one connected thing** (the owner, 2.01.2027: "gdzie są towary handlowe", the game "mało prezentuje jak bardzo wszystko jest połączone i sprawia wrażenie dosyć płytkiej symulacji"). `open`. The simulation holds 101 goods with makers, users, suppliers and buyers, and the client shows them, but only as a table under Economy, Market, and a page of one good reached by clicking a row: the owner did not find it. Wanted:
  - **A page of goods of its own** in the menu, not a table under "market": goods by group, each with what the country makes, uses, imports and exports, the price and its move, and weeks of stock, with a drawing of the flow for the chosen good: what it is made of, who makes it here, who uses it (industries, households, the state, building), from which states it comes and to which it goes, by which way (port, pipeline, crossing).
  - **The chain on one screen:** from a good up to its inputs and down to what is made of it, each link with its value, so that a cut of gas shows as fertiliser, then grain, then food prices; and the same from an industry and from a firm.
  - **On the map:** a layer of trade in a chosen good (where it is made, the flows between states by their real ways, who depends on whom), and of production by region.
  - **"What this touches" everywhere:** each figure's explanation already lists what moved it; it is to list as plainly what it moves in turn, with a way to follow the link to that page, so that connections are seen where the player already looks.
  - **In the turn's report:** the chains that moved this turn, told as chains (a strike at a port, a good short in three industries, a price, a vote), from the causes the simulation recorded.


### 1.4

- **1.4-1. The owner's remarks from playing 1.3.** (Empty; filled after the playtest. What breaks a game goes straight into the batch in work.)
- **1.4-2. The run laid over recorded history.** `open` → 4, feature 5
- **1.4-3. Forecasts with their errors, and many worlds from one save.** `partly` → 4, feature 6
- **1.4-4. Arenas of international organisations.** `partly` → 4, feature 7
- **1.4-5. A crisis room with partial reports.** `partly`; most of it exists, so it can come first. → 4, feature 8
- **1.4-6. Evasion of sanctions.** `partly` → 4, feature 9
- **1.4-7. Economic warfare, the rest:** an attack on another state's currency, a debt trap, the hostile takeover of a strategic firm, semiconductors and rare metals as a weapon, cutting a state off from the payment system. `partly` (embargoes, sanctions, transit and pipelines exist); beside feature 9, which holds secondary sanctions and frozen reserves.
- **1.4-8. Sea lanes and chokepoints.** `partly` → 4, feature 10

### 1.5

**The new features.**

- **1.5-1. Reconstruction after a war.** `partly` → 4, feature 11
- **1.5-2. Press conferences.** `partly` → 4, feature 12
- **1.5-3. Cabinet meetings.** `partly` → 4, feature 13
- **1.5-4. A budget day.** `partly` → 4, feature 14
- **1.5-5. Organised interests.** `partly` → 4, feature 15
- **1.5-6. Health and age of leaders, succession, illnesses known only to the services.** `partly`; most of it exists, so it is the cheapest of this version. → 4, feature 16
- **1.5-7. A book of the player's tenure.** `partly` → 4, feature 17

**Politics and the state, older requests.**

- **1.5-8. Democracy as something that can be lost and defended.** `partly`. Missing: the breakdown of democracies step by step against courts, press, chamber, street and partners abroad (almost none happens in the long runs); coups that fail and succeed at the rate of the record; term limits and the struggle to lift them; redrawing districts and changing the voting system or the threshold before an election, with its price; the civil service that quietly resists.
- **1.5-9. National referendums** on laws, the constitution and membership of blocs. `open` (only territory can be put to a vote).
- **1.5-10. Life inside parties and outside the state:** leadership contests and primaries, opposition in exile. `partly` (congresses, factions, splits and political prisoners exist).
- **1.5-11. Accidents at work, on rails, in the air and at sea; the executive as services with people in them** (asked for on 27.12.2026). `partly`: hospitals, roads, prisons, courts and the bodies of the state are built. → 5.2
- **1.5-12. Private health care as a market:** insurers, who is covered and who is not, with deaths that follow the uninsured share over years. `partly` (private cover decides who goes without).
- **1.5-13. Pensions as an institution with its own books:** contributions, separate retirement ages for men and women, ageing. `partly` (pensions, a retirement age and people by year of birth exist).
- **1.5-14. Three regimes for every substance** (banned, possession not punished, legal trade), with arrests and criminal records that weigh on work, treatment, and a readable path to mental health. `partly` (possession by substance has a regime of its own; records that weigh on work were not found).
- **1.5-15. Approval that answers to bans on what most people do,** in proportion to how many do it, and time that is worth something: hours of work in mood and health, so that a shorter week has a benefit to set against its cost. `open`

**The great audit of the economy** (asked for on 26.12.2026: the economy has to reproduce the cases the lessons are about; → 5.6).

- **1.5-16. Runs that feed on themselves:** on a fixed exchange rate and on bank deposits. `partly`; the run on government bonds belongs to 1.5-4.
- **1.5-17. Supply that binds:** a capped price that reaches the producer and empties shelves, a frozen rent that leaves people without flats, output that does not rise because money was handed out. `open`
- **1.5-18. Flight from money without a ceiling.** `partly` (currencies fall with prices, 95fa9197; a year of printing still lifts prices by a third where Weimar's record is fifty-fold).
- **1.5-19. People who answer to the wage after tax** and to income without work, so that revenue has a peak and a basic income costs a little labour. `open` (the ignored test `a_basic_income_lowers_the_supply_of_labour_a_little` states the second).
- **1.5-20. Credit of households by country from data for every start,** so that a housing bust reaches the banks. `not checked` for the data; the bust is too weak in `crates/ni-server/records/table.md`.
- **1.5-21. A start of 1989 or 1990** with state ownership, capped prices, unspent savings, and privatisation as the player's decision. `open`
- **1.5-22. The eight lessons that wait for these mends:** the peso of 2001, debt in a foreign currency, price caps, shock therapy, the oil shock, the housing bubble, the minimum wage, the Laffer curve. `open` (the engine and five lessons are built).

**War and the world, older requests.**

- **1.5-23. The economy of war, the rest.** `partly` → 5.8
- **1.5-24. Armed movements, the rest:** movements as sides of the front and of tactical battles, an amnesty or an accord as a law, movements that split and merge, a sanction of the Council aimed at a movement, hostages taken by a movement in the crisis room. `partly` (`docs/SPEC.md` §9)
- **1.5-25. A second-hand market for arms.** `open` (designs, licences, offsets and embargoes exist).
- **1.5-26. Real regions for the other states of one region.** `open`: Syria and DR Congo, then the rest of the list, after Sudan has shown the way in 1.3. → 5.4
- **1.5-27. Vehicles and heating that turn electric,** a consumption basket that changes with income and technology, and the emissions that follow. `open`

**Starts, scenarios and ways to play, older requests.**

- **1.5-28. What-if scenarios and "The Walker"** (asked for on 29.12.2026). `open` → 5.7
- **1.5-29. Two scenarios of the library:** one money (a world currency union with one central bank; needs a common currency other than the euro) and Black Thursday (every exchange at the top of a bubble on margin). `open`
- **1.5-30. Cold War starts** (1992, 1985, 1962) with states assembled from regions, then 1936. `open`
- **1.5-31. Paths to victory and a ranking of powers; a state of your own and map editing before the start; cities and regional development.** `open` (there is a ranking of technology, and god mode can found and merge states in a running game).
- **1.5-32. Play by several people with simultaneous turns.** `partly` (the server knows several players, a password and "ready"; it was never played by two, and orders given in one month are not resolved against each other).
- **1.5-33. More decisions a model may take:** covert operations, the answer to a sanction or an offer, a campaign plan, a programme, talks in rounds, a company's single large project, lobbying for one bill. `open`. A threatened state led by a model should also be told who would stand by it (`not checked`). Offers and calls to arms stay with the rules until the owner has seen the feature in play.
- **1.5-34. Records of games to train a model of the project's own.** `open`

**The ground under it.**

- **1.5-35. Numbers marked `estimate`:** the count falls to what cannot be known; `partly`. Which estimates matter is found by a screening: each moved up and down by a third, one at a time, on three seeds, against the table of records; those that move a line are sourced or fitted first and the fit is recorded, those that move nothing are marked inert. Only the rules of prisons were screened.
- **1.5-36. Tests that hold a size without a cause:** 517 of 1,055 rows of assertions. `partly`. Restated from their mechanism so far: heavy tariff, medicines, prisons, sale abroad, shorter week, transit fee, broken shops.
- **1.5-37. Code that can be read,** crate by crate after the numbers. `open` → 1, "Nothing without a cause"
- **1.5-38. Open questions of licences.** `partly` → 3, "Data and licences"

### 1.6

- **1.6-1. The final version.** `open`. One audit of realism, of correctness and of the connection between systems, over the whole game and against the first list of conditions (books that balance, a quiet year near the data, fifty years without a crash, a nuclear bluff, a leak from the only insider, a law in plain words, blackmail, a coup, a gas embargo, a theft of cryptocurrency, tax audits that turn a large firm's people, a whole game with two providers and without a model); performance (sixty frames on the map, a year in up to ten seconds without waiting for a model); polish; installers for Linux and Windows. The owner sends it to people to play.

### 1.7

- **1.7-1. The remarks and suggestions of those who played 1.6.** (Empty.) The version that is released.

## 3. Open debts by field

Smaller than an item of the queue, or found on the way to one. They belong to 1.3 unless a line says 1.5.

### Economy

- **E-1. The table of records** (`crates/ni-server/records/table.md`, `docs/RECORDS.md`) holds thirteen cases, 16 lines passed and 30 failed. `partly`. Still to be added from the list of the audit: other episodes, single shocks against the ranges of the literature, and regularities of long runs (→ 5.6). 1.5
- **E-2. Leaving the euro costs Italy nothing** in output after two years. `not checked` since the currency mends.
- **E-3. Lasting unemployment above 15%** in a handful of states, and Japan's rise from 1.5 to 6.4% in ordinary years. `not checked` since people can work on their own account (07591f86).
- **E-4. Neutral rates, debts and prices that ran away in single states** (Turkey and Argentina at the start, China's debt, Antigua and Lesotho, Rwanda after a long war). `not checked` since the mends of currencies and of the ledger.
- **E-5. The minimum wage and inequality.** `partly`. The floor binds and costs some jobs (07591f86), but the test that its abolition widens inequality is still ignored and the record of the case is not met.
- **E-6. Long calm runs:** the economy fell apart after year 45 to 50 of a hundred, world unemployment drifted up, Poland's bank stayed near zero for a decade. `not checked` since the mends of late December.
- **E-7. Trust hardly affects the economy.** `not checked`
- **E-8. The exchange against real markets.** `partly`. The acceptance set by the owner was never judged as a whole: returns above bonds over decades, yearly volatility of an index around 15 to 20% with calm and wild periods, prices to earnings mostly between 8 and 30, falls of a third a few times a century and falling together across markets, small markets wilder than large ones, dividends smoother than profits, waves of listings at peaks, firms that go bankrupt and are delisted. Known misses: falls too frequent, returns too predictable from month to month, too little falling together, few delistings; unemployment a little higher with the exchange than without it, cause not isolated.
- **E-9. Firms of states without an exchange cannot list abroad;** losses of banks from forced sales on margin are missing. `open`
- **E-10. Foreign lenders never stop:** in one test the debt of Rwanda's firms abroad grows from 2.9 to 54 bn USD. `open`
- **E-11. No financial contagion between states,** and aid to a state buys the giver nothing. `not checked` for aid since relations were rebuilt.
- **E-12. Housing is read by almost nothing** outside its own market, and buyers neither postpone large purchases nor hoard before a shortage. `not checked`
- **E-13. Programmes against poverty are only baskets of purchases.** `open`
- **E-14. Laws the economy cannot carry yet:** tax thresholds in money, a progressive company tax, laws for one city, controls on capital that only comes in, the growth of real wages and the health of banks as things a law can name. `open` 1.5
- **E-15. The head of a company may move a large part of its cash abroad at once.** `not checked` since the rule went into data.
- **E-16. A company's single large project** with a place and a date, a loan or a bond as a decision, delisting by choice, a defence against a takeover. `open` 1.5
- **E-17. States whose start was fitted by hand:** Iran, Syria and Yemen stay short on health and education; the jobless of eight states and Liberia rest on a modelled series; the clipped income of students is read by poverty and moves (students are fed since 8d3d4adf); North Korea and Myanmar start just under the line of an inflation crisis. `partly`
- **E-18. The historical starts against what followed:** China and India from 2000, Russia and Brazil from 2008 and 2014, the debt of the United States from 2000. `not checked` since the starts were rebuilt; neither is whether Ethiopia, Congo, Iraq and others still collapse from 2000 without a war.
- **E-19. Chips.** `partly`. More cars are made when chips are missing, where in 2021 more than ten million were not built; the price reaches its ceiling at a large cut and does not notice a small one; under a blockade of Taiwan the island loses nearly everything and the rest of the world almost nothing; whether prices on a cut-off island should run away or goods be rationed first is not decided.
- **E-20. The lanes against the record.** `partly`. The detour round the Red Sea is too strong and Suez carries too many ships; the undersea and land cases of the list were never set up (feature 10 brings them); how often piracy and sabotage occur in long runs is not measured.
- **E-21. Prices of raw materials hardly move** (oil's yearly spread is a fifth of the record's), and the climate of the 2000 start begins at the emissions of today. `not checked` for the prices since b2491b59.
- **E-22. The river as a road:** low water does not slow shipping. `not checked`
- **E-23. Spending outside the budget** (`extra_cost` of the forces) may be counted twice or not at all. `not checked`

### Diplomacy and war

- **W-1. Russia against NATO.** `partly`. The families `baltic` and Taiwan are to be run again on three seeds with the placebo, now that war costs and wills are simulated: who enters, who leaves, what it costs. Not looked at: whether such a war can end at all, Moldova's pact with Romania despite its neutrality, whether the measure of threat tells distance.
- **W-2. How often a crisis over Taiwan starts** in the unchanged world. `partly`: a game-run China has the conditions for a war from the first day of 2027 (1.3-14); the count on long runs is owed. 1.3
- **W-3. Before a war:** jamming of navigation, violations of airspace, troops without insignia, warheads stationed abroad. `open`. The estimate of the day of attack is feature 8, cables on the seabed feature 10. 1.5
- **W-4. Leaving a bloc** takes a state only out of treaties that carry the bloc's name (`diplomacy.rs::leave`). `open`
- **W-5. What follows when an ultimatum runs out** (war or backing down), and "open your market" under a threat: held back once because the tests rejected them. `not checked` since demands were rebuilt.
- **W-6. Taiwan is recognised by twelve states in one list and thirteen in another.** `not checked` since 2743799e.
- **W-7. Wars between states nearly vanish in long runs.** `not checked` since the will to fight was rebuilt; the count of fronts at a distance and of foreign troops belongs here.
- **W-8. Conflicts that come back:** too few start for the first time, too few end within a year, too many restart, few new ones grow large. `partly` (1.3-21).
- **W-9. Figures nobody reads:** the war support of a people for the morale of its units, the losses of a digital theft, the confidence of depositors. `open` (named in `docs/SPEC.md`)
- **W-10. A nuclear winter and a large eruption are far too mild** against the literature. `not checked` since hunger was rebuilt. 1.5
- **W-11. A union signs no lasting treaty itself,** and the coalition's leader has no vote of the members before large steps. `partly` (peace is decided member by member).

### Politics, persons and society

- **P-1. How cabinets live.** `partly`. Governments of one party without a majority end about twice too often, those with a majority almost never fall, early elections come at half the recorded rate; four weights were never screened.
- **P-2. Heads of state refuse too often or not:** the rule decides and nobody has set it against a record. `open`
- **P-3. Parties in government stand far from their voters on immigration,** and the norm follows policy with a memory of 140 months. `partly` (9c128f28)
- **P-4. Governments run by the computer** cut wages again and again, nationalise in waves, and a finance minister may borrow too easily (one seed of two). `not checked` since offices are repaired instead of cut.
- **P-5. The draw that starts the trails of affairs** makes a seventh of their count and is to be replaced by the age of the state's order. `open`
- **P-6. Committees of inquiry** are a little rarer than on record, almost all concern corruption and the previous government, and a lost battle opens none; the shares that can force one were written from memory for eight states. `partly`
- **P-7. People who come with a demand.** `partly`. A general who asks for leave to strike and a minister short of money almost never appear; how often strikers and party motions reach a leader has no yardstick; the thresholds were fitted on one seed.
- **P-8. Three signs that were wrong in the audit of links:** a ban on strikes, a lost tenth of the workers and a silenced press moved strikes, mood and approval the wrong way. `not checked` since.
- **P-9. Laws the parser misreads or cannot say:** 40 of 60 held-apart texts were read right without a model and 21 of 24 with a small one at the last count; "dissolve the chamber" and the reasons of a strike are missing. `partly`
- **P-10. Punishment.** `partly`. Crime answers to the death penalty and falls with early retirement, neither of which the record shows; two of the ways back into crime (jobs of the released, families without an income after an arrest) are missing; repeated amnesties do not weaken the fear of punishment; crime is one number, so a release of violent prisoners and of thieves differs only by how often each returns.
- **P-11. Prisons over twenty years** grow too much and too evenly; Poland's fall after 2007 is not reproduced and Russia goes the wrong way. `partly`. Riots and prisoners held for politics rest on estimates; the mix of offences and the length of stay outside Europe and the United States are averages; gangs are not in the cells; the forecast on the page of prisons and the measured first month of an amnesty differ.
- **P-12. Crime, addiction and suicides are read almost only inside society:** parties, firms that invest in a region and migration should read them. `not checked`
- **P-13. A judgement of a law's harm to health** (`reform.rs`) reads one old figure and not smoking, drink, diet, air, mind and germs. `open`
- **P-14. A pandemic against the last one.** `partly`: slump and rebound of world output were twice too strong, deaths too high, vaccine inequality too weak, a vaccine against a wholly new pathogen too fast; not measured since the mends of vaccines and lockdowns.
- **P-15. Migration** was three times the recorded net figure after the people were rebuilt, and rose by itself in the first year. `not checked` since.
- **P-16. Waiting and avoidable deaths** answer to pay and beds only in Poland by more than the placebo; the controlled test of doctors' pay is on its own branch; why medicines in Mexico run short late in a blockade is not found. `partly`
- **P-17. The cause of a person's death** should follow the burden of disease of the state. `not checked`
- **P-18. After a disaster:** aid stolen by named persons, bread riots, a region that remembers. `not checked`
- **P-19. Legal cannabis harms health more than the record of Canada and the American states supports.** `not checked`
- **P-20. Four policies of the roads start at the same level in every state.** `open` (named in `docs/SPEC.md`)
- **P-21. The press:** the same turn of phrase after the colon on unrelated stories; claims in plain words are not checked against the facts, only figures and names are. `not checked`

### Data and licences

- **R-1. Terms that a person has to open or decide** (1.5; the full list stands at the end of `data/SOURCES.md` and among the things that wait for the owner in `docs/HANDOVER.md`): the International Monetary Fund, series of the World Bank that rest on it, FAO's clause on promotion, the United Nations, UNHCR, the Bureau of Labor Statistics, the World Prison Brief, NATO, the Energy Institute. `open`
- **R-2. Numbers of soldiers** in the starts still rest on a series whose first source asks for permission. `partly` (budgets of defence are rebuilt, ba7d6a37)
- **R-3. Files that a script wrote and a hand changed** (eleven parameters of `policies.json`, `nations/setup.json`, names of parties, scenario files, Yugoslavia of 2000) lose the hand's changes when the script runs again. `not checked`
- **R-4. The cache of geometry** in `data/raw/cache` is older than the regions of Taiwan and breaks `build_regions.py` until it is emptied. `not checked`
- **R-5. No free source for faith by region** was found. `open`

### Tests

- **T-1. Tests that wait, marked ignored:** the closed strait of 2026 (1.3-37), a basic income and labour (1.5-19), the minimum wage and inequality (E-5), and three long ones of the economy (a floating currency that does not oscillate, ten quiet years, calm world prices for a generation) whose state nobody has looked at lately. `partly`
- **T-2. A whole save of an older version** was never loaded in a test (it needs a file); one made on another map of regions is refused in plain words (45776d5a). `partly`
- **T-3. The tests of the economy** take several times the 90 seconds aimed at. `partly` (tiers of tests, `docs/AGENTS.md`)
- **T-4. The probe of links does not say whether the law stood:** a law undone by the state reads as a law without effect. `not checked`
- **T-5. The lessons** are tested in two states on one seed, the placebo is asserted for two of five; the wait after a decision was minutes on a loaded machine and was never measured on a quiet one; the sandbox at the end of each is not checked. `partly`
- **T-6. The game with models off** was last shown to be the same game, month by month, before the eighth batch. `not checked`
- **T-7. Models with a price:** two providers with keys, the local path with one run, a slow provider's pause of several seconds. `partly` (a small real model was run through a local endpoint).

### Client

- **K-1. Nobody has listened to the sound and the music;** the joins of the loops and the synthetic brass, choir and cello need an ear. `open`
- **K-2. What the exchange card does not say:** that the few firms of a state stand for whole sectors, and a price to earnings that did not match value over profit. `not checked`
- **K-3. Fields empty before the first turn.** `partly` (the test `opening` lists what may wait and why; prisons, hospitals and bodies of the state still do).
- **K-4. The office:** ties between figures that it finds by itself, the press quoting the yearbook, the weight of the series in a long save. `not checked`
- **K-5. A doubled full stop** after names ending in one ("S.A..") and after a promise. `not checked`
- **K-6. About sixteen portraits** keep slight faults. `open`
- **K-7. The hang on quitting** is the engine's native Wayland driver (3 of 36 quits, none through XWayland); the server ends the client after five seconds. `partly`
- **K-8. Left from the walk through 107 pages:** orders shown to a state that cannot use them (a rate in Montenegro), losses abroad in the money of that state, long names of American regions cut, tables of equal numbers in the first month. `partly`

### Code quality

- **Q-1. Numbers still in the code:** about 13,900 decimal literals, of which the economy 3,500, politics 2,700, society 2,600, nations 1,700, military 1,600, climate 900 and the core 700 (`python3 tools/census.py`, 31.12.2026). `partly`. Each crate moves with an identical fingerprint; after the move come the estimates that matter (1.5-35). 1.5
- **Q-2. The list of steered states** handed to `Engine::step` has lost its effect and stands in some 260 calls. `not checked`
- **Q-3. About 860 commits that live only on branches** keep their old messages until their branch is taken; stale safety copies on GitHub are removed on the owner's word. `partly`

## 4. Features asked for on 31.12.2026

The owner, of all seventeen: "all of these points are great and I want them in the game". They are his requests. One rule binds them all: every number and rule comes from a mechanism or a record, nothing is balanced by hand, and a language model may speak and read while the mechanism decides. Where a feature overlaps an older request the two are one, and the text says which.

**1. The player rules the state through every change of government (1.3).** `partly`. Said by the owner on 31.12.2026, in place of an earlier wording about playing in opposition: this is a game in which the player rules a state, not one politician of one party, and the mechanics of parties exist in full and very realistically. When the governing party loses an election, a vote or its coalition, the game goes on with the player at the helm of the government that follows; what changes is the majority in the chamber, the cabinet, its programme and what it promised, so another programme can be carried out and the old one meets resistance. The parties bind him as they bind any government: bills need their votes, a governing party asks for its programme and its partners for the laws promised to them, and a government that goes against them loses deputies, partners and in the end the chamber. The opposition is played against him with the instruments it has on record: votes of no confidence by the rule of the state's constitution, committees of inquiry on affairs, a shadow cabinet the public compares with his ministers. During talks about a government the player acts for whoever holds the task, within what that party's leadership would accept. Exists: parties, polls, coalition talks led by the player, accords, cabinets that fall, affairs. Missing: the hand-over told as a story (who governs now, what they promised, what they will undo), the player carried over to the new government, the new majority's programme as a standing demand, and the opposition's instruments used by played parties.

**2. An election campaign by region and an election night (1.3).** `partly`; joined with the older request for the campaign as a phase of its own, with promises held against the winner. The player chooses where to speak, what to promise and to whom, meets rivals in debates decided by skill, record and what viewers care about, and then watches results come in by region, the count of small places first, beside exit polls that carry their error. It stands on votes counted by region, polls, money of parties, media and recorded promises. Exists: regional votes and seats, polls, a campaign as an order, promises. Missing: the phase itself, debates, the order in which results arrive, exit polls. Added by the owner on 31.12.2026: those in power must be able to influence the result, each way with the effect it has on record and the risk it carries. Private money given anonymously to the campaign of any party, a rival's rival included, within or against the law on party finance, with a trail that the press, a court or a foreign service can find; the budget before a vote (transfers, the calendar of spending); public media where the government holds them; the date of the vote where the law lets a government choose it; the electoral law itself (thresholds, districts, who may stand), through the chamber and under the court's eye; the services (watching rivals, compromising material, with exposure as an affair); and in states without free elections the cruder ways (fraud, bans, arrests) with what they cost in legitimacy, unrest and relations abroad. The size of every effect comes from a record or a mechanism; none is a bonus to a score.

**3. A "why" for every figure (1.3).** `partly`; joined with "What this law changed" of the audit of links and with the explanation cards approved on 24.12.2026. Any figure opens into the parts that make it and the causes that moved them, and each cause opens into its own causes, back to a decision, a harvest or a war. For a law, the same page shows which figures moved beyond chance, grouped by the path they took, by running the world without it in the background. Exists: cards with parts and causes on every figure, "ask why", the waterfall of debt, records of causes with identities, forks with a placebo. Missing: the browser that walks the chain in both directions, a waterfall for every figure, the page of a law.

**4. A wall of pinned charts, maps and tickers for a wide screen (1.3).** `open`; joined with the world dashboard of god mode and with the empty column beside pages on an ultrawide screen (3440x1440). The player pins any chart, map layer, table, line of news, person, firm or region and lays them side by side; the wall is kept with the game and refreshed each month. It stands on the store of series and the chart kit. Exists: every chart as a component, series of many states in one answer. Missing: pinning, the layout, a ticker.

**5. The run laid over recorded history (1.4).** `open`; the older name is "chronicle of divergence". A game from 2000, 2008, 2014 or 2022 shows its curves over what really happened, marks the month in which the two part and names the player's decisions near it; the newspaper and the final assessment speak of it. It needs recorded series from free sources for every start (GDP, prices, jobs, debt, population, wars, elections). Exists: twelve recorded cases in the lessons and the forms of charts.

**6. Forecasts with their errors, and many worlds from one save (1.4).** `partly`; joined with the repeated experiments of god mode. The ministry, the central bank and the Fund publish forecasts made from what they know that month; the game keeps them and shows how far each missed and in which direction, so the player learns whom to believe. A laboratory forks a save into many worlds with different seeds and draws the spread as a fan. Exists: forks, repeated runs with average and spread, estimates ordered from a minister with a range. Missing: institutions that forecast, their record, the fan chart.

**7. Arenas of international organisations (1.4).** `partly`. In the Security Council a veto is threatened, bought or cast; votes of the General Assembly are kept as a record of who stands with whom and feed relations; the Union's Council decides by qualified majority or unanimity, so a small state can block and be paid; exporters of oil agree on quotas, cheat, and are found out by their shipments. It stands on relations, trade, recorded energy (1.3-33) and the bodies that exist. Exists: Council with vetoes and lobbying, Assembly ballots, Fund, trade body, court. Missing: alignment as a figure, the Union's Council, the cartel.

**8. A crisis room with partial reports (1.4).** `partly`; joined with the older request for estimates of the services with stated confidence, among them the day of an expected attack. A crisis runs in steps of hours; each report names its source, what it claims and how sure the service is; some are wrong or planted, and what is learned later corrects them. The quality of the service decides what the player sees. Exists: thirteen kinds of crisis in hours, talks with the other side, a gauge of how much is known, cables that can be false. Missing: the source and confidence of each report, corrections, deception by the other side as an act, crises born of wars and movements.

**9. Evasion of sanctions (1.4).** `partly`; joined with the older requests for secondary sanctions, frozen reserves and sanctions evaded in cryptocurrency. Banned goods travel in fleets without insurance and through third states; the trail is visible in the statistics of trade, when a small neighbour suddenly buys what it never used; the player can hunt it, press the go-between, sanction him or look away. Reserves held abroad can be frozen, and other states draw their conclusions about where to keep theirs. It stands on routes, smuggling, mixes of reserves and recorded pairs of trade (1.3-34). Exists: smuggling round bans, a list of known evaders in the Council. Missing: the rest.

**10. Sea lanes and chokepoints (1.4).** `partly`; joined with three older requests: a blockade and a quarantine as orders of a state short of war that another navy can escort through or break, a delay that falls on every ship, and cables on the seabed. Ships insure or turn away, navies close and open straits, pirates arise where a poor coast meets dense traffic, pipelines and cables are cut by someone who can be named late or never, and freight carries it into prices. Exists: dangers on every route, war-risk premiums, detours, sabotage of lines, pirates, blockades inside a war. Missing: orders short of war, cables, prices that look ahead (1.3-37). Measured against the Red Sea of 2024, Somalia, the Baltic cables and pipelines, the Kerch bridge, the floods in Thailand and the earthquake in Japan of 2011.

**11. Reconstruction after a war (1.5).** `partly`. A peace is followed by guarantees that states sign and may break, peacekeepers with a mandate and a cost, refugees who return when homes, work and safety do, and a conference where donors promise money and later pay a part of it. It stands on damage by region, housing, refugees and the budget. Exists: damage and its repair, missions of peacekeepers, return of refugees. Missing: guarantees with a price, donors, a plan of rebuilding, what stolen aid does to it.

**12. Press conferences (1.5).** `partly`. Journalists of real papers in the world ask about what the month brought; the player answers in his own words; the answer is read into claims and promises that voters, partners and markets hold him to, and a false claim can be found out. Exists: an address to the nation with answers "as at a press conference", promises kept on record, journalists as persons. Missing: questions that follow from the news and from the paper's interest, the reaction of markets, the later reckoning. Without a model the questions are chosen from answers offered.

**13. Cabinet meetings (1.5).** `partly`. Before a large decision the ministers speak, each from his post, his party, his friends and his fear of blame; the player hears, overrules or gives way; what was said leaks by the one who has a reason, and a minister who lost too often resigns. It stands on persons, their interests, insiders and leaks. Exists: ministers' matters with reasons, resignations, leaks by motive, insiders. Missing: the meeting, the argument, memory of who was overruled on what.

**14. A budget day (1.5).** `partly`; joined with gap 3 of the audit, a market that can say no to a state. The budget is bargained line by line in the coalition and then in the legislature, each partner with lines it will not give up; the debt is sold at auctions with maturities, so old debt comes due and must be rolled over; agencies rate the state by a rule fitted to their record, and an auction can fail. Exists: the budget as a bill in December, the flow of who pays whom, the ledger of public debt. Missing: bargaining by line, maturities, auctions, ratings of states.

**15. Organised interests (1.5).** `partly`; joined with the older request for unions and chiefs of the public services as actors. Unions, employers, farmers, churches and owners of media are bodies with members, money, leaders and demands; they bargain, back parties, strike, block roads and settle; a government can listen, buy, divide or break them, and each is remembered. Exists: strikers as groups, blockades by farmers and hauliers, protests led by clergy, owners of media, lobbying by firms. Missing: the bodies, their members and funds, lasting agreements, a general strike.

**16. Health and age of leaders, succession, and illnesses known only to the services (1.5).** `partly`; the older request of 24.12.2026 is mostly met. Leaders age, fall ill, hand over for a time or die; heirs are groomed and rivals wait. Exists: all of that, testaments, acting heads, and an illness that the court hides. Missing: the service that learns of a foreign leader's illness, what a state does with that knowledge, the public that notices an absence, a head of state asked to prove health.

**17. A book of the player's tenure (1.5).** `partly`; joined with the final assessment of the reign. At the end, or at any time, the game writes the history of the rule from its log: chapters by period, the decisions and what followed, the persons who mattered, charts and maps, a judgement by historians of the world who disagree; to be read in the game and saved as a document. Exists: the chronicle, the yearbook, the end of a rule with a replay by ministers alone, charts saved as pictures. Missing: the text as a whole, its export, the choice of what mattered. Without a model it is written from templates.

## 5. Designs of work that is not finished

Each section opens with its status. What the text describes and the status does not name as missing is built.

### 5.1 Playability: explanations everywhere, a tutorial, guidance (approved on 24.12.2026)

**Status:** `partly` (1.3-2). Built: nested cards with parts, causes, trend and levers on every figure (points 1 and 2, checked by `client/dev/cards.gd` and `crates/ni-server/tests/cards.rs`), the desk and the inbox with what waits, the scale of the interface. Not built: the compendium (3), the tutorial (4), and of point 5 the summary of the turn, the preview of effects as one habit before every decision, and the delay of cards.

1. **Nested cards.** One shared mechanism: every number, term, person, party, law, region and button has an explanation topic. The card on hover says what the thing is, what it is now, what it is made of (components with causes), how it has moved, what it affects and what the player can do about it. Words inside a card are live too and open the next card; a card can be pinned (a moment without moving, or a key), Esc closes. "What can I do" leads to the right panel or action. Partial knowledge holds: about a foreign state the card shows only what intelligence knows.
2. **Server.** `world.explain` generalised to any topic and subject: value, components, trend, effects, levers. Every module exposes the breakdown of its own quantities. A coverage test: every number shown in a panel has a topic, components add up to the value, and texts exist in both languages.
3. **Compendium.** A searchable encyclopedia built from the same texts as the cards. Terms in the newspaper, the chronicle, events and descriptions of laws become links.
4. **Tutorial.** A guided first game, "The first hundred days" (Poland 2027), skippable at any moment. Chapters with goals detected from the state of the game, not from clicks in set places: the state of the country, the budget, a law, a conversation with a minister, a crisis, the end of a turn. The guide is the head of the chancellery, a real simulated person. First-time hints in every panel, with highlights.
5. **Guidance in a normal game.** A list of matters that need attention (bills waiting, a crisis, a hole in the budget, unused political capital, treaties about to expire); a summary of the turn that says what changed and why, with links to cards; a preview of effects before a decision is confirmed (whom it touches, what it costs, who will object); settings for the tooltip delay and the font scale.

Order: A — the core of the cards, the server contract and coverage of Cabinet, Economy and Finances; B — coverage of the other panels and the map; C — the compendium, the attention list, the turn summary and the preview of effects; D — the tutorial, last, when the cards work. Checks: the coverage test, screenshots of cards in both languages, a scripted run of the tutorial from start to end, a card opening in under 100 ms and no effect on the time of a turn.

### 5.2 Services of the state and everyday risk (asked for on 27.12.2026)

**Status:** `partly` (1.5-11, 1.5-12). Point 1, hospitals and emergency care, is built but for the insurers' market. Of point 2 the roads are built. Of point 3 the bodies of the state have posts, people, pay, skill and turnover, and laws are carried out at the pace of their capacity (`politics.rollouts`). The rest is below.

The owner's words: traffic accidents, moved by drinking, the state of the roads and the rules; beside the courts and the legislature an executive with all its services; beside public health the hospitals and the rescue services; each simulated in full, moving everything else and moved by it. Nothing is a rate set by hand: every service has a demand (calls, patients, cases) and a supply (people, equipment, stations) and its result comes out of the two.

**Accidents that are left.**
- Rail, air and sea accidents come as rare events from upkeep and traffic; accidents at work from the structure of industry and the labour inspectorate; accidents at home.
- Outcome: killed, injured and disabled by age and sex into demography, the hospitals, disability benefits, lost labour, wrecked vehicles as demand for repair and new cars, insurance premiums, mood. A large crash is an event in the news, and a run of them a matter for a committee.

**The executive: services with people in them.**
- Every service is staff, pay, equipment and stations set against its load: police (patrol, investigation, roads), fire and rescue, emergency medicine, border guard and customs, tax offices, the prison service, the inspectorates (sanitary, labour, building, trade), the civil service of the ministries, local government. Pay against the private sector decides vacancies and quality; vacancies decide response times, the share of crime solved, the tax gap, the queue at the border, the time a building permit takes.
- A law is carried out by a service: it takes effect at the pace and to the share that the service's capacity and honesty allow, and the card of a law says who implements it and how far it has come. A ban nobody is there to enforce stays on paper (this is what the meme programme needs, too).
- The services have interests: they strike or work to rule, their unions lobby, their chiefs are people who can be appointed, dismissed, bribed and heard by committees; a purge or a politicised service loses skill for years.
- Fires: risk from the housing stock, heating, drought and industry; outcome from the fire service's reach. The wildfire of the climate module reads the same service.
- Checked against: clear-up rates by police per head, tax gaps by size of administration, response times of fire and ambulance services by density, the police strikes of Boston 1919 and Brazil, the collapse of services in Venezuela.

**Pensions.** Contributions and benefits as an institution with its own books, separate retirement ages, the effect of ageing on it, and the choice between raising the age, the contribution or the subsidy, each with those who lose.

### 5.3 Strong services: covert action abroad with real results (asked for on 30.12.2026)

**Status:** `partly` (1.3-24). Built since: the audit of the kinds of operation (eef5d2b7); targets chosen by interest and means and not by a draw (697dd547); support for an armed movement abroad with money, arms, training and sanctuary (`conflict.back`), with patrons who are found and named; a coup from abroad that only plotters on the spot can carry (dae483b9); campaigns that last, with a budget a month (`people.campaigns`); three answers to an exposed operation (c03e8229) and a price in trust (42d2c9cc). On branch `services`: crews that limit how many attacks a state can run, and an author who counts the answers a victim is known to give; judged, three of five claims missed because every state is given the same share of output for its services, so China orders most attacks and Iran hardly any.

Missing: an opposition, protests or a union abroad as targets (order 3); prepared access and espionage by cyber means (4); the service as an institution built over years (5); of the defence, warning, turning an operation, protection of a named person or election, expulsions, a report of one's own service.

The owner's words: he wants to be able to have very strong services, for instance to play on separatist movements in Russia, cyberattacks, information campaigns, support for members of the opposition in other states, support for terrorist groups and so on, all of which can of course leak to the press; as many realistic possibilities as can be, with realistic results.

**What is missing.**

- **A movement in another state as a target.** To feed separatism in a region: money, organisers, arms and a sanctuary given to a movement that the simulation already grows from grievance (`ni-conflict`), so that support raises what the movement can do, not a number called unrest. The same door serves an armed group that uses terror, with its own price: the patron does not command it, it strikes whom it chooses, and its acts are traced back.
- **An opposition in another state.** Money, training and a voice for a party, a movement, a union, a newspaper or one person; protests that grow from real grievance and are only helped; meddling in an election (money, stories, the count), each with what the record says it moves.
- **Campaigns that last.** An information campaign as a standing effort with an audience, outlets and a cost a month, working through the narratives and the media that exist, weaker where the press is free and trusted and where the story has no ground.
- **Cyber beyond one strike.** Espionage that stays unseen, a prepared access that is spent once, theft, and disruption, with the defender's spending and the attacker's skill deciding, and attribution that takes time and is uncertain.
- **What follows.** Exposure at home (a committee, a minister's fall, the budget of the service), abroad (expulsions, sanctions, a broken treaty, an answer in kind), blowback (arms and fighters that turn up elsewhere), and deniability that costs effectiveness.
- **The service itself.** What it can do follows from its people, money, technology, stations abroad and the law that binds it, built over years; a strong service is an investment and a danger to its own government.

**Defence, and the others (added by the owner the same day).** He asked whether counterintelligence exists and wants the other states to run such actions against each other and against the player. Today a service has three levels (`foreign`, `counter`, `cyber`); `counter` and the policy `cyber_defense` lower the chance of a hostile operation, intercept it, trace it afterwards and watch persons, and a hunt for spies can be ordered. The states the game runs already choose among assassination, blackmail, cyberattack, disinformation, funding a party, sabotage, theft of cryptocurrency and support of a coup. Missing: a warning that something is being prepared and against whom; the choice between exposing an operation and quietly turning it; protection of a named person, party, plant or election; expulsions as an order; a report of the player's own service whose completeness follows from its level; and a count of who acts against whom, to see whether the choice follows interest. Every new kind of support is built together with its defence and with its use by the other states.

**Realistic results.** Every effect is set against a record before it is built, and the record's share of failures is part of the result: electoral interventions, backed coups and their rate of success, outside support in civil wars (the UCDP external support data, CC BY 4.0), cyber incidents between states, leaks and inquiries. A record whose licence does not allow shipping stays outside the repository as a yardstick. Nothing succeeds because the player paid; it succeeds because the conditions in the target were there.

**Order.** (1) An audit of the 23 kinds against the record: what each moves, how often it succeeds here, how often it is exposed. (2) Movements and armed groups as targets of support. (3) Opposition, protests and elections. (4) Standing campaigns and cyber. (5) Consequences and the service as an institution. (6) The same orders for the states the game runs, chosen by interest and not by a draw, so that the player is also a target.

### 5.4 Wars at home and real regions for one-region states (found on 30.12.2026)

**Status:** `partly` (1.3-23, 1.5-26). Step 1 and the tool of step 2 are on `main` (dbe851e5, cdcfae89, 09836f2d, 45776d5a). Sudan in six regions (step 3) waits on branch `regions`: its links by road and power were checked against free sources and still have to enter the data, and the steady rise seen after the cut has to be traced to the rule that counts regions. Steps 4 to 6 are open. On branch `homewar`: the size of a movement at its birth, how fighting kills, the sudden end of a movement.

**What was found.** A test claimed that a long war starves a large poor state. It passed only because a cut power line to Rwanda darkened all of DR Congo; the war in it is Congo's invasion of Rwanda, the front never enters Congo, and with the rebuilt start data nobody starves on one seed. The claim is withdrawn. Raised from the 2022 start, Sudan's war of April 2023 (100,000 fighters) is won by the rebels in its seventh month, kills about a tenth of the 11,710 the UCDP counts for 2023 and displaces under 1% of the people where the record has 13%.

**The audit of civil wars against the UCDP's record (20 years, two seeds).** Active conflicts a year 33 and 36 against 45; dead a year 22,500 and 31,800 against 69,000 (the game counts all sides and civilians, the record battle deaths only, so the gap is wider); the spread of dead by conflict and the largest conflict's share are close to the record, and so are the lengths; rebel victories are 11 of 105 against 13 of 277, every one of them in a one-region state; moves inside the state per dead 33 against 85; new conflicts stay small (3% reach a thousand dead within five years against 20%).

**The cause under most of it.** 144 of the 197 states are one region. In such a state a war, an occupation, hunger and flight apply to all its people at once: holding 0.4 of Sudan counts as holding its capital, nobody can flee to a quiet part, and no part can secede. The branch `homewar` mends what can be mended without regions (the victory rule, how fighting kills, what drives flight, how a new movement grows).

**Real regions, in steps that each leave the game running** (the full plan, with every file and line that assumes one region, is kept with the work notes and is to be copied here step by step as it is done):

1. Part the tier of a state from its number of regions in the tools and the validator, and hand money and people to regions by their people instead of to the first region (a fault today for the 53 states that have several). Worlds of the 144 unchanged month by month.
2. A tool that joins first-level units into regions from a list and fills people, output, languages and the chief town from free sources: Natural Earth (public domain) for borders, Kontur and WorldPop (CC BY 4.0) for people, DOSE and Kummu and others (CC BY 4.0) for output, Glottography (CC BY 4.0) for languages as a stand-in for peoples, UCDP events (CC BY 4.0) for where a movement fights. Proved on Poland, Iran and Ukraine, whose figures are known.
3. Sudan alone (six regions), with inner roads, terrain, climate, its movements, the five starts and the map; the war of April 2023 must leave the east quiet and move people there.
4. Syria and DR Congo; then measure the time of a month and the size of a save.
5. The rules that wait for regions: the capital as a place, the spread of a war, flight between regions, secession and autonomy; judged against events by region on unseen seeds.
6. Ethiopia, Nigeria, Pakistan, Myanmar, Yemen, Iraq, Afghanistan (57 regions in place of 10 with the first three); then the Sahel and the states with one fought-over corner (Karabakh, Abkhazia, Mindanao); then the large quiet states.

Not shipped, yardsticks only: Ethnic Power Relations (non-commercial licence). No free source was found for faith by region. Largest risks: the hand work on inner roads and on the four older starts, and the calibration of small regions with few firms. A save from before a split of regions cannot be read after it and needs a plain message.

Found while Sudan was cut: people who flee inside a state are shared over all safe regions without distance, and nobody goes home to a named region. It needs flows with an origin and an end.

### 5.5 Public debt as somebody's wealth (asked for on 29.12.2026)

**Status:** `partly` (1.3-38; branch `balances`, parked). The ledger closes to the last unit (every growth of debt has a name), but points 1 to 4 are not on `main`. Point 5 is in work as 1.2.0-2; the shares of buyers from the tables of central banks remain here.

**Sectoral balances.** The owner asked whether the game shows that public debt is the surplus of the private sector, and wants a simulation, not the parable of the household budget. The flows are in the ledger (a deficit is paid into private accounts; bonds go to banks, households, abroad or the central bank; each holder is paid interest), but nothing tests the identity, nothing shows it, bonds held by households are nobody's wealth, and the rule of the yield is made of numbers typed by hand (the premium on debt, the split of buyers, the thresholds of monetising and default). To build, in this order:
1. A test: every month the balances of the state, of the private sector at home and of the rest of the world sum to zero, and public debt net of cash equals what its holders hold. Where it does not close, the leak is the finding (first suspect: interest on reserves issued to banks with nobody's liability behind it).
2. The central bank as an account of its own: interest on reserves its expense, interest on the bonds it holds its income, profit remitted to the treasury, a loss shown on its books.
3. Bonds counted as wealth of the groups that hold them, so that a default hits named groups.
4. The view: three bars that sum to zero beside the waterfall of debt, the holders of the debt, and which groups are paid the interest.
5. The yield by who holds the debt and in which currency it is owed, from the record; shares of buyers from the tables of central banks and treasuries; thresholds from the record of defaults or marked as estimates in data. Claims written before runs, judged on seeds not looked at.
The identity is bookkeeping, not a verdict: a deficit at full capacity still brings inflation and a falling currency, and debt owed in another's currency is still dangerous. The game must show both.

### 5.6 The great audit of the economy (asked for on 26.12.2026)

**Status:** `partly` (1.3-36, 1.3-37, 1.5-16, 1.5-17, 1.5-18, 1.5-19, 1.5-20, 1.5-21, 1.5-22, E-1). The instrument exists (`records`, `docs/RECORDS.md`); its table on 31.12.2026: 16 lines pass, 30 fail. Repair 1 (bookkeeping) is done for public debt; repairs 2 to 7 are open or in part.

The owner's words: the game is to be a very exact simulation, so the economy has to be audited until it can reproduce the cases the lessons are about. A case reproduced on a wrong baseline is reproduced by accident. A line that passed may not start failing without a stated reason, and a lesson is built when its lines pass, never earlier. Four kinds of line:

1. **Episodes.** The thirteen trials of the lessons (`crates/ni-server/examples/trials`) and, each with a source for its numbers before it is added: Latvia 2008 to 2010 (a peg kept at the price of a fifth of output), Iceland 2008 (banks larger than the state), Ireland and Spain 2010 to 2012 (banks and the state pulling each other down), Thailand and Korea 1997 (lending from abroad that stops, debts in dollars), Russia 1998 and 2014, Turkey 2021 to 2023 (rates cut into inflation), Switzerland 2015 (a peg left upward), Japan after 1990 (falling prices, banks that do not lend), Venezuela 2014 to 2019 and Zimbabwe 2007 to 2008 (printing with price caps), the pandemic of 2020, the European gas price of 2022, the vote to leave the European Union in 2016, the Berlin rent cap of 2020, the Hungarian minimum wage of 2001 and 2002, Kansas after 2012 and Russia's flat tax of 2001, the Alaskan dividend and the Finnish trial of a basic income. Cases older than the oldest start are transplanted into a prepared world, as the lessons do.
2. **Single shocks**, in several states, against the ranges of the empirical literature (named in `data/SOURCES.md`): the policy rate one point higher for a year (output, prices, unemployment, the currency, house prices by quarter), public spending and taxes worth one per cent of GDP (the multiplier, in a slump and at full employment, with an own currency and without), oil dearer by half, the currency weaker by a fifth (pass-through to prices, exports), money handed to households, a fall of a fifth in house prices, a fifth of bank capital lost.
3. **Regularities of long runs of the whole world**, forty years on at least three seeds, against counts from history: banking crises, currency crises, sovereign defaults and hyperinflations per state-year (Laeven and Valencia; Reinhart and Rogoff; Hanke and Krus); recessions, their depth and length; how much more investment swings than consumption; unemployment against output (Okun) and prices against slack; inflation of states that target it; the drift of public debt; poor states catching up; the spread of unemployment and inflation across states beside World Bank data.
4. **Bookkeeping**, exact, every month: exports of the world equal its imports, current accounts sum to zero, every unit of money and every debt has an owner on the other side, public debt moves by the deficit and by revaluation only, banks' books balance, no good appears or vanishes outside production, use, stocks and losses on the way. Parts exist (`quiet_year_stays_near_data_and_books_balance`, `every_monetary_tool_keeps_the_books`); the audit lists what they do not cover.

**The order of repairs**, by what stands on what:

1. Bookkeeping holes found by line 4, because every other figure rests on them.
2. **The calm baseline**: inflation of targeting states far above target for a dozen years, deficits too deep and debt climbing everywhere, Japan's unemployment rising from 1.8% to 6.4% in an ordinary year, net migration rising everywhere in the first year, the collapse after year 45 of a hundred-year run, unemployment stuck above 15% in a handful of states, China. An episode is a difference from the baseline, so the baseline is repaired before the episodes are judged.
3. **Expectations in prices**: the price of a storable good answers to the expected balance and not to what is left in the tanks (gap 10, and the closed strait that does not move oil), wages and prices tied to past and expected inflation, flight from money without a ceiling (gap 1).
4. **Runs that feed on themselves**, one mechanism in three places: on a fixed rate (gap 2), on government bonds (gap 3) and on bank deposits (gap 4), with lending from abroad that stops at once and debts in foreign money on the books of firms, households and banks. The test `a_currency_board_is_left_only_when_the_state_is_bankrupt_too` asserts the opposite of Argentina's record and goes with it.
5. **Supply that binds**: output that does not rise by a tenth because money was handed out, a capped price that reaches the producer (gap 5) and a frozen rent that leaves people without flats, a spread of wages inside a skill group so that a floor binds (gap 7), labour that answers to the wage after tax and to income without work (gap 8, the basic income), time off worth something.
6. **Balance sheets from data**: household credit and mortgages for every start from the Bank for International Settlements (gap 6), so that a housing bust reaches the banks; firms' sizes and valuations.
7. **A start of 1989 or 1990** with state ownership, capped prices and unspent savings (gap 9), together with the stage of historical starts before 1992.

**What each case needs.** Each gap was traced on 26.12.2026 to the line where the path ends; the code has moved since, so the line is to be read again before work.

1. **Flight from money.** Printing 20% of GDP every month for a year should end in prices rising many times over. Households keep the new money: the wish to hold deposits falls only with expected inflation, slowly and by a bounded factor (`state.rs plans`: `keep`, `SLOW`), and expected inflation itself is anchored. Needed: a speed of spending that rises without a ceiling as money loses value, indexation of wages and prices that shortens from a year to a month, and a treasury that loses the value of its taxes between levy and payment.
2. **A run on a fixed rate.** The pieces exist and are too weak. A panic of depositors at its worst sends abroad 5% of a month's output and a threatened board at most 15% (`money.rs flows`: `fear`, `run`), the threat itself is damped by reserves and by a factor of 0.4 for boards, and a board breaks only below 0.4 months of imports (`money.rs settle`). Needed: a flight of deposits measured against deposits and paid out of reserves, lending from abroad that stops at once, and debts of firms and households in dollars, which grow when the rate breaks.
3. **A run on government bonds.** The yield follows debt smoothly (`state.rs finance`: `risk` rises by 0.022 per unit of extra debt to GDP), so 167% of GDP costs one point. Needed: a threshold beyond which fear feeds on itself, a state that cannot sell its bonds, and the euro states' banks falling with their bonds.
4. **A deposit guarantee that matters.** With the guarantee at nothing or at everything the crisis of 2008 looks almost the same. It does scale fear (`state.rs`, `1.2 - guarantee`), but the loss of all bank capital makes fear of at most a third, lending follows capital far more than panic, and no deposit leaves a bank. Needed: uninsured depositors who take their money out, so that a bank with capital can fall too.
5. **Caps that empty shelves.** The cap is applied to the price in the shop only (`week.rs`, `rules.cap`). The price the producer gets (`x.pd`) is not capped, the margin it squeezes weighs 0.06 in the plan of a plant (`firms.rs`), and the black market opens only when less than 97% of demand is met (`shadow.rs`), which was reached only with money printed on top of the caps (up to 5% of demand unmet). Needed: the loss of a capped price has to reach the producer, who then cuts output and imports.
6. **A housing bust that reaches banks.** Mortgages are far too small in the world of 2000 (Spain 3% of GDP, the United States 14%). Household debt from data exists for the start of 2008 only (`tools/era_tables.py`); elsewhere it is a share of a stock of loans that is itself what is left of money after bonds and reserves (`init.rs`). Bank capital therefore does not notice a fall in house prices, and construction sheds a tenth of the jobs it did in Spain. Needed: household credit by country from data for every start (the Bank for International Settlements publishes it), and losses in proportion.
7. **A wage floor that binds.** The minimum wage enters only as a push on the relative wage of the least skilled above 45% of the average (`state.rs`, `floor`) and as a small weight in undeclared work (`shadow.rs`). Needed: a spread of wages inside each skill group, so that a floor lifts somebody, costs their employer something and prices some of them out.
8. **People who answer to tax rates.** The supply of labour looks at the wage before tax (`state.rs labor`, `pull`), and undeclared work grows by 0.6 of the rise of the average burden, so revenue has no peak at any rate up to the legal maximum. Needed: hours and participation that follow the wage after tax at the margin, and declared high incomes that shrink when the top rate rises.
9. **A start of 1990.** With the set-up made by god powers the freed prices jump by a sixth instead of tenfold, because there is little unspent money to chase goods, and afterwards the model slides into falling prices where Poland had 44% to 70% a year. Needed: a start of the game in 1989 or 1990 with state ownership, capped prices and savings that found nothing to buy, wages tied to past prices, and privatisation as a decision of the player rather than a god power.
10. **An oil price that jumps.** The price of a raw material moves with the stocks that are left, by a few percent a week (`week.rs`, `tight` with a weight of 0.035), so the market notices the lost supply only when tanks run low, a year later. Needed: a price that reacts to the expected balance at once, demand that hardly bends in the first year, and energy costs that reach other prices within months.

State on 31.12.2026: gap 1 is mended for currencies and not for the speed of spending; gap 7 is mended in the mechanism (07591f86) and not shown in inequality (E-5); gaps 2, 3, 5, 8, 9 and 10 still fail in the table of records; for gap 4 the rescue of banks works and the guarantee still does little; for gap 6 the wave of prices is right and the bust too weak.

**Read in the core on 26.12.2026,** each a prediction to be checked by the instrument:

- **Expected inflation is written into prices and wages twice.** Every producer price moves each week by expected inflation plus a correction towards cost (`week.rs`, `step = drift + gap * ...`), and every wage grows by expected inflation plus the rest (`state.rs wages_and_growth`). Expectations in turn follow seen inflation with an anchor of 0.9 when inflation is below target and of `0.6 * independence + 0.1` when it is above. The fixed point is the target, but the anchor is lopsided: a push upward is kept, a push downward is pulled back. This predicted inflation above target in calm years. The measurement below did not show it on seed 1: the median state stays between 1.2% and 4.1%. The older finding (Japan 6.7% a year) was on older code and is neither confirmed nor refuted on other seeds.
- **The central bank answers too weakly to inflation.** The rate is neutral plus expected inflation plus at most 0.7 of a gap that is itself half made of expectations (`money.rs exchange`, `raw`), less up to 45% of any rise for a bank that is not independent, reached at 10% to 30% of the distance a month. The slow correction (`lesson`) is capped at about 2.5 points. Against seen inflation the real rate rises by roughly a tenth of a point per point of inflation, where the rule of thumb of the literature is a half. To be measured as a single shock.
- **Hyperinflation is ruled out by ceilings.** Expected inflation is clamped at 500% a year (`x.expected.clamp(-0.03, 5.0)`), wages at +49% a month, the wage rule reads inflation capped at 500%, and what households wish to hold falls to no less than 13.5% of normal (`plans`, `keep`). Poland in 1990 and every hyperinflation of the record lie beyond these. The event called "hyperinflation" fires at 40% a year, which the sources call an inflation crisis; the counts of long runs have been compared under the wrong name.
- **A state can always finance itself.** What the market does not buy of a month's need is issued anyway and put on the books of the banks and the central bank (`state.rs finance`, `left`), for members of a currency union too. Default comes only when interest reaches 42% to 70% of revenue. There is no maturity of debt: the average yield moves by one eightieth of the distance a month, so there is nothing to roll over and nothing that fails to roll. Greece in 2010 paid about a sixth of revenue in interest (from memory, unchecked). This is gap 3 seen from the other side: the missing thing is not a steeper curve but a market that can say no.
- **One bank per state.** Depositors have nowhere to run except abroad; panic lowers lending only (`finance`, `fear`, `credit`). Cash outside banks does not exist as a holding. Gap 4 needs either cash or several banks.
- **Labour reads the wage before tax** and ignores income without work (`labor`, `pull`); property and wealth taxes are levied on fixed shares of GDP by class and not on what anyone owns (`households`).

**The calm baseline, measured on 26.12.2026** (one seed, twelve years, sixteen large states, beside World Bank series). Unemployment moves two to three times too fast and follows growth too closely, because a plant needs people in exact proportion to the week's output and sheds the surplus within a year, with no cut in hours on the way down and nobody whose work does not follow output. Growth, inflation, the policy rate and jobs go round with a period of 42 to 45 months with no shock. One link weakened at a time shows that the central bank sets the period and keeps a state's loops in step, the labour side carries part of the amplitude, the answer of prices to the gap damps, and the oscillator itself is on the real side (capacity and investment, stocks, plans of households) and still to be found the same way. The missing mechanisms are hours per worker, staff kept through a bad year, and the oscillator.

**Rules.** Nothing is tuned by eye and no outcome is set: a constant is derived from data or from a named estimate, and where a choice was made, the report says so. Each repair stands alone with the table of records before and after and a comparison of forty years on two seeds beside the old code.

### 5.7 What-if scenarios and a walking launcher (asked for on 29.12.2026)

**Status:** `open` (1.5-28). Waits for North Korea as a full state (1.3-25). The name is the owner's to choose.

**What-if scenarios as overlays.** A what-if is a small file laid over an existing start that changes a few facts, instead of a whole new start. Invented numbers carry a mark of their own, `fiction`, so the census never counts them among estimates; where physics bounds them (mass, power, speed over ground, muzzle energy) the bound is stated.

**The walking launcher.** A platform that walks over any ground and fires a warhead from an electromagnetic gun, with no flame of a rocket. Two consequences, each with a home in systems that exist: it cannot be found and destroyed by a first strike, so it is a sure second strike; and its launch is not seen by early warning, so the other side loses its time to answer. In the technology tree a branch of four fields, three of them real lines of research (heavy legged machines, power of high density, electromagnetic guns) and the fourth their integration. The name and the world of the game that made the idea famous are not used; the scenario and the machine get names of their own (working title "The Walker").

**The scenario of January 2027.** North Korea has one that works. At the start the world does not know: the services hold wrong estimates, and the disclosure is an event the player can hasten, delay or bluff. Playable as North Korea (aid and relief from sanctions in exchange for restraint, on an economy that barely carries the programme), South Korea, the United States, Japan or China. It uses what is being built: threats and their defiance, leaders' answers to ultimatums, rivals' arms races, sanctions, the sale of the technology through the shadow economy. Placed after the rebuild of the start data from free sources.

### 5.8 The economy of war (asked for on 26.12.2026)

**Status:** `partly` (1.5-23). A war must cost, and the cost is simulated, not set. Built: the forces order what they use and lose from `data/military/needs.json`, armies renew worn gear in peace, orders and factories bind, a war economy by law, aid and loans, dead and disabled by region and age, conscripts out of the labour force, a budget that comes down after the peace. Missing: the share of a defence budget that no class of need explains (bought as before and named "unattributed"), ammunition and explosives as goods of their own, the ports and cargo of an enemy lost or rerouted, reserves and firms seized between enemies, an exchange that prices a war by who gains and who loses (`not checked` how far it does), and the test of the round: the families `baltic` and Taiwan again (W-1).

1. **The forces order what they use and lose.** Each month the forces state their need in real units, from what happened: ammunition fired by kind, fuel burnt by the units that moved and flew, vehicles, aircraft, ships and drones lost or worn, spare parts, food and kit per man under arms, medical care for the wounded, and the restocking of what the staff holds as a reserve. That need, not a share of the budget, is the order placed on the market; in peace it is training, wear and the reserve, which must come out near what states spend today (the check that nothing was set: peacetime budgets by state against the record without touching `spend_military`).
2. **Goods and industries that are missing.** Ammunition (shells and rockets) apart from small arms; explosives and propellants as their input, made from basic chemicals and so competing with fertiliser for natural gas, and from cotton fibre; missiles apart from other advanced weapons if the data allows a separate capacity; uniforms and rations ride on clothing and processed food. Capacities by state from data (production of 155 mm and 152 mm shells before and after 2022, missile output), recorded in `data/SOURCES.md`.
3. **Supply that binds.** Arms plants have a capacity and take time and investment to widen; orders beyond it queue and raise the price, as drones already do. A state can convert civilian plants by law (a war economy: at a cost to civilian supply), buy abroad, or be given: aid and loans from allies come out of their stocks and their plants and are counted against them. What cannot be bought is not delivered, and the front fights with what arrived: the ration of shells and fuel already lowers what a unit can do.
4. **Who pays and how.** The war bill is what was bought at the prices of the month plus the pay of those under arms, pensions for the dead and care for the wounded. The government decides how much of the staff's request to fund from what is at stake for it (survival, the war's aim, the purse), and finances the rest of the budget as it does today: taxes, debt at the yield the market asks, the central bank, cuts elsewhere, help from abroad. Each has the consequence the economy already gives it; the audit's repairs to interest and expectations apply here too.
5. **Trade, ports and energy.** States at war with each other stop trading and seize or freeze what the other holds with them (reserves, firms), by the border orders and sanctions that exist. A side that commands a sea closes the enemy's ports on it, and the cargo that left through them (Russia's oil through the Baltic and the Black Sea) is lost to the world or rerouted at a price, through the lanes of economy round 3; ships near the fighting pay for the risk. The price of oil and gas then follows from supply and demand, not from a wartime mark-up.
6. **The exchange prices the war by who gains and who loses.** A firm's value follows its expected earnings: orders for arms makers, lost markets and plants for the exposed, dearer money for the indebted, and a premium for risk that depends on how near the firm's state is to the war and how much it trades with those in it. One fear for the whole world is removed.

## 6. The record: what is done

One line for a subject; the commit is one place to begin reading, not the whole of the work.

### Releases

| Release | Date | What it brought |
|---|---|---|
| builds before 54 | 24 to 29.12.2026 | the first version of every system; batches one to eight |
| Build 54 (ninth batch, c03ec5e1) | 30.12.2026 | the night look on every page, statistics, the new cast, schools that close in an epidemic, numbers of three crates out of the code |
| Beta v1.0.0 = Build 55 (tenth batch, 54b419da) | 31.12.2026 | the only look, threats that can be misjudged and defied, covert orders chosen by interest, starts rebuilt from free sources; passed the quick set only, a crash after a state ends was mended in a8cf3e91 |
| Beta v1.1.0 = Build 58 (eleventh batch, 9eb3fec3) | 1.01.2027 | 183 commits: the mends of the reading of the world before the playtest, treaties with talks and ratification, coalition talks that end, names from each state's own pool, vaccines, refugees who cost |
| Beta v1.2.0 = Build 60 (batch of 1.2, 1c6908b2) | 1.01.2027 | 130 commits: the player rules the state through every change of government, coalition talks led by the player, influence on elections with a campaign and an election night, a "why" for twelve figures, the wall of charts, refugees from the first day, gas and energy by the record, the war in Ukraine from its recorded fifth year, the Union's deficit procedure; quick set only, full set not run |
| Beta v1.3.0 = Build 61 (batch of 1.3, 3a50766d) | 2.01.2027 | 107 commits: the first game explained (summary of the turn, preview of effects, first tasks, compendium), "what this law changed", joined news, public debt as somebody's wealth with books by sector, strong services (kept accesses, sources in institutions, stations, oversight, early warning, counterintelligence), trade between the states the customs record names, a front at a tenth of its pace and regions worn by fire, allies' money by payer, owners of firms and the fiscal aim, five mends of links between systems. Quick set 477 passed, 0 failed; the reds of the slow set are in 1.3-58 and 1.3.1-8. |

Batches one to seven (28 and 29.12.2026) brought, in this order: laws, talks and press with a real model, wide screens; the exchange mended and boards of companies; justice, people by year of birth, the public ledger; governments that fall, clubs of chambers; hospitals; the bodies of the state, war at home, roads, towns, persons who decide; the first pages of the night look. The eighth (29.12.2026) brought the mend of currencies, trials, vetoes and decrees, the budget as a flow, the record of all games.

### The world and its start

- 197 states, 641 regions, 101 goods; starts of 2000, 2008, 2014, 2022 and 2027 (`data/scenarios`), rebuilt from sources free for commercial use (ba7d6a37 for defence, 88bd5452 for debt, budgets, tax and interest).
- Every data file has a line of its source, kept by `tools/sources_check.py`; marks of numbers and their count, `tools/census.py`.
- People by year of birth, births, deaths by cause, kin and migration (88863229); towns and farmers of each start's own year (1ad1081e).
- Territory: states founded, joined, split and ceded, referendums on territory; borders, transit, pipelines and airspace with their own regimes (`ni-nations/src/territory`, `borders`).
- Terrain, cities, traffic, networks and a war layer on the map (`client/map`).
- Tables cached for the whole process mended, so that a second game in one session has its own data (80cdc037).

### Economy

- Plants, supply chains, stocks, prices by week, trade over a network with capacity, lanes with danger, premiums and detours, chips as three goods, damage and repair of lines (`economy.routes`).
- Monetary policy as asked on 23.12.2026: regimes of the exchange rate, a governor with views, interventions, purchases, reserve requirement, controls, freeze, redenomination, digital currency, swap lines, loans with conditions, a mix of reserves (`ni-economy/src/bank.rs`, `money.rs`); currencies that fall as fast as prices rise, and controls that work (95fa9197).
- Housing with prices, rents, building, mortgages, repossessions and the tools of the state (`economy.housing`).
- The public ledger: the growth of debt is the deficit plus named terms every month (d277fc75, 18bdf867).
- Work on one's own account, a binding minimum wage (07591f86); upkeep of public works (64acb412); fuel at home with a price of its own (698fb04c); answers to foreign barriers (b963d1f1).
- A wealth tax with a threshold and visible revenue; a tax on few felt by few (f0635cdd).
- The shadow economy, cryptocurrencies, a black market for every good.
- The exchange as a main system: holders, order books, valuations, listings, takeovers, booms and crashes, regulation, the state as actor (`ni-market`); its faults of one-off sales and empty markets mended.
- The records of thirteen cases as an instrument (`docs/RECORDS.md`); five lessons with an engine (`docs/LESSONS.md`).
- The bound for Brazil's start, loosened for a time, is back at 0.9 points (3155b8ae).

### War, diplomacy, services

- Land war with formations, commanders, supply, fronts and terrain; air, navy, strategic strikes, nuclear weapons and the ladder; the tactical view (`ni-military`, `military.*` in `docs/PROTOCOL.md`).
- Orders for arms with designs, licences, offsets and embargoes (`economy.arms_order`); plans of forces over years; garrisons that stay in place (54b419da); worn gear renewed (adf67388); spending that follows danger (301282a2).
- War reaches home: dead, disabled, conscripts out of the labour force, approval (bc73ed84); the will to fight and the aims of a war (1a2cfe6e, 2207bcb5).
- Coalitions in which each member decides on peace; treaties that call allies by their text (50fa1f7f).
- Threats that can be misjudged, defied and shown (e42a631a), leaders who answer ultimatums and calls to war.
- International organisations: Council with vetoes, Assembly, Fund, trade body, court, nuclear agency, missions (`ni-nations/src/orgs`).
- Armed movements, civil wars, mercenaries, pirates, patrons of rebels, militias, amnesties and offers (`ni-conflict`).
- Covert operations with insiders, interception, exposure and leaks; information campaigns and narratives (`people.narratives`, `people.campaigns`).
- Taiwan as a full state in every start and a family of scenarios that name the real cause.

### Politics, persons, society

- Institutions and building blocks of law; laws in plain words, 188 ideas and 594 further texts as benchmarks, honest marks of symbolic parts; the pace at which a law takes effect (`politics.rollouts`).
- President, constitutional court, second chamber, regions with power (`ni-politics/src/powers`).
- Governments that fall, minority cabinets with support from outside, talks that can fail (cd204892, fd1bb22b, 3130aa86), a player in opposition who can return; succession and health of rulers (`politics.succession`).
- The programmes of four parties and the meme playable in full (`crates/ni-server/src/programme.rs`).
- A state that runs itself: ministers with skills and instructions, committees, inquiries, one inbox, petitions (`cabinet.*`); the crisis room with thirteen kinds (`crisis.*`).
- Persons with fortunes, interests, purchases that do something, bribes, families, secrets; versions of a secret told to each insider; leaks by motive (`people.*`).
- Leaders present on the first day (f352f5f9), offices filled in the month they fall vacant (0664d6a1), promises that were already law gone (8436534e), affairs weighed before an appointment (694513ff).
- The state as bodies: corruption, effectiveness, tenders, staff (b70b5e4a, be80801b).
- Hospitals with beds, staff and queues (d5134bf4); deaths on the roads (0811b16e); prisons, courts, amnesties, possession of a drug apart from trade (d3679edd); diseases as particular pathogens, lockdowns and vaccines (68299471, f633d6ce); schools that close (1aa1bce6); students who are fed (8d3d4adf).
- Weather, disasters, levees, insurance, appeals for aid (`ni-climate`); religion, generations, refugees (`ni-society`); technology with breakthroughs, theft and megaprojects by rules in data (`ni-tech`, d1ef0cc8).

### Models

- Any provider by key or address, several at once, a limit of spending, a local model; five kinds of text and talk with facts named.
- Decisions of states, ministers, central banks, boards, clubs of chambers and persons through a model, with the rules as fallback, a record of who decided, questions paced by importance (`ni-server/src/minds`); tested with a scripted stand-in and with a small real model.

### Client, scenarios, observing

- The night look as the only look (90e2fdc1), portraits and round signs of a cast of 1,140 (473896c5), wide screens, sound and music that follow the state of the country.
- The record of all games (6b3d3e66), the office with any figure over time (5d40cc5e), before and after (d1325592), "test it" (1e26a91a, afe93d2a), the yearbook (bbc6358a), the end of a rule with its replay (338e437f), tenths of incomes (87b980ff), flows on the map (c46a83e8), the web of leaks (e565abaa), regions by months (661cccc4), charts as CSV and PNG (61a785fb), the budget as a flow (e91b6293).
- The newspaper with world news and names that explain themselves.
- Observer, editor and god mode with experiments, forks and repeated runs (`ni-god`, `ni-server/src/lab.rs`).
- The scenario engine, editor, sharing, drafts from a question, a library of some forty.
- README as an invitation, in two languages (ec8318ed), `docs/MANUAL.md`.

### How the work is done

- Tests in tiers (`docs/AGENTS.md`), installers from the branch `tested` after a full set, commit messages by convention with the history of `main` rewritten to it on 29.12.2026.

**Withdrawn, not to be quoted:** the claim that an arms race moves budgets as first measured; the results on labour that rest on seeds where one fails; that a long war starves a large poor state; that an oil shock costs jobs as in 1973; that staking all on one technology closes a gap within a year; agreement of a model with the rules on foreign bills before the units were mended; most figures of 29.12.2026, which come from one seed.
