# National Interest: plan and technical requirements

A turn-based strategy in which you run a real state with fictional people. Economy, politics and people matter equally, so a thin slice through all three pillars comes first and then they grow in parallel. The project is built in a new git repository.

## Rules of the game
- **World:** about 55 playable states: all of Europe, the USA, China, India, Japan, South Korea, Canada, Brazil, Turkey, Israel, Iran and the Gulf states. The rest of the world are simplified markets. Start: January 2027.
- **Turn:** a month, a quarter, half a year or a year, changeable during the game. You can hand domains over to ministers and set how important an event must be to interrupt the turn.
- **Limit on actions:** the budget, political capital and separate resources of the services for covert actions.
- **End:** you play a state, so after losing power you take over the next government with its programme and constraints. The assessment covers every government and the whole game.
- **Observer mode:** the AI runs all states and you only watch: pause, speed control, full insight into covert actions too, charts and the history of events.
- **Editor mode:** at any moment you change the data of any state, firm and character, trigger events, make or undo AI decisions and take over any state. You can go back to an earlier moment and compare two runs. Such games are marked and get no final assessment.

## Three pillars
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

## Architecture
- **A server in Rust** computes the simulation without a window; **a client in Godot 4.6** only displays the state and sends decisions. The same server will later handle multiplayer with simultaneous turns.
- **Extensibility:** every system is a separate module with a shared interface. States, goods, regimes, actions and the map are in data files, which leaves room for an editor and random maps.
- **Simulation step:** market and transport every week, the rest every month, on many threads.
- **Determinism:** a random seed and a record of all decisions, including model answers, so every game can be replayed.
- **Performance:** the goal is 60 frames on the map and a year in up to 10 s without waiting for a model. The interface never freezes; features take priority over further optimisation.

## AI
- For every state you choose an algorithm or a language model. A comparison mode plays the same games with both methods.
- A model chooses only from allowed actions and sees only what the given state knows. That lets it see through a nuclear bluff like the one in your file.
- Locally: `llama.cpp` (`llama-server`) started and stopped by the game, with a forced [response format](https://raw.github.com/ggerganov/llama.cpp/master/./grammars/README.md) for short schemas and ordinary JSON mode for laws. Decision of 24.12.2026: we do not compare models, on the author's computer the game uses an API; the local path is prepared and checked with one run (start, law, conversation), and the player chooses the model. Instructions are in the README.
- **API from the first launch:** you pick a provider from a list (Claude, DeepSeek, OpenAI, Gemini, Mistral, OpenRouter), paste a key, click "Test" and play, without downloading a local model. You add another provider by giving an address, a key and a model name.
- You can have several APIs at once and assign them to tasks or states, for example a cheaper one for the newspaper, a stronger one for diplomacy. The game shows usage, enforces a spending limit and moves to the next one on failure. It keeps keys outside the repository and the saves.
- When the cloud refuses a brutal scene, a local model or a template takes over.
- Without a model the game still works: text templates and a law form. Game records will later serve to train a model of our own.

## Look and data
- Up close a 3D terrain with cities, factories and trains, and on zooming out a smooth transition into a drawn paper map. One palette and one set of materials for all models from Blender and CC0.
- Data: Natural Earth (borders, networks), NOAA (elevation), the World Bank, UNODC (drug markets) and the [OECD flow tables](https://oecd.org/en/data/datasets/inter-country-input-output-tables.html). I will check licences before use and mark gaps as estimates.
- Texts in Polish and English in translation files.

## Build order (in one go, without stops)
1. A local git repository (a commit after every finished step), tools local to the project, a trial of the [Rust–Godot connection](https://godot-rust.github.io/book/toolchain/compatibility.html), a full specification in `docs/`, downloading the data.
2. I build the core myself: the world state, the network of interests (all systems use it), module interfaces, saves, basic observer and editor modes and a slice on 3 states, from a decision to the newspaper.
3. Subagents, at most 4 at a time (16 GB RAM limit): economy with the shadow economy and cryptocurrencies; logistics and population; politics and law; people, intelligence and press; AI and diplomacy; map; interface.
4. I merge everything, extend it to all states, tune, play test games and build the Linux version.

## Monetary policy and currency

A wish of 23.12.2026. The amounts of your own state are in its currency.

- **Exchange rate:** floating, managed, fixed, currency board, foreign currency, currency union. A change costs and takes time.
- **Central bank:** the governor is a specific person with views. An independent bank sets rates itself, and the government can pressure it and pay for that with market trust.
- **Tools:** interventions, bond purchases, reserve requirement, capital controls, deposit freeze, redenomination, digital currency, swap lines, a rescue loan with conditions.
- **Reserves:** dollars, euros, yuan, gold, bitcoin. Held abroad, they can be frozen by sanctions.
- **Mechanisms:** an attack on an overvalued rate with small reserves, dearer imports, heavier foreign-currency debt, the flight of savings into the dollar.

## Housing market, credit and chains of effects

A wish of 23.12.2026: as many variables as possible that really act on each other. It comes together with monetary policy, after calibration.

- **Housing as wealth:** the housing stock in a region, the purchase price separate from rent, construction that takes many months and is limited by land, permits, workers and materials. Prices follow from demand, credit, incomes, migration and expectations, so a bubble and a crash are possible.
- **Mortgages:** separate from consumer credit, fixed or variable rate, down payment, creditworthiness, instalments, default, repossessions and bank losses.
- **State tools:** credit subsidies, down-payment guarantees, public construction, a tax on vacant homes, rent caps, requirements for banks.
- **Wealth and spending:** owners, tenants and the indebted react differently to the same changes, at the ballot box too.
- **Consumer behaviour:** substitutes when prices rise, postponing big purchases, panic stockpiling, saving out of fear of unemployment.
- **Trials of chains of effects:** the same world with one shock and without it. Dearer oil: fuels, transport, shop prices, rates, growth. Lower rates: credit, housing, construction, cement and steel, employment, prices. Direction, lag and scale compared with the literature.

## Laws without limits: institutions and building blocks of law

A wish of 23.12.2026: laws should change the state deeply, and the range of ideas should be as wide as possible (abolishing the social insurance institution, privatising health care and the police, nationalising developers, prohibition). Measurement on that day: the interpretation without a model fully understood 2 of 12 such ideas.

- **Institutions as entities:** pensions, health, police, courts, prisons, schools, universities, armed forces, fire service, railways, post, public media, social care and others. Each has a provider (the state, local government, firms, organisations, nobody), a way of paying (taxes, contributions, insurance, out of pocket), a range of those entitled, staff, quality and people's acquired rights.
- **Building blocks of law:** change of an institution; nationalisation, privatisation, monopoly or licences for a whole industry; a ban on a good or activity with a penalty and strength of enforcement; any levy (on what, who pays, how much); any benefit (who, how much, on what condition); a limit or an obligation (who, what, how much); a transition period and compensation.
- **A black market for every good:** a ban on alcohol works like Prohibition: smuggling, moonshine, poisonings, gangs, lost excise, corruption in the police.
- **Effects that follow from mechanisms:** a private police protects those who can afford it, and the absence of pensions changes saving, old-age poverty and children's work in family firms.
- **An honest boundary:** before the vote a law shows which of its parts work in the simulation and which are only symbolic. Nothing pretends to work.
- **Benchmark:** a fixed set of at least 150 ideas written colloquially in Polish and English; we count the share understood and the share that changes the world in the checked direction.

## Seats of power: president, constitutional court, second chamber, regions

A wish of 23.12.2026, accepted for building. Principle: an organ of power enters the game only if it can say "no" and something can be done about it. No procedures (committees, readings, standing orders).

- **The president as a player:** has views, a party, ambitions and an electoral calendar. The signature depends on the content of the law, the relationship, the polls and what was promised. You can talk to the president and bargain for the signature. The president proposes laws, blocks nominations and, in a dispute, builds support at the government's expense.
- **Constitutional court:** a bench with terms, views and a level of independence. It reviews laws that someone challenges (the president, the opposition, regions, those harmed) and can strike them down wholly or in part. The government can accept the ruling, pack the court, apply pressure or ignore it; each road has a cost in institutions, in the street, with partners and in the markets.
- **Second chamber:** only where it matters, in three kinds: equal (USA, Italy), required in some matters (Germany, India), delaying (Poland, United Kingdom, France). Its own composition and its own bargaining.
- **Regions and local government:** regional authorities in federations (USA, Germany, India and others): party, budget and dispute with the centre. They can challenge laws, refuse to implement them and bargain for money.
- **Balance:** regimes are not levelled by force. In a dictatorship laws pass easily, but a coup threatens and reports are embellished; in a democracy it is slower, but a defeat ends in elections.

## The "party programmes" benchmark

A wish of 23.12.2026: the programmes of Razem, Konfederacja, Korona and KORWiN and the meme "Mój plan na naprawę Polski" ("My plan to fix Poland") must be playable in full. The set: the files `razem`, `konfederacja`, `korona`, `korwin` and `mem` in `data/library` (demands, sources, expected effects written down before measuring).

- **The whole programme at once:** the player pastes a list of points, and the game splits them into laws, diplomatic and military actions and conditions ("in case of refusal…"). Every point shows what the game will do with it and waits for consent.
- **Measurement:** in Polish, with typos and colloquially. We count the points understood, feasible, and those that changed the world in the expected direction.
- **Assessment of realism:** the same world with the programme and without it for 5 years, two seeds; GDP, prices, unemployment, debt, approval, protests and relations compared with expectations.
- Absurd ideas work in earnest: a law passes or not, can be enforced or not, and the world reacts.
- **Ready-made scenarios (wish of 24.12.2026, done):** the same programmes are offered in the main menu under Scenarios, to be watched in observer mode or played; `crates/ni-server/src/programme.rs`, described in the README.

## Stage after assembling v1: weather, disasters and crisis management

A wish of 23.12.2026. It starts when the economy is calibrated and all systems work together.

- **Weather:** every month each region has temperature and precipitation against the norm for its climate and season, with continuity between months and neighbours (a drought lasts and covers several states). The warming trend depends on emissions in the game.
- **Effects in the economy:** yields of cereals and other crops, fodder and livestock, water for hydro and nuclear plants, wind and sun, gas and electricity use in winter, river shipping. Food prices follow from the ordinary market, without separate multipliers.
- **Disasters:** drought, flood, fire, hurricane, earthquake, heat wave, frost, epidemic, industrial accident. A region's risk follows from data (coast, rivers, faults, climate), and the scale of losses from infrastructure, services and earlier spending. Weather disasters follow from the state of the weather, not from a separate draw.
- **Crisis management:** warnings with uncertainty, evacuation, troops, state reserves, money for reconstruction, a request for foreign aid and its acceptance, a statement to the people (truth, reassurance, silence). Beforehand: levees, reservoirs, fire service, warning system, crop insurance.
- **Politics and people:** the government is judged for preparation and response, the region remembers, inquiries, theft of aid by specific people, refugees, food export bans, bread riots.
- **Map and interface:** weather and crop layers, disaster markers, a crisis panel with decisions and a loss counter.

## When I will consider v1 ready
- Money and goods do not disappear or appear out of nowhere (automated tests on every change).
- A year without shocks stays close to the starting data, and 50 years in observer mode pass without a crash. The same mode also works without a window, in series of games with a report for tuning the balance.
- The scenarios pass: a nuclear bluff, a leak from the only insider, a law in your own words, blackmail, a coup, a gas embargo, a crypto theft by cyberattack, and tax audits after which the people of a large firm turn against you.
- A game from the menu to the final assessment works with a model, with the APIs of at least two providers (if you supply keys) and without AI.

## Risks and decisions for you
- **Restart the laptop before the start:** the NVIDIA driver has mismatched versions and the card does not respond now.
- Named characters have the full network and memory (a few dozen to a few hundred per state), and the rest of society reacts as groups. Relations are computed by an algorithm, a language model only acts them out, so the scale does not depend on the speed of the AI.
- The 3D map and the model share the card's memory. If space runs out, part of the model moves to the processor and answers slow down. With an API this problem disappears, because the card renders graphics only.
- I will model the great powers and all of Europe most accurately: industries, regions, resources, networks, regime, party landscape and tensions checked state by state. The other playable states are built from the same data, but with less manual correction. Names of firms and people remain fictional.
- The shadow economy has weak data by nature, so its size will be an estimate, clearly marked in the files.
- To be confirmed: the start date, the list of states and the limits of brutality.

## Queue after 24.12.2026: war, technology, historical starts

Agreed on 24.12.2026: Fable designs features and runs periodic audits, the work is done by Opus 5.6 subagents, at most four at a time. Characters, parties and firms remain fictional in the historical starts too.

1. The economy in the long run (in progress): world prices without a seesaw, wages following productivity, states with high inflation, the frequency of banking crises. Condition: 40 years without a player without falling apart.
2. Armed forces (`ni-military`): formations with equipment by type, commanders as people, a front by region with terrain and weather, supply over the transport network, mobilisation, occupation and resistance; the battle simulation core for the tactical view.
3. Technology (`ni-tech`): the level of every field as a development year (`Tech::year`), spending, personnel, diffusion, espionage, breakthroughs to unlock, races and megaprojects.
4. Historical starts in stages: dates after 1991 on today's borders and World Bank data (2000, 2008, 2014, 2022), then the Cold War with states assembled from regions, and finally 1936.
5. Air force, navy and total war (raids on the network, power plants and firms, blockades), nuclear weapons and the escalation ladder.
6. Arms industry and arms trade: programmes with delays, equipment designs, licences, embargoes, mercenaries.
7. Tactical battle view in the client: a simulation with the commander's orders, markers instead of models, the option of automatic resolution.
8. Civil wars and non-state actors; international organisations; religion; pandemics; cities and regional development; a state of your own and map editing before the start; paths to victory and a ranking of powers.
9. Fable's ideas added on 24.12.2026 (after the owner asked what else is worth simulating):
   - Economic warfare as a full toolkit: a speculative attack on another state's currency, a debt trap, hostile takeovers of strategic firms, control of chokepoints (semiconductors, rare metals, grain, straits), cutting off from the payment system, secondary sanctions.
   - Crisis room: short crises counted in days (a missile crisis, a kidnapping, a nuclear accident, a bank run, an assassination attempt) with decision branches, time pressure, incomplete information and conversations with people on the other side.
   - Health, age and succession of leaders: illness, incapacity, the struggle for succession in autocracies, regencies, political testaments.
   - State capacity: a law does not work at once or in full; implementation depends on the administration, corruption and the resistance of officials, and the player sees how much of the law has actually taken effect.
   - Generations: cohorts carry the views of their youth (war, crisis, prosperity), so the effects of decisions return after 20–30 years at elections.
   - Information warfare: narratives as entities that spread, compete and fade; social media, troll farms, censorship and its costs.
   - Chronicle of divergence from history: in the historical starts the newspaper and the final assessment show how the player's world differs from the real course of events.

### State of the queue (24.12.2026, evening)

Done and merged: land war (`ni-military`), technology (`ni-tech`), the 2000/2008/2014/2022 starts, international organisations (`ni-nations/src/orgs`), the first round of the long-run economy, air force, navy, strategic strikes and nuclear weapons, the tactical battle view and the war on the map, the first version of religion, pandemics and generations. The repository is published on GitHub. In progress: refugees and displacement in society; the second round of the economy (technology hooks, catch-up growth, arms orders, blockade, Fund credit, historical starts, 40–50 years); territorial changes in the core; state capacity, succession of leaders and the crisis room.

Next, in this order:
1. English pass over the code base (rule of 24.12.2026 in `CLAUDE.md`): server errors, test and tool output and remaining documents in English, Polish only in the localisation files; names transliterated per language.
2. Civil wars and non-state actors: guerrillas, militias, terrorist organisations, cartels, mercenaries; control of territory without a state; outside support; proxy wars. Requires territorial changes. First version built on branch `conflict` (`crates/ni-conflict`, see "Armed movements and disputes" in SPEC §9). Left for later: movements as sides of the tactical and front model (today only a declared state fights on a front), tactical battles against rebels, amnesty and accords as laws, movements that split and merge, UN sanctions aimed at a movement, hostage taking by movements in the crisis staff.
3. Arms industry and arms trade on the economy's order API: equipment designs, licences, offsets, embargoes, the second-hand market.
4. Paths to victory and the ranking of powers; a state of your own and map editing before the start; cities and regional development.
5. The rest of item 9 (Fable's ideas): economic warfare, information warfare (in progress), the chronicle of divergence from history.
   Economic warfare includes **borders and transit** (asked for on 24.12.2026): separate regimes for people, goods and transit on every land border, closing single crossings (the `closed` flag of network edges exists but nothing sets it), airspace and overflight bans, transit fees, permits and quotas, pipeline transit and shut-offs, blockades of crossings by protesters; effects through the transport network (detours, dearer transport, shortages in third states, smuggling), retaliation and disputes in organisations.
6. Cold War starts (1992, 1985, 1962), then 1936.

### State of the queue (25.12.2026, morning)

Done and merged since the evening: the second round of the economy with its final report, personal interest, god mode, civil wars and interstate war onset, the newspaper with world news and name cards, the English pass, borders and transit. In progress: a state that runs itself (branch `cabinet`), scenarios (branch `scenario`), the stock market (branch `stocks`).

Left open by the economy's final report, for a third round after the stock market:
- Output follows demand too easily: a gift of 40% of GDP to households lifts prices by 16% and the dollar by 26% in thirteen months, and real GDP rises by up to 13% on the way. The lesson on printing money is built on what is right today, money for the budget against purchases of bonds, and says on screen that nobody flees from money here.
- Leaving the euro costs Italy nothing in output after two years.
- Two cases of high inflation without an own currency (Antigua 41%, Lesotho 28%) in 40-year runs.
- Lasting unemployment above 15%: Bosnia, Belarus, the Bahamas on one seed; at times Ukraine, France, Iran, North Macedonia, Slovakia.
- China's public debt reaches 199–240% of GDP because its government keeps stimulating.
- Historical starts: China and India too slow from 2000, Russia and Brazil too fast from 2008 and 2014, the debt of the United States falls from 2000, Poland's unemployment too high from 2014.
- Tests of the economy take about 250 s; the target is 90 s.
- Outside the economy, found by reading: repeated wage cuts and waves of nationalisation by AI governments (`ni-politics/src/agenda.rs`), `Act::Capital` taking 4–16% of firms' cash at once (`ni-people/src/react.rs`), `leave()` leaving only the treaties named like the bloc (`ni-nations/src/diplomacy.rs`).
- Found while building the scenario library (25.12.2026), not fixed: closing the Strait of Hormuz alone does not move the oil price (since the second round of conflicts the strait stays closed and the flow stops, Gulf exports of crude fall by half within two months, but `trade.world_price` moves by less than one per cent: the price side is left to the economy); world GDP in dollars jumps when the dollar or the United States collapses (352 against 129 trillion), so the world total needs a measure that does not hang on one currency; Japan's unemployment rises from 1.5 to 6.4% in three ordinary years; trust hardly affects the economy or approval; heat and drought cause almost no migration, the leader of a coalition makes peace for all its members without asking them (both fixed in the second round of conflicts). Hunger that kills nobody goes to the public-health branch.
- Scenarios left out until the mechanisms exist: one world currency (the game has a common currency only for the euro), Black Thursday (needs bubbles and margin debt from the stock market).
- Finished arms orders arrive in the forces since the second round of conflicts (`upkeep.rs::gear`).

### State of the queue (25.12.2026, evening)

Done and merged since the morning: the scenario library, drafts from a question, and the second stage of the state that runs itself (skills in eight fields, standing committees, committees of inquiry, the `pin` flag of scenario steps). In progress: the stock market and public health.

Left open by the second stage of the state that runs itself:
- Committees of inquiry come out at 0.45–0.52 a year in parliamentary states on two seeds of twelve years, against 0.63 for the Bundestag and 0.7–3.5 elsewhere: the lower end. Almost all of them concern corruption, scandals, the services and the previous government; an epidemic opened none, banks, shortages and the use of force a few at most. A lost battle opens none, only a finished war.
- The share of deputies that can force an inquiry in eight states was written from memory and has no source in `data/SOURCES.md` yet. For states without a free parliament there is nothing to compare the frequency with.
- Turkey on seed 2 ends twenty years with a debt of 98–100% of GDP under ministers against 76–84% otherwise; seed 1 shows no such gap. Two seeds do not settle whether the finance minister borrows too easily.
- The spread between two runs of the same state reaches seven points of approval, mostly from waves of refugees and unemployment, so run-against-algorithm tables need more seeds before they prove anything.
- Constants of skills, the taste of the head of government in appointments and the strength of committee amendments are estimates, not measurements.
- Screenshots of the pin button in the scenario editor and of the committee reading next to a bill were never taken.

Merged later the same evening: the stock market in full (crate `ni-market`, the Exchange panel) and public health (burden of disease, hunger, known diseases, pathogens with a race for a cure). In progress: the second round of conflicts with piracy (`conflict`), the third round of the economy with chokepoints and supply chains (`economy3`), Taiwan as a full state with its family of scenarios (`scenario`). Waiting for a free place: sound, music and the decisions that come to you.

Left open by the stock market (the economy's third round, stage B):
- The world economy is slightly worse with the exchange than with it asleep: median unemployment 0.3–0.5 points higher on both seeds of forty years, sovereign defaults always a few more. The cause is not isolated.
- In hundred-year runs of the economy alone, with or without the exchange, the economy falls apart after year 45–50 and unemployment is near 48 per cent by year 100. The cause is not known.
- World market value reaches 243 per cent of GDP on one seed; falls by a third come about eight times a century against five or six; returns are too predictable from month to month; correlation between markets is lower than in World Bank data; delistings after bankruptcy are rare; some markets jump in the first year because their starting valuation does not fit.
- Firms of states without an exchange cannot list abroad. All constants of `ni-market` are estimates fitted to statistics of real markets; the shares of foreign holders and the size of eleven European exchanges were written from memory.

Left open by public health:
- The slump and the rebound of world product in a pandemic of the COVID kind are twice too strong (−5.9 then +12.4 per cent against −3.1 and about +6), and deaths are about half too high (24–26 million in two and a half years against 14.9 million excess deaths in two).
- Life expectancy after 2027 rises by 0.28 years a year where the United Nations expect about 0.15.
- A nuclear winter is far too mild: six degrees of cooling cut harvests by a fifth and kill nine million by hunger in a year, where the literature gives a loss of most calories and deaths in billions. A large eruption is too mild as well.
- Vaccine inequality is weaker than in 2021. The historical starts of 2008, 2014 and 2022 were not measured against the record, nor a forty-year path.
- In the 2000 start Ethiopia's only region is occupied in the second year and its economy goes to zero; Rwanda, Congo, Iraq, Moldova, Tajikistan, Zimbabwe and Angola collapse in a similar way. Second round of conflicts: the occupation is fixed (an army whose state has one region counted as cut off in its own capital), `tests/starts.rs` checks every historical start for it. Not checked: whether the economies of the other states still collapse without a war.
- What conflicts still miss after the second round (`docs/SPEC.md` §9, example `conflicts`): too few conflicts that start for the first time and too few that end within a year, restarts within ten years too frequent, internationalised ones too small, no strikes at a distance between states without a common border, displaced people at the start of the game not loaded from UNHCR.
- `ni-politics/src/reform.rs` judges the harm of a law to health only through the old single figure, not through the new channels (smoking, drink, diet, air, mind, vaccines, germs).

## Playability: explanations everywhere, a tutorial, guidance (approved 24.12.2026)

Today only the figures of the top bar say what they are and where they came from (`world.explain`). The rest of the client has a few dozen plain tooltips, no glossary, no tutorial and no list of what needs attention, although the server already keeps chains of causes.

1. **Nested cards.** One shared mechanism: every number, term, person, party, law, region and button has an explanation topic. The card on hover says what the thing is, what it is now, what it is made of (components with causes), how it has moved, what it affects and what the player can do about it. Words inside a card are live too and open the next card; a card can be pinned (a moment without moving, or a key), Esc closes. "What can I do" leads to the right panel or action. Partial knowledge holds: about a foreign state the card shows only what intelligence knows.
2. **Server.** `world.explain` generalised to any topic and subject: value, components, trend, effects, levers. Every module exposes the breakdown of its own quantities. A coverage test: every number shown in a panel has a topic, components add up to the value, and texts exist in both languages.
3. **Compendium.** A searchable encyclopedia built from the same texts as the cards. Terms in the newspaper, the chronicle, events and descriptions of laws become links.
4. **Tutorial.** A guided first game, "The first hundred days" (Poland 2027), skippable at any moment. Chapters with goals detected from the state of the game, not from clicks in set places: the state of the country, the budget, a law, a conversation with a minister, a crisis, the end of a turn. The guide is the head of the chancellery, a real simulated person. First-time hints in every panel, with highlights.
5. **Guidance in a normal game.** A list of matters that need attention (bills waiting, a crisis, a hole in the budget, unused political capital, treaties about to expire); a summary of the turn that says what changed and why, with links to cards; a preview of effects before a decision is confirmed (whom it touches, what it costs, who will object); settings for the tooltip delay and the font scale.

Order: A — the core of the cards, the server contract and coverage of Cabinet, Economy and Finances; B — coverage of the other panels and the map; C — the compendium, the attention list, the turn summary and the preview of effects; D — the tutorial, last, when the cards work. Checks: the coverage test, screenshots of cards in both languages, a scripted run of the tutorial from start to end, a card opening in under 100 ms and no effect on the time of a turn.

## Personal interest and the stock market (asked for on 24.12.2026, to be built in full)

Two linked features. The stock market goes first because private fortunes are held in it.

**A. Companies and the stock market** (`ni-economy`, starts when the long-run economy round is handed over)
This is a main system of the game, not an ornament (confirmed on 24.12.2026): it gets its own agent for as long as it takes, it is built on real mechanisms (an order book, holders with balance sheets, valuation from cash flows and rates) and it is accepted only when a long run of the whole world reproduces what real markets show: returns on shares above bonds over decades, yearly volatility of an index around 15–20% with calm and wild periods, price to earnings mostly between 8 and 30, crashes of a third or more a few times a century and falling together across markets, small markets more volatile than large ones, dividends smoother than profits, IPO waves at market peaks, and firms that actually go bankrupt and are delisted.
1. Company finances that react to the world: demand from its real customers (households, other firms, the state, export markets), market share and brand, costs, debt and its rollover, investment plans, dividends, buybacks and share issues; events hit single firms (strikes, scandals, sanctions, cyber attacks, disasters, lost contracts, court rulings).
2. Shareholders as real holders: founders and families, managers, households, pension and investment funds, banks, the state, foreign investors, oligarchs; registers, voting power, free float.
3. Price formation by orders, not by a formula alone: fundamental value from expected profit and the interest rate, sentiment, momentum, liquidity, margin debt; short selling; trading halts.
4. Exchanges and indices per state, listings and delistings, IPOs and privatisations through the exchange, takeovers and mergers, hostile bids, bankruptcies and restructurings, rating changes.
5. Booms and crashes that come out of the model: bubbles, margin calls, contagion between markets through foreign holders, flight of capital, the wealth effect on consumption, pension funds losing money, bank losses on collateral.
6. The state as actor: regulation (insider trading rules, short-selling bans, limits on foreign ownership, golden shares), capital gains and transaction taxes, rescues and nationalisations, a sovereign fund, the central bank buying assets.
7. Client: an exchange screen (indices, movers, sectors), a company card (finances, owners, customers, news, price history with the events that moved it), a screener; explanations of every price move.

**B. Personal interest** (`ni-people`, `ni-politics`; starts when a slot frees, uses the ownership register)
1. The leader's private fortune: salary, declared and hidden assets, shares, property, family members' holdings, accounts abroad, shell companies, crypto.
2. Taking: bribes offered for contracts, laws, permits and appointments by firms, oligarchs and foreign states; kickbacks on public projects; skimming state firms; insider trading on one's own decisions; favours for relatives. Every offer comes from a simulated person with an interest, and every taker and go-between can talk.
3. Giving: paying deputies, judges, officials, journalists and foreign politicians from the private purse or through a patron who then expects something; campaign money.
4. Risk: asset declarations, the anti-corruption office, prosecutors and courts as far as they are independent, journalists following the money, leaks by insiders, foreign services collecting the same material as leverage, sanctions on private assets, what happens after losing office (immunity, trial, exile with the money).
5. Everyone plays the same game (asked for on 24.12.2026): every simulated person, at home and abroad (ministers, deputies, judges, generals, officials, journalists, businesspeople, rulers of other states), has a private fortune with the same kinds of assets, earns, spends and invests it by character and position, buys and sells shares (also on what they know from office), takes and gives bribes, and leaves the same trail. The level of this in a state follows its corruption data and its institutions. The player can investigate, expose, press or join in; a clean leader gains trust and loses allies who expected to be paid.
6. Client: a private ledger only the player sees, offers as conversations, the trail each deal leaves, and how exposed the player is.
7. What the money is for (asked for on 24.12.2026): every purchase does something in the simulation and can be found by those who follow the money.
   - Survival: a private guard, a bunker and a double (chances in an attempt on the leader's life), the best doctors abroad (the leader's health and years), a second passport and a house in a safe state (what a lost office or a coup ends with), lawyers and shell structures (harder to trace).
   - Power: a newspaper, a television station or a platform bought through a front; a football club or a foundation for popularity; party coffers and campaign money; the loyalty of commanders, judges and governors; lobbyists and friendly experts abroad.
   - Dynasty and legacy: schools and posts for the children and a groomed heir, a monument, a mausoleum, a ghost-written memoir and a commissioned film, all of which count in the final assessment of the reign.
   - Show: residences, a yacht, a plane, an art collection; they please the court and enrage the street when they come out.
   - Interface skins bought with the private fortune: a gilded palace office, cold marble, a field tent, an ascetic's cell; items for the desk and the trophy cabinet earned by deeds. A skin is visible only to the player, but what it stands for (the palace) exists in the world.

## The newspaper: the world, and who is who (asked for on 25.12.2026)

- **A world section in every issue.** The most important events abroad of the past month, chosen as an editor of that country would choose them: weight by how large the event is, how large and how close the states involved are, and how tied they are to the reader's country (trade, alliance, enmity, a shared border, a diaspora). A war, a coup, a default, a pandemic or the death of a great power's leader reaches every paper; a cabinet change in a small distant state reaches none. The paper's own slant and the state's press freedom apply as to home news, and a story planted abroad can arrive through this section. The paper never prints what only the foreign government knows.
- **Every name explains itself.** People, firms, parties, organisations, media, armed movements, states and places in an article are links: hovering shows a short card (who this is, office or role and since when, party and side, country, one line on why they matter to the reader, a portrait or emblem), clicking opens the full panel. All names are fictional, so the first mention in an article also says the role in words ("the finance minister, X"). The same links work in the chronicle, in decision windows, in conversations and in event texts, through the explanation cards that already exist. A card about a foreigner shows only what the reader's state can know.

## Public health as a real factor (asked for on 25.12.2026, to be built)

What exists: epidemics are pathogens with their own spread, lethality by age, hidden cases, mutation and a vaccine race per state (`ni-society/src/plague.rs`), and there is a first model of addiction, drug resistance and care (`ills.rs`). What is missing is health as a state of the whole population that everything else moves and that moves everything else.

**The health of a population.**
- A burden of disease per state and social group, by cause: heart and circulation, cancer, diabetes and obesity, lungs, infections, mental illness (depression, anxiety), addictions, injuries and suicide. Each has its own causes in the simulation: age structure, income and diet, tobacco and alcohol (and what the law does about them), air and water, work (hours, accidents, insecurity), loneliness and the breaking of communities, war and displacement, and the reach and quality of care.
- Unemployment and insecurity raise depression, addiction and suicide with a delay, long unemployment more than short; a crash leaves a mark for years. Mental illness in turn lowers work, raises absence and early retirement, and feeds anger and radical politics.
- Consequences everywhere: life expectancy and deaths by age in demography, sick days, productivity and the size of the labour force in the economy, the cost of care and of disability in the budget, mood and trust in opinion, fitness of recruits in the army.
- Tools for a government: prevention and screening, vaccination programmes, taxes and bans on tobacco, alcohol, sugar, rules on air and food, mental-health care, the size and pay of the medical professions, public or private care and who is left out of it. Results come slowly and voters do not thank for a disease that did not happen.

**Pathogens instead of a "pandemic crisis".**
- Every outbreak is a particular pathogen: a known one (flu, measles, cholera, tuberculosis, malaria, HIV, plague) with existing vaccines or drugs, where the question is coverage, stocks, money and whether anyone resists treatment; or a new one, about which at first nobody knows how it spreads, how deadly it is or whom it kills.
- A new pathogen has to be worked out in steps that cost time and resources: noticing it (surveillance, and whether the state of origin tells the truth), identifying and sequencing it, tests, treatment protocols, a vaccine or a drug, factories, doses, delivery, and getting people to take it. Knowledge improves with cases and research; early decisions are made half blind and are judged later.
- The world has to work together or pay for not doing so: sharing samples and data, pooled research that goes faster than national races, agreements on who makes and who gets doses, money for poor states, a health body with or without teeth. States can also hoard, outbid, close borders, steal research, hide deaths or blame a rival, and a pathogen left alone in a poor region comes back changed.
- The same pathogen stays in the world afterwards: endemic, seasonal, returning in new strains, or eradicated by a campaign that takes decades.
- Old diseases return when their causes return: measles when vaccination falls, cholera in war and flood, tuberculosis with poverty, resistant bacteria when antibiotics are overused.

**Measured, not tuned.** Burden of disease by cause and income against the Global Burden of Disease figures; life expectancy by state against the record; the rise of suicides with unemployment against the studies of 2008–2010; how often a pandemic of a given size arrives per century; time from the first case to a vaccine and to half the world dosed, against 2020–2022 and against earlier diseases; excess deaths by income and by policy.

## A state that runs itself (asked for on 25.12.2026, to be built)

The player leads; the player does not administer. By default the government governs: ministers, the central bank, the general staff, the services and the diplomats do their work every month as well as they are able, and the leader steps in when a decision is large, when something comes to them (the section below), or when they have an idea of their own. Today a player can hand 13 domains of law to ministers (`politics.delegate`); this turns that exception into the rule and extends it to every system.

**Who does what without being asked.**
- Each office has its routine: the finance minister drafts the budget and keeps to the deficit, the economy minister answers a slump or a shortage, the central bank sets rates within its mandate, the foreign minister keeps up relations, answers ordinary proposals and renews treaties, the defence minister and the chief of staff buy, train, deploy and plan, the interior minister polices and answers disorder, health answers an outbreak, the services run collection and counter-intelligence, regional governments run their regions.
- They act by their own views, skill, loyalty and interests, inside what the law, the budget and the coalition allow. A minister of another party pursues that party's line; a corrupt one steers contracts; a loyal one asks first; an ambitious one builds a base of their own. This is the same machinery that already runs the AI states, pointed at the player's own cabinet.
- The leader steers by direction rather than by lever: priorities for the government (a short ranked list: growth, prices, order, the army, the alliance, the election), instructions and limits for a minister ("no new taxes", "never below 2% on defence", "ask me before anything that touches the unions"), and the choice of people. Changing a minister is the strongest lever there is.
- **The player is always in command.** Ministers take the wheel only where the player has let go of it, and only to spare the player the routine; they never overrule. Whatever the player sets by hand (a tax rate, a budget line, a deployment, an answer to an envoy) is pinned: no minister changes or undoes it, they plan around it, and it stays until the player changes it or releases it back to them. A minister who disagrees can say so, warn of the cost, ask to be relieved, or in the end resign or talk to the press, as people do; none of that alters the decision.
- How much to hold personally is set per field and can be changed at any time: from "I do everything myself" (the game as it is today, every lever by hand) through "ask me about what matters" to "run it and report". The player may micromanage one field in full and never open another, and may reach into a delegated field for a single decision without taking the whole field back.
- What reaches the leader: decisions above a threshold of money, risk or irreversibility; disagreements inside the cabinet; anything a minister is afraid to own; and a monthly report in plain words of what each minister did and why, with the reasons a card can open.
- An autocrat, a president and a prime minister of a coalition do not hold the same reins: what can be ordered, what must be bargained for and what others can simply do against the leader follows the constitution and the balance of power.

**Skill.** People differ in what they are good at, not only in how good they are. One number of competence becomes several: economics and finance, law and administration, diplomacy, military command, security and intelligence, public speaking, organisation and party work, a field of expertise (medicine, engineering, science), and experience in the present post that grows with years in it. Skill comes from education, career and age, shows only partly before someone is tried (a brilliant professor can be a poor minister), and decides the quality of what they do on their own: a weak finance minister misses the forecast, a weak general loses the battle the numbers should have won, a weak spokesman turns an incident into a scandal. Loyal and able is rare, and the choice between the two is a real one for every appointment. The same holds for every person in the world: officers, judges, editors, managers, the heads of services.

**Committees of the chamber.**
- Standing committees by field (finance, defence, foreign affairs, justice, health, and so on) through which bills pass: members are real deputies, the chair matters, a bill can be amended, delayed or buried there, and experts and lobbyists appear before them.
- A committee of inquiry is called when an affair comes out or something goes badly wrong (a scandal, a disaster handled poorly, a lost battle, a bank collapse, deaths in custody): who has the votes to call it, who sits on it and who chairs it are fought over. It summons ministers, officials and the leader, demands documents, hears witnesses who may talk, lie or refuse, leaks to the press, and ends with a report: clearing, blaming, recommending dismissal, sending the matter to the prosecutor, or starting removal from office.
- The government can cooperate, stall, withhold papers, discredit the chair, bargain with members or let a minister take the fall; every one of these is seen by someone and has its price. In a state without a free chamber the same role is played, more quietly, by the party's control commission, the security service or the palace.
- AI states have them too, and their findings are news abroad.

## Decisions that come to you (asked for on 24.12.2026, to be built with sound and music)

Matters that need the leader arrive on their own, as in the event windows of Paradox games, instead of waiting in a panel to be found: a private offer, a coalition partner's demand, a minister asking for money or threatening to resign, a party congress with a motion, a delegation of strikers, a general asking for leave to act, a court ruling to obey or defy, a foreign proposal or a threat, a journalist asking for comment before publishing.

- Nothing comes from a deck of random events. Each matter is raised by a simulated person or body with its own motive, at the moment the simulation gives them a reason, and the same matter would exist if the player never looked: ignoring it is a decision with a default outcome and a date.
- A window shows who is asking and why, two to four answers, and for each answer what the simulation expects (who gains, who loses, what it costs), with explanation cards on every term; "talk to them" opens the conversation, "decide later" puts it in a tray with its deadline.
- Urgency decides the form: a window that stops the turn for what cannot wait, a notice in the corner for the rest, a line in the tray for small things. The player sets how much is allowed to interrupt, and can leave whole classes of matters to a minister, who then decides by their own views and loyalty.
- One inbox for everything that already raises its hand today (crisis alerts, battle alerts, offers of bribes, threats with a deadline, bills waiting for signature) so there is a single place and a single habit.
- Each class of matter has its own sound, which is why this is built together with sound and music.
- The AI states face the same matters and answer them by the same rules.

## Large assets (decided on 24.12.2026, set up on 25.12.2026)

Git LFS is on since work on sound began. `.gitattributes` sends audio (`ogg`, `wav`, `mp3`, `flac`), sound fonts, 3D models (`glb`, `blend`) and video to LFS; images and the map data stay in ordinary git, because moving them would mean rewriting history. Whoever clones the repository to work on it needs `git-lfs` installed; without it audio files arrive as small pointer files. The release workflow fetches LFS objects through a cache, so that a build does not download them again and use up the account's LFS bandwidth.

## Sound and music (asked for on 25.12.2026, to be built)

- **Buses and settings**: master, music, effects, interface, ambience; a slider for each, silence when the window loses focus if the player wants it.
- **Effects**: made for this game and reproducible from a script in `tools/`, so that there is no licence to track: the interface (press, hover, open and close, confirm, refuse, error), the turn (end of turn, a month passing), the state at work (a stamp under a law, a gavel at a vote, coins, paper for the newspaper), the map (select, zoom), war (guns far away, a siren), disasters, the exchange bell. One sound per class of matter that comes to the player, so that the ear knows who is asking before the eye does.
- **Music that follows the state of the world** as the player's state lives it: calm, unease, crisis, war, mourning after a defeat, relief, and a theme for the menu, chosen by a director that reads the simulation (stability, war, crisis staff, markets) and crossfades; never a playlist on shuffle. Pieces are original, written as scores and rendered with instruments under a licence that allows it, every source and licence in `tools/installer/NOTICE.txt`. The player can drop their own files into a folder per mood.
- **Budget**: Ogg Vorbis, the whole soundtrack within a few dozen megabytes, so that the installer and the automatic update stay light.
- Built together with *Decisions that come to you* below, which needs the sounds.

## God mode: the observer who intervenes (asked for on 24.12.2026, to be built in full)

Observer mode grows into a god simulator: the AI runs every state and the person at the screen can do anything to the world and watch what follows. Today the editor can set a value, give money, hand over control, move a border and launch a crisis; this replaces that with a full set of powers.

**Principle.** A power is not an edit of a number. It goes through the same models everything else uses, so the consequences come out of the simulation: a plague released by hand spreads by the plague model, people removed are missing from the labour force, demand, housing and the tax base, a price pushed by hand meets real supply and demand and returns unless its cause is changed too. States, markets and the press react as to any event; they do not know who did it. Every use is written to a log, marked in the chronicle, and can be undone by going back in time.

**Powers.**
1. People: remove, add or move people by region, state, age band and social group (a cull, a baby boom, an exodus, a resettlement), change fertility and mortality, change what groups believe and how angry they are.
2. Disease: release a pandemic with chosen spread, lethality, incubation and place of origin; cure one; hand a vaccine to a state.
3. Nature: weather anywhere for a chosen time (drought, flood, heat, frost, storms), an earthquake, an eruption with a year without summer, a warmer or colder climate, a failed or a record harvest, water in a river basin.
4. Resources: discover or exhaust deposits of oil, gas, ores and water; ruin or enrich soil.
5. Markets and money: move a world price or a stock of any good, sink or lift a currency, crash an exchange, cancel or impose a debt, give or take money, break a bank.
6. Technology: grant or remove a breakthrough, set a field's development year for a state or for the world, leak a secret technology.
7. Politics and persons: change a regime, a ruler, the support of parties; make a person die, fall ill, recover, change views or learn a secret; trigger an election, a coup, a revolution, a scandal.
8. War and diplomacy: start or end a war, set relations, make or break an alliance, close a border, arm or disarm a state, hand out or remove nuclear weapons, fire one.
9. Information: plant a story anywhere, reveal a secret to the world, silence the press of a state.
10. The map: move regions between states, create a state, dissolve one, merge states.

**Experiments.**
- Fork: from any moment, run two or more branches of the same world, one with the intervention and one without, for a chosen number of years, and compare them side by side: curves, tables of differences, the list of events that happened in only one branch.
- Repeat: run the same experiment on many seeds without a window and report the average and the spread, so that "what does a pandemic do to trade" has an answer that is not one lucky run.
- Keep: experiments are saved, named and exported as tables; an intervention list is a scenario file (see below), so anything done by hand can be shared and replayed.

**Watching.** Every secret is visible, every figure has its reasons, anything can be followed (a person, a firm, a region, a price); a world dashboard with the yearly record; time controls with pause, speed and going back to any earlier month.

**Client.** A toolbar of powers and a brush on the map: pick a power, its strength and duration, and paint it on regions or states; forms only where a brush makes no sense. The same powers are available in an editor game where one state is played.

**Order.** (1) The layer of operations with checks and tests, shared with the scenario format; (2) the toolbar, the brush and the log; (3) forks and comparison; (4) repeated runs and export; (5) the remaining powers. Each operation needs a test that the world stays sound after it (no broken sums, no negative people) and that its consequences reach the other systems.

## Lessons in economics (asked for on 24.12.2026; engine and five lessons built on 26.12.2026)

A set of lessons in the main menu that teach how an economy works by letting the player do it, each built on a real case. A lesson is a scenario with a narrator: a prepared world, a few steps the player takes with their own hands, the curves that follow, and the same thing as it happened in history beside the simulated result.

- First lessons: printing money (Weimar 1923, Zimbabwe 2008, and why 2009–2019 printing did not end the same way), interest rates and inflation (Volcker 1979–1982), a fixed exchange rate that breaks (the pound in 1992, Argentina 2001), debt in a currency you cannot print (Greece 2010), a bank run and the lender of last resort (2008), price controls and shortages (Venezuela, the Polish 1980s), shock therapy against gradual reform (Poland 1990 and its neighbours), an oil shock (1973), a housing bubble (Japan 1990, Spain 2008), tariffs and who pays them, the minimum wage, the Laffer curve and where it does and does not hold.
- Each lesson says what the model simplifies and where economists disagree, and shows both readings where they do; a lesson never claims more than the simulation and the record support.
- Lessons use what exists: explanation cards for every term, the operations of god mode for the set-up, forks to show "with and without", the chronicle of divergence for the comparison with history.
- A free sandbox at the end of each lesson, and a short list of things to try.
- Built: the engine (`crates/ni-server/src/lesson`), the format for lessons as data (`docs/LESSONS.md`), the record of twelve cases (`data/lessons/history`), and the lessons on printing money, stopping inflation, a fixed rate that is too strong, the rescue of the banks and tariffs.

### What was measured (26.12.2026)

Every candidate was run first as an experiment (`crates/ni-server/examples/trials`): the same world replayed with the choice, with the opposite and with a harmless law, two or three seeds, at least two states where the case allows it. The harmless law moved next to nothing, because most systems sleep in the world of a lesson (the one exception is the reform trial, where it moved inflation by up to a point after four years), so what separates a lesson from a gap is direction and size against the record. Differences are against the replay without the choice.

| Case | Experiment | What moved | The record | Verdict |
|---|---|---|---|---|
| Printing money | JPN, GBR, POL, TUR: 20% of GDP printed for the budget once; the same every month for a year; bond purchases of 20% | inflation +6.4 to +7.7 points after a year, unemployment −1 and then +1.7 to +3.9; printed monthly, prices +34% in a year and +70% in two; purchases +0.6 (JPN) to +1.6 (TUR) points, refused in GBR and POL | after 2009 purchases hardly moved prices, after 2020 inflation reached 9%; Weimar: prices rise 55 times in the last year before the end | **built**; hyperinflation is not reached, see 1 |
| Interest rates | USA, POL after 30 months of cheap money: 19% held, 3% held, 19% for a year and then 3% | USA, 19%: inflation −2.2 points after 12 months and −5.9 after 24, unemployment +2.4 and +3.9; 3%: inflation +10.4 after 24; giving in after a year: +6.5 after 36 | inflation 11.8% to 3.7% in two years, unemployment to 10.8% | **built** |
| Fixed rate, the pound | SWE, HUN with a currency a third too strong: float, defend, stay | floating: unemployment −4.6 and −2.8 points after two years, policy rate −4.1 and −3.1 after one, dollar +18% and +10% after two, inflation +3.8 (SWE) | the dollar +27% in three months, rate 9.9% to 5.9%, unemployment 10.4% to 8.7% in two years, inflation did not rise | **built**; the fall is slower and dearer than the record, said in the lesson |
| Fixed rate, Argentina | ARG 2000, five years, debt raised by 30% of GDP; the peso let go at once | the board stands with 9 to 14 months of reserves, no run, no default, unemployment 16% to 20%; let go, the peso gains (the dollar −1% after a year, −12% after three) | 2002: GDP −10.9%, the dollar from 1 to above 3, default | needs 2 |
| Debt in a foreign currency | GRC with 167% of GDP: austerity, leaving the euro, half cancelled | yield 6% to 7.6%; austerity: growth −2.4 points and debt to GDP +4.6 to +8.7; leaving: inflation +8.2, unemployment −2.1; cancelling: yield −1 to −3 | yield 29%, GDP −27% from 2007 to 2013, unemployment 8% to 28% | needs 3 |
| Banks, 2008 | USA, GBR 2008, bank capital lost: rescue of 10% and 3% of GDP, money for the budget, bond purchases, nothing | nothing done: unemployment 5.4% to 9.9%, lending halved; rescue: unemployment −4.8 and −4.3 points after two years, debt lower than without it in the end; money printed for the budget: −1.6, then +1.0 | unemployment 6.1% to 10.0% | **built**; the deposit guarantee does almost nothing, see 4 |
| Price caps | ITA, KOR, ESP: food held at 70% and at 40% of its price, fuel at 60%, rent at 70% | the opposite of the textbook: nothing leaves the shelves (rent: 0.8% of demand unmet after three years), real wage +0.6% to +8%, unemployment lower, approval up by up to 39 points | empty shelves, queues and a black market within months to a few years (from memory, not checked against a source) | needs 5 |
| Shock or gradual reform | POL, HUN: firms owned by the state, six basic goods capped at 80%, 18 months of printing; then everything freed at once, or over 30 months | at once: inflation to 31% and 36% within half a year, unmet demand from 2% to nothing, output −20% and −23% in two years, unemployment 17% and 20%, then falling prices; slowly: the same two years later, output −16% to −22%, unemployment 17% and 13% | Poland: inflation above 1000% a year in 1990 and still 44% in 1992, GDP −7.0% in 1991 and +2.5% in 1992, unemployment 14% to 15% | jobs and output are near the record, prices are not: needs 9 |
| Oil shock | USA, JPN, DEU, POL: six Gulf states pump 60% less for two years; the policy rate left to the bank, held at 2%, held at 8% | crude +6% to +20% after half a year, +32% to +68% after one, +85% to +150% after two; inflation +1.3 to +1.7 points, unemployment +1.2 to +1.7 after two years; at 2% inflation +5.3 (USA) and more jobs, at 8% inflation −1.0 and unemployment +4.6 | crude ×3.9 between the averages of 1973 and 1974; American inflation 3.4% to 12%, unemployment 4.6% to 9% | the dilemma of the bank is there, the shock is not: needs 10 |
| Housing bubble | ESP, GBR, USA 2000: no deposit and no limit on instalments, then 40% down after two years | prices +20% to +21% after two years, −23% to −30% against the same boom three years after the brake; unemployment −1.2 to −1.4 and then +1.3 to +3.1; bank capital and credit do not notice | Spain: real prices doubled in ten years and fell by 43% in six, unemployment 8% to 26% | the price wave is right, the bust is not: needs 6 |
| Tariffs | USA, BRA, TUR: 10%, 25%, 50%, 100% on everything; 25% on appliances | 25% on everything: prices +2.3% to +5.5% after a year, real wage −0.7% to −2.9%, customs revenue +70% and more, unemployment +0.4 to +0.6; on appliances: their price +5.8%, imported share −4 points, nothing else moves | washing machines 2018: +12% in five months, then about +7% for a year, all prices +2% | **built** |
| Minimum wage | FRA, BRA, CAN: none, 65% and 85% of the average wage | nobody notices: unemployment moves by 0.4 points at most and in both directions, real wage by 1%, inequality by 0.3 points | higher pay at the bottom, small effects on jobs at moderate floors, disputed above | needs 7 |
| Laffer curve | DEU, POL, KOR: all income taxes ×0.4, ×1.5, ×2, ×3 | revenue rises at every step (DEU +8%, +18%, +23% after a year; +5%, +10%, +12% after three) and never turns; ×0.4 returns a third of its cost by the third year | revenue peaks somewhere between 60% and 75% for the top rate in most estimates (from memory, not checked against a source) | needs 8 |

### What the economy must gain first

Numbered as in the table. Each gap was traced to the line where the path ends.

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

## The great audit of the economy (asked for on 26.12.2026)

The owner's words: the game is to be a very exact simulation, so the economy has to be audited until it can reproduce the cases the lessons are about. The eight cases that were measured and not built are the visible part; the audit covers the whole economy, because a case reproduced on a wrong baseline is reproduced by accident.

**The instrument comes first.** One command, `records`, replays every recorded case and prints the model beside the record with its source and a verdict. It is run before and after every change to the economy, and a hand-over shows both tables. A line that passed may not start failing without a stated reason. A lesson is built when its lines pass, never earlier. Four kinds of line:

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

**Rules.** Nothing is tuned by eye and no outcome is set: a constant is derived from data or from a named estimate, and where the builder had to choose, the report says so. Each repair is a hand-over of its own with the `records` table before and after, the forty-year comparison on two seeds beside the old code, the placebo rule for every comparison, and the lessons test. A repair that makes a case pass by a special rule for that case is refused.

**Found by reading the core (26.12.2026), not yet measured.** Each is a reading of the code and a prediction to be checked by the instrument.

- **Expected inflation is written into prices and wages twice.** Every producer price moves each week by expected inflation plus a correction towards cost (`week.rs`, `step = drift + gap * ...`), and every wage grows by expected inflation plus the rest (`state.rs wages_and_growth`). Expectations in turn follow seen inflation with an anchor of 0.9 when inflation is below target and of `0.6 * independence + 0.1` when it is above. The fixed point is the target, but the anchor is lopsided: a push upward is kept, a push downward is pulled back. This predicted inflation above target in calm years. The measurement below did not show it on seed 1: the median state stays between 1.2% and 4.1%. The older finding (Japan 6.7% a year) was on older code and is neither confirmed nor refuted on other seeds.
- **The central bank answers too weakly to inflation.** The rate is neutral plus expected inflation plus at most 0.7 of a gap that is itself half made of expectations (`money.rs exchange`, `raw`), less up to 45% of any rise for a bank that is not independent, reached at 10% to 30% of the distance a month. The slow correction (`lesson`) is capped at about 2.5 points. Against seen inflation the real rate rises by roughly a tenth of a point per point of inflation, where the rule of thumb of the literature is a half. To be measured as a single shock.
- **Hyperinflation is ruled out by ceilings.** Expected inflation is clamped at 500% a year (`x.expected.clamp(-0.03, 5.0)`), wages at +49% a month, the wage rule reads inflation capped at 500%, and what households wish to hold falls to no less than 13.5% of normal (`plans`, `keep`). Poland in 1990 and every hyperinflation of the record lie beyond these. The event called "hyperinflation" fires at 40% a year, which the sources call an inflation crisis; the counts of long runs have been compared under the wrong name.
- **A state can always finance itself.** What the market does not buy of a month's need is issued anyway and put on the books of the banks and the central bank (`state.rs finance`, `left`), for members of a currency union too. Default comes only when interest reaches 42% to 70% of revenue. There is no maturity of debt: the average yield moves by one eightieth of the distance a month, so there is nothing to roll over and nothing that fails to roll. Greece in 2010 paid about a sixth of revenue in interest (from memory, unchecked). This is gap 3 seen from the other side: the missing thing is not a steeper curve but a market that can say no.
- **One bank per state.** Depositors have nowhere to run except abroad; panic lowers lending only (`finance`, `fear`, `credit`). Cash outside banks does not exist as a holding. Gap 4 needs either cash or several banks.
- **Labour reads the wage before tax** and ignores income without work (`labor`, `pull`); property and wealth taxes are levied on fixed shares of GDP by class and not on what anyone owns (`households`).
- **About seven thousand decimal constants** stand in `crates/ni-economy/src`. No list says which are data, which a named estimate and which the builder's choice. The audit does not rewrite them all; each repair lists the ones on its path.

**The calm baseline, measured (26.12.2026).** Twelve years from 2027 on seed 1, sixteen large states, once with only the economy, the exchange, society and politics awake and nobody deciding, once the whole world. Beside it the same figures from World Bank yearly data for every twelve-year window between 1995 and 2024, which contain 2008 and 2020. One seed, so these are sizes to explain, not verdicts. Trial files and scripts: `target/fable/audit` (outside the repository; the instrument takes them over).

| Figure, median of sixteen states | Record, median window | Record, worst window | Economy alone | Whole world |
|---|---|---|---|---|
| Spread of yearly growth (standard deviation, points) | 1.8 | 2.7 | 1.7 | 2.4 |
| Spread of yearly inflation | 1.0 | 2.1 | 1.2 | 2.4 |
| Unemployment, highest minus lowest | 2.8 | 4.8 | 4.0 | 5.2 |
| Unemployment, mean change from year to year | 0.45 | 0.80 | 1.09 | 1.19 |
| Change of unemployment per point of growth | −0.19 | | −0.60 | −0.40 |

- **Unemployment moves two to three times too fast.** With no shock at all, ten states of sixteen change unemployment faster than in their worst recorded window. Japan goes 2.0%, 4.4%, 2.2%, 4.4%, 2.2%, 6.3%, 1.9% (record: 0.34 points a year); Australia goes from 3.5% to 12.8% in two years with inflation at 9% and the policy rate at 7.6%, where the record has no recession for a generation. Unemployment follows growth by −0.60 per point where the record gives −0.19, and by nearly the same in every state where the record runs from −0.02 (China) to −0.61 (the United States). Firms shed and hire as if nobody kept staff through a bad year.
- **Where the speed of unemployment comes from (read on 26.12.2026, not measured).** In `week.rs` a plant needs people in exact proportion to the week's output and sheds 3.5% of the surplus a week, less 2.5 points times `labor_protection`: 84% of a gap closed within a year with no protection, 69% at 0.5, 41% at 1.0. A plant has no cut in hours on the way down (it has 12% of overtime on the way up) and nobody whose work does not follow the week's output. The repair is those two mechanisms and a range of `labor_protection` fitted to recorded slopes by state (Ball, Leigh and Loungani 2017; Ball, Furceri, Leigh and Loungani 2019; both named from memory and to be read before use), tested so that a real shock where protection is low can still cost what Spain lost after 2008. The record median of −0.19 above is pulled down by China and India, whose yearly series barely move; the papers' figure for advanced economies is about twice that, which the instrument has to settle.
- **States swing by themselves.** Growth, inflation, the policy rate and jobs go round with a period of three to four years in the economy alone (Japan's growth: −1.7, +4.0, +2.2, −1.3, +1.7, +4.5, −0.8, −1.3, +4.3). The size of the swing in growth and inflation is that of a record which holds two world crises, produced here by none.
- **World unemployment drifts up**: 5.3% at the start, 6.8% in the first year, 8% to 9% after a decade in the economy alone and 12% in the whole world, where a pandemic struck in 2035.
- **Poland's bank sits near zero for a decade** with inflation around 1% against its target, and deficits of 5% to 7% take the debt from 69% to 104% of GDP. Nobody consolidates in the economy alone; the whole world reaches 110% with the governments awake.
- **Debt grows by more than the budget shows.** Turkey's debt goes from 24% to 82% of GDP while the reported deficit is 2% to 5% and prices rise by 13% to 25% a year: each year 7 to 12 points of GDP of new debt are not explained by the deficit and nominal growth (Brazil 2 to 5, Poland none). Two causes are in the code and neither was separated by measurement: debt in foreign money revalued as the lira falls fivefold, and the part of the yield above a coupon of 8% plus a quarter of the excess, which is added to the stock of bonds without passing through spending (`state.rs budget`, `k`). The second hides about half of the interest bill of a state that pays 20%.

**Who.** The economy round builds the mechanisms, one repair at a time, after stage A of the trade lanes. A second builder, the one who measured the lessons, builds the instrument (lines 1 to 4) and the data of points 6 and 7 without touching the mechanisms, so the two do not write the same files. Fable reads the core of the economy (`state.rs`, `money.rs`, `week.rs`, `bank.rs`, `firms.rs`), judges each hand-over against the table and decides when a lesson may be built.

## Scenarios: a library, an editor and sharing (asked for on 24.12.2026)

A scenario is one small text file: a start (2027 or a historical one), a list of steps applied before the first turn and a timeline of later steps. A step is an ordinary command, a law written in plain words, or an editor operation, aimed at one state, a list, a group or the whole world. Files are data, never code, and are checked before use.

1. **Format and engine**: the file format with a version, selectors, a check that reports every step that cannot be applied, the operations of god mode above as steps, the missing editor operations (regime with a real ruler and heirs, parties, wars, nuclear strikes, blocs and memberships, relations), the timeline.
2. **Editor in the game**: details of the scenario, the list of steps built from the same forms as ordinary actions, a "record what I do" mode in an editor game, a trial run, the report of what was applied.
3. **Sharing**: a scenarios folder next to the saves, import and export of a file, dropping a file on the window, a share code copied to and pasted from the clipboard; the same for saves.
4. **Library**: nuclear war in Europe, nuclear war of the world, the brink, a communist America, a world of crowns, the Intermarium, the fall of the dollar, the closed strait, the plague, the year without a summer, everything private, the broken federation, a bomb for everyone; each with both languages, a test that it loads and runs, and a judgement of realism.
   A second batch, built on the modules added since (borders, information warfare, private fortunes, the exchange): the walls (every border in the world closed to people on the same day), America goes home (the United States leaves every alliance and base), the alliance dissolved, one Europe (the union as a federal state with one army and one budget), one money (a world currency union with one central bank), the jubilee (all sovereign debt cancelled overnight, and what lenders do next), Black Thursday (every exchange at the top of a bubble on margin), the wells run dry (oil and gas reserves at a fifth), the great trek (heat and drought empty whole regions within a decade), truth is dead (trust at the floor, every state running campaigns abroad), the kleptocrat (a leader who owes the office to a patron and has a trail to hide), the empty throne (an old ruler dies in the first month with no agreed heir), one Korea, the strait blockaded.
5. The ready-made party programmes stay and are listed in the same place.
6. **Scenarios from a question (asked for on 25.12.2026).** The player writes a premise in their own words ("what if Russia ended the war in Ukraine today, withdrew its troops and held free elections?") and a language model prepares the simulation from that state.
   - The model does not touch the world. It writes a scenario file: steps from the same vocabulary of operations as god mode and the editor, with selectors and values inside their allowed ranges. The checker of item 1 validates every step; what fails goes back to the model with the reason, and what cannot be expressed at all is reported to the player as "the game cannot do this yet" instead of being dropped in silence.
   - The model sets conditions and the simulation decides outcomes. "Free elections" becomes a lifted ban on parties, a freed press, an election date and a changed regime, not a winner; "withdraws its troops" becomes an end of the war on stated terms, not a guess at what Ukraine does next.
   - A premise is rarely complete, so the draft comes back as a readable list with the model's reading of it and the choices it had to make (withdrawn to which line? is the president still in office? are the sanctions lifted or left to the states that imposed them?). The player answers, edits any step by hand in the scenario editor, and starts.
   - Second-order consistency is the model's job in the set-up and the simulation's afterwards: the draft is checked against the world for contradictions (an election in a state whose constitution has none, an alliance with a state at war with a member) before it is offered.
   - The result can be played, watched, or run as an experiment beside the unchanged world (forks of god mode), and it is an ordinary scenario file: it can be saved, shared and opened by someone who has no model configured.
   - Works with any provider the game supports, local models included; only the premise, the list of operations and the facts of the world needed to aim them are sent. Without a model the editor remains.
   - Accepted on a set of test premises in both languages with the steps they should produce, as the law parser is tested on `ideas.json`, and on a count of how often a draft passes the checker without a human fixing it.

## Taiwan: chips, a blockade and a war of great powers (asked for on 25.12.2026)

The owner wants to see what the world economy and the markets do when the island's chip production is blockaded, when China takes the foundries, when China and the United States go to war, when China loses and when the United States loses.

State today: the library has `strait_blockaded`, and its own note says the game feels the closing of the route too weakly, so the scenario writes the loss of output by hand. Taiwan is a `Simple` state with one region and no simulated firms, chips are one good, and a closed strait does not move prices (the same fault as the Strait of Hormuz). A question to the scenario drafter would produce valid steps today, but the answer of the simulation would not be worth reading until the mechanisms below exist.

1. **Chokepoints that bite** (third round of the economy): a closed strait or a blockade stops the flows that pass through it, ships reroute at a cost in time and freight, stocks buffer for a while and then run out, prices respond. Measured against the Suez closure of 2021, the Red Sea rerouting of 2024, the oil shocks of 1973 and 1979.
2. **Supply chains**: inputs are complements in the short run and substitutes only over years and through investment; a missing input stops production downstream once stocks are gone; a new plant takes years and capital. Measured against the chip shortage of 2021 (cars not built), the earthquake of 2011 in Japan and the Thai floods of the same year.
3. **Chips as more than one good**: leading-edge logic and mature nodes, and the equipment that makes them as an input made in a few states, so that export controls and a lost island differ in what they stop.
4. **Taiwan as a full state**: firms including a leading foundry under a fictional name, an exchange, a parliament, people.
5. **Taking plants in occupied land**: what a seized plant produces depends on the inputs and the staff it still has; the defender or an ally can disable it first.
6. **A family of scenarios** on one start: quarantine, full blockade, foundries destroyed, annexation with the foundries intact, open war between China and the United States with the outcome left to the simulation, the world after a Chinese defeat, the world after an American defeat. Scenarios set conditions, so the two aftermaths begin from a state written by steps.
7. **A comparison** of the family against the undisturbed world on the same seed, as a tool (`--example`) and in the trial report of the editor: world product, trade, prices of chips and of what is made from them, inflation, unemployment, currencies, and the indices of every exchange and sector.
8. A verdict against published estimates of the cost of a blockade and of a war, with sources.

In progress since the evening of 25.12.2026: points 1–3 and 5 on branch `economy3`, points 4, 6 and 7 on branch `scenario`.

### Flows of goods that can be attacked (asked for on 25.12.2026)

The owner asked that the flows themselves be simulated, with sabotage of routes, piracy and blockades, cargo moved to another route when one is in trouble, and the price following. Split between two branches:

- `economy3`: shipments over the network with capacity, time and freight per edge; a risk and damage value per edge and node that sets an insurance and war-risk premium, losses and rerouting; damage to pipelines, cables, bridges, ports and rail lines with the time and cost of repair; god powers. Measured against the Red Sea in 2024, Somalia 2008–2011, Nord Stream, the Baltic cables, the Kerch bridge.
- `conflict`: pirates as armed movements of the sea that arise where a poor coast and a weak state meet dense traffic, navies that patrol and escort, movements and states at war attacking shipping, a blockade only as tight as the forces that hold it. Frequencies come out of conditions and are compared with the yearly record.
- The covert operation of sabotage by a state and its attribution stay with the services in `ni-people`.

## The README, screenshots and an audit of everything (asked for on 25.12.2026)

The README is restructured so that a newcomer finds what the game is, how to install it and how to play it before anything else, with screenshots of every large part including the exchange, health, committees, the scenario editor and the cabinet. Fable audits the whole project (every module against its specification, long runs against history, the client panel by panel) and writes the findings into this plan.

### Audit, first pass (25.12.2026): a twelve-year run of the whole world and the client panel by panel

Run on main `d9e5104` (exchange and public health in), seed 5, twelve years from 2027, all 58 full states:

- Medians over the states: growth 2.6% a year, inflation 4.3%, unemployment 5.9%, public debt 48% of GDP rising to 64%, budget balance −4.5% of GDP, approval 53, stability 54. Seven sovereign defaults (Niger, Egypt, Syria, Bolivia, Guinea-Bissau, Venezuela, Sierra Leone), seventeen changes of regime, no pandemic.
- **Inflation runs too high in calm years**: Japan 6.7% a year, the United Kingdom 7.5%, Canada 6.5%, Norway 7.8%, Luxembourg 8.4%, India 13.8%, Brazil 10%. Central banks that target 2% should not miss by this much for twelve years. For the third round of the economy.
- **Deficits run too deep and debt climbs everywhere**: Poland 68% to 111% of GDP, France 120% to 159%, Italy 139% to 171%, the United States 130% to 153%, Ukraine 109% to 233%, China −9.2% of GDP a year.
- China grows by 3.2% a year with 11% unemployment and a stability of 16; France keeps 12.3% unemployment, Bosnia 20%.
- A world year took 10–15 s on a loaded machine (economy week 4–5 s, decisions about 3 s, people 1.5 s, politics about 1 s, the exchange 0.5 s).

From the client:

- The press named old age as the cause of death of a man of forty. Fixed: under 75 the cause is left unnamed. The cause of a person's death should come from the burden of disease of their state; it does not yet.
- Headlines still repeat the same spin after the colon ("the government is in control") on unrelated stories.
- A company card shows a price-to-earnings ratio of 8.2 where value divided by profit gives 13.9. One developer is worth 368 billion zloty, more than a quarter of the whole Warsaw exchange: the few firms of a state stand for whole sectors, and the card does not say so.
- Three ministers in one German crisis room share one portrait, and two of them share a first name.
- The short names of some invented parties were those of real ones (SPD, SNP). Fixed on 26.12.2026: 78 abbreviations in 30 states over all five starts were exact abbreviations of real parties of the same state (VVD, D66, CDA, KKE, PSD, PNL, AWS, SLD, SVP, FDP, KDH, IYI and others; Germany's far right carried DAF), and four names were real names. They were renamed in `data/politics`, `data/scenarios/*/politics`, the `powers.json` files and `tools/era_politics.py`. Truncations of real names (LIK, SHA, PAS) stay: the parties are meant to be recognisable counterparts, not copies.
- A new coronavirus with a lethality of 3% set by hand kills 36.7 million in nine months and has an approved vaccine after seven; states lock down to 75% and Poland's deficit reaches 10% of GDP. Plausible in direction; the speed of the vaccine for a wholly new pathogen is on the fast side.
- The screenshot scene leaves the newspaper open over the panel after a turn unless it is closed by a click.

Baseline for chokepoints, measured by `economy3` on the old code: the Strait of Hormuz closed for three months lifts the price of oil by 15.6%, and only after fifteen months.

## How connected everything is (asked for on 25.12.2026)

The owner's test of the simulation: what does a basic income do to society, what does legal cannabis do to depression, what does an amnesty for every prisoner do to crime. A law must travel through the economy, health, crime, opinion, parties and the budget by mechanisms, and the game must be able to show the path.

**The probe.** `tools/build.sh run --release -p ni-server --example links -- <months> <seeds> <ISO3,...> <cases>` enacts one law written in plain words in several states of the same world and compares about 1,700 figures per state (the headline figures plus everything the panels of the economy, the budget, the shadow economy, housing, finance, society, health, government and parties show) with the unchanged world on the same seed. The world is chaotic: a resolution declaring a new holiday moves the median figure by 0.18%, one figure in ten by more than 3.5% and one in a hundred by more than 44%. So the probe first measures this butterfly noise with a placebo law and reports an effect only where it is three times the placebo's and has the same sign in at least four of five state-and-seed pairs. Any comparison of two runs in this project (forks of god mode, scenario variants, the lessons) has to do the same. The reader of figures is `ni_server::probe`.

**First results** (six states, two seeds, three years; medians):

| Law | Reaches | Verdict |
|---|---|---|
| A basic income of a quarter of the average wage | 14 of 20 headline figures and 704 named ones: inequality −17%, crime −14%, prices +16%, house prices +28%, mortgage rate 6.0% → 10.6%, public debt +30%, deficit 1.5% → 8.0% of GDP, approval +10 points, votes and seats of parties | Well connected. Unemployment and the labour force do not answer at all, and real GDP +6% with no supply limit looks too kind. The deficit grows by 6.5 points for a transfer worth about a fifth of GDP: check who is really paid. |
| Legal cannabis | the market +17%, laundering −13%, gang revenue −11%, excise up, crime −1.3 points, health index −1.5 points, mood −0.7 points | Reaches health and mood through the size of the market and addiction. The size of the harm to health is larger than the record of Canada and the American states supports; arrests and criminal records are not modelled. |
| "Decriminalise all drugs" | read as a legal trade in opiates, cocaine and synthetics: market ×3.7, health −10 points, population −0.9% in three years, approval −11 points, unrest ×4 | A wrong reading. Decriminalised possession (Portugal 2001) is a different regime from a legal trade and has the opposite record. |
| A ban on alcohol | drinking −25%, excise −30%, shadow economy +5%, laundering +27%, bribes +18%, health +1.6 points | Good against 1920–1933. Approval falls by 0.4 points, far too little for Poland or Germany. |
| Much harsher sentences | nothing beyond the noise, and no cost | A dead lever: there are no prisons. |
| Police and courts spending doubled | crime −14%, gangs under more heat, markups of illegal goods +8% | In line with the measured elasticity of crime to police. |
| An amnesty for all prisoners | not read as a law | Missing. |

Static reading of the code agrees: unemployment, inflation, growth, debt, trust, approval, stability and unrest are read by five to eight modules each; crime, addiction, suicides and life expectancy are read almost only inside society.

**Second round, 26.12.2026** (eleven more laws, six states, one seed, three years; medians, and only what stood three times above the placebo with the same sign in five states of six):

| Law | Reaches | Verdict |
|---|---|---|
| Retirement at 55 | retirees +36%, pension spending +36%, deficit 1.7% → 3.3% of GDP, debt +13%, share prices −37%, the currency −13%, growth to zero, expected inflation and interest up, spending on the jobless −53% | The best connected of all. Crime −8% rides on the jobs the retired leave to the young, which the record of early retirement does not support. |
| A tripled child benefit | births +5%, prices +2.4%, crime −1.2%, inequality −0.5% | Births agree with the Polish record after 2016. Spending on children rises by 65%, not 200%. The likely cause, not yet confirmed in the code, is the budget's own restraint, whose cut grew by half in the same runs. A law must pay what it says or say what it cut. |
| A rent freeze | rents −6%, price-to-rent +8%, flats finished −5%, inflation 3.7% → 2.9%, mortgage defaults halved, approval +4 points | The gain and the fall in building are there. The shortage is not: nobody queues, nothing decays, no one is locked into a flat. |
| Private health care | public health spending halved, deaths +13%, suicides +17%, health index −5.5%, mood −5%, approval −4%, unrest +34% | Direction right, size and speed too large for three years; there is no insurance market in between, so "private" means "unpaid". |
| A 32-hour week | real GDP −3.6%, investment −9%, share prices −19%, building −11%, unemployment up, approval −2.4% | Behaves as the same pay for fewer hours (income tax revenue rises while output falls; inferred from the figures, not read in the code), which is what makes it costly. Free time is worth nothing to anyone, so the law is unpopular with the people who got it. |
| Compulsory service for all | approval −3.5%, legitimacy −2.7%, unrest +33%, strikes | Opinion answers. The labour force and the budget do not, although every young man has left work for a year. |
| A wealth tax of 3% | investment −16%, building −12%, the middle class's income −13%, professionals' approval −28%, bad loans ×5, stability −20%, unrest +88%, inequality up, the deficit wider | Wrong. There is no threshold, so the tax falls on everybody's flat; the revenue is not visible in the budget; inequality rises. |
| A ban on social media | approval −3.7%, trust −3.6%, crime +3.9%, health +0.6%, education +0.2% | Plausible signs, but a ban on what two people in three do daily costs under four points. |
| The death penalty | sentencing 55 → 90, crime −2%, trust −1.6%, unemployment up | Crime answers to severity, which the record does not show; nothing explains unemployment. |
| No minimum wage | undeclared work −2.5%, the currency +2.8%, radicalism of workers up | The lowest wages, the jobs of the low-paid and inequality do not move at all. |
| Open borders | read since 26.12.2026; in twelve months net arrivals about double where the law stands (Poland 157 to 298 thousand a year, the United States 1.6 to 2.4 million, Japan 178 to 382 thousand, Brazil and Turkey likewise), unemployment in Poland 3.9% to 4.5% | Connected. In Germany the decree did not stand: openness stayed at 54/100 with and without it, two regions refused it and another law passed in the same month; which of the two held it back is not confirmed. |

The probe now ignores figures that exist in one state only (a party's polls, a gang's power): with one seed they passed as "agreed everywhere".

**Standing tests.** `crates/ni-server/tests/links.rs` enacts two sets of five laws in rotating states of the same world and asserts the direction and a floor well under the measured size for each link above. Six more tests are marked ignored and name what does not exist yet (amnesty, the labour supply under a basic income, decriminalised possession, the cost of sentences, a wealth tax with a threshold, the minimum wage); whoever builds the mechanism removes the mark. The first version of the cannabis test failed in a telling way: laundering in Japan fell by 13% when Japan legalised alone and rose by 8% when the United States legalised hard drugs in the same world. Laws cross borders through the gangs and markets that states share, so a test or an experiment must keep its treatments apart or measure the leak; one test now asserts the leak.

**To build, from this:**

1. **Justice: prisons, sentences and amnesties.** A stock of inmates per state (World Prison Brief rates for every start), fed by recorded crime, the share solved (police money and powers, corruption) and the share sent to custody (sentencing, drug policy, bans punished with prison), emptied by the length of sentences. A cost per inmate in the budget, capacity and overcrowding (riots, tuberculosis), inmates missing from the labour force, families without income. Crime answers to incapacitation with falling returns, to the certainty of punishment much more than to its severity, and to re-offending by those released, which depends on jobs and age. Amnesty as a law and a command: for all, by category (political, drugs, short sentences) or a share. Political prisoners are already people (`LifeStatus::Arrested`) and count. Checked against Italy 2006 (over a third of inmates released, crime up in the following months), the Soviet amnesty of 1953, and the American prison boom.
2. **Three regimes for every substance**: banned, possession not punished, legal trade; with treatment as a policy. Arrests and criminal records feed employment and prisons. Checked against Portugal after 2001, Canada and the American states after legal cannabis, the American opioid epidemic for a legal supply, and Prohibition. Mental health gets its own readable path (use, dependence, psychosis at heavy use, fewer records and prison terms), so that the card of a law can answer "what did this do to depression" with both channels and their sizes.
3. **The supply of labour answers to income without work** (participation and hours, small, as in the Finnish and Alaskan record and the American experiments of the 1970s), and a law that spends must say how it is paid for or be shown as debt. For the economy's third round.
4. **Approval answers to bans on what most people do** in proportion to how many do it.
5. **Paths on the card of a law.** The probe's method, run in the background on a fork when the player asks, becomes "what this law changed": the figures that moved beyond the noise, grouped by the path they took. The same engine serves the lessons in economics.
6. Crime, addiction, suicides and life expectancy should be read by more than society: the press and committees (partly done for plagues), parties' programmes, the willingness of firms to invest in a region, migration.
7. **A law pays what it says.** First confirm where two thirds of the tripled child benefit went. The budget's restraint may not quietly hold back a benefit a law has just set; if money is short the player is told and chooses (borrow, cut elsewhere, or amend the law). Seen on the child benefit; check the basic income for the same.
8. **A wealth tax with a threshold**, levied on net wealth above it, with visible revenue, avoidance and flight of capital and of the rich (France 1982 to 2017, Norway after 2022, Spain), and its own line in the budget.
9. **The minimum wage reaches the lowest wages**: the pay of the bottom groups, the jobs of the young and unskilled (small effects at moderate levels, larger near the median wage), undeclared work and inequality.
10. **Time is worth something**: hours of work enter mood and health, so a shorter week, a holiday or longer leave has a benefit to set against its cost; with and without the same pay as two different laws.
11. **Shortage under a price cap**: a frozen rent (or price) below the market leaves unmet demand that shows as queues, a black market, lower quality and people who cannot move.
12. **Private health care as a market**: insurers, who is covered and who is not, with the deaths following the uninsured share over years (the American record), instead of the public service simply stopping.
13. **Conscripts leave the labour force** for the length of service and cost the budget their upkeep.
14. Done on 26.12.2026: the reading of laws lost "open the borders to all immigrants" and five sentences like it, in both languages; the test of open borders is switched on.
15. **The probe says whether the law stood.** A law decreed from outside in a state run by the AI can be undone or held back by that state: its government legislates its own way, regions of a federation refuse. The probe and the standing tests judge the effect without checking that the law is still in force at the end, so a law that did not stand reads as a law without effect (Germany under open borders). The probe gets a column for it, and the tests assert it before they assert the effect.
16. Seen in the same run and not explained: in the unchanged world unemployment in Japan goes from 1.8% to 6.4% in twelve months, and net migration of every state looked at rises by a fifth to a half within the first year.

### State of the queue (26.12.2026)

- On main: Taiwan as a full state in all five starts (59 full states), the family of seven Taiwan scenarios with stand-ins for the loss of chips, the comparison of scenarios against a placebo, sound (buses, 47 effects, a sound test) and music (seven pieces and a director that follows the state of the country), the probe and tests of links between laws and the rest of the simulation.
- Nobody has listened to the sound or the music; the loop joins of the pieces and the synthetic brass, choir and solo cello need a human ear first.
- On main since 26.12.2026: the conflict branch (points 1 to 9: conflicts that come back, foreign troops, flight in proportion to the killing, peace decided by each member of a coalition, limited wars, arms orders that arrive). It had bounced once, because flight from lost harvests read the weather of a world whose climate was switched off. Its constants of recurrence and of flight were fitted on the seeds they were reported on; a table on unused seeds is owed, and the rates that are data move to `data/conflict/`.
- On main since 26.12.2026: offers and demands sent to a state played by a person are weighed by that state's own reckoning instead of counting as certain, a demand for a region weighs the odds, the credibility of the threat and the price of a called bluff, and is made once per holder with two years' pause. The builder's count (three years, seeds 101, 202 and 303, an idle player as Taiwan): demands for a region fell from 4, 4, 4 to 0, 2, 0. That count was taken before the rebase and has no placebo beside it; it is owed again on main. Not handed over, because the builder's own tests reject them: war or backing down when an ultimatum runs out (in the test engine without an economy trade is worth nothing, so war looks cheaper than it is), "open your market" under threat of war (fell to nothing while "lift the sanctions" rose from 3-4 to about 100 a decade, because the reward for lifting sanctions does not depend on the harm of the embargo), and the rung between a claim and a war (112 and 136 crises a decade, and not between the pairs history knows).
- Asked for on 26.12.2026 and on main as data: a ready scenario of Russia against NATO that begins with the preparations and not with the attack. Three files and a family for comparisons (`the_gap`, `the_gap_alone`, `narva`, family `baltic`): a ceasefire in Ukraine on the first day, then month by month the same stories online, cyberattacks, joint exercises with Belarus, sabotage of a port and a railway, people pushed across the border, partial mobilisation, an ultimatum, full mobilisation and a raised nuclear alert, and the strike in month 7. The preparations are orders given by Russia and Belarus, so the signs reach the player through counter-intelligence, the press and the inbox. Seen on one observer run (seed 11) and handed to the conflict branch as its first priority: 32 states enter the war at once, neutral ones among them; the first month after the invasion has no losses; allies make separate peace after three to four months at 15 thousand dead against 7 thousand, the invaded Lithuania and Poland too, and a year on Estonia fights alone; Russia blockades the ports of Belgium, Germany, the Netherlands and Norway; an ultimatum followed by the war it threatened is recorded as an empty threat. Until those are fixed the scenario is sound up to the day of the attack and not after it. Missing for the preparations: jamming of navigation, cables on the seabed (comes with the routes of economy round 3), airspace violations, troops without insignia, warheads stationed abroad, intelligence estimates of the day of attack with stated confidence. The comparison of the family against the undisturbed world has not been run.
- To measure: playing Taiwan from 2027, China delivered an ultimatum within the first two turns on the default seed. How often a crisis or a war over Taiwan starts in the unchanged world has to be counted on long runs and several seeds before the scenarios are judged.
- Old saves may not load after Taiwan (region indices moved); not checked.
- On main since 26.12.2026: one inbox for everything that waits for the leader (crises, battles, threats, offers from abroad, bills held up, court rulings, private offers, ministers' matters) with a window, corner notices, a tray and Cabinet > "Needs you", and eight kinds of people who come with a demand (a coalition partner, a minister short of money, a minister ready to resign, a party congress, strikers, a general asking for exercises, a general asking for leave to strike, a journalist before publishing). Each is raised from the state of the simulation and none is drawn from a deck; the three random draws in `audience.rs` decide outcomes (a minister persuaded to stay, a motion at a congress, a story hushed) from computed odds.
- Owed on the inbox: the thresholds in `crates/ni-politics/src/audience.rs` (`NERVE`, `SWAY`, the 0.15 pull of a coalition partner, the 0.3 heat of a congress, the 0.25 danger for a general) are the builder's estimates, adjusted after looking at one seed over five years, so they count as fitted on that seed. A second seed (12, five years, 59 states of which 49 democratic) gave nearly the same rates a state a year as the builder's seed 11: a journalist before publishing 0.61 (0.53), a minister ready to resign 0.27 (0.26), a coalition partner 0.22 (0.20), a general asking for exercises 0.17 (0.19), strikers 0.06 (0.06), a party congress 0.03 (0.03), a minister short of money 0.00 (0.01), a general asking for leave to strike 0 (0). So the rates are stable; whether they are right is a separate matter:
  - **Coalitions never break and governments never fall.** Seed 12: no coalition exit and no fall of a government in 245 democracy-years; seed 11: one exit. AI leaders answered 53 of 65 partners' demands with the compromise, and the compromise always holds. One conference paper (ECPR, not checked at the source) puts coalitions ended early by internal conflict at about a third; whoever fixes this takes the counts from the ParlGov or PAGED data, records them in `data/SOURCES.md`, and lets the break come out of what the partner loses by staying (polls, a broken pledge, a rival offer of a new majority), not out of a raised rate.
  - Ministers who left: 34 in 245 democracy-years, about 0.14 a state a year. The one figure found (Bovens 2015, the Netherlands 1946-2010: 5.3% of ministers resign for political reasons) gives the same order of magnitude for a cabinet of fifteen; one country is not a yardstick yet.
  - A general asking for leave to strike never appeared and a minister short of money almost never; either the conditions are too narrow or the test world gives no occasion. To be looked at with a war under way.
  - Still without a yardstick: how often ruling parties face a leadership motion, how often strikers reach the head of government. Only the window, the corner notices and the "Needs you" tab were looked at on screen, in both languages; of the eight kinds of petition two were seen. Seen there: the counter in the window said "1 of 2" in one run and "1 of 7" in another with the same seven matters on the desk, and each row of the list prints its class twice.
- On main since 26.12.2026: lessons in economics, the engine and five lessons (printing money, stopping inflation, a fixed rate, the banks of 2008, tariffs), opened from "Lessons" in the main menu. The whole lap passed on the branch (528 passed, 11 ignored), both smoke games ran, the tariff lesson was played to the end in English and the first step of the interest-rate lesson in Polish. Owed:
  - **The wait.** After a decision the player waits for the replays: 123 s and 360 s for the two steps of the tariff lesson and 150 s for the first step on interest rates, measured with four threads at low priority while two agents were running long simulations. To be measured on a quiet machine; if a step of two years still takes minutes, fewer replays or shorter spans have to be weighed against the rule of three runs.
  - Eight cases were measured and not built; the ten gaps under "What the economy must gain first" are handed to the economy round as part of stage B.
  - Effects are tested in two states with one seed, and the placebo is asserted for two of the five lessons only. The set-ups of the lessons (thirty months of cheap money, a currency a third too strong, bank capital lost) are the builder's choices.
  - Two records in the table above are from memory (the Laffer peak, shortages under price caps). The two sentences of the tariff lesson about studies of 2018 were checked against abstracts and summaries on 26.12.2026 (`data/SOURCES.md`).
  - Not looked at on screen after the last change of the charts: the fixed rate and the banks. The second step of printing money was not seen in English.
- Paused on 26.12.2026: the round on justice and public health (prisons and their population by state, an amnesty as a law, sentences that cost, three regimes per substance, a path from joblessness to mental health, approval for bans, tests in `links.rs`, a screen). Its builder had only begun to look for data on prison populations and was stopped, because the great audit of the economy took its slot of three. It resumes with the same brief when the conflict branch hands over its repair of the Baltic war.

## What a full political simulation still lacks (Fable's proposals of 25.12.2026, to be confirmed by the audit)

- National referendums on laws, the constitution and membership of blocs; today only territory can be put to a vote.
- Term limits, and the struggle to lift or evade them.
- The civil service as an actor: capacity, patronage, purges, quiet resistance to a government it dislikes.
- Electoral law as a tool of power: redrawing districts, changing the voting system or the threshold before an election, and the price of doing so.
- Life inside parties: leadership contests and primaries (factions and splits exist).
- The campaign as a phase of its own: promises that are recorded and held against the winner, debates, the last weeks.
- Opposition in exile, political prisoners as persons, amnesties.

### How the work is integrated (from 24.12.2026)

Agents work on their own branches in their own working trees and never merge into `main`; they hand a branch over when a stage is green on the checks listed in `docs/AGENTS.md` and keep working. The coordinator integrates branches in the order they arrive, runs the whole workspace's tests once per batch and pushes. Shared files that everybody used to append to (`client/i18n/errors.json`, `client/i18n/*/ui.json`) are replaced for new work by one file per module or feature.
