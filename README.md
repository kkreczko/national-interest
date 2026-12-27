# National Interest

A turn-based grand strategy about running a state in the real world. You start in January 2027 or in one of the historical starts (2000, 2008, 2014, 2022) and lead one of several dozen countries: its economy, laws, coalitions, secret services, diplomacy and wars. People, firms and parties are invented; the map and the starting point are built from real data.

The game is played in Polish or English; the language can be switched in the settings at any time.

![The map of Europe in January 2027, seen from Warsaw](docs/screenshots/map.jpg)

## What is in it

- **An economy that is simulated, not forecast.** Households, firms, banks and governments buy, sell, borrow and go bankrupt on markets for about 80 goods; prices, interest rates, exchange rates and migration follow from what they do.
- **Laws written in your own words.** Describe a law in plain language and the game turns it into changes it can simulate, tells you which parts are only symbolic, and counts the votes.
- **Every seat of power is a person.** Ministers, deputies, judges, generals, executives and journalists have views, skills, loyalties, money and secrets, and they act on them.
- **A state that runs itself when you let it.** Hand any field to its minister, keep any decision for yourself, and change your mind at any moment.
- **A stock exchange in every state that has one**, with real holders, an order book, funds, crashes that spread, and insider trading that can be traced.
- **Public health as a real factor**: what people die of and why, hunger, known diseases, and new pathogens the world has to race against.
- **War on a front and war inside states**: formations, supply, air force, navy, nuclear weapons, and insurgents, militias and cartels with causes of their own.
- **A reason for everything.** Rest the pointer on any figure and see what it is made of, what moved it and what you can do about it.
- **God mode and experiments.** Reach into the world as an observer, or run the same world many times with and without an intervention and compare.
- **Lessons in economics** played inside the simulation: take one decision, then see what it did, what would have happened without it, and what happened in history.
- **Scenarios** that start from a changed world, an editor to make your own, a code to share them, and a language model that drafts one from a question.

## Contents

- [Installing](#installing)
- [A first game](#a-first-game)
- [The state runs itself, and you are in command](#the-state-runs-itself-and-you-are-in-command)
- [Finding out why](#finding-out-why)
- [The panels](#the-panels)
- [How the world works](#how-the-world-works)
- [Playing god](#playing-god)
- [Historical starts](#historical-starts)
- [Scenarios](#scenarios)
- [Lessons in economics](#lessons-in-economics)
- [Sound and music](#sound-and-music)
- [Language models](#language-models)
- [For developers](#for-developers)
- [State of the project](#state-of-the-project)
- [Licence](#licence)

## Installing

Every change on `main` is built and published automatically on the [releases page](https://github.com/kkreczko/national-interest/releases/latest).

**Windows.** Download `NationalInterest-Setup.exe` from the latest release and run it. It installs for the current user only (no administrator rights), adds a shortcut to the Start menu and the desktop, and can be removed from "Apps" in the system settings. The installer is not signed, so Windows may show a warning the first time; choose "More info" and "Run anyway".

**Linux.** One line in a terminal:

```sh
curl -fsSL https://github.com/kkreczko/national-interest/releases/latest/download/install-linux.sh | sh
```

It installs into `~/.local/share/national-interest`, adds the game to the applications menu and a `national-interest` command. To remove it, run the same script with `--uninstall`. `NationalInterest-linux-x86_64.zip` on the releases page is the same game as a plain archive: unpack it and run `NationalInterest.x86_64`.

**Updates.** An installed game looks for a new build when it starts, downloads it in the background while you are in the menu and offers "Restart and update"; it never interrupts a game in progress. If a new build fails to start, the launcher goes back to the previous one by itself. In Settings you can switch updates to "ask first" or off. The check is one request to GitHub and sends nothing about you or your games. While the game is in development a save made in one build may not load in a later one. The details are in [docs/RELEASES.md](docs/RELEASES.md).

## A first game

In the main menu choose **New game**, pick the starting year and then a country, from the list or by clicking it on the map. 59 countries are fully simulated and playable: all of Europe, the USA, China, Taiwan, India, Japan, South Korea, Canada, Brazil, Turkey, Israel, Iran and the Gulf states. The rest of the world takes part as simplified states with one region each.

There are three modes:

- **Game**: you run one state. There is no imposed goal and no victory screen you must reach. You end your rule whenever you want from the game menu and receive an assessment of it, with the moments that mattered most.
- **Observer**: the world runs on its own. You can look inside any country, including its secret operations, and see why it decided what it did. You can also reach in: see [Playing god](#playing-god).
- **Editor**: you change any value in any country and give orders on its behalf. Good for testing ideas and building your own situations.

**A turn.** Time moves in turns of a month, a quarter, half a year or a year; you choose the length in the top bar and can change it at any moment. Press **End turn** and the simulation runs: markets and transport every week, everything else every month. An important event (a war, a fallen government, a disaster) interrupts a long turn so that you can react.

The top bar shows what limits you:

- **treasury** and **budget balance**: money in the state's account, in your own currency. When it runs out, the state borrows at the market's price;
- **political capital**: the government's weight. Laws, decrees, appointments and hard decisions spend it;
- **covert points**: the capacity of your services for secret operations;
- **approval**, **stability**, growth, inflation and unemployment: the consequences.

## The state runs itself, and you are in command

You do not have to steer every system. The government is split into thirteen fields (state finances, the economy, energy, foreign affairs, defence, the general staff, the interior, justice, health, education and others), each held by a minister or commander who is a simulated person with skills of their own. In **Cabinet > Who runs what** you choose for every field, or for all at once:

- **mine**: nothing moves in that field unless you move it;
- **ask me**: the holder prepares decisions and brings them to you;
- **run it**: the holder decides and reports.

![Who runs what: every field of government with its holder and its setting](docs/screenshots/reins.jpg)

Whatever you set with your own hand is pinned. Ministers plan around a pin and never change it; one who thinks you are wrong can warn you with what it will cost, ask to be relieved, resign or talk to the press. You can also give the government ranked priorities, standing instructions and limits ("no new or higher taxes", "defence never below 3% of GDP"). **Needs you** lists the matters that wait for you with a deadline, the reason they came to you and what happens if you do not answer; **Report** tells you every month what was done in your name. Wars, a change of regime, rigged elections and troops abroad never happen without your word.

![Needs you: matters waiting for a decision, with the minister's weighing and the deadline](docs/screenshots/needs_you.jpg)

How well a field is run depends on who holds it. Every person has skills in eight fields that come from their career, education and age and grow in office; a weak minister misjudges and is late. You see an estimate of a candidate's skill with its margin of error, and the less a person is known, the wider the margin. Appointing the loyal over the able is a choice with a price.

## Finding out why

Rest the pointer on a figure, a term, a person or an action and a card opens: what it is, the parts it is made of with their values, the chain of reasons behind a change, what it in turn affects, and the levers you have, as buttons that take you there. Words inside a card are links to further cards, so you can follow a deficit down to pensions and from pensions to the retirement age without leaving the screen. A card stays when the pointer rests on it for half a second or when you press T; Esc closes the last one. For other states a card shows what your services know: an exact figure, an estimate with its range, or nothing. Cards are added panel by panel; not every figure in every panel has one yet.

![A card inside a card: where a figure comes from and what can be done about it](docs/screenshots/cards.jpg)

## The panels

Everything is done from the panels on the left edge; the map behind them shows regions, cities, transport, prices, weather, fronts and more through its layers.

| Panel | What happens there |
|---|---|
| Cabinet | your government, who runs what, matters that need you, the monthly report, coalition, promises you made, the pillars your power rests on |
| Economy | markets for about 80 goods, firms, regions, trade partners, construction of roads, power plants and factories |
| Exchange | the trading floor, listed companies with their owners and order books, the exchanges of the world, and what the state can do to a market |
| Finances | budget, taxes, debt, the central bank, the exchange-rate regime, housing and mortgages |
| Law | parliament, parties, bills, elections, and **laws written in your own words** |
| Powers | the president, the constitutional court, the second chamber, parliamentary committees, regional governments: everyone who can say no |
| Society | social groups, their views and mood, protests, faiths, public health, generations |
| People | every politician, officer, executive and journalist as a person you can talk to |
| Intelligence | surveillance and full vetting of a person, agents, blackmail and fabricated dirt, intimidation, quiet deaths, sabotage, cyberattacks, leaks and the hunt for their source; the stories circulating at home and abroad, campaigns, censorship and its price |
| Diplomacy | relations, treaties, sanctions, blocs, the UN and other organisations, demands and threats; border regimes for people, goods and transit, pipelines, ports and airspace, single crossings |
| Military | forces, fronts, battles you can command, air force, navy, strategic strikes, nuclear weapons, and the rebellions and border disputes of your state |
| Science | technology fields measured as a development year, breakthroughs, races, megaprojects |
| Disasters | weather, forecasts, floods, droughts and earthquakes, and your crisis response |
| Private | the leader's own purse, which nobody else sees: assets declared and hidden, offers of bribes, deals and who knows about each, how exposed you are, and what the money buys |
| Newspaper | what the press of your country writes, at home and about the world: only what is public or has leaked |
| Chronicle | the history of your rule |

| | |
|---|---|
| ![Cabinet](docs/screenshots/cabinet.jpg) The cabinet: every office is held by a simulated person with a party, skills and loyalty. | ![Parliament](docs/screenshots/parliament.jpg) Parliament and the parties, each with its voters and its place on four axes. |
| ![Economy](docs/screenshots/economy.jpg) Markets, firms and regions of your economy. | ![Finances](docs/screenshots/finances.jpg) The budget, the debt and the central bank. |
| ![Diplomacy](docs/screenshots/diplomacy.jpg) Relations, treaties and threats, with the war in Ukraine on the map behind. | ![Map layer](docs/screenshots/layer.jpg) One of the map layers: religious practice by region. |

## How the world works

### The economy and money

Nothing is free and nothing is hidden behind a rule. Prices, interest rates, bankruptcies and migration correct what you break. Low interest rates or a programme of cheap loans enlarge the housing market and then its prices; dearer oil raises the cost of transport and, through it, of everything that is carried. Every state has its own currency or shares one, a central bank with its own governor, and an exchange-rate regime you can change at a cost. Money moves only between accounts: what one side pays, another receives.

### The exchange

![The trading floor: the index, what moved it, what investors expect, sectors](docs/screenshots/exchange.jpg)

Shares of listed firms are held by named owners, small investors, index funds, active funds, pension funds, insurers, hedge funds and foreigners, and change hands in an auction every week. A price moves because somebody bought or sold, and the company card says why: profits, interest rates, fear, forced sales by those who bought on credit. Firms pay dividends, buy back shares, issue new ones, go public, take each other over and are delisted. Markets fall together when fear spreads. The state can ban short selling, close the exchange, buy shares, hold a golden share, privatise through the market and tax gains, and its prosecutors can go after those who traded on what they knew, the leader included.

![A listed company: price, value, profit, debt, rating, owners](docs/screenshots/company.jpg)

### Law and power

**Laws change the state for real.** In Law → New law you describe a law in plain language ("abolish social insurance contributions", "ban alcohol", "nationalise the developers") and the game turns it into changes it can simulate. Before the vote it tells you honestly which parts will work and which are only symbolic, who gains and who loses, and how the vote is likely to go. In Law → Programme you can paste a whole party programme and the game splits it into bills and actions.

A bill passes through a standing committee that can amend it, hold it or advise against it, then the chamber, the second chamber where there is one, the president's signature or veto, and the constitutional court. Parties rise, split, merge and are founded; elections, coalition break-ups, coups and revolutions end governments. You play the state, so after losing power you continue with the next government, its programme and its constraints.

**Committees of inquiry.** When a scandal, a disaster, a banking collapse, a lost war or an exposed operation of the services gives parliament a reason, deputies can vote an inquiry; in some states a minority is enough. It hears witnesses, who speak, lie or refuse, and writes a report with consequences. You can cooperate, stall, withhold papers, discredit the chair, bargain with members one by one, or let a minister fall. You can be summoned yourself, and you can aim an inquiry at a rival. Where parliament is not free, the party or the services do the same work quietly.

### People, secrets and the press

- **People remember.** Each decision has real winners and losers computed by the simulation. A tax audit that cuts a large firm's profit turns the MP who depends on that firm against you, and they will lobby, vote against you, fund the opposition or talk to the press.
- **Secrets leak for a reason.** You choose who is told about a secret plan. Nobody leaks by dice roll: someone talks because they have a motive and access to a journalist. If only one person knew, you know who it was.
- **Stories have a life of their own.** What people believe grows out of real conditions (prices, a war next door, a scandal), spreads through social groups and across borders, competes for attention and fades. You can start a campaign, amplify or answer a story, trace and expose a foreign one, or censor, which works at first and costs trust, most of all when it comes out.
- **Everyone has a purse, and so do you.** Every simulated person owns something, earns, spends and invests; in a corrupt state they also take and give. Firms and patrons with a real interest come to you with offers, and what you accept binds you. You can pay for a vote, a verdict, an article or a general's loyalty, skim state firms or trade on your own decisions. Every deal leaves a trail and a circle of people who know, and prosecutors, journalists and foreign services follow the money as far as the state's institutions let them. The money buys things that matter: a guard and a bunker, doctors abroad, a second passport, a newspaper through a front, a monument, a yacht that enrages the street when it comes out, and the look of your own office. A clean leader gains trust and loses the allies who expected to be paid.

| | |
|---|---|
| ![Newspaper](docs/screenshots/newspaper.jpg) The press after a turn, written from what really happened in the simulation; names are links to who they are. | ![A person](docs/screenshots/person.jpg) A person: views, skills by field, what they want, what they own, what you know about them. |
| ![Intelligence](docs/screenshots/intelligence.jpg) The stories in circulation: who believes them, whom they serve, and what you can do. | ![Private](docs/screenshots/private.jpg) The leader's own purse, which nobody else sees. |

### Society and public health

Social groups have views, moods and interests, and take to the streets when pushed. Faiths and generations shift slowly under them.

Health is counted by cause: heart disease, cancer, diabetes, lung disease, infections, mental illness, addictions, injuries and suicide, each driven by what the simulation already knows about a society (age, income, diet, tobacco and alcohol and the laws about them, air, work, loneliness, access to care). Lasting unemployment raises depression, addiction and suicide. Hunger kills when food cannot be bought, and aid from abroad saves lives. Tuberculosis, malaria, HIV, measles, cholera and influenza are diseases with their own rules: measles returns when vaccination falls, cholera when the water fails. A pandemic is a particular pathogen with its own spread, its own deaths by age and its own mutations, known or new. A new one has to be recognised, sequenced, tested for, treated and vaccinated against, step by step and at a cost, faster when states share what they know and slower when they hoard doses; a government that reacts late and loses far more people than its neighbours can be called to account for it.

| | |
|---|---|
| ![Public health](docs/screenshots/health.jpg) What people die of and where it comes from. | ![A pathogen](docs/screenshots/pathogen.jpg) A new coronavirus released in an editor game, nine months on: how it spreads, whom it kills, how far the race for a cure has come. |
| ![Society](docs/screenshots/society.jpg) Faiths, public health and generations, next to opinion and social groups. | ![Committees](docs/screenshots/committee.jpg) A committee of inquiry in session: witnesses, members, and what the government can do. |

### Borders

A border is a lever. You can check or stop people, goods and transit at any border, charge transit fees or set quotas, shut a pipeline, a port, your airspace or one crossing, against one state or all. Cargo then finds another way, pays more or does not arrive; landlocked neighbours suffer most; refugees go elsewhere; your own border regions, hauliers and exporters pay too, and may block the crossings themselves. Neighbours answer in kind, and inside the EU a long closure brings a warning and then a fine.

### War

**War is fought on a front.** Formations, supply, terrain and weather decide battles; you can command a battle yourself in the tactical view or leave it to your generals. The air force, the navy and strategic strikes reach behind the front. Escalation up to nuclear weapons is possible and has a price.

![A battle you command with orders: axis of attack, reserves, artillery](docs/screenshots/battle.jpg)

**Wars begin inside states too.** Insurgents, separatists, jihadists, militias, cartels and mercenaries are armed movements with a cause, a leader, fighters, money, supporters among particular groups and regions, and ground they hold. They arise where people are shut out of power, the state is weak or poor, a crackdown or a coup has just happened, or a neighbour is at war; nothing is rolled from a table. You can fight them, contain them, win over the people they live among, arm militias, offer an amnesty or a deal, or hire others to do it, and a movement can fade, lose, sign an accord and break it, split the country or take the capital. Other states fund, arm and shelter the movements of their rivals, and so can you. The world starts with the wars of the start year under way: about fifty-five armed conflicts, as in life.

### Crises, disasters and science

Weather drives harvests and disasters; a flood, a drought or an earthquake opens the crisis staff, with hours on the clock, advisers who disagree and options with uncertain odds. Technology is measured field by field as a development year, with breakthroughs, races between states and megaprojects.

![The crisis staff](docs/screenshots/crisis.jpg)

## Playing god

In an observer or editor game a toolbar at the bottom of the map holds more than sixty interventions in ten groups: people, diseases, nature, deposits, markets, technology, politics, war, information and the map. Pick one, set its strength and how long it lasts, and paint it on regions or whole states; a preview shows what will be hit before you confirm.

![Choosing who to move: two states painted on the map, with a preview of what is hit](docs/screenshots/god.jpg)

An intervention is not an edited number. It enters the simulation where the real thing would, and the rest follows by itself: a released virus spreads by the epidemic model, people who vanish are missing from factories, shops and the tax office, a drought goes through the weather into the harvest and the price of bread, a crash is a wave of selling on the exchange. In the tests, removing a fifth of Romania's working-age people cost 5.9% of output and raised real wages by 4.1% within a year; a drought in Argentina cut its cereals by 41%. Governments, markets and newspapers react as to any event and do not know who did it.

Every intervention is written to a log, and you can go back to the month before it.

**Experiments.** From any moment, start the same world several times, each branch with its own list of interventions and one without any, for as many years as you like and on several seeds. The report puts them side by side: a table with mean and spread, curves, the events that did not happen in every branch, and a CSV file. This is how you ask the simulation a question and get an answer that is not one lucky run.

## Historical starts

The starting year decides the whole world: economies, currencies, blocs, exchanges, wars in progress and the political scene of 1 January of that year.

- **2000**: the turn of the century, before the dot-com crash, Poland outside the EU, China outside the WTO.
- **2008**: on the eve of the financial crisis, oil at record prices.
- **2014**: the Maidan winter; Crimea still Ukrainian, the war in Syria.
- **2022**: after the pandemic, Russian troops gathering on Ukraine's border.
- **2027**: today, with the freshest data.

## Scenarios

**Scenarios** in the main menu start the game from a changed world. The library has 34 “what if” situations and five programmes of real parties. Each says in one line what the simulation does not model. A scenario sets the starting conditions, and a few also script later moments (in “The gap” Russia spends seven months preparing before it strikes); everything else is worked out by the simulation.

![The library of scenarios](docs/screenshots/scenarios.jpg)

| | |
|---|---|
| **War** | the gap (Russia prepares for seven months, then strikes the Baltic states and the Suwałki gap), the gap without America, Narva, nuclear war in Europe, nuclear war of the world, the brink, a bomb for everyone, the strait blockaded, one Korea |
| **Taiwan** | Taiwan under quarantine, the foundries destroyed, Taiwan annexed, war over Taiwan, after China lost, after America lost |
| **Order of the world** | America goes home, the alliance dissolved, one Europe, the Intermarium, the broken federation, the walls, the closed strait |
| **Regimes** | a communist America, a world of crowns, the kleptocrat, the empty throne, truth is dead |
| **Money** | the fall of the dollar, the jubilee, everything private |
| **Nature and people** | the plague, the year without a summer, the wells run dry, the great trek |

- **Play**: choose a scenario, choose whom you lead (the suggested state, any other, or nobody at all as an observer) and press Start.
- **Make**: press New or Edit. An editor game opens with the list of steps under Tools → Scenario. A step is an intervention from the god-mode bar, a decision of a state, or a law in plain words. Steps can be put in order, changed, pinned so that ministers leave them alone, and moved to a later moment: after so many months, or when unemployment, a war or a change of regime makes it true. With “Record what I do” switched on, whatever you do in the editor game is written down as a step. “Trial run” applies everything to a fresh world and shows what cannot be applied and why, and what the first day looks like. If one step fails, the game does not start.
- **Share**: copy the code to the clipboard or save a file. To receive one, paste the code, open the file or drop it on the window; you see what is inside before you keep it. Your scenarios are plain text files in the folder `scenarios` next to the saves. A saved game can be exported to a file too, but it is far too large for a code.
- **Ask**: press “From a question” and write a premise in your own words, for example “What if Russia ended the war in Ukraine today, withdrew its troops and held free elections?”. This needs a [language model](#language-models). The model turns the premise into steps, the game checks them, and you see how the model understood you, what it had to assume (you can answer differently and have it drafted again) and what the game cannot do yet. The model sets the conditions and never the outcome. Any step can be changed in the editor before you start.

![The scenario editor](docs/screenshots/editor.jpg)

The file format is described in [docs/DATA.md](docs/DATA.md).

### Party programmes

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

## Lessons in economics

**Lessons** in the main menu are short cases played in the simulation itself, about ten minutes each. You run a prepared country and take one real decision at a time through the same form the game uses. The same months are then replayed without your decision, with a harmless law and with the other choices, and the lines are drawn together, with the historical record laid over them and its source named.

![A lesson: the tariff on appliances beside the washing machines of 2018](docs/screenshots/lesson.jpg)

- **Printing money**: money for the budget against purchases of bonds, beside the United States after 2009 and after 2020.
- **Stopping inflation**: a rate of 19 per cent and what it costs in jobs, beside 1981.
- **The rate that had to be defended**: a fixed exchange rate that is too strong, beside the pound in 1992.
- **When the banks fall**: a rescue, or none, in 2008.
- **Who pays a tariff**: a tariff on appliances and on everything, beside the washing machines of 2018.

Each lesson ends with what the model simplifies and where economists disagree, and you can keep playing its world as an ordinary game. A lesson never sets an outcome: eight more cases (Argentina's currency board, Greek debt, price caps, Poland in 1990, the oil shock of 1973, a housing bust, the Laffer curve, the minimum wage) are not offered, because the economy does not reproduce them well enough yet. After a decision the replays take a minute or more. Lessons are data, and the format is in [docs/LESSONS.md](docs/LESSONS.md).

## Sound and music

The music follows the state of your country, not a playlist: calm, unease, crisis, war, mourning, relief, and a theme for the menu. Settings → Sound shows what is playing and why, and has a slider each for everything, music, events, the interface and ambience. Settings → Sound test plays every sound of the game and the beginning of every piece.

You can use your own music. Put `ogg`, `mp3` or `wav` files into the folder of a mood; the button Open the music folder in Settings → Sound takes you there:

| System | Folder |
|---|---|
| Linux | `~/.local/share/godot/app_userdata/National Interest/music/<mood>/` |
| Windows | `%APPDATA%\Godot\app_userdata\National Interest\music\<mood>\` |

The moods are `menu`, `calm`, `unease`, `crisis`, `war`, `mourning` and `relief`. Your files replace the game's piece for that mood and play one after another in the order of their names; an empty folder brings the game's piece back. New files are noticed when you return to the game window.

Every sound and every piece is generated by the scripts and scores in `tools/sound`, without recordings or samples made by others.

## Language models

The game works without a model. A model adds conversations in your own words, better reading of laws and press articles, scenarios drafted from a question, and countries run by AI.

In the settings you choose a provider (Anthropic, OpenAI, DeepSeek and others compatible with OpenAI) and enter a key, or you use a model that runs on your own computer. Keys are stored in the user's settings directory, never in saved games.

### Models in decisions

By default the rules of the simulation run every state, minister, central bank and company. In the settings of a running game, tab "Models in decisions", you can hand some of these decisions to a model:

- **who**: governments of other states, your own ministers (only the fields you leave to them), central banks, large companies (the pace of investment, entering the exchange, new shares, takeovers, pressure on the government);
- **which other states**: none, those you name on a list, your neighbours, those the game models in full, or all;
- **how often** each of them is asked, from every month to once a year.

A model never invents a move. It gets a report with what that actor would know and a list of moves the rules allow, and picks from the list with one sentence of reason. When it does not answer, answers wrongly or the monthly spending limit is used up, the rules decide. The tab shows how many questions a game month will take and what they will cost before you switch it on, and "Who decided" lists every such decision, with the reason and with what the rules would have chosen. News, articles and explanations that follow from such a decision say so. The setting is saved with the game.

### A model on your own computer

1. Download a [llama.cpp](https://github.com/ggml-org/llama.cpp/releases) release for your system (for NVIDIA and AMD cards the Vulkan build is enough) and unpack it into `~/.config/national-interest/local/runtime/`, or add `llama-server` to the system path. Another location can be given with the `NI_LLAMA_SERVER` variable.
2. Put a `.gguf` model file into `~/.config/national-interest/local/models/`, or paste its address in the settings, in the local model tab. A sensible size is about 4 billion parameters in Q4 quantisation (a file of about 3 GB).
3. In the same tab switch on "Use the model on this computer". The game starts and stops `llama-server` itself and shows the cause if it fails.

The local model is used when there is no provider with a key, or when the provider refuses or fails. On a laptop card with 6 GB of memory an answer in a conversation takes a dozen or so seconds, and turning the text of a law into provisions takes 2–3 minutes, because the catalogue of provisions is about 15 thousand tokens. Small models get laws wrong more often than cloud models; the game then rejects the invalid answer and falls back to its ordinary reading of laws.

## For developers

You need Rust, Godot 4.6 in `tools/bin/godot`, and [Git LFS](https://git-lfs.com) (audio and other heavy assets are stored through it):

```sh
tools/build.sh build --release -p ni-server
tools/bin/godot --path client --import
tools/bin/godot --path client
```

| Directory | Content |
|---|---|
| `crates/ni-core` | world, turns, commands, saves, the money ledger |
| `crates/ni-economy` | markets, firms, trade, budget, banks, shadow economy |
| `crates/ni-market` | stock exchanges: holders, auctions, funds, corporate actions |
| `crates/ni-politics` | parliament, parties, laws, elections, regime, committees |
| `crates/ni-cabinet` | the ministers of a state led by a human: what they run, what they ask, what they may not touch |
| `crates/ni-people` | characters, secrets, leaks, services, media, private fortunes |
| `crates/ni-society` | social groups, mood, protests, faiths, public health, generations |
| `crates/ni-nations` | diplomacy, blocs, sanctions, international organisations, borders, state AI |
| `crates/ni-conflict` | armed movements, civil wars, how wars begin and end |
| `crates/ni-climate` | weather, harvests, disasters, crisis management |
| `crates/ni-military` | formations, front, battles, air force, navy, strategic strikes, nuclear forces |
| `crates/ni-tech` | technology fields measured as a development year, breakthroughs, races, megaprojects |
| `crates/ni-god` | interventions of an observer: people, disease, nature, markets, politics, war, the map |
| `crates/ni-llm` | model providers |
| `crates/ni-server` | server, protocol, scenarios, batch mode |
| `crates/ni-launch` | the launcher and the automatic update |
| `client` | the game in Godot: map and interface |
| `data` | world data and texts; sources in `data/SOURCES.md` |

The rules of the simulation are described in [docs/SPEC.md](docs/SPEC.md), the protocol in [docs/PROTOCOL.md](docs/PROTOCOL.md), the data in [docs/DATA.md](docs/DATA.md), the rules for contributors and agents in [docs/AGENTS.md](docs/AGENTS.md), and the plan with the work queue in [docs/PLAN.md](docs/PLAN.md). Everything on the programming side is written in English; the game ships with Polish and English localisations (`data/i18n`, `client/i18n`). There are no comments in the code; explanations live in `docs/`.

```sh
tools/build.sh test --release --workspace
python3 tools/smoke.py target/shared/release/ni-server 12
python3 tools/monkey.py target/shared/release/ni-server 60 POL,CHN
tools/build.sh build --release -p ni-server -p ni-launch && tools/package.sh
```

## State of the project

The project is under construction. The simulation is checked against history on long runs of the whole world, and where it misses, the miss is written down rather than hidden: [docs/PLAN.md](docs/PLAN.md) lists what each part still gets wrong. The largest open items today are the economy over a horizon of many decades, the historical starts, and chokepoints and supply chains.

## Licence

National Interest is free for any noncommercial use: play it, study it, change it and share it, with your changes too, as long as nobody makes money on it. Commercial use of any kind (selling the game or a version of it, paid access, bundling it with a paid product) needs a separate agreement with the author, Konrad Kreczko (konradkreczko@gmail.com). The full terms are the [PolyForm Noncommercial License 1.0.0](LICENSE.md); anyone who gets a copy from you must get those terms and the copyright notice with it.

The engine, the fonts and the source data belong to their authors and keep their own licences: see `tools/installer/NOTICE.txt` and `data/SOURCES.md`.
