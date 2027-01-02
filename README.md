[Polski](README.pl.md) · **English**

# National Interest

**Run a state in the real world, and find out what your ideas actually do.**

![Europe in 2027 seen from Warsaw: the map, the desk with the matters that wait for you, and the end of the turn](docs/screenshots/night/hero.jpg)

National Interest is a turn-based grand strategy game. You take one of 59 fully simulated countries in January 2027, or in 2000, 2008, 2014 or 2022, and you govern it: its budget and its central bank, its laws and coalitions, its secret services, its alliances and its wars. The map and the starting point are built from real data. The people, firms and parties are invented, and every one of them wants something.

There is no tech tree to climb and no victory screen to reach. There is a country, a world that answers back, and a card behind every number that tells you why.

**[Download for Windows](https://github.com/kkreczko/national-interest/releases/latest)** · **Linux:** `curl -fsSL https://github.com/kkreczko/national-interest/releases/latest/download/install-linux.sh | sh` · free for noncommercial use · Polish and English

## Write a law in your own words

![A law read by the game: what it changes, the votes it lacks in both chambers, what the president will do and which parties are for it](docs/screenshots/night/law.jpg)

Type "abolish social insurance contributions", "ban alcohol" or "nationalise the developers". The game turns the sentence into changes it can simulate, tells you before the vote which parts will bite and which are only symbolic, who gains and who loses, and how the chamber is likely to split. Then the bill has to get through a committee, both chambers, the president and the constitutional court. You can paste a whole party programme and watch it become bills; the programmes of five real Polish parties ship with the game, including an internet meme taken dead seriously.

How it works: [laws and programmes in the manual](docs/MANUAL.md#law-and-power) · [what a law can change](docs/SPEC.md) · [the library of programmes](docs/DATA.md)

## Everyone in power is a person

![A talk with the leader of the opposition, who names his price](docs/screenshots/night/talk.jpg)

Ministers, deputies, judges, generals, executives and journalists have views, skills, loyalties, money and secrets, and they act on them. A tax audit that hurts a large firm turns the deputy who depends on it against you. A secret leaks because somebody who knew had a motive and a journalist, and if only one person knew, you know who it was. You can talk to any of them, appoint them, buy them, watch them or lose them.

![Six of the people of the game: the portrait you meet in a talk, and beneath it the sign that stands for the same person in lists, in the colour of their party](docs/screenshots/night/faces.jpg)

Every person has a face of their own, shaped after measured human proportions and rendered with their age, their region and their clothes: a portrait where you meet them, and a sign in the colour of their party wherever they are one of many.

How it works: [people, secrets and the press](docs/MANUAL.md#people-secrets-and-the-press) · [what the server knows about a person](docs/PROTOCOL.md)

## The state runs itself until you say otherwise

![A matter on the desk: the choices side by side, with what each costs and what it changes](docs/screenshots/night/matter.jpg)

Government is split into thirteen fields, each held by a minister who is a simulated person. For every field you choose: mine, ask me, or run it. Whatever you set with your own hand is pinned, and ministers plan around it; one who thinks you are wrong can warn you, resign, or talk to the press. The matters that need you arrive on the desk with a deadline, the reason they came to you, and the choices laid out with their prices.

How it works: [who runs what](docs/MANUAL.md#the-state-runs-itself-and-you-are-in-command) · [the cabinet and the inbox](docs/PROTOCOL.md)

## A reason for every figure

![A figure opened beside its page: what it is made of, what moved it, what it affects and what you can do](docs/screenshots/night/why.jpg)

Rest the pointer on a number, a term, a person or an action. A card says what it is, which parts it is made of, what moved it this year, what it moves in turn, and which levers you hold, as buttons that take you there. Words inside a card open further cards, so a deficit leads to pensions and pensions to the retirement age without leaving the screen. For other states the card shows what your services know: a figure, an estimate with its range, or nothing.

How it works: [explanation cards](docs/CLIENT.md#explanation-cards)

## An economy that pushes back

![The trading floor: the index with what moved it, and who owns the shares, one coin for every hundredth](docs/screenshots/night/exchange.jpg)

Households, firms, banks and governments buy, sell, borrow and go bankrupt on markets for about 80 goods. Prices, interest rates, exchange rates and migration follow from what they do, so they correct what you break: cheap loans enlarge the housing market and then its prices; dearer oil raises the cost of carrying everything else. Money only moves between accounts, and what one side pays another receives. Every state with a stock exchange has one with named holders, an order book, funds, crashes that spread and insider trading that can be traced.

How it works: [the rules of the simulation](docs/SPEC.md) · [the exchange](docs/MANUAL.md#the-exchange) · [where every number comes from](docs/DATA.md)

## Follow a good to the shop shelf

![The chain of natural gas in Poland: where it comes from and by which pipeline or port, what is made of it three links on, and what people pay in the end](docs/screenshots/night/chain.jpg)

Every good has a page that shows where it comes from and where it goes: what it is made of, which states send it and by which pipeline, port or crossing, who makes it at home, who uses it, and what is made of it several links on, down to what households pay. Gas that gets dearer reaches fertilisers, then cereals, then food and inflation, and every link says what part of its cost hangs on the one before. Nothing in the drawing is written by hand: it is read from the recipes of the industries and the flows of the month.

![The map layer of one good: natural gas, who makes it and the routes it travels, with your own trade in green and red over the trade of other states](docs/screenshots/night/goods_map.jpg)

The same good can be laid over the map: where it is made, the routes it travels between states, and who depends on whom. Beside the explanation of any figure stands what that figure moved in turn, with the amounts, and the page of a turn begins with the chains that moved in it.

How it works: [goods, chains and what moves what](docs/CLIENT.md#goods-chains-and-what-moves-what)

## A society that is counted, not scored

![Prisons: who sits, for what, for how long, and who comes back](docs/screenshots/night/people.jpg)

Births, deaths and migration by age. What people die of and why, with hospitals that have beds, doctors and waiting lists. Prisons that fill and empty. Roads that kill, by drink, by speed and by the state of the road. Social groups with interests of their own, faiths and generations that shift slowly, stories that spread through them and across borders. A pandemic is a particular pathogen that has to be recognised, sequenced, tested for and vaccinated against, faster when states share and slower when they hoard.

How it works: [society and public health](docs/MANUAL.md#society-and-public-health) · [the data of society](docs/DATA.md)

## War on a front, and war inside states

![A battle you command: seven selected units waiting for their axis of attack](docs/screenshots/night/battle.jpg)

Formations, supply, terrain and weather decide battles; you can command one yourself or leave it to your generals. Armies have to be paid for, equipped and replaced, and a long war empties treasuries and factories before it empties barracks. Insurgents, separatists, militias and cartels are movements with a cause, a leader, money and ground they hold, and they arise where people are shut out of power, not from a table of dice. The world starts with the wars of its year under way: about fifty-five of them, as in life.

How it works: [war](docs/MANUAL.md#war) · [army and war in the protocol](docs/PROTOCOL.md)

## Five starting years, thirty-four what-ifs

![The start of a game: the year, the country, or a scenario](docs/screenshots/night/start.jpg)

Start before the dot-com crash, on the eve of the financial crisis, in the Maidan winter, with Russian troops gathering on Ukraine's border, or today. Or start from a changed world: Taiwan under quarantine, America gone home, the fall of the dollar, a year without a summer. Scenarios are made in an editor, shared as a short code, or drafted by a language model from a question in your own words; the model sets the conditions and never the outcome.

How it works: [historical starts](docs/MANUAL.md#historical-starts) · [scenarios](docs/MANUAL.md#scenarios) · [the scenario format](docs/DATA.md)

## Learn economics by running the experiment

![A lesson: a tariff on appliances, the months without it, and the prices of washing machines in 2018 laid over them](docs/screenshots/night/lesson.jpg)

Short lessons played inside the simulation: print money, stop an inflation with a rate of 19 per cent, defend an exchange rate that cannot be defended, let the banks fall or save them, put a tariff on washing machines. After your decision the same months are replayed without it and with the other choices, and the historical record is laid over the lines with its source named. In observer games you can go further: more than sixty interventions, from a drought to a coup, enter the world where the real thing would, and the same world can be run many times with and without them and compared.

![Playing god: a drought painted over Spain and Portugal, with a preview of what it hits](docs/screenshots/night/god.jpg)

How it works: [lessons](docs/LESSONS.md) · [playing god and experiments](docs/MANUAL.md#playing-god)

## Language models, on your terms

The game works without one. With one (Anthropic, OpenAI, DeepSeek, anything that speaks the OpenAI protocol, or a model on your own computer) you get conversations in your own words, a better reading of laws, a press that writes about what really happened, and, if you switch it on, other governments, your own ministers, central banks and company boards that decide for themselves. A model never invents a move: it picks from what the rules allow and gives its reason, and a list shows every such decision beside what the rules would have done. You see what a month will cost before you agree to it.

How it works: [language models in the manual](docs/MANUAL.md#language-models) · [models in decisions](docs/PROTOCOL.md)

## Made for a wide desk

The interface is laid out for anything from a laptop to a 32:9 monitor: on a wide screen the explanation of a figure docks beside its page and the map keeps the room that is left. The size of the interface is a setting with three steps. The music is generated, follows the state of your country, and can be replaced with your own.

## How much of it is true

The aim is a simulation, not a set of numbers multiplied by coefficients, and the project keeps score against itself:

- **History is the yardstick.** Frequencies of wars, coups, fallen governments, defaults and recessions are meant to come out of mechanisms and are measured on long runs of the whole world against the record. [docs/RECORDS.md](docs/RECORDS.md) holds historical cases with verdicts.
- **Every number has a mark.** A figure in the data is read from a source, taken second-hand, fitted, physical, or an estimate, and says which. [docs/DATA.md](docs/DATA.md) explains the marks; [data/SOURCES.md](data/SOURCES.md) names every source and its licence.
- **Claims are tested against a placebo.** An effect counts when it has the same sign on every seed and stands well clear of what a harmless law does to the same world.
- **Misses are written down.** [docs/PLAN.md](docs/PLAN.md) lists what each part still gets wrong. Today the largest are slumps that feed themselves over decades, the historical starts, and supply chains.

## Install

Every build that has passed the full set of tests is published on the [releases page](https://github.com/kkreczko/national-interest/releases/latest).

**Windows.** Download `NationalInterest-Setup.exe` and run it. It installs for the current user without administrator rights. The installer is not signed, so Windows may warn the first time: choose "More info", then "Run anyway".

**Linux.**

```sh
curl -fsSL https://github.com/kkreczko/national-interest/releases/latest/download/install-linux.sh | sh
```

It installs into `~/.local/share/national-interest` and adds the game to the applications menu; the same script with `--uninstall` removes it. The game updates itself between sessions and never in the middle of one: [docs/RELEASES.md](docs/RELEASES.md).

## State of the project

Under construction, and playable. The new portraits arrive with the coming builds. A save made in one build may not load in a later one.

## Read on

- **[The manual](docs/MANUAL.md)**: a first game, every panel, how the world works, scenarios, lessons, sound, language models.
- **[The rules of the simulation](docs/SPEC.md)**, **[the data](docs/DATA.md)** and **[the protocol between the server and the client](docs/PROTOCOL.md)**.
- **[The client](docs/CLIENT.md)**: cards, wide screens, portraits, the looks.

## For developers

A Rust simulation server (`crates/`), a Godot 4.6 client (`client/`), data in `data/`. You need Rust, Godot 4.6 as `tools/bin/godot` and [Git LFS](https://git-lfs.com):

```sh
tools/build.sh build --release -p ni-server
tools/bin/godot --path client --import
tools/bin/godot --path client
```

The layout of the crates, the tests and the packaging are in [the manual](docs/MANUAL.md#for-developers). Everything on the programming side is in English, there are no comments in the code, and explanations live in `docs/`.

## Licence

Free for any noncommercial use: play it, study it, change it and share it, with your changes too, as long as nobody makes money on it. Commercial use needs a separate agreement with the author, Konrad Kreczko (konradkreczko@gmail.com). The full terms are the [PolyForm Noncommercial License 1.0.0](LICENSE.md). The engine, the fonts and the source data keep their own licences: see `tools/installer/NOTICE.txt` and [data/SOURCES.md](data/SOURCES.md).
