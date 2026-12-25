# National Interest

A turn-based grand strategy about running a state in the real world. You start in January 2027 or in one of the historical starts (2000, 2008, 2014, 2022) and lead one of several dozen countries: its economy, laws, coalitions, secret services, diplomacy and wars. People, firms and parties are invented; the map and the starting point are built from real data.

The game is played in Polish or English; the language can be switched in the settings at any time.

![The map of Europe in January 2027, seen from Warsaw](docs/screenshots/map.jpg)

## Screenshots

| | |
|---|---|
| ![Cabinet](docs/screenshots/cabinet.jpg) The cabinet: every office is held by a simulated person with a party, competence and loyalty. | ![Parliament](docs/screenshots/parliament.jpg) Parliament and the parties, each with its voters and its place on four axes. |
| ![Diplomacy](docs/screenshots/diplomacy.jpg) Relations, treaties and threats, with the war in Ukraine on the map behind. | ![Battle](docs/screenshots/battle.jpg) A battle you command with orders: axis of attack, reserves, artillery. |
| ![Crisis staff](docs/screenshots/crisis.jpg) The crisis staff: hours on the clock, advisers who disagree, options with uncertain odds. | ![Newspaper](docs/screenshots/newspaper.jpg) The press after a turn, written from what really happened in the simulation. |
| ![Society](docs/screenshots/society.jpg) Faiths, public health and generations, next to opinion and social groups. | ![Map layer](docs/screenshots/layer.jpg) One of the map layers: religious practice by region. |
| ![Scenarios](docs/screenshots/scenarios.jpg) The library of scenarios: “what if” situations and party programmes. | ![Cards](docs/screenshots/cards.jpg) Hover over any figure: what it is made of, what it affects, what you can do, and a card inside a card. |

## Installing

Every change on `main` is built and published automatically on the [releases page](https://github.com/kkreczko/national-interest/releases/latest).

**Windows.** Download `NationalInterest-Setup.exe` from the latest release and run it. It installs for the current user only (no administrator rights), adds a shortcut to the Start menu and the desktop, and can be removed from "Apps" in the system settings. The installer is not signed, so Windows may show a warning the first time; choose "More info" and "Run anyway".

**Linux.** One line in a terminal:

```sh
curl -fsSL https://github.com/kkreczko/national-interest/releases/latest/download/install-linux.sh | sh
```

It installs into `~/.local/share/national-interest`, adds the game to the applications menu and a `national-interest` command. To remove it, run the same script with `--uninstall`. `NationalInterest-linux-x86_64.zip` on the releases page is the same game as a plain archive: unpack it and run `NationalInterest.x86_64`.

**Updates.** An installed game looks for a new build when it starts, downloads it in the background while you are in the menu and offers "Restart and update"; it never interrupts a game in progress. Only the parts that changed are downloaded (the engine and the map data, most of the size, rarely do). The previous build is kept: if a new build fails to start, the launcher goes back to the previous one by itself and skips the broken build. In Settings you can switch updates to "ask first" or off. The check is one request to GitHub and sends nothing about you or your games. While the game is in development a save made in one build may not load in a later one.

## Running from source

You need Rust and Godot 4.6 in `tools/bin/godot`:

```sh
tools/build.sh build --release -p ni-server
tools/bin/godot --path client --import
tools/bin/godot --path client
```

## How the game is played

### Starting a game

In the main menu choose **New game**, pick the starting year and then a country, from the list or by clicking it on the map. About 57 countries are fully simulated and playable: all of Europe, the USA, China, India, Japan, South Korea, Canada, Brazil, Turkey, Israel, Iran and the Gulf states. The rest of the world takes part as simplified states with one region each.

There are three modes:

- **Game**: you run one state. There is no imposed goal and no victory screen you must reach. You end your rule whenever you want from the game menu and receive an assessment of it, with the moments that mattered most.
- **Observer**: the world runs on its own. You can look inside any country, including its secret operations, and see why it decided what it did. You can also reach in: see *Playing god* below.
- **Editor**: you change any value in any country and give orders on its behalf. Good for testing ideas and building your own situations.

### Playing god

In an observer or editor game a toolbar at the bottom of the map holds sixty interventions in ten groups: people, diseases, nature, deposits, markets, technology, politics, war, information and the map. Pick one, set its strength and how long it lasts, and paint it on regions or whole states; a preview shows what will be hit before you confirm.

![Choosing who to move: two states painted on the map, with a preview of what is hit](docs/screenshots/god.jpg)

An intervention is not an edited number. It enters the simulation where the real thing would, and the rest follows by itself: a released virus spreads by the epidemic model, people who vanish are missing from factories, shops and the tax office, a drought goes through the weather into the harvest and the price of bread. In the tests, removing a fifth of Romania's working-age people cost 5.9% of output and raised real wages by 4.1% within a year; a drought in Argentina cut its cereals by 41%. Governments, markets and newspapers react as to any event and do not know who did it.

Every intervention is written to a log, and you can go back to the month before it.

**Experiments.** From any moment, start the same world several times, each branch with its own list of interventions and one without any, for as many years as you like and on several seeds. The report puts them side by side: a table with mean and spread, curves, the events that did not happen in every branch, and a CSV file. This is how you ask the simulation a question and get an answer that is not one lucky run.

### A turn

Time moves in turns of a month, a quarter, half a year or a year; you choose the length in the top bar and can change it at any moment. Press **End turn** and the simulation runs: markets and transport every week, everything else every month. An important event (a war, a fallen government, a disaster) interrupts a long turn so that you can react.

The top bar shows what limits you:

- **treasury** and **budget balance**: money in the state's account, in your own currency. When it runs out, the state borrows at the market's price;
- **political capital**: the government's weight. Laws, decrees, appointments and hard decisions spend it;
- **covert points**: the capacity of your services for secret operations;
- **approval**, **stability**, growth, inflation and unemployment: the consequences.

### The state runs itself, and you are in command

You do not have to steer every system. The government is split into thirteen fields (state finances, the economy, energy, foreign affairs, defence, the general staff, the interior, justice, health, education and others), each held by a minister or commander who is a simulated person. In **Cabinet > Who runs what** you choose for every field, or for all at once:

- **mine**: nothing moves in that field unless you move it;
- **ask me**: the holder prepares decisions and brings them to you;
- **run it**: the holder decides and reports.

Whatever you set with your own hand is pinned. Ministers plan around a pin and never change it; one who thinks you are wrong can warn you with what it will cost, ask to be relieved, resign or talk to the press. You can also give the government ranked priorities, standing instructions and limits ("no new or higher taxes", "defence never below 3% of GDP"). **Needs you** lists the matters that wait for you with a deadline, the reason they came to you and what happens if you do not answer; **Report** tells you every month what was done in your name. Wars, a change of regime, rigged elections and troops abroad never happen without your word.

### Finding out why

Rest the pointer on a figure, a term, a person or an action and a card opens: what it is, the parts it is made of with their values, the chain of reasons behind a change, what it in turn affects, and the levers you have, as buttons that take you there. Words inside a card are links to further cards, so you can follow a deficit down to pensions and from pensions to the retirement age without leaving the screen. A card stays when the pointer rests on it for half a second or when you press T; Esc closes the last one. For other states a card shows what your services know: an exact figure, an estimate with its range, or nothing. So far the top bar and the Cabinet, Economy and Finances panels are covered; the rest follows.

### What you do

Everything is done from the panels on the left edge; the map behind them shows regions, cities, transport, prices, weather, fronts and more through its layers.

| Panel | What happens there |
|---|---|
| Cabinet | your government, ministers, coalition, promises you made, the pillars your power rests on |
| Economy | markets for about 80 goods, firms, regions, trade partners, construction of roads, power plants and factories |
| Finances | budget, taxes, debt, the central bank, the exchange-rate regime, housing and mortgages |
| Law | parliament, parties, bills, elections, and **laws written in your own words** |
| Powers | the president, the constitutional court, the second chamber, regional governments: everyone who can say no |
| Society | social groups, their views and mood, protests, faiths, public health, generations |
| People | every politician, officer, executive and journalist as a person you can talk to |
| Intelligence | surveillance and full vetting of a person, agents, blackmail and fabricated dirt, intimidation, quiet deaths, sabotage, cyberattacks, leaks and the hunt for their source; the stories circulating at home and abroad, campaigns, censorship and its price |
| Diplomacy | relations, treaties, sanctions, blocs, the UN and other organisations, demands and threats; border regimes for people, goods and transit, pipelines, ports and airspace, single crossings |
| Military | forces, fronts, battles you can command, air force, navy, strategic strikes, nuclear weapons, and the rebellions and border disputes of your state |
| Science | technology fields measured as a development year, breakthroughs, races, megaprojects |
| Disasters | weather, forecasts, floods, droughts and earthquakes, and your crisis response |
| Private | the leader's own purse, which nobody else sees: assets declared and hidden, offers of bribes, deals and who knows about each, how exposed you are, and what the money buys |
| Newspaper | what the press of your country writes: only what is public or has leaked |
| Chronicle | the history of your rule |

A few rules worth knowing before the first turn:

- **Laws change the state for real.** In Law → New law you describe a law in plain language ("abolish social insurance contributions", "ban alcohol", "nationalise the developers") and the game turns it into changes it can simulate. Before the vote it tells you honestly which parts will work and which are only symbolic, who gains and who loses, and how the vote is likely to go. In Law → Programme you can paste a whole party programme and the game splits it into bills and actions.
- **Nothing is free and nothing is hidden behind a rule.** Prices, interest rates, bankruptcies and migration correct what you break. Almost every number has a "why?" that shows its causes.
- **People remember.** Each decision has real winners and losers computed by the simulation. A tax audit that cuts a large firm's profit turns the MP who depends on that firm against you, and they will lobby, vote against you, fund the opposition or talk to the press.
- **Secrets leak for a reason.** You choose who is told about a secret plan. Nobody leaks by dice roll: someone talks because they have a motive and access to a journalist. If only one person knew, you know who it was.
- **Stories have a life of their own.** What people believe grows out of real conditions (prices, a war next door, a scandal), spreads through social groups and across borders, competes for attention and fades. You can start a campaign, amplify or answer a story, trace and expose a foreign one, or censor, which works at first and costs trust, most of all when it comes out.
- **A border is a lever.** You can check or stop people, goods and transit at any border, charge transit fees or set quotas, shut a pipeline, a port, your airspace or one crossing, against one state or all. Cargo then finds another way, pays more or does not arrive; landlocked neighbours suffer most; refugees go elsewhere; your own border regions, hauliers and exporters pay too, and may block the crossings themselves. Neighbours answer in kind, and inside the EU a long closure brings a warning and then a fine.
- **Everyone has a purse, and so do you.** Every simulated person owns something, earns, spends and invests; in a corrupt state they also take and give. Firms and patrons with a real interest come to you with offers, and what you accept binds you. You can pay for a vote, a verdict, an article or a general's loyalty, skim state firms or trade on your own decisions. Every deal leaves a trail and a circle of people who know, and prosecutors, journalists and foreign services follow the money as far as the state's institutions let them. The money buys things that matter: a guard and a bunker, doctors abroad, a second passport, a newspaper through a front, a monument, a yacht that enrages the street when it comes out, and the look of your own office. A clean leader gains trust and loses the allies who expected to be paid.
- **Wars begin inside states too.** Insurgents, separatists, jihadists, militias, cartels and mercenaries are armed movements with a cause, a leader, fighters, money, supporters among particular groups and regions, and ground they hold. They arise where people are shut out of power, the state is weak or poor, a crackdown or a coup has just happened, or a neighbour is at war; nothing is rolled from a table. You can fight them, contain them, win over the people they live among, arm militias, offer an amnesty or a deal, or hire others to do it, and a movement can fade, lose, sign an accord and break it, split the country or take the capital. Other states fund, arm and shelter the movements of their rivals, and so can you. The world starts with the wars of the start year under way: about fifty-five armed conflicts, as in life.
- **Power can be lost.** Elections, coalition break-ups, coups and revolutions end governments. You play the state, so after losing power you continue with the next government, its programme and its constraints.
- **War is fought on a front.** Formations, supply, terrain and weather decide battles; you can command a battle yourself in the tactical view or leave it to your generals. Escalation up to nuclear weapons is possible and has a price.

### Historical starts

The starting year decides the whole world: economies, currencies, blocs, wars in progress and the political scene of 1 January of that year.

- **2000**: the turn of the century, before the dot-com crash, Poland outside the EU, China outside the WTO.
- **2008**: on the eve of the financial crisis, oil at record prices.
- **2014**: the Maidan winter; Crimea still Ukrainian, the war in Syria.
- **2022**: after the pandemic, Russian troops gathering on Ukraine's border.
- **2027**: today, with the freshest data.

### Scenarios

**Scenarios** in the main menu start the game from a changed world. The library has 25 “what if” situations (nuclear war in Europe, nuclear war of the world, the brink, a communist America, a world of crowns, the Intermarium, the fall of the dollar, the closed strait, the plague, the year without a summer, everything private, the broken federation, a bomb for everyone, the walls, America goes home, the alliance dissolved, one Europe, the jubilee, the wells run dry, the great trek, truth is dead, the kleptocrat, the empty throne, one Korea, the strait blockaded) and five programmes of real parties. Each says in one line what the simulation does not model. A scenario only sets the starting conditions; everything after the first day is worked out by the simulation.

![The scenario editor](docs/screenshots/editor.jpg)

- **Play**: choose a scenario, choose whom you lead (the suggested state, any other, or nobody at all as an observer) and press Start.
- **Make**: press New or Edit. An editor game opens with the list of steps under Tools → Scenario. A step is an intervention from the god-mode bar, a decision of a state, or a law in plain words. Steps can be put in order, changed and moved to a later moment: after so many months, or when unemployment, a war or a change of regime makes it true. With “Record what I do” switched on, whatever you do in the editor game is written down as a step. “Trial run” applies everything to a fresh world and shows what cannot be applied and why, and what the first day looks like. If one step fails, the game does not start.
- **Share**: copy the code to the clipboard or save a file. To receive one, paste the code, open the file or drop it on the window; you see what is inside before you keep it. Your scenarios are plain text files in the folder `scenarios` next to the saves. A saved game can be exported to a file too, but it is far too large for a code.
- **Ask**: press “From a question” and write a premise in your own words, for example “What if Russia ended the war in Ukraine today, withdrew its troops and held free elections?”. This needs a [language model](#language-models). The model turns the premise into steps, the game checks them, and you see how the model understood you, what it had to assume (you can answer differently and have it drafted again) and what the game cannot do yet. The model sets the conditions and never the outcome. Any step can be changed in the editor before you start.

The file format is described in [docs/DATA.md](docs/DATA.md).

#### Party programmes

The five programmes start in January 2027 in Poland with a complete political programme taken from real life, written down point by point with its sources in a file of `data/library`:

- **Razem in power**: health at 8 per cent of GDP, a 35-hour week, a 75 per cent top tax rate, eight nuclear reactors, the euro.
- **Konfederacja in power**: no income tax, voluntary social insurance for firms, education vouchers, competing health insurers, out of the Green Deal.
- **Korona in power**: one low payroll tax, a ban on deficits, out of NATO, an alliance with Belarus, Iran, Turkey and China.
- **KORWiN in power**: no income taxes, no compulsory insurance, private health care and schools, no minimum wage, no benefits.
- **My plan to fix Poland**: an internet meme taken dead seriously. Leave the EU, found the Intermarium, break off relations with half of Europe, ban skinny jeans, demand the Tupolev wreck from Russia and declare war if refused.

The people in these games are invented as everywhere else; only the programmes are real. Absurd ideas are simulated in earnest: a law can be enforced or not, courts, partners and markets react, and seven months after an unanswered ultimatum the war really starts.

Each programme can be started in three ways:

- **Watch as an observer**: the programme comes into force by decree on day one, the algorithm keeps running Poland, and you watch the years go by. Press End turn (or switch on "Time runs by itself") and follow the top bar, the newspaper and the panels. Law → Programme shows what was done with every point.
- **Play and push the programme through**: you run Poland and the programme waits in Law → Programme. You submit the bills yourself, need a majority for each, and the president, the court and the street get their say.
- **Play after the programme is in force**: the programme is decreed on day one and you take over to live with the consequences.

The same programmes are the simulation's realism benchmark. To run one without the window and get the numbers year by year:

```sh
tools/build.sh build --release -p ni-server --example programs
target/shared/release/examples/programs razem 60 1
```

The arguments are the programme id (`razem`, `konfederacja`, `korona`, `korwin`, `mem`), the number of months and the random seed. You can also paste any programme of your own into Law → Programme in an ordinary game.

## Language models

The game works without a model. A model adds conversations in your own words, better reading of laws and press articles, and countries run by AI.

In the settings you choose a provider (Anthropic, OpenAI, DeepSeek and others compatible with OpenAI) and enter a key, or you use a model that runs on your own computer. Keys are stored in the user's settings directory, never in saved games.

### A model on your own computer

1. Download a [llama.cpp](https://github.com/ggml-org/llama.cpp/releases) release for your system (for NVIDIA and AMD cards the Vulkan build is enough) and unpack it into `~/.config/national-interest/local/runtime/`, or add `llama-server` to the system path. Another location can be given with the `NI_LLAMA_SERVER` variable.
2. Put a `.gguf` model file into `~/.config/national-interest/local/models/`, or paste its address in the settings, in the local model tab. A sensible size is about 4 billion parameters in Q4 quantisation (a file of about 3 GB).
3. In the same tab switch on "Use the model on this computer". The game starts and stops `llama-server` itself and shows the cause if it fails.

The local model is used when there is no provider with a key, or when the provider refuses or fails. On a laptop card with 6 GB of memory an answer in a conversation takes a dozen or so seconds, and turning the text of a law into provisions takes 2–3 minutes, because the catalogue of provisions is about 15 thousand tokens. Small models get laws wrong more often than cloud models; the game then rejects the invalid answer and falls back to its ordinary reading of laws.

## Code

| Directory | Content |
|---|---|
| `crates/ni-core` | world, turns, commands, saves, the money ledger |
| `crates/ni-economy` | markets, firms, trade, budget, banks, shadow economy |
| `crates/ni-politics` | parliament, parties, laws, elections, regime |
| `crates/ni-cabinet` | the ministers of a state led by a human: what they run, what they ask, what they may not touch |
| `crates/ni-people` | characters, secrets, leaks, services, media |
| `crates/ni-society` | social groups, mood, protests, faiths, pandemics, generations |
| `crates/ni-nations` | diplomacy, blocs, sanctions, international organisations, war, state AI |
| `crates/ni-climate` | weather, harvests, disasters, crisis management |
| `crates/ni-military` | formations, front, battles, air force, navy, strategic strikes, nuclear forces |
| `crates/ni-tech` | technology fields measured as a development year, breakthroughs, races, megaprojects |
| `crates/ni-god` | interventions of an observer: people, disease, nature, markets, politics, war, the map |
| `crates/ni-llm` | model providers |
| `crates/ni-server` | server, protocol, batch mode |
| `client` | the game in Godot: map and interface |
| `data` | world data and texts; sources in `data/SOURCES.md` |

The rules of the simulation are described in `docs/SPEC.md`, the protocol in `docs/PROTOCOL.md`, the plan and the work queue in `docs/PLAN.md`. Everything on the programming side is written in English; the game ships with Polish and English localisations (`data/i18n`, `client/i18n`).

The project is under construction: the economy over a horizon of several decades and the historical starts are still being tuned.

```sh
tools/build.sh test --release --workspace
python3 tools/smoke.py target/shared/release/ni-server 12
python3 tools/monkey.py target/shared/release/ni-server 60 POL,CHN
tools/build.sh build --release -p ni-server -p ni-launch && tools/package.sh
```

## Licence

National Interest is free for any noncommercial use: play it, study it, change it and share it, with your changes too, as long as nobody makes money on it. Commercial use of any kind (selling the game or a version of it, paid access, bundling it with a paid product) needs a separate agreement with the author, Konrad Kreczko (konradkreczko@gmail.com). The full terms are the [PolyForm Noncommercial License 1.0.0](LICENSE.md); anyone who gets a copy from you must get those terms and the copyright notice with it.

The engine, the fonts and the source data belong to their authors and keep their own licences: see `tools/installer/NOTICE.txt` and `data/SOURCES.md`.
