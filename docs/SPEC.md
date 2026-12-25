# National Interest: technical specification

The requirements come from `docs/PLAN.md`. This file describes how they are met. Code and identifiers are in English, game text lives in `data/i18n/{pl,en}/`.

## 1. Layout
| Directory | Role |
|---|---|
| `crates/ni-core` | world model, ledger, registry of systems and actions, time loop, saves, replay |
| `crates/ni-economy` | markets, firms, banks, budget, currencies, trade, logistics, shadow economy, crypto |
| `crates/ni-market` | stock exchange: register of holders, auction, funds, corporate actions, state measures |
| `crates/ni-society` | demography, labour, views, mood, health, education, migration, protests |
| `crates/ni-politics` | regimes, parties, parliament, laws, elections, government, coups |
| `crates/ni-cabinet` | who runs each field of a state led by a human: settings, pins, instructions, matters for the leader, monthly report, dissent |
| `crates/ni-people` | characters, network of interests, reactions, intelligence, covert operations, press |
| `crates/ni-nations` | state AI, diplomacy, sanctions, war v1 |
| `crates/ni-god` | interventions of an observer or an editor: targets, powers, lasting effects, the log |
| `crates/ni-climate` | weather, disasters, crisis management, disaster preparedness |
| `crates/ni-llm` | model providers, queue, response schemas, fallback templates |
| `crates/ni-server` | TCP server, sessions, views, saves, headless batch mode |
| `client/` | Godot 4.6, GDScript; only displays the world and sends decisions |
| `data/` | game data (versioned); `data/raw` holds downloaded sources (outside git) |
| `tools/` | data scripts in Python |

The client connects to a local server over TCP. It shares no code with it, so multiplayer is the same protocol.

## 2. Time
- A year = 12 months = 48 economic weeks (4 per month). Start: January 2027.
- Week: production, wages, trade, transport, market, consumption.
- Month: treasury, banks, demography, views, politics, people, operations, press, diplomacy, war, AI.
- A player's turn = 1, 3, 6 or 12 months; an important event interrupts the turn after a month.

## 3. Rules that must not be broken
1. **Money only through the `Ledger`.** Every state has its own ledger in its own currency (i64, unit = 1 USD of 01.2027). The sum of balances = money issued. Credit and the central bank are the only places where money is created.
2. **A foreign payment** goes through the `FxDealer` account in both ledgers. Its balance is the foreign position of that currency and drives the exchange rate.
3. **Goods only through `Stock`**, with a register of sources (production, imports) and sinks (use, exports, losses). The balance test runs every week.
4. **Randomness only from `Ctx::rng(tag)`.** The same start and the same commands give the same world. No iteration over `HashMap`, no system clock.
5. **Only systems and commands change the world.** Every command (player, AI, model, editor) goes to the journal and is enough to replay the game. A model's answer is a command, never a hidden input.
6. **Every important change has a cause** (`Cause`) and an entry in `Explain`. That is where "why?" comes from.
7. **No hidden brakes.** Limits are physical or institutional only.
8. **Knowledge is partial.** Everything the player, the AI or a model sees passes through the `Knowledge` of the given state.
9. Names of people and firms are fictional.

## 4. World model (`ni-core::model`)
- `World`: date, settings, `countries`, `regions`, `people`, `ties`, `network`, `trade`, `relations`, `crypto`, `crime`, `ops`, `causes`, `events`, `impacts`, `press`.
- `Country`: definition, `econ`, `society`, `politics`, `services`, `military`, `policies`, `ai`. Tier `Full` (59) or `Simple` (the rest of the world, one region, one small cast).
- The weekly step of states runs in parallel, because each has its own ledger, market and firms. Trade between states is a shared phase.

### Economy
- Quantity of a good: unit = 1 million USD at base prices. Price 1.0 = base price in the local currency normalised to 1 USD at the start; `fx_display` is used for display only.
- A `Plant` = region × industry × owner. The owner is a named firm or the aggregate sector of small firms.
- Bilateral trade: supplier shares react to price with tariff and transport, have inertia, and know sanctions and contracts.
- Routes are computed on the road, rail, sea, pipeline and power networks; capacity limits deliveries and raises cost.

### Stock exchange (`ni-market`)

System `market`, right after `economy`. State: `Country.market` (`Floor`: listings, books of holders, mind of the market, rules, orders of the state) and `World.market` (home countries of foreign investors, world index, world news). When the system sleeps, `ni-economy` falls back to the price from profits it used before.

- **Register.** Blocks of named owners (founders, families, other firms, the state) stay in `Firm.owners`. The rest, `Listing.own` and `Listing.abroad`, is divided between households, active funds, index funds, pension funds, insurers, hedge funds, the state's portfolio and investors from 16 home countries. Blocks and lines always add up to 1 (`shares::sync`). Anything that changes `Firm.owners` needs no other step.
- **Money.** Every kind of holder has an account. Funds hold little cash: what they lack they call from the accounts of the groups that own them, what is left over goes back. Foreign purchases go through `fx_dealer` in both ledgers, so they move the exchange rate. One-off sums (takeovers across a border, a foreign parent selling a subsidiary) are allowed only while their yearly balance stays within 1.5% of GDP on both sides (`corporate.rs::fits`, `Floor.abroad`: portfolio, dividends, deals, each fading over a year): without this limit a single deal in a small state ended in a currency crash and hyperinflation. A short position is a negative line covered by shares lent by index funds, pension funds and insurers.
- **Weekly auction (`exchange.rs`).** Every holder has a demand curve: its usual share of the company, times mood, times the response to the gap between its valuation and the price, which grows with the gap. The price is where all curves and waiting orders cross. A fall of 36% or a rise of 57% in a week stops the trade and the remaining orders are filled in proportion. Orders of the state and of persons are in the same book, so a large order moves the price by its size against `Listing.depth`.
- **Valuation (`belief.rs`).** Payments to shareholders (dividends and buybacks smoothed over 10 months, and a part of profits, the profits of subsidiaries included) divided by the real bond yield, plus a premium for risk, minus a share of the growth the country is used to. On top of it come changes of rates and of the premium, and the outlook: a common belief moved by growth above the usual, panic, stability and by news. World news reaches all markets at once. Wars and waves of strikes are news with a known cause (`month.rs::tidings`).
- **Why it is restless.** News comes in bursts, and a market which has moved much lately reacts more strongly to the next news (three memories: 6 and 26 weeks, 10 years), more after falls than after rises. A share of the active money follows the trend or the valuation, whichever did better lately, and leaves the trend when prices have run far. Households put money into funds after good years. Hedge funds borrow against shares and are sold out when their own money falls below 27% of the position; what is missing is a loss of the banks. Foreigners leave all markets together when the world index is shaken, and buy more where the currency is cheap against price levels (`Mind.cheap`), which steadies the exchange rate.
- **Indices and ratings.** An exchange index follows prices in local money. The world index is weighted by size and counted in dollars, so a hyperinflation in one state does not lift it. When runaway prices push an index above 1e9, the index, its peak and its whole history are divided by 1000, as real exchanges do; the world index follows the same rule. A credit rating comes from interest cover, debt against capital, size against the economy and how much the price swings. The cut-offs between grades are set by the spread of scores after 37 years of a whole-world run, so that about half of the companies stand at BBB or above and AAA is rare. The profits of subsidiaries count towards the parent (`Listing.kin`) from the first day of the game. Public services (industries of the sector `public`) cannot be sold on the exchange.
- **Companies.** Investors receive what `firms.rs` pays out. It goes through a common account, from which dividends follow profits slowly (Lintner) and the surplus buys back shares. A company lists when prices are high, when it is in debt and when its owners are inclined to sell (a trait of the firm that changes every five years). A subsidiary can be listed by its parent, which takes the money and repays debt. A listed company issues shares when it is overindebted or expensive. A company with a cheap price receives a bid 30% above it from a stronger one of its industry, paid half in new shares of the buyer and half with a loan; a golden share or a block above half stops hostile bids. A bankrupt company leaves with nothing for its owners.
- **Back to the economy.** `EconX.stake` (spending out of gains, 3.5% a year of the change against the three-year average, levelling off at 2.5% of GDP, spread by who owns shares), `EconX.equity` (investment of an industry follows price against valuation), consumer and business confidence, bank losses, pensions through what pension funds pay, taxes on gains, dividends and transactions, the exchange rate.
- **Causes.** `Listing.parts` splits every price into profits, rates, risk, outlook, the company's own news and the pressure of buyers and sellers. The monthly difference is the explanation of the change; a large one is kept in `marks` with the `CauseId` of the news. Any `World::impact` on a listed firm becomes news about it, so a module that hits a firm needs no code for the exchange.
- **What long runs show.** `cargo run --example market -- <seed> <years>` prints returns, volatility, falls and their causes, and compares states with and without an exchange. Whole-world runs of 40 years on seeds 1 and 2, with the market awake against asleep: sovereign defaults 78 and 80 against 74 and 79, mean of the median unemployment 6.0 and 5.8% against 5.4 and 5.5%, hyperinflations 24 and 27 against 22 and 23. The world market moves between 64 and 243% of GDP, and the top of that range is above what history has seen. The constants of `ni-market` are estimates fitted to the moments of real markets.

### Borders and transit
- `World.borders.orders` holds the regimes: who sets one, towards whom (`None` = everyone), for which lane (`people, goods, transit, pipes, ports, air`) and at which level. No order means open. Every order has a reason (`why`) and a `CauseId`.
- `World.borders.shut` holds for every shut edge the list of reasons `{who, since, cause, kind}`. `World::derive_borders` alone turns that list into `Edge.closed`, and checks and reduced flows into `Edge.hold` (0.35 of capacity lost to full checks, 0.6 to a reduced pipeline). An edge closed by someone else is adopted into the list as `other`, or as `derelict` when it has no capacity.
- Routes: a shut crossing drops out. A transit ban or closed ports aimed at a state apply only to routes from or to it, so a separate search is run only for the pairs whose usual route breaks a rule. A fee is a share of the cargo's value; it is added to the route's cost when a route is chosen, to the buyer's bill, and is paid to the transit state. Permits cap the tonnage and make crowded routes dearer. A pair of states with no route left keeps an air bridge at 1800 USD a tonne and 12% of capacity.
- Transit earns more than fees: foreign buyers of freight services choose a carrier state less when less cargo crosses it than usual.
- People: a closure or checks cut migration, refugee arrivals, tourism and the spread of an epidemic between the two states. `RegionEcon.cut` lowers the efficiency of plants in border regions (lost commuters and local trade) and in regions cut off from their own country.
- The airspace has no edges of its own. A closure is a cost on travel and services between the closing state and its target, and a smaller one for pairs whose straight line between capitals runs close to the closing state.
- Smuggling grows with closed goods borders, checks, bans and fees (`shadow.transit`).
- Restrictions that already follow from the situation on the first day (wars, sanctions, exclaves) are recorded as `inherited`: they are shown, but have no further effect, because the starting data were measured with them in force. Lifting one is a gesture; tightening one is a new order.
- States run by the algorithm act once a month for a reason found in the simulation: war, tension, an epidemic next door, refugees, a trade dispute, pressure on a dependent neighbour, sanctions, or an answer in kind. They stand down when the reason is gone, and then leave the matter alone for 14 months.
- Protest: farmers grow angry when food imports from a neighbour rise above what they are used to, hauliers when a neighbour restricts goods or transit. Anger builds up over months, and only where assembly is allowed. A blockade ends through a concession, the police or exhaustion.
- An internal EU border restricted for six months draws a warning, then a fine every six months. Restrictions on goods, transit, ports and pipelines count as barriers in a trade dispute, and a lost case lifts them.

### Society
- A region has an age × education structure and 10 social groups with size, income, account, views, approval and radicalism.
- Views: 4 axes from −1 to 1: `econ` (left–right), `social` (progress–tradition), `auth` (liberty–order), `foreign` (openness–sovereignty). Parties, people, media and laws have the same axes.

### Health of the population
- `Ills.body` (`Burden`) is the state of health of a country. At the start `ni-society/src/body.rs` builds a table of deaths by age (17 bands) and cause (heart, cancer, metabolic, lungs, infections, mind, addiction, injury, other) that agrees with the recorded life expectancy, crude death rate, child deaths and the WHO shares of infections and injuries (`data/society/health.json`). This table replaced the old common death table and the constant that scaled it.
- Every month nine exposures move against their value at the start: tobacco, alcohol, weight, air, poverty, care, medical knowledge, work and resistance to drugs; mental illness is the tenth. Each comes from another system: goods people really buy (the legal and the black market), income, coal and fuel burnt, laws (`smoke, drink, diet, air, mind, vaccines, germs` effect channels), the money and service of the health institution, medics, technology, war damage. The effect on deaths is the attributable share of the cause, and tobacco and air act on cancer and lungs only after years (`now` and `late`).
- Unemployment acts through `slump` (against its five-year usual level) and `worn` (long unemployment, an 18-month memory), weakened by benefits. Depression rises in months and falls in years; suicides follow it.
- Consequences: deaths by age in `demography.rs`, `EconX.unfit` (people out of the labour force) and `EconX.sick` (idle capacity), disability pay in the budget, `felt` and `anger` in opinion, `fitness` for recruits.
- Hunger (`hunger.rs`): the economy records the calories each group in each region really bought (`RegionEcon.fed`), against the first months (`fed0`). Intake inside a group is spread log-normally as in the FAO method; the starting threshold of a country comes from its recorded undernourishment. Deaths grow steeply only when the lower tail reaches starvation; the curve is set to China 1959-61 and checked against North Korea 1995-98. Children under five and the old die first. Half of any difference between groups is evened out inside families and nobody falls below three quarters of the local average; students eat at the family table. Farmers in poor countries eat from their own fields even when the market fails, as far as the weather lets them, and feed part of their neighbours. Members of the health agreement get food aid while the world as a whole has enough; in a nuclear winter it stops.
- Known diseases (`scourge.rs`): tuberculosis, malaria, HIV, measles, cholera, seasonal flu, polio and plague, each with its own cause of return: missed vaccination, unsafe water and flood, poverty, war and flight, resistance, a neighbour's epidemic. A disease with no carriers for three years is eradicated.
- New pathogens (`plague.rs`, `remedy.rs`): noticed, sequenced, tested, treated, a vaccine worked out and tried, made in factories, shared out and accepted. What the player sees is a range that narrows with cases and research. `pact.rs` holds the health agreement: shared samples and data, a common pool of doses, money for the poor; its strength decides how far hoarding is punished.
- Tools (`care.rs`): seven programmes with a yearly cost as a share of GDP (screening, vaccination, mental care, medical schools, doctors' pay, control of germs, food aid), campaigns against a disease at home or abroad, joining, leaving and strengthening the agreement, factories, export bans, releasing and stealing research. States run by the algorithm choose them from the burden they have, their money and their elections.

### People and interests
- `Tie { from, to, kind, strength, hidden, since }` links any `EntityRef`: a person, firm, party, media outlet, service, social group, criminal group, state.
- `Impact { target, magnitude, money, cause }` is the effect of a decision on an entity. The people system spreads it along ties, and each person records a memory and changes their attitude to the one responsible.
- A secret plan has a list of insiders that the player can see. A leak needs a motive and access to a journalist. With a single insider the source is certain.

### Personal interest

`ni-people::interest`, state in `World.interest` and `Person.fortune`. `World.interest.off` switches the whole mechanism off (used by `ni-server/examples/interest.rs` to measure its effect).

- **Fortune.** Every person holds assets (`cash`, `account`, `property`, `shell`, `crypto`), each declared or hidden, with a `trace` (how easily it is found) and a `dirty` share (how much of it came from bribes). Shares are not stored here: they are read from `Firm.owners`; buying and selling them goes through an order on the exchange (`play::fills` settles what was traded). `Person.wealth` stays the summary. Code that changes `wealth` directly keeps working: `purse::absorb` turns the difference into cash. Household cash belongs to group accounts; the fortune is a layer above the ledger. When a firm or a state pays a person, the ledger pays the middle class of the capital region and the same amount is added to the fortune. An honest declaration makes every asset declared; if less than one yearly income was hidden, its dirty part is given up and the leader counts as clean, otherwise dirty money becomes a scandal. One state company can lose at most 2% of its yearly revenue and 2000 yearly incomes to skimming (`offers::spare`).
- **Two scales.** `lawless` (0 clean, 1 corrupt) comes from the corruption indicator, the anti-corruption, court, press and lobbying policies and the shadow economy. `strength` is the power of the law: anti-corruption office, courts, press, administration. Everything else follows from these two and from character.
- **Deal.** `Deal` holds who paid, through whom, who took, for what, how much, what is still owed and who knows. It creates a secret of the taker with the same circle of people. Nobody talks at random: `deals::motive` uses the leak module's motives (grievance, opposition, money, blackmail against restraint), and the first person above the threshold goes to a journalist. If a deal comes out and one person knew, the player gets a certain finding.
- **Offers.** `offers.rs` computes what a real interest is worth (a contract from the value of recent works, a permit from tax saved, a law from `exposure` of the bill, a post from the size of the firm, state secrets from the needs of a foreign service) and the payer offers a share of it. The next offer depends on how corrupt the country is and what the payer believes about the leader. A contract or a law is paid half in advance; a broken promise makes an enemy who knows everything.
- **Others.** `play.rs` runs the same deals between simulated people in every full state. Whether someone offers or takes follows from character, law and gain.
- **Risk.** Declarations are due in January. An inquiry gathers evidence from traceable money and known deeds, is slowed by shielding of the rulers where courts are dependent and speeded up against those out of favour. A sitting leader is charged but not tried. After losing office `risk::odds` weighs threat against escape: quiet retirement, trial, exile with the money or prison. Accounts and property in a state with an embargo on the owner's country are frozen.
- **Purchases.** The catalogue is `data/people/interest.json`, prices in yearly incomes per head. Each item changes an existing mechanism: `ops::protection` and `vitals::assassins` (guard, bunker, double), `vitals::treat` (clinic), `risk::odds` (passport, refuge), `trace` (lawyers, shells), a media owner and independence (newspaper), group approval (club, foundation), relations (lobbyists), `succession.blessed` (heir), the `legacy` grade of a government (monument, mausoleum, memoir, film), `favor/2` of the elites and a secret that angers the street (luxury).
- **Clean hands.** `LandInterest.clean` grows without dirty money. It adds a little trust and takes a little favour of the elites, more where favours are the custom.

## 5. Systems and actions
A system implements `System` (`init`, `week`, `month`, `year`, `actions`, `apply`, `preview`). It registers actions as `ActionDef`: id, domain, secrecy, cost, parameters. The same definition produces the form in the client, the list of AI moves and the schema for a model.

A law is a list of `LawOp` (policy parameter change, tariff, embargo, subsidy, ban or legalisation of a good, nationalisation, programme, regime change). Policy parameters are in `data/policies.json`; systems read them by id.

## 6. Protocol
Frame: 4 bytes of length (big endian) and JSON in UTF-8. Request `{id, method, params}`, response `{id, ok, result|error}`, notification `{push, data}`. List of methods: `docs/PROTOCOL.md`.

## 7. Saves
A world snapshot (postcard + zstd) and the command journal from the start. The editor rewinds to any snapshot and creates a branch.

## 8. Quality
- `cargo test --workspace` always passes; balance tests, determinism tests and the scenarios from the plan.
- No `unwrap` on data from outside (network, save, model).
- Modules developed in parallel change only their own crate, their file in `ni-core/src/model/` and their translation file. A change to a shared contract must be written down in this file.

## 9. Contracts between modules
A module **writes** only its own fields and reads the rest. Exceptions are listed. Order of systems: economy, society, politics, people, nations, climate. `init` runs in the same order, so a module can rely on what earlier ones filled in.

| Module | Writes |
|---|---|
| economy | `econ`, `firms` (except `ceo` and person `owners`), `Region.econ`, `trade`, `network` (load, construction), `crypto` (price, mines), `gangs`, group incomes (`income`, `spending`, `debt`), `pending_ops` |
| society | `Region.pop`, `Group.{size,views,approval,mood,radicalism,fear}`, `Region.unrest`, `society` |
| politics | `politics`, `policies` and `measures` (through `laws::enact`), `Group.party_support` |
| people | `people`, `ties`, `services`, `ops`, `media`, `talks`, `impacts` (drains them), `firms.ceo` and person owners; effects of operations: `network.damage`, `crypto.holdings` |
| nations | `diplomacy`, `wars`, `military`, `ai`, `Region.{damage,occupied_by}`, AI decisions (`Brain`) |
| conflict | `conflict` (see "Armed movements and disputes" below) |
| climate | `climate`; in disasters also `Region.{damage,unrest}`, deaths in `pop.ages`, `network.damage`, food reserves and stocks, `military.readiness`, `services.pressure.scandal`, relations after aid, secrets and wealth of people who steal aid, `econ.x.month_budget` (item `climate`) |

**Politicians and starting data.** `data/politics/<ISO3>.json` holds the regime, parties, leaders and hand-written policy values; policies and the regime are already loaded by `genesis`, so economy and society see them in `init`. `politics` fills in parties in its `init` from `leader_name`, `presidency.name`, `ruler.name` and `portfolio` (office → party). `people` creates these characters in its `init` and may write their numbers to `Party.leader`, `government.leader`, `presidency.person`, `ruler.person` and `offices`; whatever it leaves out, `politics` picks in the first month from existing characters. After that `politics` decides about offices and also sets `Person.office` on appointment (the only exception to "people writes people"). `politics.grievances` is the resentment of groups after legal changes, for society to read.

**Law → effects.** `politics` checks the text through `laws::validate`, and in the preview and at the vote it asks `ctx.exposure(...)` who gains and who loses. After the law passes it calls `laws::enact` and turns the same exposures into `World::impact`. Modules compute exposure in their own domain in `System::exposure`: economy (firms, industries, groups through taxes, prices and subsidies), society (groups through benefits and rights), politics (parties), people (media, services, gangs).

**Lasting effects.** When a policy keeps hitting an entity (for example tax audits take a firm's profit every month), the module that computes it sends an `impact` with the same cause. Economy compares a firm's profit with its average and, when it changes by more than 10%, points to the most important cause from `Explain` or the measure.

**Events.** Texts: `event.<key>.title`, `event.<key>.body`. Every module keeps its texts in `data/i18n/pl/<module>.json` and `data/i18n/en/<module>.json`; the module's test checks that every key used exists in both languages (`GameData::has_text`). Keys: `action.*`, `event.*`, `cause.*`, `why.*`, `warn.*`, `result.*`, `metric.*`. In parameters an entity is written as an `EntityRef`, and a text key as "#key".

**Event importance 0..100:** 20 local, 40 national, 60 major crisis, 80 war or fall of a government, 95 nuclear weapons.

**AI goals** (`Candidate.value`, roughly −1..1): growth, stability, power, security, prestige, ideology, survival, wealth.

**Attitude.** People keep their attitude to the government in `opinion[Country(c)]`, and to particular people in `opinion[Person(p)]`.

**Actions** (prefix = module):
- `economy.*`: construction (project), strategic stocks, rescue of a firm or bank, money issue, state mining and sale of crypto.
- `society.*`: social campaign, emergency aid, suppressing or calming protests.
- `politics.*`: law (bill), decree, vote negotiations, early elections, appointment and dismissal, coalitions, address to the nation, state of emergency.
- `cabinet.*`: who runs each field of government, priorities, standing instructions, answers to ministers.
- `people.*`: a conversation and its effects (offer, threat, bribe), and covert ones: surveillance, blackmail, compromising material (obtained or fake, made public or sent to the family), intimidation, kidnapping, assassination, arrest, recruiting an agent, bringing someone into a plan, a trap for the source of a leak, holding back an article, sabotage, cyberattack, crypto theft, disinformation, funding a foreign party, backing a coup; and information: campaigns, answers, fact-checking, censorship, troll farms, amplifying a true story, tracing and exposing a foreign campaign, influence on newsrooms.
- `nations.*`: treaties, trade contracts, sanctions, aid, demands and threats (including nuclear), declaration of war, peace, mobilisation, exercises, nuclear strike.
- `conflict.*`: strategy against rebels, militias, amnesty, peace offers, mercenaries, backing foreign movements, troops for a friendly government, border strikes, calming a dispute.
- `climate.*`: evacuation, troops for relief, food reserves, money for victims, reconstruction, foreign aid, public statement, quarantine, commission of inquiry, disaster preparedness.

**Queries** (`System::query`): each module exposes the data of its panels as `<module>.<method>`; described in `docs/PROTOCOL.md`. They always respect the `Viewer`.

**Explanation cards.** Whatever the player sees on screen can be hovered over and explained (`explain.card`, see `docs/PROTOCOL.md`). Three places take part:
- `data/concepts.json` is the registry: concept id → `kind` (`metric`, `term`, `entity`, `action`), `unit`, `good` (1 more is better, −1 worse, 0 neither), `panel` and `tab` where it lives, `affects` (`+id` raises, `-id` lowers, `~id` depends) and `levers` (`policy:<id>`, `action:<id>?param=value`, `panel:<panel>/<tab>`). List an effect or a lever only when the code really contains it. An id ending in `.*` is a family (`office.*`), and `id/item` points at one element of a metric (`pillar_loyalty/army`); `item` and `name` are the text keys of that element with `{}` in place of its id. `history` names a series in `Country.history`, `changes` a metric recorded in `Explain`. `secret` hides everything about a foreign country, `inside` only the breakdown, `intel` names the metric our services may estimate, `blurred` marks a figure that is uncertain even at home.
- Texts are `concept.<id>` and `concept.<id>.about` in `data/i18n/{pl,en}/concepts.json`, with links written as `[[id|words]]`. One element may have its own `concept.<family>.<item>.about`.
- `System::card(w, ctx, ask) -> Option<Card>` returns the value and its breakdown. The server asks the systems in order and takes the first answer; a module returns `None` for concepts that are not its own. `Card::parts` must add up to `Card::value`, or to `Card::total` when the parts explain something other than the level shown (say which in `note`). The server adds "other" for any difference and the dev check fails when it is large. Names in parts are `#text_key` or `@entity:1`. Anything a foreign viewer may not know has to be guarded: `ask.sees` is true for the owner, the observer and the editor. A card is computed on demand and never changes the world, so it costs nothing in a turn.
- A concept without a `Card` still works: its value comes from `history`, its reasons from `Explain`.

Economy (`ni-economy/src/card.rs`), politics (`ni-politics/src/card.rs`) and people (`ni-people/src/card.rs`) answer for the top bar and the Cabinet, Economy and Finances panels. The other modules still return `None`.

**Armed movements and disputes** (`crates/ni-conflict`, state in `World.conflict`). The module writes `conflict`; besides that, through the ledger, money taken in regions it works in, `Region.{damage,unrest}` above the level of the first day, deaths in `pop.ages` and `forces`, `politics.{legitimacy,stability}` of a state that is losing, `econ.x.month_budget` (item `conflict`), and a change of power through `ni_politics::takeover`.
- **Onset.** Every region carries a stock per kind of movement. It fills at the hazard of `data/conflict/onset.json` (state weakness, poverty, excluded groups, population, share of Sunnis) times the exponent of the shocks since the first day (radicalism, unrest, anger, repression, a coup, war next door), and a movement appears when it passes a limit drawn from an exponential distribution. There is no yearly chance to roll.
- **Anchors.** A conflict that has gone on for years is in balance by definition. On the first day the module works out from the ground a movement holds, its size and its support which balance of forces (`tilt`), recruiting ground (`room`) and support (`lean`) keep it there, and from then on only changes move it. The mean and the spread of these figures over all movements of that start are used for new ones. `grudge` is the same idea for talks: what was refused before the first day is not accepted on the first day.
- **Fighting.** Balance = government force in the field / (fighters × arms × unity × 10 × terrain, support, shelter abroad), times `tilt`. Ground follows from the balance and support, losses from fighters, arms and balance, support from the views of social groups, crimes of both sides and money spent on residents.
- **Ends.** Fading, defeat, victory (holds the capital and the balance is below 0.35), an accord (kept or broken by the legitimacy and strength of the state and by foreign guarantors), a declared state, which then goes through `territory` like any other and may be fought over by the ordinary war model.
- **Disputes.** Heat comes from the weight of the claim, relations and the character of both leaders; clashes come from heat. A clash opens a crisis, and only a crisis, a movement armed from abroad or a refused ultimatum lets the AI weigh a war (`border::motive`). Wars with the goal `punish` stay limited for 18 months (`ni_military::nuclear::aims`).
- **Hooks elsewhere.** `politics` reads movements in the army's reasons (`why.pillar.rebels`); organisations see them as internal war (`orgs/agenda.rs: fire`); obeying the demand `stop_support` ends the backing.
- **By hand (god mode).** `ni_conflict::god` holds plain functions for the observer's powers: `raise` founds a movement in chosen regions with a chosen strength and backer, `civil_war` founds one that already holds a given share of the country, `support` hands or withdraws outside help to either side (`Help::Rebels`, `Help::State`, `Help::Nothing`), `stop` and `pacify` end a movement or all rebels of a state with an outcome from `OUTCOMES`. A movement founded by hand gets the same anchors as one from the first day, so it lives on by the ordinary rules; it is called a war only when 1000 people a year die in it.
- A movement whose name is taken gets the name of its region (`Banners of the Faithful – Kidal`), like branches of real organisations.

**Disputed states.** `territory::standing` reads `data/nations/recognition.json` on the first day: the disputed state gets a `Statehood` with the states that recognise it, the claimant gets an open `LandContest` and a claim on every region. Each state's opinion on that day is kept as `stance`; it gives or withdraws recognition only when its opinion moves by 0.35 from there. Taiwan is such a state in every start.

**Border changes.** Nobody moves a `Region` directly. Whoever wants a change adds a `Handover` to `world.territory.queue` (or calls `ni_nations::territory::{queue, ceded, poll::declare, poll::free}`) with a legal basis (`Basis`), a kind (`Passing`), a cause, a share of the debt, a currency and a split of the armed forces. The engine carries out the queue in one place, at the very end of `step()` once the month has turned: `ni_core::territory::carry` founds a new state if needed, moves the regions, refreshes `region_loc` and the history (`territory.past`), and then calls `System::territory(w, ctx, &Change)` in the usual order of systems. Every module has a `src/territory.rs` for this and corrects only its own fields.
- The current owner of a region is `world.owner(r)`. `data.regions[r].iso3` is only the state on the starting day.
- A new state goes to the end of `world.countries` and `data.countries`; a state without regions stays in the vector as an empty one. `world.country_ids()` yields only existing states, `world.slots()` all of them (use it for tables indexed by country). `Country::alive()` decides in loops.
- `Change.moved` holds the old and new local index of a region, `Change.kept` maps the old indices of the state giving the land away. `founded` and `ended` say whether a state came into being or disappeared.

## 10. Parallel work
Everyone builds and tests only their own crate through `tools/build.sh` (see `docs/AGENTS.md`). Commit only your own paths: `git add <paths> && git commit -m "…" -- <paths>`. If you need a change in `ni-core`: you may add fields in your file `model/<module>.rs` (and their starting values in `genesis.rs`) and helper functions; you may not change the meaning of existing ones. Check every such change with `tools/build.sh check -p ni-core` before committing.

**People for other modules.** `services.pressure` (0..1, written by people): `strike`, `protest`, `support`, `capital_flight`, `scandal`, `conspiracy` with a list of `conspirators` and a foreign `backer`; read by politics, society and nations. Attitude changes only through memories (an `impact` on any entity reaches people along ties) and is recomputed every month, so a direct write to `Person.opinion` will disappear. An `impact` on a party with `money` means a donation. After a resignation, arrest or death `Person.office` is empty and politics appoints the successor. `people.*` events carry `actor` (the one responsible) and `target` or `victim` in their parameters only when the one responsible is publicly known. An officer's surrender is the event `people.officer_surrendered` and an `impact` on `Agency(c, 6)`. Sabotage raises `network.edges[].damage` or reduces `plant.capacity`. Planted data is a finding `finding.people.metric` about a given state with parameters `id` (metric) and `value`; `ni_people::estimate` takes it into account.

**Information for other modules.** `World.info` is written by people (`ni-people/src/info/`, model in `ni-core/src/model/info.rs`).
- A `Narrative` is a story with a kind (`data/people/narratives.json`), a subject, a claim strength, a `truth` (0..1, how much of it really happened), an origin, a birth date and one `Spot` per country it reached: the share of each of the ten groups that believes it, their fatigue, how well it fits daily life (`lived`), how much of it was suppressed. Beliefs of one group add up to at most 0.85, so stories compete for attention.
- Every month a story gains believers in proportion to what the group hears (newsrooms by slant, owner and quality; social media by internet access and age; talk; foreign inflow by closeness of culture and by refugees; paid campaigns) times how well it resonates (real conditions, views, approval, distrust, polarisation), and loses them with age, fatigue, fact-checking, denials and exposure.
- Stories start by themselves when conditions or events build up and somebody has a motive (opposition, newsrooms, unions, churches, movements, the government), or are planted on purpose. The covert operation `disinformation` plants one and starts a `InfoCampaign`; open campaigns, amplification, troll farms, censorship, fact-checking, answers and exposure are `people.info_*` actions. Media literacy is the `digital` programme; `platform_rules` and `media_transparency` are ordinary policies; a ban on `social_media` blocks platforms.
- `World.info.sway(country)` is the pressure others read: `views` (shift of each group's views), `group(Feel, group)` and `all(Feel)` for `Approval`, `Trust`, `Fear`, `Radicalism`, `Protest`, `WarSupport`, `Vaccine`, `Deposits`, `Tension`, `toward(country)` for the attitude to a named state, and `causes` for explanations. It is the difference from what the country is used to (`usual`, a four-year average), so a constant level of noise does not shift anything.
- Who reads it: society (approval as `why.narratives`, views, radicalism, fear, trust, readiness to protest, vaccine doubt, tension between faiths), nations (`toward` in relations, `war_support()` in peace talks, `unmasked` for the fall in relations and for the AI's expulsions and sanctions). Not read yet: `deposit_confidence()` (0 is normal, about -0.3 is a panic; meant for `econ.x.panic` and withdrawals), `lands[country].digital_loss` (share of the digital economy lost to blocks and shutdowns, meant for output of software, telecom and services) and `war_support()` for the morale of units.
- Stories, pressures and campaigns are looked up by `CountryId` every month. When borders change (`ni-people/src/info/borders.rs`) a new state inherits the stories of the old one, and a state that disappears hands its stories over and its campaigns end.
- `cargo run --release -p ni-server --example stories -- <seed> <years>` (through `tools/build.sh`) plays the same world with the module off and on, and prints approval, stability, the number of stories and the time the module takes.
- A foreign sponsor is known only through `Narrative.known_to`, a finding or an exposure. Queries must not reveal it otherwise.

**Kinds of programmes** (`LawOp::Program.kind`; `target` is a social group, an industry or an empty string). Economy pays the budget (wages and purchases in the right industries), society computes the effects: `stem_women` (girls into technical universities), `stem`, `vocational`, `family`, `health`, `anti_drug`, `integration`, `housing`, `jobs`, `culture`, `patriotism`, `veterans`, `digital`, `poverty`.
