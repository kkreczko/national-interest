# Client–server protocol
Frame: 4 length bytes (big endian) + UTF-8 JSON. Request `{id, method, params}`, response `{id, ok, result|error}`, notification `{push, data}`.

Module methods have the form `<module>.<method>`; every module adds its own section below.

**Amounts in texts.** The server writes an amount as `¤12.5¤` (millions of model units, in a template `{amount:money}`). The client shows it in the player's currency (`I18n.local`, `I18n.amounts`), and language models receive it as millions of dollars.

## Server (`crates/ni-server/src/views.rs`)
| Method | Parameters | Result |
|---|---|---|
| `hello` | `token?` | version; with a password-protected server it must come first |
| `static.defs` | – | goods, industries, policies, countries, regions, actions with parameters and texts; `start` the year of these data, `starts` the available start years (name and description of the era in the texts `start.<year>` and `start.<year>.desc`) |
| `static.era` | `start` | `{start, countries}`: list of countries of the given start year, in the same order as in `static.defs` |
| `game.new` | `mode: play/observer/editor`, `start?` (start year, 2027 by default), `country`, `seed?`, `lang`, `turn_months`, `llm: {ISO: provider}`, `name`, `answers?` (recorded answers, see “Models in decisions”) | status |
| `game.new` with a scenario | `programme: <id>` from `static.defs.programmes` (`[{id, country, text, points: [{pl, en}]}]`, names in the texts `programme.<id>` and `programme.<id>.desc`), `enact?` (default: true for `observer`) | status; `meta.programme = {id, country, enacted, due, later, report, after}`. The country comes from the programme. With `enact` the whole programme is decreed on day one (`report`: per point `{text, title, done: [{law: [changes]} or {action, params, name, result}, each with `error` on failure], lost, problem}`); actions waiting for a refusal sit in `later` and run after 7 months (`after`). Without `enact` the client fills Law → Programme with `text`. Only for the base start year |
| `game.join` | `name`, `country` | player number |
| `game.saves`, `game.save {name}`, `game.load {file}` | | |
| `game.status` | – | date `{year, month}`, players, `busy`, `auto` |
| `game.settings` | `turn_months`, `interrupt`, `lang` (pl, en; changes the language of server texts) | player |
| `game.end_turn` | – | start of the computation; then the notifications `turn` and `turn_end` |
| `game.auto` | `on`, `delay_ms` | observer and editor |
| `action.preview`, `action.execute` | `action`, `params`, in the editor also `country` | forecast; result with a text |
| `talk.send` | `person`, `text` | result of the conversation; `by` the provider or `rules`, `refused` lists what was agreed but the simulation cannot carry out, `note` is the reason when the model failed (see “Models in texts”) |
| `law.translate` | `text` | title, `ops`, a plain description, `unsupported`, `actions` (decisions outside the law), `by` and `note`; then `politics.bill` (see “Models in texts”) |
| `why.ask` | `question` | why a figure moved, or what moves it, from the cards of the simulation (see “Models in texts”) |
| `speech.read` | `text` | what an address or a press conference binds the leader to; `params` go to `politics.address` (see “Models in texts”) |
| `press.issue` | `date?`, `country?` | newspaper; parts written anew by a model arrive as `press`, one push for each part. An article has `photo` (`{id, name, female, face, age, country, role}` or null) and `place` (the country for the flag when there is no photo) |
| `world.map` | `layer`, `good?` | values and owners in the order of regions; society layers: `faith_practice`, `faith_tension`, `epidemic` (share infected; a player sees only diseases already detected), `flight` (danger that drives people out), `refugees` (hosted refugees per inhabitant) |
| `world.lands` | – | `{stamp, countries[], owner[]}`: the list of states as in `static.defs` with the fields `alive`, `parent`, `since`, and the current owner of every region. `stamp` is also in `game.status` as `date.borders`; when it changes, the client fetches this again |
| `world.countries`, `world.country {country}`, `world.region {region}` | | |
| `world.history` | `country`, `metrics[]` | monthly series |
| `world.explain` | `country`, `metric`, `months` | components of “why?” |
| `world.events` | `since`, `country?`, `min` | events with a text; `by_model` says that the event follows from a move chosen by a model, `decision` is the id of that decision in `minds.record` when the viewer may see it |
| `world.search` | `kinds[]`, `search`, `country?` | up to 60 entities `{id, name, country}` |
| `ai.options` | `country` | moves the country is considering |
| `llm.info`, `llm.config`, `llm.key`, `llm.test`, `llm.local`, `llm.download` | | model settings |
| `minds.info`, `minds.set`, `minds.estimate`, `minds.record`, `minds.answers` | | who decides through a model, see “Models in decisions” |
| `game.times`, `game.rewind {file}` | | observer and editor: the autosaves of this world `[{date, file}]`, and going back to one of them |
| `lab.compare {family, scenarios?, years?, runs?, lang}` | | a family of scenarios against the undisturbed world, see “Experiments” |
| `lab.start {plan}`, `lab.status`, `lab.cancel`, `lab.list`, `lab.report {name}`, `lab.remove {name}` | | experiments, see “Interventions” |
| `compare.start {countries, seeds, years, start?}`, `compare.report` | | algorithm against model |

Notifications: `lab`, `game`, `players`, `turn {done,total}`, `turn_end {stopped_by, call}` (`call` is the id of a matter that stopped a turn of several months, see the inbox), `press {key}`, `chat`, `minds {date, counts, budget}`, `compare`, `error`. When a turn breaks down the server restores the last autosave, sends `error` and then an ordinary `turn_end`.
The start year of a game is in `meta.start` of the status and in the save; a save without this field dates from 2027.
A date in parameters and events is the number of months since year 0 (`year*12 + month-1`). `game.status` gives the year and the month separately.

### Explanation cards (`explain.card {topic, subject?, months?, params?}`)
`topic` is a concept id from `data/concepts.json` (`inflation`, `office.finance`, `good.price/steel`), an entity (`person:881`, `country:12`) or an action (`action.politics.appoint`). `subject` is the entity the concept is about, by default the player's country. `months` is how far back the reasons go (12, at most 24). `params` presets the parameters of an action, which allows a preview of its cost.

Result: `{id, kind, name, about, unit, good, subject, subject_name, home, money: {code, per_unit, fx}, panel?: {id, tab}, value?: {now?, text?, year_ago?, series?}, parts: [{name, value, topic?, share?}], total?: {name, value}, residual?, note?, facts: [{name, value, unit, text?, topic?}], changes: [{text, value, cause}], affects: [{topic, name, how, sign}], levers: [{text, topic?, panel?, tab?, action?, params?}], knowledge, range?}`.
- `home` is the country of the subject; links in texts and in `affects` are about that country.
- `parts` add up to `value.now`, or to `total.value` when it is given. `residual` is the last part, named "other", when the model has one.
- `unit` tells how to format numbers: `money` (millions of units, multiply by `money.per_unit`), `usd` (millions), `percent`, `percent0`, `rate`, `signed`, `points`, `people` (thousands), `weeks`, `months` and others listed in `client/ui/cards/card_body.gd`.
- `knowledge` is `exact`, `estimate` (with `range` when it comes from our services) or `unknown`. An unknown card has a name, an explanation and links, but no numbers. When the player may know a metric but there is nothing to measure (a good nobody makes, no plot), the card is `exact` without `value` and `note` says so.
- `levers` appear only for the player's own country. A lever with `action` opens the action form with `params`, the others open a panel.
- An action also has `cost`, `minds: [{topic, name, value, text}]`, `success`, `warnings` and `blocked` with the reason why it cannot be done now. Missing numbers, choices and flags take the values the form starts with, and then `sample` is `start`, or `money` when the player still chooses a sum, which `cost.money` leaves out. With any other required parameter missing none of these fields are given. A policy has `minds` for a rise by a tenth of its range.
- Texts in `about` contain links `[[topic|words]]`.
- Foreign affairs: `relation_with/<country>`, `trade_share/<country>`, `threat_from/<country>` (home only), `treaty.<kind>`, `bloc.<id>`, `bloc_term.<key>`, `land_reliance/<country>`, `transit_value, transit_usual, transit_weight, transit_fee_month, transit_fee_year`, `border_rule.<lane>`, `world_body.<id>`, `fund_need, fund_quota`, `atom_doubt/<country>`, `isolation_of/<country>`. Forces (home only): `army_strength, soldiers, formations, warheads, ammunition, ammunition_made, army_fuel, army_extra_cost`, `force.<quality>`, `manpower.<kind>`. Society: `group_approval|group_mood|group_radicalism|group_burden/<group>`, `view.<axis>`, `epidemic_rule.<rule>`, `disease_cases|disease_deaths|disease_cover/<disease>`, `prison_cause/<offence>`, `generation|generation_trust|generation_protest/<year of birth>`, `institution_disorder/<id>`. All the others in the panels `society`, `foreign` and `military` are terms: a name, an explanation and links.

## Economy (`economy.*`)
Parameter `country` (ISO code, number or `country:<id>`, the player's country by default) and `lang`. Goods and industries are named by their data identifier (`steel`, `car_ind`), firms by `firm:<id>`, regions by identifier or `region:<id>`. Almost every list element has `id` and `name` (a ready caption).

**Money.** Amounts without a note are in millions of “model units”: 1 unit = 1 dollar in January of the start year. The object `money: {code, per_unit, fx}` makes it possible to show them: amount × `per_unit` = the country's currency `code`, amount / `fx` = dollars. Fields ending in `_usd` are already in millions of dollars. Shares, rates and changes are fractions (0.031 = 3.1%). Numbers of workers are in thousands. The wage `wage` is a monthly amount per person in units, not in millions.

| Method | Parameters | Result |
|---|---|---|
| `economy.overview` | | `gdp, gdp_usd, gdp_real, per_person_usd, growth, inflation, expected_inflation, unemployment, natural_unemployment, labor_force, wage, wages[{id, name, value}]` (1 = starting level, in real terms), `gini, consumer_confidence, business_confidence, productivity_growth, sectors[{id, name, value, share}], uses[{id, name, value}], exports, imports, revenue, spending, balance, debt, debt_gdp, policy_rate, loan_rate, bond_yield, fx, reserves_usd, stock_index, shadow_share, energy_security, history{gdp_real[], cpi[]}` (24 months), `shortages[{id, name, missing}]`, `catch_up{gap, yearly, rebound, invest, reach, schooling, institutions, farms}` (`gap`: log distance to the frontier, `yearly`: growth points a year from catching up, then the split by cause), `curb{contact, other, industry, absent, borders}` (temporary restrictions on activity, 0 = none), `coped` (how far the economy has adapted to them), `shield[furlough, grants to firms]`, `war{taken_usd, lost_usd, grid}` (spoils of occupation and the monthly loss, state of the power grid) |
| `economy.budget` | | `revenue[]` and `spending[]`: `{id, name, month, year, share}` (`share` is a fraction of GDP), `revenue_total, spending_total, balance, balance_gdp, debt, debt_gdp, yield, average_yield, interest_year, indexation_year, debt_year{debt, deficit, cash, currency, assets, assumed, relief, rest}` (`average_yield` = all interest over the debt that bears it; `indexation_year` = the part of it added to the debt instead of being paid; `debt_year` = what the debt grew by in twelve months: deficit + cash put aside + revaluation of foreign-currency debt + assets bought + debts taken over − debts forgiven + `rest`, which the books keep at zero), `funding` (what part of the needs the market is willing to finance), `collection` (how much of the tax due is collected), `restraint{cut_gdp, held, deficit, limit, by_law}` (what part of spending the finance ministry holds back and what deficit it aims for; `by_law` = a deficit limit law orders it), `default_months`, `cash` (own country only) |
| `economy.market` | `category?, search?, sort: demand/price/shortage/imports/exports` | `categories[{id, name}], goods[{id, name, category, price, price_change, price_real, output, demand, imports, exports, import_share, shortage, stock_weeks, world_price, capped, black_market, reserve_weeks}]`; `price` 1 = the starting wholesale price, `output`…`exports` are yearly values, `shortage` 0.1 = 10% of demand is missing |
| `economy.good` | `good` | the same for one good and `makers[], users[], use[{id, name, value}]` (industries, households, state, investment), `suppliers[]` and `buyers[]` `{id, name, usd, share, relation}`, `regions[{id, name, price, stock_weeks}], firms[], measures[]` |
| `economy.industries` | `sector?` | `sectors[], industries[{id, ref, name, sector, output, output_change, margin, profit, workers, load, cost_change, knowhow, supplied, firms}]`; `load` = capacity use, `supplied` = how far material needs are covered |
| `economy.industry` | `industry` | as above and `year` (yearly account), `inputs[{id, name, share, price_change, shortage}], outputs[], regions[{id, name, output, workers}], firm_list[], concentration` (share of the three largest) |
| `economy.firms` | `industry?, region?, ownership: private/listed/state/foreign?, search?, bankrupt?, sort: revenue/profit/loss/workers/debt/value, offset, limit` | `total, firms[{id, name, industry, industry_name, sector, ownership, ownership_name, region, revenue, profit, workers, value, debt, bankrupt, ceo{id, name}}]` |
| `economy.firm` | `firm` (`firm:<id>`, foreign ones too) | the firm's row and `country, money, hq, year{revenue, subsidy, inputs, energy, wages, tax, audit, interest, carbon, other, profit}` (costs negative), `history[]` (monthly profit, up to 36), `share_price, cash, market_share, plants[{region, name, output, load, workers, profit}], owners[{id\|null, name, share}], owns[], people[{id, name, kind, strength}]` (open ties), `contracts[]` (construction), `news[{date, title}]`; `hidden` (hidden income) only in observer mode |
| `economy.trade` | | `exports_usd, imports_usd, exports_gdp, imports_gdp, partners[{id, name, imports_usd, exports_usd, relation, free_trade, measures}], goods[{id, name, imports_usd, exports_usd, import_share}], dependencies[{id, name, supplier, share, relation}]` (whom we depend on, the most dangerous first), `contracts[], measures[]` |
| `economy.trade` | `partner` | `partner, relation, imports_usd, exports_usd, imports[{id, name, usd}], exports[], contracts[], measures[{ours, op, since}]` |
| `economy.finance` | | `central_bank{policy_rate, real_rate, neutral_rate, target, path, independence, expected_inflation, reserves_usd, reserve_months, printed, zone[]}` (`zone`: other countries with the same currency; `path`: the transitional target by which the bank walks down from high inflation to `target`; `neutral_rate` includes a correction the bank learns from inflation that has been missing the target for long), `currency{code, name, per_usd, change, capital_inflow_usd, foreign_assets_usd}` (`change` > 0: the currency is weaker than at the start), `bonds{debt, debt_gdp, yield, average_yield, spread, funding, default_months, holders[]}`, `banks{equity, required, health, loans, bad_loans, bad_share, deposits, loan_rate, credit, panic, firm_debt, small_debt, household_debt}` (`health` 1 = the required capital), `stocks{index, value, top[]}` |
| `economy.monetary` | | `regime{id: float/managed/peg/board/union/adopted, name, about, anchor, band, parity, since, pressure` (0–1, strength of the attack on the rate)`, overvalued` (fraction)`, defence` (reserves against the possible outflow)`, members[], moving{to, name, anchor, ready}}, currency{code, name, per_usd, change}, reserves{usd, usable_usd, frozen_usd, months` (of imports)`, assets[{id, name, usd, share, frozen}], intervention_usd{monthly, months, quiet}, swaps[{id, name, usd, until}], credits[{kind: fund/bank/state, total_usd, drawn_usd, owed_usd, rate, since, repay_from, senior, missed}]}, bank{policy_rate, next_rate, reasons[{text, value}], ordered, ordered_months` (a rate set on the government's order expires after a year)`, target, inflation, expected_inflation, independence, real_independence, credibility, pressure, governor{id, name, stance, stance_name, hawk, loyalty}, promise{direction, until}}, balance_sheet{bonds, bonds_gdp, reserves, printed, program_gdp, program_months, reserve_requirement}, trust{foreign_savings, foreign_debt, debt_change, flight_month, deposit_freeze, digital}, regimes[{regime, name, about, anchor, months, capital, error, hurdles[]}], history{fx[], policy_rate[], inflation[], reserves_usd[]}` (24 months). For a foreign country reserves are shown rounded, and `loyalty` and `intervention_usd` are empty |
| `economy.housing` | | `flats` (thousands)`, building, started_month, finished_month, delay_months, price` (amount per flat, millions)`, price_index, month_change, year_change, real_index, rent_index, price_rent` (price against rent, 1 = start)`, price_income` (how many yearly family incomes a flat costs)`, value, mortgages{debt, debt_gdp, loan_to_value, new_month, fixed_rate, variable_rate, average_rate, fixed_share, default_rate, losses_year, consumer_debt}, owners` (share of owners)`, caution` (caution of families)`, tools[{id, name, value, min, max}]` (policies to be changed by law)`, regions[{id, name, flats, building, finished, started, price, price_index, price_change, expected, price_income, mortgages, loan_to_value, default_rate, quality, rent}], history{price[], real_price[]}` (37 months) |
| `economy.shadow` | | `share, undeclared_work, lost_taxes, organized, transit, interdiction, black_market[], gangs[{id, name, home, influence, power, heat, goods[]}]`; own country additionally `markets[{id, name, street_value, exports, imports, markup, sources[]}], laundered, bribes` and the `revenue` of gangs. `estimate: true` marks rounded police estimates |
| `economy.crypto` | | `coins[{code, name, price, month_change, year_change, supply, market_usd, trust, privacy, mined, mining_usd, history[], ours{amount, usd}, holders[]}], policy, miners[{id, name, twh, share}], state_mining{budget_gdp, coin}` |
| `economy.projects` | | `active[]` and `finished[]`: `{index, kind, name, industry, owner, region, to, size, unit, cost, spent, progress, started, months_left, contractor, done, cancelled}` |
| `economy.project_kinds` | `region?` | catalogue of constructions with the cost in this region: `kinds[{id, name, about, min, max, size, unit, to: required/optional/none, industry, cost, months, error?, options[]}], contractors[]`; the exact cost comes from `action.preview` |
| `economy.energy` | | `security, electricity{demand_twh, output_twh, imports_twh, exports_twh, price_change, shortage, crypto_twh, sources[{id, name, twh, share, load, cost_change}], partners[]}, gas{demand_twh, import_share, price_change, shortage, lng_need_twh, lng_capacity_twh, suppliers[{…, open, lng}]}, oil{…}, reserves[{id, name, weeks, planned}]` |
| `economy.regions` | | `regions[{id, name, gdp, share, per_person_usd, unemployment, employed, transport, power, digital, housing, damage, occupied_by, seized[{id, name, staff, inputs, missing}]` (what still runs in occupied plants: share of the staff that stayed and of the inputs that still arrive)`, industries[]}]`; infrastructure: 1 = the norm of a rich country |
| `economy.network` | `mode?, world?, brief?` | `regions` (number of land nodes, basins follow), `edges[{i, a, b, mode: road/rail/sea/pipeline_oil/pipeline_gas/power, capacity, load, damage, closed, new}]`; `load` 1 = full capacity. With `brief: true` instead of `edges`: `state[[i, load, damage or 1 when closed]]` and `new[]` (full descriptions of edges built during the game); every edge also has `ships`, `usual` (ships a month, now and as a rule), `premium` and `queue_days` |
| `economy.routes` | | `freight{general, tankers}` (rate of ship hire, 1 = the start), `queues[{at, days, ships}]` (ships waiting at a strait or canal), `dangers[{kind: piracy/raid/mines/war/sabotage/blockade, name, at, attacks` (a month)`, stopped` (share of passages turned back)`, delay_days, goods[], since, ships, usual, avoided, premium` (share of the value of ship and cargo a passage)`, lost_usd, ransom_usd` (a year)`}]`, `damaged[{at, kind, name, since, out, months_left, cost_usd, paid_usd}]`; `at` is a place `{id, name}` or a line `{i, mode, a, b}` |

Actions: `economy.project {kind, region?, to?, industry?, size?, count?, contractor?}` (without `region` the game itself picks the places where the need is greatest; `count` is the number of pieces of size `size`, spread over regions; the result has `projects[]`, and pipelines and power lines still require `region` and `to`), `cancel_project {project}` (`index` from the list), `reserve {good, weeks}` (negative releases), `inspect_firm {firm}`, `rescue_firm {firm, amount, shares?}`, `rescue_bank {amount}` (fraction of GDP), `print_money {amount}` (fraction of GDP), `crypto_mine {coin, amount}` (fraction of GDP per year, 0 ends it), `crypto_trade {coin, side: buy|sell, amount}`. Taxes, tariffs, subsidies, nationalisation and the rest go through laws (`politics.bill`, `politics.decree`).

Money (group `monetary`): `economy.currency_regime {regime, anchor?, band?}`, `intervene {side: buy|sell, amount, months?, quiet?}` (fraction of reserves), `swap_line {country, amount}`, `set_rate {rate, free?}` (works when the bank's independence is low, `free` gives the decision back to the bank), `pressure_bank {direction: lower|higher, public?}`, `bond_program {side, amount, months}`, `rate_promise {direction: lower|steady|higher, months}`, `redenominate {zeros}`, `deposit_freeze {months}` (0 unfreezes), `reserve_mix {asset: usd|eur|cny|gold|crypto, share}`. Amounts of swaps, loans and programmes are fractions of GDP. The bank's governor is appointed and dismissed with `politics.appoint` / `politics.dismiss`. Policies of this field: `reserve_requirement` (minimum reserves), `export_conversion` (forced conversion of export revenue), `digital_currency` (a digital state currency); the ones that existed before are `cb_independence`, `inflation_target`, `fx_intervention`, `capital_controls`.

Housing: the policies `down_payment` (own contribution), `debt_service_limit` (instalment against income), `down_payment_guarantee`, `mortgage_subsidy` (subsidy to the rate), `vacancy_tax`, `spend_housing` (public construction). A rent cap is a price cap on the good `housing`, and a single estate is `economy.project` with `kind: housing`. Events: `housing_boom`, `housing_crash`, `mortgage_squeeze`.

Kinds of construction: `road, rail` (m t per year), `port`, `lng` (TWh per year), `pipeline_oil`, `pipeline_gas`, `power_line` (MW), `power_plant` (MW, `industry`: `power_coal|power_gas|power_nuclear|power_renewable`), `factory` (value of yearly output), `housing` (thousands of flats), `digital` (gain in coverage), `hospital` (beds), `university` (thousands of places).
Loans from the Fund, the Bank and other states have no action of their own: an international organisation or an agreement grants them and the economy runs the schedule (grace period, instalments, interest in the `official_interest` expense, arrears and the `credit_arrears` event). `senior: true` survives a default without a haircut.

Plants before a retreat: `economy.disable_plants {region, industry, share}` (own country at war, or an ally's land when the ally is at war) destroys a share 0.1–1 of the capacity of one industry in one region. The preview gives `world_output` (share of world output lost), `rebuild_cost`, `rebuild_months` and `jobs`; the plant comes back only through the investment of its owner.

Arms and crises: `economy.arms_order {class, count, seller?, firm?, offset?, licence?}` (without `seller` the order goes to domestic industry; `offset` 0–0.5 is the part made in our plants; `licence` raises the price by 12% and leaves the know-how), `arms_cancel {order}` (penalty of 10% of the remainder), `war_economy {level}` (0–1, car, machinery and electronics plants switch to arms at 5 points a month), `crisis_shield {furlough, grants}` (works only while `curb` restrictions are in force). The preview returns `months`, `unit_price`, `yearly_cost`. `economy.arms` → `classes[{id, name, good, price_usd, months}], orders[{id, class, name, seller, firm, count, ready, handed, paid, placed, due, offset, licence, state: open/blocked/done/cancelled}], depot{class: units}, licences[], war_economy{level, now}, sold_usd`. Air, naval and missile classes carry the prefixes `air.`, `navy.`, `store.`. Events: `arms_order`, `arms_import`, `arms_blocked`, `arms_done`, `war_economy`, `peace_economy`, `crisis_shield`.

The `coin_launch {coin}` event announces a new cryptocurrency: in historical starts coins appear only when their time comes.

Entry points for other modules (`ni_core::model::economy`, no dependency on `ni-economy`):

| Call | Meaning |
|---|---|
| `World::lend(to, usd, &[(CountryId, share)], Lender, tag, Terms, cause) -> f64` | pays out a foreign loan; the creditors' budgets pay (empty list = money from outside the world), returns the amount paid. Calling again with the same `kind` and `tag` is another tranche |
| `World::owed_on(who, Lender, tag) -> f64` | what is left to repay (million USD) |
| `Terms::fund() / bank() / state()` | ready terms: interest, grace and repayment in months, seniority |
| `EconX::collect_arms() -> BTreeMap<String, f64>` | takes finished equipment out of the depot, by class |
| `EconX.curb = Curb::lockdown(activity, absence, borders)` | restrictions on activity; contact services lose three times more than the average, `Curb::default()` lifts everything; the economy adapts with time (`EconX.coped` 0–0.8, about 9 months) and `EconX::felt()` returns the restrictions actually felt |

Helper fields of the state: `x.core_months` – monthly price index without food and energy (feeds expectations and the central bank rule); `x.cur.pact` – months left of a stabilisation plan (an AI government with inflation above 35% and a sane budget anchors wages, the budget and the exchange rate to the target for 24 months, at most once in 5 years; event `stabilisation`); `x.chase.under`, `x.chase.worth` – how cheap a country is for its wealth and how much of that its currency has made up; `x.fiscal.habit` – the usual deficit of the state; `x.cheap[public debt, capital flows, bank independence]` – which part of the market price the state pays on old debt and with what monetary regime it started (debt from cheap loans gets dearer only after the market opens); `state::coupon(rate)` – interest paid in cash, the rest is indexation added to the debt; `x.shadow.banned` – monthly turnover of goods and services banned by law. `NI_SOUND=1` turns on monthly checks of finite values in release builds (always on in debug builds). `x.cheap` `[k, controls, independence]` – `k` is the ratio of the interest the state really pays to the market rate at the start (captive savers, old concessional loans; 1 = market terms), it returns to 1 when capital controls are lifted or the central bank gains independence, the other two remember both policies at the start; it falls when lenders forgive interest in a restructuring. `x.buyout` – the price of recent takeovers of firms with compensation, as a share of GDP, repaid at 2% of GDP a year; the next takeover waits in `pending_ops` until it reaches 0, and seizures without compensation do not wait. `x.grip` `[coal, gas, nuclear, renewable]` – the part of the called output that power plants really deliver (0–1); the dispatcher counts on that instead of on nameplate capacity, so plants without staff or fuel are replaced by others.

Fixed exchange rates and state debt: `x.cur.transfers` `[share of GDP, US dollars a month]` – remittances and grants that come in every month and create no debt; `x.cur.broke` – the date of the last forced devaluation. A peg that breaks is moved and stays fixed (event `peg_moved`); a second break within 60 months floats it (`peg_broken`). A board leaves the fixed rate only when it breaks again while the state is bankrupt. An AI government cannot order a float of its own accord unless the peg has already broken in the last 60 months or is under heavy attack (`blocked.rate_kept`), and it leaves a shared currency only within three years of a bankruptcy and with unemployment 12 points above normal (`blocked.shared_kept`). A union whose money is pegged (XOF, XAF, XCD) defends the rate like a board; members with more than three months of imports in reserve cover those that run short, and the sum is booked as a claim between them (`foreign_assets`). A state goes bankrupt when interest is out of reach and it cannot print: event `default {debt, foreign, burden, inflation, cut}`, where `foreign` is the share of debt in foreign money. A state with its own currency and less than 15% of its debt in foreign money does not default: the central bank buys bonds for a year (event `debt_monetised {debt, burden}`), for `x.cur.yields` months it keeps the rate below expected inflation, and the state pays with a weaker currency and higher prices. The share of debt in foreign money at the start (`money::abroad`) is an estimate from the size of the economy and inflation. A state company without cash for a week of work gets money from the treasury (budget item `bailouts`) and its debt above 13 weeks of costs is written down. Cutting zeros (`economy.redenominate`) divides the amounts in the model only by the powers of ten that prices have really gained since the start; the other zeros go into `currency.per_usd`, the displayed unit. `x.offline` and `x.rumour` – losses from cut networks and the trust of depositors, read from the information war. `x.shadow.organized0` – organised crime at the start; `organized` follows policing, unemployment, undeclared work and bans.

Money from nowhere: households spend savings above their usual nest at 2% a month. When a country's deposits jump by more than 5% of GDP above their habit (`x.cur.nest`), they spend the rest of the jump at a further 3.5% a month (about half of a windfall in the first year, an estimate after studies of lottery wins), and the part that people keep in dollars (`x.cur.dollar`) is bought on the market (`x.cur.hoard` marks what has been bought), so the currency falls.

Measurement examples (`crates/ni-server/examples`): `budget <seed> <years> ISO,.. [start year]` (`NI_SEC=1` adds industries, goods and partners), `world <seed> <years> [ISO,..]` (`NI_SAVE=<dir>` writes a save every five years, `NI_LOAD=<file>` resumes), `shocks <months> [name]` (`NI_START=<year>`), `programs <file> <id> <months> <seed>`.

Text keys for options: `project.*`, `unit.*`, `ownership.*`, `side.*`, `arms.*`.

## Countries (`nations.*`)
The parameter `country` is an ISO code or a number; without it, the player's country.

| Method | Result |
|---|---|
| `nations.relations` | list of `{country, score, trust, threat, trade, allied, war, sanctions:[ours, theirs], credibility}`; `trust` and `threat` for one's own country only |
| `nations.treaties` | `{kind, text, members, since, until, secret}` |
| `nations.wars` | `{name, attackers, defenders, since, until, outcome, score, exhaustion, losses (thousands), civilian (thousands), front:[[region, progress]], goal}` |
| `nations.threats` | unresolved ultimatums `{id, from, to, demand, means, text, made, deadline, nuclear}` |
| `nations.offers` | proposals to us and from us `{id, from, to, what:{kind,…}, until}` |
| `nations.accession` | blocs: `{bloc, member, progress, terms:[{key, text, value}]}` |
| `nations.military` | own forces exactly, others according to intelligence |
| `nations.ai` | plan, goals and log of decisions (own country or observer mode) |

Other diplomatic actions: `nations.diplomatic_ties {country, step: break|restore|expel}`, `found_bloc {name, members: [ISO] or comma-separated text, kind: alliance|union}` (every country decides for itself, a refusal is not final), `bloc_stance {bloc, topic: green_deal|treaty|common_army|primacy|migration, stance: support|reject}`, `pledge {country, what: no_troops}`. `nations.demand` also knows `return_object` with the field `object`.

### Borders (`nations.land {region}`, `nations.territory {country?}`)
`nations.land` returns one region: `held[{country, since, until, kind, basis, cause}]` (who held the region and when), `claims[{country, weight, since, text}]`, `contest` (a disputed change: `holder, loser, basis, lawful, accepted[], total, we_accept`), `autonomy` 0–1, `moving {to, due, kind}`, `crisis {id, stage: demands|declared, support, answer}`, `polls[{question, on, held, yes, turnout, groups[], why[]}]`, `movement` (name of the possible state) and `independence {yes, turnout, why[]}`; for foreign regions rounded to 5 points.
`nations.territory` covers the whole world: `contests, crises, polls, claims, states, exiles, past`.

Actions: `nations.cede {country, region, price?}`, `request_land {country, region, price?}`, `swap_land {country, region, other}` and `unify {country, into: us|them}` are proposals the other side answers according to its own interests; `price` is a share of the payer's GDP. `referendum {region, question: independence|join, country?}`, `release_region {region, debt?, coin?: own|keep}`, `autonomy {region, level}`, `crisis {crisis, step: autonomy|referendum|release|refuse}`, `recognise {country, step: accept|revoke}`, `land_claim {region, step: raise|drop}`. Peace has the extra terms `cession`: each side keeps what it has taken, except a capital. A declared annexation (`military.occupation`) becomes a real transfer after three months without a front and with weak resistance.

Editor: `editor.border {regions[], country? | state?, kind?, basis?, debt?, coin?, army?, support?}` moves a border at once, without asking anyone. Without `country` a new state is founded (`state`: a code from `data/world/dormant.json`, otherwise it is named after the region).

### Crossings and transit (`nations.borders {country?}`, `nations.border_orders`)

`nations.borders` returns the borders of one state (without `country`: the viewer's). Money is in millions of that state's currency a year, tonnage in thousand tonnes a week.

| Field | Content |
|---|---|
| `neighbours[]` | `country, score, trade` (share of our trade), `union` (both in one customs bloc), `piped`; `ours` and `theirs`: for each lane `people, goods, transit, pipes, ports, air` `{level, text, inherited}`; `crossings[]` |
| `crossings[]` | `id, a, b` (regions), `mode` (`road, rail, oil, gas, power`), `mode_text, capacity, load, closed, slowed` (share of capacity lost to checks), `value`, `transit` (part of it that belongs to third states), `ours` (we can reopen it), `reasons[{who, kind, text, since, cause}]` |
| `transit` | foreign cargo across the state: `value, usual, kt, fees` (this month), `fees_year, flows[{from, to, value, kt}]` |
| `relies_on[]` | states our own trade crosses: `country, share, value` |
| `orders[]`, `against[]` | restrictions we set and restrictions aimed at us: `by, on` (null = everyone), `matter, level, text, why, rate, quota, region, since, until, cause, inherited, warned, weight` |
| `blockades[]` | `id, country, on, group, why, since, stamina, crossings, regions, ended {date, how}` |
| `exclaves[]` | groups of regions with no land link to the capital inside the state |
| `past[]` | `{order, ended, how}` |

`nations.border_orders` covers the whole world: `orders, blockades, shut[{id, a, b, mode, why[]}]`.

Actions: `nations.border {country, matter: people|goods, level: open|checks|closed, months?}`, `nations.crossing {crossing, step: shut|open}`, `nations.transit {country?, level: open|fee|quota|closed, rate?, quota?, region?}` (without `country` for everyone; `region` limits a ban to supplies of one cut-off region), `nations.pipeline {country, level: open|reduced|closed}`, `nations.closure {country, matter: ports|air, level: open|closed}`, `nations.blockade {blockade, answer: talk|police|wait}`. The law operation is `border {country?, matter, level, rate?, quota?}`.

Map layer `borders` of `world.map`: for each region the share of its links abroad that is shut or restricted, 0-1.

### International organisations

`nations.orgs {country}` returns everything at once (dates as numbers of months, amounts in m USD):

| Field | Content |
|---|---|
| `bodies` | `{id: un|fund|trade|atom|court, name, about, members, suspended, mine: member|suspended|out, head}` |
| `council`, `next_council` | the Council's members `{country, permanent, until, group, vetoes}` and those elected for next year |
| `agenda` | matters in the world `{text, target, victim, gravity, options:[{kind, scope, yes, vetoes, passes}]}`; `options` is a forecast of the vote for every measure |
| `drafts` | drafts and history: `{id, kind, scope, target, victim, sponsor, assembly, vote_on, stage: tabled|passed|failed|vetoed|withdrawn, yes, no, unknown, passes, ballots:[{country, vote, veto, sure, why}], voting, may_veto, mine}` |
| `regimes`, `mandates` | UN sanctions with the number of enforcers, the known evaders and the review date; mandates to use force, for a no-fly zone and for inspections |
| `missions` | peacekeeping missions with contingents, effectiveness and losses |
| `programmes`, `loans`, `trouble` | programmes of the Fund (`phase: asked|active|held|repaying|closed|refused|broken`, conditions, votes of the creditors), loans of the Bank, our troubles and share of votes |
| `cases` | cases of the Court: `stage: watch|inquiry|indicted|closed`, evidence, facts, suspects |
| `atom`, `disputes`, `isolation`, `me` | nuclear inspections, trade disputes, isolation of countries, our arrears and status |

`vote: null` and `sure: false` mean that our intelligence does not know the country's intentions (such votes are counted by `unknown`; with poor knowledge the motives `why` are missing too).

Actions: `nations.resolution {country, kind: condemn|arms|sanctions|no_fly|force|peacekeeping|referral|inspections|suspend|expel|lift, scope?, forum?: council|assembly}`, `vote {draft, vote}`, `lobby {draft, country, side: for|against, means: persuade|promise|aid|pressure, share?}`, `veto_threat {draft}`, `candidacy {}`, `org {body, step: join|leave}`, `dues {step: pay|withhold}`, `regime_policy {regime, step: enforce|evade}`, `fund_program {share}`, `fund_comply {condition}`, `bank_loan {sector, share}`, `peacekeepers {mission, troops}`, `observers {step: invite|refuse}`, `inspectors {access: full|limited|expel}`, `evidence {country}`, `surrender_suspect {person}`, `trade_case {country}`.

A draft waits a month for the vote. A player who sits on the Council and casts no vote abstains; `no` from a permanent member is a veto. UN sanctions are ordinary `LawOp::Embargo` entries in `Country.measures` with the resolution as their cause, so the economy applies them unchanged and `lift_sanctions` does not touch them. For other modules: `World.orgs.mandated(target, "no_fly"|"force", date)`, `World.orgs.isolated(c)`, `World.orgs.wanted(person)`, `World.orgs.member(body, c)`.

## Society (`society.*`)
`society.overview {country}`: `groups`, `stance`, `drivers` (components of support), `issues`, `unrest`. `society.population {country}`: see below.

### Population
`society.population {country}`: `ages` (17 bands × education), `pyramid` (17 bands × [men, women]), `births`, `deaths`, `migration`, `came`, `left`, `fertility` (births per woman now), `wished` (without passing influences), `why_births` (logarithms of the influences: `benefits, early, homes, slump, mood, war, laws, hunger`), `mothers_age`, `mothers_schooled`, `planned`, `under5`, `life`, `life_men`, `life_women`, `median`, `burden_old`, `burden_young`, `school_age`, `army_age`, `causes` ([{cause, dead}]), `from` and `to` ([{country, people, came, back}], the eight largest), `abroad`, `forecast` (every five years for fifty: `year, people, children, working, old, median, fertility, life`, with policy, income and migration unchanged), `graduates`, `regions`. People are in thousands. Cards: `births_per_woman`, `median_age`, `old_burden`, `net_migration`.


### Faiths (`society.faith {country}`)
`faiths[{id, name, share, start, pressure, pressure_start, grievance, extremism, main, kin[{country, name, relation}]}]` (13 faiths from `FAITHS`, `none` are people without a religion), `practice`, `practice_start`, `tension` (the country's interfaith indicator), `tension_start`, `role` (policy `religion_state`), `minority_rights`, `hours` (multiple of the hours of religion and humanities from `LawOp::Limit{humanities_hours}`), `churches[{faith, name, leader, leader_name, stance, stance_start, wealth, influence, captured` (own country only)`, funding, budget}]`, `laws[{kind, text, since, cause}]` (bans in force, levy on churches, limit of hours), `sponsors[{from, name, faith, until}]` (uncovered or one's own), `attacks`, `victims`, `solidarity`, `regions[{id, name, practice, tension, tension_start, stage` (0–3: calm, incidents, riots, violence)`, fled, estimated, faiths[[id, share]]}]`.
Actions: `society.clergy {faith, method: dialogue|fund|control|repress, budget?}` (yearly budget as a share of GDP; 0 ends the funding) and the secret `society.sponsor {country, faith, budget}` (a year of funding radicals; being uncovered spoils relations).
Events: `faith.incidents|riots|violence|clash|brink|attack|clergy_protest|believers_protest|solidarity|exodus|sponsor|sponsor_exposed|clergy_*`. `faith.brink` is a signal for the civil war module: `Country.society.faith.sectarian` above 0.62 and rising.

### Public health (`society.health {country}`)
`plagues[{id, name, kind, kind_name, since, known, over, endemic, origin, origin_name, lab, r0, lethality, hidden, strain, cases, dead, new, killed, countries, vaccine, maker, race[{country, name, progress}], worst[{country, name, new, dead, per_million}], regions[[region_id, new infections per inhabitant]]}]` — a country that hides its data (`secrecy`) shows understated numbers to others; `levels{borders, lockdown, testing, masks, mandate, secrecy}` (`secrecy` only for oneself), `cases`, `dead`, `dead_total`, `load` (1 = full hospitals), `dosed`, `stock`, `appetite` (how many are willing to be vaccinated), `fatigue`, `doubt`, `fear`, `compliance`, `activity` (multiplier of economic activity), `cost`, `research`, `orders`, `race_months` (how many months one's own vaccine will take), `readiness`, `ills{addiction, overdoses, resistance, resistance_start, elder_care, old_per_worker}`.
Actions: `society.health_policy {borders?, lockdown?, testing?, masks?, mandate?, secrecy?}` (each degree 0–1, only the ones being changed are given) and `society.vaccines {method: research|buy|share, budget, country?}`.
Since the health model: a pathogen also has `lore` 0–1 (how certain the figures are), `r0_range` and `lethality_range` (what is believed; `r0` and `lethality` are the middle of the range and can be wrong while `lore` is low, an all-seeing viewer gets the true values), `genome, test, trial, drug, half, back, gone` (dates of the steps or `null`; `half` = half the world vaccinated, `back` = the last return of an endemic pathogen), `relief` (share of deaths the drug prevents), `cure` (progress towards a drug), `world_dosed`, `level` (endemic monthly infection rate), `team` (countries pooling the research). `society.vaccines` also takes `factories` (two years of building capacity), `hoard` and `release`. New top-level fields: `hoard`, `plant`, `body` (next section).
Events: `plague.alarm|leak|known|variant|variant_worse|vaccine|over|endemic|hidden_exposed|lab_exposed|overload|protest|doubt|lifted|shared|policy_*|vaccines_*`, `ills.addiction|resistance|elder`.

### Health of the population (`society.health` → `body`)
`body` is `null` until the first month has been counted. Fields:
- `life`, `life_start`, `life_calm` (without epidemics and hunger), `healthy` (years in good health);
- `causes[{cause, dead` (thousands a year)`, per_100k, change` (relative risk since the start)`, years_lost` (years of life and health per 1,000 people)`, why[[risk, change]]}]` for the 9 causes `heart, cancer, metabolic, lungs, infections, mind, addiction, injury, other`;
- `exposure[[risk, ratio to the start]]` for the 10 risks `smoke, drink, weight, air, poverty, care, knowledge, stress, work, resistance`;
- `groups[{group, name, load` (years lost per 1,000 people)`, worst, mind, hungry}]`, `mind[10]`, `mind_mean`, `suicides` (thousands), `suicide_rate` (per 100,000);
- `known[{disease, cases, cases_start, dead, dead_start, cover, outbreak, campaign, gone, world_gone}]` for `tuberculosis, malaria, hiv, measles, cholera, flu, polio, plague` (thousands a year);
- `tools[{id, level, start, cost` (share of GDP at full level)`}]`, `paid`, `medics`, `trainees` (1 = the start), `unfit`, `sick` (change since the start), `fitness` (recruits), `smoke, alcohol, diabetes, air` (levels today);
- `food{kcal, kcal_start, relief, hungry, hungry_start, dead, dead_all, famine}`;
- `pact{member, members, teeth, fund, fund_usual, doses_poor, our_wish, our_money, outside[]}`; `makers` (our share of world vaccine capacity, own country only); `ready`.

Actions: `society.health_care {screening?, vaccination?, mind?, training?, pay?, antibiotics?, food?}` (levels 0–1, only the ones being changed), `society.disease_campaign {disease, budget, country?}` (a year; a campaign abroad is foreign aid), `society.health_pact {method: join|leave|strengthen|weaken|fund, budget?}`, and the secret `society.steal_research {country}`.
Laws act through effect channels: `smoke, drink, diet, air` (negative = less exposure), `mind, vaccines` (positive = better), `germs` (negative = slower resistance), next to the older `health`.
Events: `hunger.shortage|famine|over`, `disease.measles|cholera|over|free|eradicated|campaign`, `care.more|less`, `pact.*`, `plague.genome|test|trial|drug|back|theft`.
Cards: `life_expectancy, healthy_life, death_cause.<cause>, health_risk.<risk>, mental_illness, suicides, hunger, medics, unfit, health_tool.<tool>, known_disease.<disease>, pathogen/<id>, pathogen_knowledge, vaccine_share, health_accord`.
God mode, group "Diseases": `god.outbreak {disease, share}`, `god.eradicate {disease}`, `god.health {years}`; `god.plague` also takes `season`, `immunity` (months) and `mutation`.

### Hospitals (`society.hospitals {country}`)
`null` until the health institution has been counted (the second month). People are in thousands, except staff, which is in persons.
`beds`, `beds_per_1000`, `load` (patients per bed), `queue` (waiting for planned treatment), `wait` (weeks a typical person on the list has waited), `minutes` (to an ambulance), `avoidable`, `avoidable_per_100k` (deaths a year that care would have prevented), each with `*_start` where a comparison makes sense; `causes[{cause, dead, per_100k}]`, `staff[{kind: doctors|nurses, number, per_1000, per_1000_start, posts, vacant, new, left, came}]` (the last three a year), `gone_to[{country, people}]`, `pay`, `pay_expected` (1 = the start), `anger` (0–1), `strike` (share of staff out), `strikes`, `medicines` (share of the need that is bought), `private`, `idle` (work lost to waiting), `groups[{group, name, insured, pays, without, care}]`, `tools {training, pay}`, `regions[{id, name, beds, doctors, nurses (per 1000), load, wait, minutes, sent, taken, avoidable_per_100k, treated [urgent, planned], harmed}]`.
Levers: `spend_health`, `public_wages`, `private_healthcare`, `immigration`, `society.health_care` (`training`, `pay`), `economy.project {kind: hospital, region, size}`, whose beds go to that region.
Events: `hospital.full|strike|flight|drugs|wait`. Cards: `hospital_load, hospital_wait, avoidable_deaths, medical_staff, medicine_supply, rescue_minutes, private_care`.

### Prisons and amnesty (`society.prisons {country}`)
`null` until the first month has been counted. `inmates`, `rate` (per 100,000 people), `rate_start`, `capacity`, `crowding` (inmates per place), `crowding_start`, `remand` (share awaiting trial), `entered`, `left` (people a year), `cost` (a year), `cost_gdp`, `cost_head`, `stay` (average months), `causes[{id: violent|property|drugs|other|political, inmates, rate, remand, months, returns}]` (`returns`: share back within two years), `causes_known` (false when the mix is an estimate), `made[{id: women|young|foreign|short|work, share, known}]` (as counted at the start), `courts{backlog, backlog_start, remand_months, remand_start, judges, decided, known}` (months), `staff{people, needed, per_inmate, known}`, `deaths` (a year), `work` (share of inmates at work now), `ruling` (date of a court ruling in force or null), `rulings`, `redress` (compensation a year), `released` (left prison within two years), `reoffend` (share of them who return), `crime_effect` (how much the change in prisoners since the start moved crime), `strain`, `riot` (date of the last), `riots`, `year` (start of the game), `amnesty` (date of the last), `named` (people of the game held), `pardon_limit` (share of all inmates the government may pardon without parliament) and `options[{id, who, months, freed, share, crime, by_law}]`, the amnesties with the forecast of crime in the first month.

Action `society.amnesty {who: all|violent|property|drugs|other|political|remand, share?, months?}`: `months` limits it to sentences shorter than that. In a democracy a pardon covers at most a tenth of all inmates and comes once in twelve months; an autocracy has no limit.
Law operation `amnesty {who, share, months}`, carried out once when the act comes into force.
Events: `society.amnesty`, `prison.riot|crowded|boom|ruling`. Cards: `prisoners, prison_crowding, prison_cost, prison_term, reoffending, court_backlog, remand_wait`, terms `inmate_make_up, amnesty_forecast`. Budget line `prisons`, taken out of `police`.

### Generations (`society.generations {country}`)
`span` (length of a cohort in years), `cohorts[{born, until, age[2], size, weight` (voting weight)`, views, trust, protest, marks[{kind, name, text, weight, year, about, estimated}], foes[{country, name, feeling}], votes[{party, name, share, color}]}]`, `feelings[{country, name, feeling, relation}]` (attitude of the whole society), `live[{year, kind, name, weight}]` (experiences lived through during the game).

### Refugees (`society.refuge {country}`)
People flee regions that become dangerous: fighting and city strikes (`Region.damage`), occupation, riots, religious persecution and sectarian violence (the faith module), and economic collapse. Danger counts only as the rise above the state of the region at the start of the game, so a war that is already running at the start does not restart the exodus; it is the deterioration that moves people. Killing moves people by itself, in proportion to the deaths in the region (`Warfare.blood`), whoever fights there, and lost harvests push a small part of the farmers out, nine in ten of them within the country. Those who can stay in the country go to its calmest regions, the rest cross the border.

Fields: `displaced` (internally displaced, thousands), `abroad` (our people who fled abroad), `guests` (refugees hosted here), `strain` 0–1 (social tension over hosting them), `closed` 0–1 (how tightly the border is shut to refugees), `camps` 0–1 (level of support spending), `cost` (last month's bill), `left_year`, `came_year`, `back_year` (yearly rates), `hosted[{country, name, people}]` and `ours[{country, name, people}]` (stocks by origin and by host), `danger[{region, name, danger}]` (the most dangerous regions of this country).

Where people go depends on distance, the size and wealth of the host, its `immigration` and `border_control` policies, how close its faiths are to the newcomers', the diaspora already there, and the host's own `closed` level. Hosting costs money every month (budget line `refugees`), raises `strain` the faster the arrivals are and the more distant the cultures, feeds the `why.refugees` driver of public opinion, pushes up unrest and radicalism, and changes the faith composition of the host's regions. When the danger at home falls, part of the people go back every month.

Action: `society.refugees {method: open|camps|close, budget?}` — `close` turns people back (the stream bends to the neighbours, relations with the countries they flee from worsen), `open` lifts that, `camps` sets the yearly support spending as a share of GDP.

Events: `refuge.flight`, `refuge.wave`, `refuge.strain`, `refuge.return`, `refuge.policy_open|policy_close|policy_camps`.

## Domestic politics (`politics.*`)
Parameters `country` (ISO code, number or `country:<id>`, the player's country by default) and `lang`. Methods marked (O) work only for one's own country. A party in results is always `{id, ref, name, short, color}`, a person `{id|null, name}`.

| Method | Parameters | Result |
|---|---|---|
| `politics.government` | | `regime, regime_name, leader, coalition[], seats, majority, president, ruler, offices[{id, name, party, person}], next_election, emergency, forming, approval, stability, legitimacy, past[]`; for one's own country also `capital, capital_gain, domains[{id, name, office, delegated}], pledges[]` |
| `politics.parliament` | | name of the chamber, `seats_total, majority, constitutional, parties[], bills[]` (bills under way) |
| `politics.parties` | `all?` | without `all: true` dissolved parties are skipped, so look up by `id`, not by position. Fields: `views, seats, vote, polls, relation, leader, voters[], strongholds[], governing, leads, live, founded, pending, dissolved, heir, list, former[{until, name}], origin{kind, name, founder, from[], issue, region, cause, op}, trend[]` (support over 12 months), `owns[{issue, name, value}]`, `drivers[{text, value}]` (where the support comes from), `backers[{ref, name, strength, hidden}]` (only those known to the asker), `scandal, underground`; own: `join_will, split_risk`, and `origin.op` is the number of a secret operation |
| `politics.pressure` (O) | | room for a new party: `value` (1 = a party is formed), `level, barrier, rising, room, threshold, parts[{text, value}], groups[{group, name, unmet, share}], region, issue, views, founders[{person, ready, readiness, confidence}]` (only persons known to counter-intelligence or to the public), `underground[], waiting[]` (waiting for registration) |
| `politics.bills`, `politics.bill` | `bill` | bills; the list and the details give the same result `yes` and `chance`; a single one with `ops`, `parts`, `forecast` and `exposure` or with `result` |
| `politics.forecast` (O) | `ops` | `parts[]`, `constitutional`, `forecast`, `exposure`, `budget`, `size`, `cost`, `decree` (`null`: requires a law, a number: loss of legitimacy) |
| `politics.draft` | `text` | the version without a language model: `title, ops, changes[], parts[], constitutional, in_force[]` (numbers of the changes already in force), `problem` (text or `null`), `alternatives[{ops, changes[]}]`, `unsupported[]` (fragments not understood) |
| `politics.plan` | `text` | splits a pasted programme (a list of points, each on a new line or numbered) into laws and actions and carries out nothing: `title` (heading of the list or `null`), `points[{text, title, laws` (operations ready for `politics.bill`)`, changes[], parts[], constitutional, problem, actions[{action, params, name, when: now|refused, available, problem}], condition` (e.g. “w razie odmowy”, “in case of refusal”, or `null`)`, unsupported[]}]`. `available: false` means that the game does not have such an action yet. Actions with `when: refused` are proposed by the client only after a refusal |
| `politics.institutions` | | `institutions[{id, name, office, now{provider, funding, access, scope, *_name}, before, since, until, law, service` (1 = as at the start)`, quality, disorder, staff, morale, guaranteed, acquired_rights, covered[{group, name, value}]}]`, `rules[{id, text, since, law, world, economy, symbolic}]` (bans, levies, benefits, limits, industry rules), `flows[{id, name, month}]`, `black_market[{id, name, year}]`, `effects[]`, `mood[]`, `reasons[]`, `phases[]` (transition periods), `payouts[]`, `currency`; the amounts of `flows`, `black_market` and `payouts` are already in millions of the country's currency |
| `politics.bricks` | | building blocks for laws: `bans, levies, benefits, limits, declarations` (`{id, name, unit, side, default, rate, amount, economy, active}`), `providers, fundings, accesses, rules, penalties, conditions` (`{id, name}`), `currency`, `per_unit` |
| `politics.wishes` | `party` | what the party wants: `[{ops, changes[], value}]` |
| `politics.offer` (O) | `bill, party` | the best offer `{params, cost}` ready for `politics.negotiate`, or `null` |
| `politics.laws` | | `[{id, title, date, decree, repealed, reversible, changes[]}]`; `id` goes to `politics.repeal` |
| `politics.elections` | | `next, president_next, polls[], past[]` |
| `politics.pillars` (O) | | `pillars[{id, name, loyalty, power, why[]}], coup_risk, coup_parts[], revolt, plot, grievances[]` |
| `politics.assessment` | | `score` 0–100, `grades[{id, name, value, text}]`, `verdict`, `current_government`, `governments[]` |
| `politics.policies` | | all the dials: `value, shown, usual, min, max, unit, domain, decree` |
| `politics.people` | | up to 80 persons who can be given an office |
| `politics.candidates` | `office`, `limit?` | who can be appointed: `skills[2]` the office needs, `subject` that helps, `holder` and `list[]` with `ability` as the viewer sees it, its usual `error`, `marks[2]`, `school`, `subject`, `months` of experience in that very office, `opinion`, `party`, `refuses`, `problem`. Own state only |
| `politics.powers` | | `president` (trust, conflict with the government, vetoes), `ruler`, `house` (second chamber), `court` (judges, cases with the expected votes, candidates for vacancies), `regions` (heads of regional authorities, relations, `refuses[]`), `federal`, `strain`; a missing body is `null` |
| `politics.members` | `chamber: lower\|upper\|regions`, `bill?` | list of names: `complete` (whether every seat has a person), `members[{id, name, party, region, vote, why, promised}]`; `vote` above zero is a vote in favour |
| `politics.stand` (O) | `person, matter` | how the given person would vote today; `matter` is `bill:12` or `case:3` |

`forecast`: `{yes, no, needed, passes, chance, veto, override_needed, parties[{party, seats, yes, for, reasons[{text, value}]}], rebels[{person, yes, votes, text}]}`.

`parts[]` says honestly what the law will do: `{text, world, economy, symbolic, note, effects[{id, name, value}], groups[{group, name, value}], budget, black_market}`. `world` concerns people and the state, `economy` the economy; the values are `works`, `partial`, `pending` (no effect yet) and `none`. `symbolic: true` is shown separately from those that work.

Building blocks of law in `ops` (next to the older `set_policy`, `tariff` and so on):
- `institution {institution, provider?: state|local|firms|nonprofit|nobody, funding?: taxes|contributions|insurance|pocket, access?: all|citizens|insured|workers|poor, scope?, months, compensation}`; a missing field means “no change”, `months` is the transition period, `compensation` 0–1 is the refund of acquired rights,
- `industry_rule {industry, rule: normal|open|licensed|monopoly|state|private|closed, compensation, months}`,
- `ban {subject, label, on, penalty: fine|warning|license|prison|death, enforcement 0–1, months}`; `subject` is a good or a block from `bans`,
- `levy {base, label, who, rate, amount}`, `benefit {who, label, amount, condition}`, `limit {matter, label, who, min?, max?, on, months}`, `declaration {matter, label, on}`, `amnesty {who, share, months}`.

The amount in `benefit` is a monthly sum per person, in `levy` a yearly one per item or person, both in model units: the amount on the screen divided by `per_unit` from `politics.bricks`. A limit with the unit `money` is a multiple of the average income. A subject outside the list is `other` with its own `label`. The server adds derived changes (for example contributions and spending after an institution is abolished), so after `politics.draft` send the returned `ops`.

Actions: `politics.bill {title, text?, ops, urgent?}`, `decree {title, text?, ops}`, `negotiate {bill, party, offer: law|office|region|bill, ops?, office?, region?, money?, other?}`, `position {bill, stance: support|neutral|oppose}`, `withdraw {bill}`, `repeal {law}`, `early_election`, `confidence_vote`, `appoint {office, person}`, `dismiss {office}`, `coalition {party, join}`, `address {topic: reform|unity|threat|apology}`, `emergency {months}` (0 ends it), `delegate {domain, on}`, `favor {pillar, budget}` (fraction of GDP), `purge {pillar}`, `rig {scale}` (secret). `ops` is a list of `LawOp`, objects from `law.translate` or plain text.

Centres of power: `sign_deal {bill, offer: law|office|region|bill, …}` (a deal with the president), `nominate_judge {person}`, `pack_court {seats}`, `verdict {case, comply}`, `region_deal {region, money}`, `force_region {region}`. A single person is persuaded with `people.deal {person, demand: "vote", matter, amount?, against?}` or in an ordinary conversation. A bill has `path {step, step_name, waiting, lower, upper, overturned, signed}`, and `forecast` additionally `upper` and `president`.

Parties (action group `parties`): `found_party {person, kind, issue?, name?, against?, secret?, budget?, insiders?}` (`secret` creates a secret operation, `against` aims the programme at the voters of that party, `budget` is a fraction of GDP), `merge {party, form: merger|list}`, `campaign {topic, region?, group?, budget?}`, `programme {axis: econ|social|auth|foreign, direction: -1..1}`, `party_leader {person}`, `rename_party {name?}`, `poach {person, offer: money|office|conviction, budget?}` (here `budget` is an amount), `provoke_split {party, person?, budget, insiders?}` (secret), `register {party, decision: allow|refuse|ban}`, `legalize {party}`. They act on the governing party. The preview gives `effects.will`: above zero the other side agrees. The electoral threshold is an ordinary law: the policy `election_threshold`. A party's number is permanent; after a merger `heir` points to the successor.

Text keys for options: `choice.politics.*`, `offer.*`, `stance.*`, `office.*`, `pillar.*`, `address.*`, `domain.*`, `regime.*`.

### Implementing decisions (`politics.rollouts {country}`)

A law sets the enacted value. `c.policies[...]` and `c.measures` always hold the value **in force in practice**, which approaches the enacted one as the offices do their work. The enacted value is given by `Country::enacted(data, policy)`, the full text of a measure by `delivery.full(measure)`. In `politics.policies`, `value` is the enacted value, `practice` the state in practice and `practice_shown` the state according to reports.

Returns `capacity` (0–1), `grade, grade_name, parts[{id, name, value}], digital, building` and, for your own country, `list[{law, title, since, office, office_name, minister, envoy, done, ceiling, months_left, stuck, verified, audited, priority, local, extra, cost, steps[{kind, name, from, now, to, done}], drags[{id, name, value, who, who_name}], lost, programme}]`. `done` is the degree of implementation **according to reports**: when officials are afraid, it is inflated. The true one appears after an audit (`verified`), after a leak, or to an omniscient viewer.

Actions: `politics.expedite {law, on}` (three at a time at most), `envoy {law, person?}` (without a person it dismisses), `rollout_money {law, budget}`, `inspect {law}`, `replace_staff {office}`, `digitize {budget}`, `entrust {law, on}`. The preview of a law has `forecast.rollout {months, ceiling, office, why}`.

### Health and succession (`politics.succession {country}`)

`rule, rule_name, rule_text` (how the system hands over power), `leader, deputy, deputy_title, acting, regency, heir, contest {kind, old, since, until, rivals[{who, base, base_name, force}]}`; for your own country also `clarity, backing, testament, strain, rivals[]`. `health {grade, stress, wear, away, leave, hush, open, gossip, ills[{id, name, since, grade}]}` is always visible at home, and abroad only when the illness is public.

Actions: `politics.anoint {person}`, `testament {person}`, `build_base {budget}`, `back_rival {person}`, `people.health_statement {open}` (the truth or a denial), `people.leader_leave {months}`.

## The cabinet runs the state (`cabinet.*`)

For a state led by a human, every field of government has a holder and a setting. Fields and holders: `finance, economy, energy, bank, foreign, defence, staff, interior, justice, health, education, services, chamber` (`ni_core::model::FIELDS`). Settings: `mine` (nothing happens unless the player does it), `ask` (the holder runs the routine and brings large, risky or irreversible matters to the leader), `run` (the holder runs it; only matters of the highest weight are brought).

| Query | Returns |
|---|---|
| `cabinet.overview` | `fields[{id, name, about, office, office_name, who, skill, rein, mood, open, pins[], orders[], last[]}]`, `reins[]`, `priorities[]`, `ranks[]`, `orders[]`, `presets[]`, `reserve`, `capital`, `open` |
| `cabinet.matters` | `open[]` and `closed[]` matters. `reasons[]` is the weighing of the minister (no unit, only comparable with each other); `effects[{key, name, value, unit}]` is what the decision does to the figures of the state where that can be estimated, `unit` being `money` (a year), `gdp` (share) or `points` |
| `cabinet.report {back?}` | what every holder did in a month: `fields[{deeds[], protests[]}]`, `silent[]` (matters settled without an answer), `quiet[]`, `months[]`; `back` counts months from the last one |

Only the state itself (or an omniscient viewer) may ask.

Actions: `cabinet.field {field, rein}`, `all {rein: mine|ask|run|usual}`, `release {lever}` (`*` for every pin), `priorities {first?, second?, third?}`, `instruct {order, value?}` (one of the presets), `limit {lever, bound, value?}` (`floor|ceiling|no_rise|no_cut|forbid|ask` on `policy:<id>`, `domain:<id>`, `action:<id>` or `deficit`), `lift {id}`, `answer {matter, accept}`, `reserve {value}`. The older `politics.delegate {domain, on}` sets the field that owns the domain.

**A matter** (`Referral` in `ni_core::model::cabinet`) is plain data for any future window or inbox: `id, kind (option|relief), field, who, made, due, action, params, key, args, value` (weight of each reason), `why[]` (why the leader is asked: `sole, grave, money, budget, reform, lasting, capital, odds, timid, order, relief`), `cost, grave, go` (what happens at `due` without an answer: carried out or dropped), `levers[], state (open|approved|declined|lapsed|defaulted|void), closed`. The deadline is never shorter than one turn of the player, except where the outside world sets it (an ultimatum, an offer that expires).

**Pins.** Any action of the player that sets something lasting records a pin on its lever (`policy:vat`, `treaty:DEU:alliance`, `rate`, `border:BLR:people`, …; `ni_cabinet::levers`). Options that touch a pinned lever never reach the holder's choice, and a matter that has come to touch one is void. A pinned spending or tax rule also stops the finance minister from holding back spending or easing collection. A pin made by a bill disappears when the bill fails. Parliament, courts and foreign states are not holders and are not bound by pins.

`cabinet.field, all, priorities, instruct, limit, reserve` are ordinary commands and work as steps of a scenario, also before anyone plays the state; settings made that way survive the usual mix a new player gets. The commands of the holders themselves (`cabinet.pact, pace, raise, object`) are kept out of the catalogue of steps.

A pin outlives a lost vote in the chamber. An answer given through `cabinet.answer` to a foreign proposal or threat pins its lever as well; a policy changed with the leader's consent is left alone for two years. `god.pact`, `god.border`, `god.regime` and `editor.set` on a policy move pins like the hand of the player.

When the justice field is not `mine`, the leader's office files the yearly declaration of assets if there is nothing hidden to declare; a leader with a hidden fortune is asked first (`people.interest_declare`), and if the deadline passes in silence the office files the cautious declaration that leaves the hidden part out, as the offices of unplayed leaders do, and says so in a secret event (`people.interest_filed`). Such a declaration can be probed like any other. Only a leader who keeps justice as `mine` and stays silent gets the public `people.interest_undeclared`.

Rebels at home belong to the interior ministry (strategy, militias, amnesty, offers), mercenaries and troops abroad to defence, backing of foreign movements to the services, naming a sponsor and calming a border dispute to foreign affairs. All but cutting support, dismissing mercenaries and calming a dispute count as grave, so with `ask` they go to the leader; autonomy, a share of power and troops abroad go to the leader even with `run`, and independence or a border clash is never carried out without an answer.

Events: `cabinet.matter, cabinet.warns, cabinet.relief_asked` (seen only by the state itself), `cabinet.resigned, cabinet.leak` (public).

## The inbox: everything that waits for the leader (`cabinet.inbox`)

One model for every decision that comes to a head of state. A system lists its open decisions as `Call`s (`ni_core::calls`, `System::calls`); it keeps their state, their deadline and what happens without an answer. `ni_cabinet::inbox` collects them, folds a minister's paper about a letter from abroad into that letter as advice, and decides how far each may interrupt. Nothing is stored twice.

| Class | Raised by |
|---|---|
| `crisis` | the crisis staff (`crisis.*`) |
| `threat`, `foreign` | ultimatums, our own expired ultimatums, offers (`nations.*`) |
| `battle` | battles where the state commands (`military.*`) |
| `bill`, `court` | bills held by the president or the upper house, laws struck down by the court (`politics.*`) |
| `offer` | private offers and blackmail (`people.interest_*`) |
| `minister` | matters a minister does not decide alone (`Referral`); a minister asking for money or threatening to resign |
| `coalition`, `congress`, `strike`, `general`, `press` | people who come with a demand (`politics.hear`); a motion of no confidence and a budget without a majority come in the class `coalition` |
| `opposition` | a player whose party is out of power: whether to follow it into opposition, an offer to join a new majority. The only class a player in opposition receives |

`cabinet.inbox` → `calls[{id, class, class_name, press: tray|notice|stop, handled, grave, sole, made, due, left, asks, who, title, text, details[], why[], room: {panel, args}?, replies[{id, name, action, params, reasons[], preview, blocked}], lapse, advice: {who, reply, reasons}?}]`, `classes[{id, name, about, field, field_name, usual, level, left, rein}]`, `pace`, `capital`. `handled` means a minister will answer; `room` names the panel or view where the matter is settled; `lapse` says what happens without an answer.

Actions: `cabinet.decide {call, reply}` carries out the action of the chosen answer as the player's own order, with its price and its pins. `cabinet.leave {class, on}` leaves a class to the minister of its field: he answers its matters whatever the setting of the field, but never against a pin and never one marked `sole`. Setting the field to `mine` takes the class back. `cabinet.interrupt {class, level: usual|tray|notice|stop}`.

A matter stops the turn when it is `sole` and `grave` and its deadline falls within one turn, or when the player has set its class to `stop`. A turn of several months ends early when such a matter comes up on the way.

`politics.persuade {bill}` buys the president's signature with political capital at the price ministers already paid for it; it is refused when the president is too far from the bill.

## People who come with a demand (`politics.hear`)

`Politics.audience` (`ni_core::model::audience`) holds the petitions of a state: who came, why, what they want, the deadline, the answer. Every full state has them, whoever runs it. They are raised in the monthly step by a person or a body with a motive read from the state of the world, never by a draw:

| Kind | Raised when | Without an answer |
|---|---|---|
| `coalition` | a junior partner is unhappy (low `relation`, votes lost since the election, a majority that hangs on it), or leaving already pays it better than staying: then the demand is an ultimatum. `part` records a pledge of half of the demand, due in nine months | the partner is offended more than by a refusal; after an ultimatum it leaves |
| `motion` | a motion of no confidence, a vote of confidence or a budget that has no majority; the forecast of votes is in the letter | the vote is held |
| `enter` | the player's cabinet has no majority and a party outside it would have one with it and wants in (`agenda::join_will`) | the party stays outside, a little colder |
| `join` | talks about a new majority include the player's party, which is in opposition | the talks go on without it |
| `lost` | the player's party no longer leads the government | the player goes on governing the state in the name of the new cabinet |
| `money` | a rollout in the minister's field is slow, money would bring it to the same point at least a month sooner, and the minister is able and ambitious enough to push | no money, a colder minister |
| `resign` | a minister distrusts the leader and the course, stands far from the government and has the courage or ambition to say so | the minister leaves |
| `congress` | the rift in the leader's party has grown (`Party.rift`) and a faction has a head | the delegates vote without the leader |
| `strike` | strikes have spread; the angriest of three groups of workers sends a delegation, with the policy that concerns it | the strike goes on |
| `guard` | the army chief sees a hostile neighbour, its strength and our low readiness | no exercises |
| `front` | the leader's own order holds a sector where the staff sees a good chance (`ni_military::staff::plead`) | the troops hold |
| `press` | a newsroom has most of a story about somebody in power | it is printed without a comment |

`politics.hear {petition, reply}` answers. Answers use existing mechanisms: a bill and a pledge, `politics.rollout_money`, `politics.expedite`, `politics.dismiss`, `nations.exercise`, `military.sector`, the relation of a party, memories of people, the evidence of an inquiry, the severity of a secret. A state run by the program answers at the deadline: each answer is weighed with its goals (`AiState.goals`) against its price. A player's silence is not a choice made for him: it has its own consequence, given in the table. A petition whose ground has gone is closed without an answer.

Events: `politics.asks_coalition, asks_strike, asks_congress, partner_heard, partner_soothed, partner_refused, minister_left, motion_settled, motion_beaten, motion_taken, motion_lost, strikers_heard, strikers_half, strikers_refused, hush_failed`.

## Governments that can fall (`politics.tenure`)

In every regime where the government needs a majority (`Regime::needs_majority`) the chamber decides how long it lives. Code: `ni-politics/src/tenure.rs` (partners, motions, budget, dissolution), `bench.rs` (a player in opposition), `standing.rs` (the view); state: `Politics.tenure`; constitutions and weights: `data/politics/cabinets.json`.

- **A partner's case.** Each month every junior partner compares leaving with staying. For staying speak the office it holds, laws it wanted, its liking for the leader; against it, votes lost since the election to the senior partner or a rival, pledges broken, a scandal, a majority without the present leader, a good election close at hand. When the sum is above zero, it first comes with an ultimatum (`politics.hear`); it leaves when the answer does not bring the sum back. `politics.partner_leaves` and `promise_recorded` warn in the preview.
- **A compromise is a promise.** It lands in `pledges` with the partner as addressee; keeping or breaking it changes the partner's account (`Tenure.books`), which fades with time. Governments run by the program pursue such pledges like any other.
- **A motion** is announced a month ahead with the count expected. It is tabled when enough seats would sign and the count can succeed, or as a gesture before an election. Where the constitution demands a successor, only a new majority can table it, and it takes office at once.
- **The budget** is voted in December. A defeat brings the government down or leaves last year's budget in force (`rolled`), as the constitution says; without a budget no bill may raise spending.
- **Dissolution** follows the rule of the state: the prime minister, only after lost confidence, the chamber itself, the head of state, or nobody. After a fall the chamber may choose an early election when most of it expects to gain.
- **Talks** may fail; after the number of months in the data the voters are asked again. Until then the old cabinet is a caretaker. One party with a majority of its own forms a government at once.

`politics.tenure {country?}` → `null` where the rule does not apply, else `type, type_name, seats, seats_total, majority, partners[{party, value, why[], kept, broken}], motion, count{against, support, away, needed, falls, voters[]}, rival[], budget{next, rolled}, rules[], past[], bench, mine, voice`. `partners` is shown only for one's own government. On screen and on the card `partner_case/<id>` the pull to leave is `0.5 + 0.5 × value`, and `why[]` of a partner is in the same points.

Actions: `politics.opposition {on}` follows one's party out of power and back, `politics.motion` tables a motion, `politics.accord {party}` talks with another party about bringing the government down, `politics.rally` wins voters. They cost `voice`, the weight of the opposition, which grows by the month. A player in opposition has no other order: the state is run by its government, and the engine refuses the rest (`Engine::BENCH_ACTIONS`). `Country::human()` says that a person sits at the controls, `Country::played()` that this person also governs.

Events: `politics.motion_tabled, motion_carried, motion_failed, motion_deal, trust_asked, budget_at_risk, budget_defeated, budget_passed, dissolved_by_president, snap_election, pledge_kept_partner, opposition_rally, back_in_power`. `politics.coalition_exit` carries the main reason.

The four functions `forecast`, `voice`, `rebels` and `vote` of `parliament.rs` have the signatures they had.

## Crisis staff (`crisis.*`)

A crisis has phases and a clock counted in hours. The clock moves only with decisions, conversations and waiting. The end of the turn closes an open crisis with the staff's own decisions. In countries run by the algorithm, and in observer mode, a crisis is settled at once and the outcome goes to the chronicle as `crisis.<kind>.end.<ending>`. The start of a player's crisis is the event `crisis.<kind>.start` with an importance of at least 64, so it interrupts the turn.

| Query | Parameters | Result |
|---|---|---|
| `crisis.current` | `country` | `{open, last}`: the crisis under way and the last one closed, both in the same form or `null` |
| `crisis.history` | `country` | `past[{kind, title, ending, ending_name, tone, date, foe}]`, `precedent` (−1: known for firmness, 1: known for giving way) |

Form of a crisis: `id, kind, icon, title, brief, phase, phase_name, phase_text, hour, due, opened, stake, place` (region id from `client/map/map.json`), `foe, region, dead, channel, currency, gauges[{id, name, about, value, start}]` (`tension, edge, trust, public, intel`), `feed[{hour, text, source, source_name, sure, kind}]` (`kind`: `report, secret, rumour, result, setback`), `cast[{role, role_name, person, ref, name, face, female, age, country, calling, foreign, opinion, topics[{id, name}]}]`, `advice[{person, name, face, female, age, country, role, office, option, option_name, text}]`, `options[{id, name, about, lean, hours, capital, covert, money, blocked, sure, low, high, good[], bad[]}]`, `words[]`, `steps[]`, `stall, bluff` (a chance or `null`), `can_channel`. `calling` (and `role` in `advice`) is `officer`, `cleric` or `civilian` and only picks the portrait. After the end, `ending {id, title, text, tone, marks[{id, name, value}]}`.

`low` and `high` are the staff's estimate, not the true chance: the lower the intelligence (`intel`), the wider and the more skewed the range. The true chance (`odds`) and an adviser's honesty (`honest`) are only for an omniscient viewer.

Actions: `crisis.choose {option}`, `wait {hours}`, `talk {role, topic: ask|press|offer|threaten|reassure}` (a canned answer that depends on the person's attitude, one hour per conversation), `stall`, `bluff`, `channel`, `delegate`. In editor mode `launch {kind, foe?}` starts the chosen crisis at once. A free conversation (`people.talk`) with a participant also moves the gauges, once per phase, depending on its tone.

## People, intelligence and the press (`people.*`)
A person is `person:<id>`, a country in the parameter `country`: ISO code, number or `country:<id>`. `lang` is optional. The player gets only what their country knows; observer and editor mode see everything. Short form of a person (`brief`): `{id, name, female, face, age, country, role, roles[], position, office, party, party_name, employer, employer_name, region, status, influence, opinion, known}`. `opinion` is computed only from known reasons, `known` 0–1 says how complete the file is.

| Method | Parameters | Result |
|---|---|---|
| `people.list` | `country, role, party (number), status, office: true, near (entity), search, min_influence, sort: influence/opinion/hostile/age, offset, limit` | `{total, people[brief]}` |
| `people.person` | `person` | `brief` and `traits` and `traits_certainty`, `views`, `goal`, `reasons[]`, `reasons_us[]` (a foreigner towards us), `family[{index, name, relation, adult, alive, person}]`, `secrets[{index, text, severity, public, fake}]`, `memories[]`, `ties[]`, `news[]`, `findings[]`, `watched_until`, `evidence`, `suggestions[]`; unknown fields are `null` |
| `people.reasons` | `person, about?` | `[{text, value, known, date, cause, cause_text}]`; everything we do not know is gathered in one entry with `known: false` |
| `people.network` | `entity, depth 1–3, limit` | `{root, nodes[{id, name, step, influence?, opinion?, position?}], edges[{from, to, kind, text, strength, secret}]}` |
| `people.operations` | `limit` | our operations: `op, kind, text, title, words, target, status, progress, budget, note, insiders[brief + version, told, since, risky, suspicion], published, source {kind, text, people[]}` |
| `people.insider` | `person` | assessment before letting the person in: `loyalty, integrity, greed, risky, reasons[]` |
| `people.findings` | | findings of intelligence `{date, about, name, text, confidence}`; they may be wrong or planted |
| `people.services` | | abilities, points, `intel[]`, `focus[]`, `watched[]`, `agents[]`, `held[]` (bribed and blackmailed), `agencies[]`, `prisoners[]`, `secrets[]`, `pressure` |
| `people.media` | `country` | newsrooms: `owner, views, reach, quality, independence, slant, journalists[], inquiries[{story, journalist, about, op, killed, near}]` (only the investigations we know about) |
| `people.newspaper` | `date?, country?` | `{date, year, month, name, articles[{outlet, media, slant, section, title, body, author, journalist, importance, event}]}`; sections `front, politics, economy, world, crime, opinion`; last month by default |
| `people.conversation`, `people.conversations` | `person` | `{person, talk, lines[], pending[{action, params, name, summary, preview}], suggestions[{id, text}]}`; list of recent conversations |
| `people.estimate` | `country, metric?` | estimates about a country: `{metric: {name, value, low, high, confidence}}` |
| `people.narratives` | `country?` | `{country, own, stories[], attention{used, limit}, trust, pressure{}, toward[{country, name, value}], tools{}}`; `pressure`, `toward` and `tools` only for one's own country. A story: `id, kind, name, claim, subject, subject_name, home, home_name, born, reach` (estimate, share of the population), `peak, trend: up/down/flat, groups[{kind, name, share}], effects{approval, trust, fear, radicalism, protest, war_support, vaccine, deposits, tension}, tired, lived, basis: facts/mixed/none` (null without fact-checkers), `truth` (observer only), `exposed, reply, against, event, hushed, origin{known, suspected, entity, name, foreign, text}, ours, can_expose`. Abroad only loud stories are visible |
| `people.campaigns` | `country?` | `{campaigns[{id, story, name, claim, actor, target, mode: covert/amplify/open/state, mode_name, monthly, since, until, live, op, reach, trend, risk` (exposure within a year), `exposed, traced}], trolls, craft}`; ours, an observer sees all |

### Skills
Every person has eight skills (`economy, law, diplomacy, command, intelligence, speech, organisation, expertise`, 0 to 1) in place of one competence. They follow from the profession, the school and the subject studied, age and talent (`traits.competence`), grow in an office that uses them and drift back after leaving it. `people.person` gives `skills[{id, name, value}]` as the viewer sees them, `skills_error` (the usual error of these values; what is little known is drawn towards the average, so a stranger never looks perfect) and `basis {school, subject, career[], posts[{office, months, now, gain, ability}]}`. The error is smaller for people long in office, well known or examined by the services. A skill acts through mistakes and delay: slower implementation of laws, longer and less accurate rulings, a central bank rate set off the mark.

### Committees (`politics.committees {country?}`)
`{free, needed, seats, minority, sees, panels[], inquiries[]}`. `needed` votes of `seats` set up an inquiry; `minority: true` where the law lets a minority do it. `panels[]` are the standing committees `{field, name, chair, members[], seats[{party, seats}], amended, delayed, buried}`; empty without a free chamber. A bill that is not urgent is read by its committee in the month of the vote; `politics.bills[].path.reading` then holds `{field, name, chair, yes, all, advice: passed|amended|delayed|against|buried, was[]}`, where `was` describes the bill before the change.

`inquiries[]`, newest first: `{id, kind: scandal|corruption|theft|disaster|health|bank|supply|waste|force|services|war|legacy|loyalty|suspicion, matter, forum: parliament|party|service, phase: hearings|reported|dissolved, open, subject, by, minority, votes, chair, members[{…, bought, price}], seats[], opened, due, ended, proof, line, left, hearings[{person, date, reply: called|told|lied|refused|absent, text, caught}], conduct, chosen, conduct_name, ways[{date, text}], finding{id: clears|blames|dismiss|prosecute|remove, text, yes, no}, demand, obeyed, called, ruling}`. `proof` is what the hearings show so far, not the truth. A lie that was not caught is shown as testimony. Inquiries by the party or the services are visible only to their own state; `conduct`, `bought` and `price` too.

Commands: `politics.inquiry_open {person}`, `inquiry_conduct {inquiry, way: cooperate|stall|withhold|discredit}`, `inquiry_bargain {inquiry, person}`, `inquiry_fall {inquiry}` (the person under inquiry loses office at once), `inquiry_testify {inquiry, reply: truth|lie|refuse}` within the month in which `called` is true, `inquiry_answer {inquiry, accept}` until `demand`.

`source.kind`: `none`, `certain` (one person knew this version), `suspects`, `interception` (foreign intelligence, the insiders are innocent), `victim`, `service`.

Open actions: `people.arrest {person}`, `release {person}`, `reward {person, amount?}`, `punish {person, how: reprimand|dismiss}`, `talk {person, text}`, `confirm {talk, index, reject?}`, `close_talk {talk}`, `deal {person, demand: support|silence|information|resign, amount?}`, `focus {country, on}`.
Operations (each takes `insiders[]` and `versions: true`, that is a different version for every insider): `plan`, `trap`, `surveil`, `bribe`, `threaten`, `blackmail`, `gather`, `fabricate`, `disclose`, `intimidate`, `kidnap`, `assassinate`, `recruit`, `turn_officer`, `sabotage`, `cyberattack`, `steal_crypto`, `disinformation`, `fund_party`, `support_coup`, `kill_story`, `interrogate`; for an operation under way: `inform {op, person, text?}`, `abort {op}`. The forecast returns `required` (who has to know), `success` computed from what we know, and `warnings`. Without `insiders` only the indispensable persons know. Editor: `edit_opinion {person, about, value}`, `edit_tie {from, to, kind, strength, hidden}`.
Information (`people.info_*`): `campaign {story, country?, subject?, budget?, months?}` (`budget` per month), `rebut {story, how: facts|deny|admit|blame, country?}`, `censor {tool: platforms|shutdown|licence|arrest|lift, level?, region?, media?, months?}`, `checkers {level}`, `trolls {level}`, `amplify {story, country?, budget?, months?}`, `trace {story}`, `expose {story}`, `outlet {media, how: fund|warn|stop, budget?}`. In `campaign` the `story` is a kind (`prices`, `enemy_gates`, …), elsewhere it is the `id` from `people.narratives`. `disinformation {country, story?, about?, metric?, level?, subject?, budget?}` plants a hidden story; without `story` the service picks the one that resonates best, and `metric` with `level` additionally feeds the other side's estimates.
Text keys for options: `demand.people.*`, `metric.*`, `sabotage.*`, `sector.*`, `method.*`, `secret.*`.

### Personal interest (`people.purse {country?}`)

The private ledger of the leader of `country`. Only its owner sees it (and an observer); every other viewer gets an error. Amounts are in millions of the country's internal unit, like all other money.

| Method | Answer |
|---|---|
| `people.purse` | `{ready, person, total, hidden, free, dirty, shares_value, assets[], shares[], flow[], offers[], deals[], exposure{value, reasons[{id, text, value}]}, goods[], probes[], kickback, clean, skin, filed, debts[{who, amount}], outlets[], trophies[{id, name}], fall{threat, escape, coup_threat, coup_escape}, corruption, law, state_firms[{id, name, limit}]}`; `{ready: false}` before the first month |
| `people.bribable {purpose}` | up to 40 people who can deliver a `vote`, `verdict`, `silence`, `article`, `loyalty` or `influence`, each with `influence` and, for votes and verdicts, `matters[{id, title}]` |
| `people.skin` | `{skin}`: `""`, `gilded`, `marble`, `tent` or `cell`, only for one's own country |

- An asset: `{kind: cash|account|property|shell|crypto, name, place, value, declared, trace, dirty, frozen}`. `trace` and `dirty` are 0..1, `frozen` is the month of freezing or `null`.
- An offer: `{id, what, name, from, by, amount, matter, until, text}`. A deal: `{id, what, name, given, with, payer, amount, rest, matter, since, due, state: pending|done|broken|out, state_name, knows[person + feel, dead], gravity, leaker}`. `leaker` is filled only when the deal came out and exactly one other person knew.
- A purchase: `{id, group: safety|power|dynasty|show|style, name, about, price, upkeep, target, many, owned[{since, target, out}], afford, barred, show}`. `barred` is an English error text.
- Actions: `people.take_offer {offer, way?}`, `refuse_offer {offer, report?}`, `renege {deal}`, `pay {person, purpose, amount, source: purse|patron, matter?, against?, via?, about?}`, `fund_campaign {amount, hidden?}`, `kickbacks {share}`, `skim {firm, amount, way?}`, `trade_shares {firm, amount, sell?}`, `stash {amount, way}`, `donate {amount}`, `declaration {honest}`, `buy_private {good, target?}`, `probe {person}`, `drop_probe {probe}`. A parameter with the unit `private` is money entered in whole units of the currency. A preview shows the private cost as the effect `private_cost`.

## Weather and disasters (`climate.*`)
A region in a parameter: a code (`POL-MZ`) or `region:<number>`. A country: ISO code or number, ours by default. Amounts are in model units of the country they concern (`I18n.local(amount, country)`). Weather, warnings, damage and official losses are public. The true number of dead when the data are understated, the assessment of the response, spending, goals and trust are seen only by that country, an observer and the editor. The stolen amount (`stolen`) is seen only by an observer, and the thief (`thief`) by whoever knows their secret.

| Method | Parameters | Result |
|---|---|---|
| `climate.map` | `layer?` | `layers{layer: [value for every region]}`, `marks[{disaster, kind, region, country, force}]`, `warming` (°C since 1991–2020), `warming_preindustrial`, `emissions_gt` |
| `climate.region` | `region` | `weather{temp, temp_norm, rain_mm, rain_norm_mm, soil, soil_norm, snow_mm, river, wind_kt, drought}`, `normal{temp[12], rain_mm[12], elevation_m}`, `effects{}`, `reasons[{id, value, text}]`, `past[{date, temp_anomaly, rain, drought, crops}]` (24 months), `hazards[{kind, name, value, estimated}]`, `warnings[]`, `disasters[]`, `memory[]` (past disasters, who governed and the assessment), `works{levees, reservoirs}`, `repairs[]`, `evacuation` |
| `climate.disasters` | `country?`, `id?` | `active[]`, `ended[]` (up to 60 and 40, most important first), `count{active, ended}`, `year{disasters, dead, loss_usd}` |
| `climate.preparedness` | `country?` | `kinds[{kind, name, about, level, risk, local, goal, monthly, regions[]}]`, `development`, `harvest` (harvest against the norm), `trust`, `yearly_cost`, `insurance_paid`, `food_reserves[{id, name, weeks}]`, `repairs[]`; for others only a rounded `level` and `risk` |
| `climate.forecast` | `country?` | `quality`, `warnings[{region, name, kind, kind_name, date, chance, force, sure, decisions[]}]`, `regions[{region, name, drought, crops, months[{date, temp, temp_norm, temp_error, rain, rain_error, drought?}]}]` |

Map layers (`climate.layer.*`): `temp` °C, `temp_anomaly` °C, `rain` mm per month, `rain_anomaly` (1 = norm), `soil` 0–1, `drought` 0–1, `crops` (1 = norm), `river` (1 = norm), `hazard` 0–1, `warning` 0–1, `damage` 0–1.

A disaster: `id, kind, name, title, country, country_name, started, ended, active, force` 0–1, `magnitude?, industry?, warned, dead, displaced` (persons), `loss, loss_crops, currency, importance, sites[{region, name, force, dead, displaced, damage, evacuated, sick?, host}]`, `appeal, aid[{from, name, amount, currency, ours, accepted, date}]` (`accepted: null` waits for a reply), `measures, revealed, strain?{spread, lethality, sick}`. For us additionally `announced, tone, response{need, stock, months, met, care, troops, food, spent, foreign, acted, grade, probed}, blame, praise` and `decisions[{action, name, params, preview, blocked}]`: ready actions with a preview or with the reason why they are unavailable.

Actions: `climate.evacuate {region, share}`, `army {disaster, troops}` (thousands, 0 recalls them), `reserves {disaster, weeks}`, `relief {disaster, budget}`, `rebuild {region, budget, months?}`, `appeal {disaster}`, `answer {disaster, country, accept}`, `aid {disaster, budget}` (a disaster in another country), `message {disaster, tone: truth|calm|silence}`, `quarantine {disaster, level}` (0 ends it), `investigate {disaster}`, `prepare {kind: levees|reservoirs|rescue|warning|insurance, level, region?}`. `budget` is a fraction of GDP. `disaster` is the `id` of the disaster.

Text keys: `disaster.*`, `climate.layer.*`, `climate.effect.*`, `climate.prepare.*` (descriptions), `choice.prepare.kind.*`, `choice.message.tone.*`, `budget.climate`, `effect.*` (preview).

### Effects of the weather for other modules
`World.climate.effect(region)` returns `Effects`; 1.0 means no influence, missing data also give 1.0. The economy does not read them yet.

| Field | Range | Meaning |
|---|---|---|
| `crops`, `pasture` | 0.1–1.2; 0.4–1.1 | crop yield; fodder and livestock |
| `hydro`, `wind`, `solar` | 0.25–1.35; 0.5–1.5; 0.5–1.4 | possible output from water, wind and sun |
| `cooling` | 0.5–1 | possible power of nuclear and thermal plants when water is low or warm |
| `heating`, `air_con` | 0.3–3 | demand for heating and cooling against the norm of the month, on the scale of the yearly average |
| `river` | 0.2–1 | capacity of river transport |
| `infra` | 0.3–1 | temporary obstacles during a disaster, separate from the lasting `Region.damage` |

## Science and technology (`tech.*`)

The level of a field is a year of development (2012.4 = the level of the world frontier from the middle of 2012). In code: `c.tech.year("electronics")`. Fields: `TECH_FIELDS` in `crates/ni-core/src/model/tech.rs`. Military fields of foreign countries are rounded to 3 years (to one year with good intelligence), secret programmes are visible from intelligence 0.55.

| Method | Parameters | Response |
|---|---|---|
| `tech.overview` | `country?` | `fields[{id, name, about, military, year, frontier, gap, leader, focus, funds, pace{public, firms, abroad, all}, source}]`, `rank`, `score`, `prestige`, `average`, `world`, `funding{public, firms, army, policy, gdp}`, `talent`, `institutions`, `openness`, `effects[{id, name, value}]`, `licences[]`, `given[]`, `controls[]`, `controlled_by[]`, `ventures[]`; for others `funding`, `focus`, `funds`, `pace` and `source` are empty |
| `tech.breakthroughs` | `country?` | `list[{id, name, about, year, stage: done|running|ready|locked, date, kind, secret, first{country, date}, holders, needs[{field, name, year, have}], after[{id, name, done}], margin, cost, months, chance, suggested, effects[], prestige, race, why}]`, `early`, `max_budget` |
| `tech.projects` | `country?` | `list[]` (megaprojects: as above and `boost[{field, name, years}]`), `running[{id, kind: program|project, name, since, progress, budget, monthly, spent, cost, months_left, setbacks, chance, margin, partners[]}]`, `limit` |
| `tech.races` | `country?` | `list[{id, name, goal, goal_name, winner, stages[{id, name, first}], runners[{country, done, firsts, running, progress, margin}], can_join, why, prestige}]` |
| `tech.ranking` | `limit?` | `list[{place, country, score, average, leads[], firsts}]` |
| `tech.partners` | `field`, `country?` | `list[{country, year, gap, access, sells, fee}]`: whom one can learn from and who will sell a licence |

Actions: `tech.focus {field, share}` (the other fields scale proportionally; the additional `shares{field: share}` sets many at once), `tech.strategy {strategy: balanced|industry|digital|health|green|space|military}`, `tech.program {breakthrough, budget}`, `tech.project {megaproject, budget}` (both change the budget when used on a programme under way), `tech.stop {venture}`, `tech.partner {venture, country, share}` (the partner may refuse, `success` 0 or 1), `tech.share {country, field, months}` (0 ends it), `tech.license {country, field, months}`, `tech.control {country, level}` (0 lifts it). `budget` is a fraction of GDP per year, at most 0.03. The amount of public research spending is set by the policy `spend_research`.

Text keys: `tech.field.*`, `tech.break.*`, `tech.mega.*` (with `.about`), `tech.race.*`, `tech.effect.*`, `budget.technology`.

### Effects of technology for other modules

`c.tech.effect("key")` returns a multiplier, 1.0 when there is no influence or no data. Civilian multipliers start at 1.0 in the first month of the game and measure only the deviation from ordinary progress (year for year) and new breakthroughs, so they do not duplicate `tfp_trend`. The keys `military.*` and `defense.*` are absolute: they also contain breakthroughs from before the start.

| Key | Meaning |
|---|---|
| `industry.<id>` | productivity of the industry |
| `energy.efficiency` | how much service a unit of energy gives |
| `energy.nuclear`, `energy.renewable`, `energy.fusion` | productivity of power plants of the given kind |
| `energy.emissions` | emissions per unit of output (less = better) |
| `health`, `agri.yield`, `transport.cost` (less = better), `space.launch`, `research.speed` | health, yields, cost of transport, launch capability, pace of research |
| `military.land`, `.air`, `.naval`, `.missiles`, `.sensors`, `.cyber`, `defense.missile` | advantage from mastered military breakthroughs |

`c.tech.has("atomic_bomb")` says whether a country has mastered a breakthrough; `World.progress.firsts` who was first, `World.progress.races` who won a race, `World.progress.ranking` the order of countries.

`ni_tech::steal(w, d, who, from, field) -> Theft{field, gap, gain, plans, progress}` changes nothing; `ni_tech::receive(w, d, who, &theft)` books the gain.

## Armed movements and disputes (`conflict.*`)

The module is `crates/ni-conflict`; its state is `World.conflict` (`ni-core/src/model/conflict.rs`). Every text field is already in the language of the game. Figures about other states are blurred by intelligence coverage, `sure: false` marks them, and a movement the viewer's services do not know is left out.

| Method | Content |
|---|---|
| `conflict.country {country?}` | `movements[]` (full), `abroad[]` (movements elsewhere in which this state takes part), `past[]`, `disputes[]`, `stance {approach, hearts, militias, effort, men, spent, amnesty}`, `risk {year, kinds[{id, text, year}], why[{text, value}]}` |
| `conflict.world` | `movements[]`, `past[]` (the last 40), `disputes[]` with tension or clashes; feeds the `war` map layer |

A movement: `id, name, band (insurgency, separatist, jihadist, militia, cartel, mercenary), home, foe` (set when it fights somebody other than its home state), `phase (cells, insurgency, war, frozen, state, over), founded, opened, ended, end, fighters, held` (share of the state's population), `toll` (deaths in the last 12 months), `dead [rebels, state, civilians], regions[{region, hold, support}], backing[{country, state, money, arms, training, haven, troops, since, public, dead}]` (`state: true` helps the government; money and arms in million USD a year), `years[[year, dead]]`. The full form adds `leader, arms, why[], atrocities, accord {since, terms, kept}`, and with enough intelligence `income_usd[], funded, unity, groups[{group, support}]`. The state it fights also gets `odds` (balance of forces in the field) and `terms[{id, chance, why[]}]`.

A dispute: `by, holder, region, kind (land, sea, water, rivalry, backing), weight, heat, clashes, dead, year` (deaths this year), `last, crisis, fighting, war {win, worth, goal, why[]}` (only for the viewer's own disputes).

Actions: `conflict.strategy {approach: contain|force|hearts, hearts?, effort?}`, `conflict.militia {level}`, `conflict.amnesty {months}`, `conflict.offer {movement, terms: ceasefire|power_sharing|autonomy|independence}`, `conflict.hire {men}`, `conflict.dismiss {movement}`, `conflict.back {movement, money?, arms?, training?, haven?}` (secret), `conflict.cut {movement}` (secret), `conflict.troops {movement, men}` (0 brings them home), `conflict.expose {movement, country}`, `conflict.clash {country, scale: probe|strike}`, `conflict.calm {country}`.

Card topics: `conflict.risk`, `conflict.toll`, `conflict.held`.

Peace in a coalition: `nations.peace {country, terms}` may be sent by any member of a war to the leader of the other side (or by a leader to any member). Between two leaders it ends the war as before; otherwise it is a separate peace of that member and only `status_quo` and `white` are possible. Events: `war_left` (a member left the war), `war_goes_on` (the leaders made peace, others fight on; the war continues under a new id with the same start). A player whose leader made peace gets an offer of `peace` in `diplomacy.offers`.

## Army and war (`military.*`)

Details are seen by the owner of the forces and by an omniscient observer. Other countries' numbers are an intelligence estimate and have `estimated: true`. The sides of a war are numbered by an index: 0 are the attackers, 1 the defenders, and all two-element arrays (`men`, `losses`, `supply` and so on) are ordered the same way.

| Method | Parameters | Result |
|---|---|---|
| `military.overview` | `country?` | `units`, `personnel`, `mobilization`, `arms[{arm, text, units, men}]`, `gear[{id, text, have, need, stock, shop, monthly, generation}]`, `puppets[]`; own additionally `detail{strength, training, morale, readiness, supplies, other, pool, school[], reservists, wounded, called, dead, ammo, ammo_made, ammo_used, fuel, extra_cost, budget_musd, staff, projection, reserve, front, moving, garrison, forming}` |
| `military.forces` | – | `corps[{id, name, commander, since, won, lost, units[]}]`, `officers[]` (free officers), `staff` |
| `military.unit` | `unit` | full description of a formation: `gear`, `need`, `generation` by class of equipment, commander |
| `military.fronts` | – | list of wars under way: `war`, `attackers`, `defenders`, `side` (our side or `null`), `score`, `sectors[]`, `gains[{region, side, share}]` |
| `military.battles` | `war?`, `country?` | current and recent battles (short form) |
| `military.battle` | `battle`, `since?` | the battlefield, described below |
| `military.occupation` | `country?` | `region, by, owner, since, annexed, policy, population, damage`; to the parties to the dispute `resistance, collaboration, attacks`; to the occupier `garrison, wanted, why[]` |

A front sector (`sectors[]`): `id`, `ends[2]` (the region on the attackers' side and the region on the defenders' side), `names`, `holders`, `km`, `river`, `hills`, `sea` (a landing sector), `side`, `posture`, `manual`, `men`, `power`, `supply`, `recon`, `air`, `blockade`, `losses`, `battle`, `works` (fortifications), `gains`, `terrain`, `chance` (chance of an attack) and `why[]` (components of that chance).

### The battlefield

`military.battle` returns a short form (`id, war, sector, region, name, attacker, lead, side, limited, started, hour, active, men, losses, front_km, gear_lost, civilian, commanders, verdict`), and to participants and an observer also:

- `field`: `width` and `depth` in kilometres, `cols` × `rows` cells in `cells` (by rows, the first row at y = 0), `legend` with the names of types (`open, forest, town, hills, water, marsh, works`), `start` (the starting line of the attack, 10 km), `tick_hours` (simulation step, 4 h), `limit` (the longest time in hours; twice as long when the player commands), `roads` and `rivers` (lists of polylines `[[x, y]…]` in km), `gain` (the shift of the front in km that the gained ground gives), `breakthrough` (the y at which the attack breaks the defence), `mud`, `snow`, `fort`, `night`.
- `units[]`: one element is a battalion or a group of battalions. `id` (a permanent number within the battle), `side`, `owner`, `arm`, `x`, `y`, `strength` (fraction of the establishment), `men`, `fate` (`fighting|broken|withdrawn|destroyed`), `seen` (0–1, how well the enemy sees it), `hit` (it was hit in the last step), `range` in km. One's own also have `morale, org, ammo, dug, task` (`hold|advance|support|reserve|fallback`), `goal[x, y]`, `unit` (number of the formation), `name` and `order` (the group's own order in the shape of `plans[]`, or `null`).
- Enemy units appear only at `seen` ≥ 0.25, with a blurred position and rounded numbers. The position error is constant for a given unit and shrinks to zero as `seen` grows to 1. `hidden: true` means that something has not been detected yet.
- `plans[2]`: the orders of our side `{intent: defend|assault|retreat, axis, breadth, line, commit, reserve_x, fire[x, y], air, manual}`, `null` for the enemy.
- `grade[2]` (cohesion), `supply[2]`, `recon`, `air[2]`, `advance_left` (how many hours can still be played), `log[{hour, text}]`.
- `outlook`: an estimate of the attacker's chances (0.05–0.95, in steps of 0.05) from strength, cohesion and the shift of the front; `null` after the decision. A participant gets an assessment with an error that grows with poor reconnaissance and changes once a day.
- `events[{hour, kind, side, from, to, at, goal, area, n}]`: what happened during the last day; `since` limits the list to entries from the given hour. `kind`: `fire` (direct fire), `shell` (artillery, `area` is the radius in km), `air` (air strike, `n` are the aircraft lost), `broken`, `destroyed`, `retreat`, `breach` (the line broken through). `from` and `to` are the `id` of units, `at` and `goal` – from where and to where. An undetected shooter has `from` and `at` equal to `null`, and with fire at an undetected target `goal` is approximate. Events are not in the save: after loading, the list starts with the next step.
- `planes_lost[2]`: aircraft lost over the field, `held`: the battle waits for the player's orders.

After the verdict `units` and `field` stay in the last state: for a month, and for a year in battles commanded by the player. Both sides are then fully revealed. Later `units` and `field.cells` are empty.

Roads follow from the region's road connections in `World.network`, and a river from the region's data. On a road a unit moves faster and mud hinders it less; a road across a river is a bridge, unless the region's road network is badly damaged.

The attacker always starts at y = 0 and moves towards growing y, whether it is side 0 or 1: `attacker` decides.

Orders: `military.battle_order {battle, order, x?, y?, units?}`. `units` is a list of `id` of one's own units (or the string `"3,7,12"`): then only that group gets the order and keeps to it independently of the plan of the whole side, until `auto` with the same list. A group order does not switch the staff off for the rest of the troops. The orders `auto` and `retreat` for the whole side cancel the orders of groups.

| `order` | Meaning | Parameters |
|---|---|---|
| `axis` | attack along an axis | `x` |
| `line` | defence on a line; for the attacker it breaks off the attack | `y` |
| `reserve` | the reserve enters the fight | `x` |
| `artillery` | concentration of long-range fire | `x`, `y` |
| `air` | air support, works when `air` > 0 | `x?`, `y?` |
| `retreat` | retreat | – |
| `auto` | command returns to the staff | – |

The first order switches the staff off for that side (`manual`): it stops changing the axis, the line and the reserves and no longer breaks off the attack on its own. `military.battle_advance {battle, hours}` plays the battle up to 672 hours (four weeks) ahead within one turn. A battle in which the player has given an order does not run by itself: if undecided it passes to the next turn with the same arrangement of troops, and after 13 weeks without orders the staff takes it over. In the others a week of the game only adds the missing hours, and randomness depends on the battle's seed and the hour, so a battle played by hand without orders ends the same way as an automatic one. The client refreshes the view with successive `military.battle` requests after every `battle_advance`; positions between steps can be interpolated by `id`.

`verdict`: `winner` (side), `country`, `reason` (`breakthrough, ground_gained, culminated, line_held, repelled, attacker_withdrew, defender_withdrew, called_off`), `text`, `km`, `factors[]`.

### Actions

`military.sector {sector, posture: hold|attack|limited|withdraw|staff}`, `military.deploy {corps, sector? | region?}`, `military.move {unit, sector? | region?}`, `military.staff {on}`, `military.fortify {region, share}`, `military.landing {region}`, `military.battle_order`, `military.battle_advance`, `military.raise {arm, region?}`, `military.disband {unit}`, `military.commander {corps, person}`, `military.occupation {region, policy: mild|firm|harsh}`, `military.annex {region}`, `military.release {region}`, `military.free_puppet {country}`. Mobilisation, exercises, war and peace stay in `nations.*`; peace has a new condition `puppet` (a dependent state).

### Air force (`military.air {country?}`)
`total.<kind>{planes, generation, lost}` for `fighter, strike, bomber, transport, scout, tanker, drone, helicopter`; `air_defense{power, launchers, interceptors, stopped}` (`stopped`: the fraction of missiles stopped last month); `sectors[{id, war, names, side, sky[2], support[2], eyes}]` (air control, support of troops and reconnaissance on a front sector). Only the owner gets `wings[{id, name, craft, planes, full, generation, pilots, ready, base, base_name, range, task, tasks[], war, manual, lost}]`, `orders[{kind, n, due}]`, `stores` and `made` (monthly production).

Tasks (`task`): `rest` rest, `cover` cover, `support` support of troops, `interdict` isolation of the battlefield (destroys supply routes and trains, that is the edges of `World.network`), `suppress` suppression of air defence, `recon` reconnaissance, `strategic` strategic strikes, `naval` the fight for the sea, `lift` airlift. `wings[].tasks` gives the tasks allowed for the given aircraft.

### Navy (`military.navy {country?}`)
`projection`, `lift` (how many soldiers the first wave can carry), `total.<class>` for `carrier, nuclear_sub, submarine, escort, landing, coastal`, `waters[{war, sea{id, name}, control, enemy, ours, theirs}]`, `blockades[{war, country, by, level, since}]`, `straits[{id, name, keys[], ours, mode, by, since}]`; to the owner `fleets[{id, name, ships, lost, crew, ready, generation, port, port_name, sea, mission, reach[{id, name}], war, manual}]` and `orders`. A basin in actions is the `id` from `reach`.

Tasks: `port, patrol, blockade, convoy, hunt` (hunting submarines), `assault` (cover of a landing). A strait has the mode `open`, `warships` (closed to foreign warships) or `closed` (closed to trade as well).

### Strategic strikes (`military.strikes {country?}`)
`ours[]` and `theirs[]`: `{id, war, by, foe, target, firm, effort, manual, since, fired, stopped, planes, damage, total, civilian}` (`damage` is the effect of the last month, the other numbers are sums since the start of the campaign); `foes[{war, country, shots, planes, stopped, targets[{id, damage}], firms[]}]` – a forecast with all forces used; `defense{shelter, dispersed, stopped, arms_damage, shield}`, `wrecks[]` (destroyed plants being rebuilt), `stores` and `made` for `cruise, ballistic, drones, guided, interceptors`.

Targets: `energy, fuel, transport, arms, firms` (a single firm can be named), `command, airfields, cities`. Three campaigns can be run at a time.

### Nuclear forces (`military.nuclear {country?}`)
`ours` and `powers[]`: `{country, estimated, intel, warheads, legs{land, sea, air, tactical}, boats, doctrine, alert 0–3, reliability, tested, shield, warning, scares}`; in `powers` also `their_answer` (how many warheads would reach us after our first strike), `our_answer`, `fear` 0–1 (with the allies' umbrella) and `threat`. What intelligence does not know is `null`. Then `program{progress, material, design, obstacle}`, `rungs[{id, name}]`, `ladders[{war, who, foe, rung, step, since, used, steps, want, pressure, why[]}]`, `fallout[{region, name, level, since, by}]`, `cooling` (degrees).

Rungs: `calm, threat, alert, test, tactical, counterforce, cities`. `pressure` is an open sum of the components in `why` (doctrine, stakes of the war, front, leader, fear of retaliation); `want` is the rung the command wants to climb to. The algorithm climbs one rung a month, the player may skip one at most. Doctrines: `no_first_use, retaliation, escalate, warning`.

### Actions of the air force, navy, strikes and nuclear weapons
`military.wing {wing, task, region?}`, `military.air_tasks {craft, task}`, `military.fleet {fleet, mission, sea?}` (`task` and `mission` equal to `staff` hand the decision to the staff), `military.strait {strait, mode}`, `military.campaign {country, target, effort, firm?}`, `military.campaign_stop {campaign}`, `military.order_planes {craft, n}`, `military.order_ships {ship, n}`, `military.stockpile {store, share}`, `military.shelters {share}`, `military.air_defense {share}`, `military.dispersal {on}`, `military.doctrine {doctrine}`, `military.alert {level}`, `military.escalate {country, rung, region?}`, `military.deescalate {country}`, `military.warheads {share}`. `nations.nuclear_strike` takes `scale`: `tactical | counterforce | strategic`.

### Air support in a battle
`air[side]` (0–1) is the value of the sector's `support` at the moment the battle opened, and the order `air` points to where the strikes fall. They are weakened by enemy air defence standing on the field. `recon` includes air reconnaissance (`eyes`). Strikes and lost aircraft are in `events` (`air`) and in `planes_lost`; lost aircraft are taken from the wings supporting the troops.

UN mandates: a no-fly zone (`no_fly`) weakens the air force of the country it covers, the more so the stronger the air forces of the countries that backed it. Flights despite the ban cost aircraft and relations (event `military.no_fly`), so under strong surveillance the staff keeps the aircraft on the ground. The mandate `force` lowers the political price of strikes, but not of strikes on cities.

### What the forces need (`military.overview`, `detail.need`)
Own forces only: `asked` (need of the month, million USD), `ceiling` (`spend_military` as a month's money), `granted` (0-1, the part the government funds), `stake` (share of a year's output accepted above the ceiling because of a war), `classes[{id, text, musd, lasting}]` and `goods[{good, units, lasting}]`, the same need as goods in real units. The classes are `pay`, `reserves`, `civilians`, `pensions`, `care`, `kit`, `support`, `signals`, `fuel`, `upkeep`, `ammunition`, `missiles`, `replacement`, `losses`, `programmes` (weapons on order), `estate`, `research`, `warheads`. `lasting` marks a class that is investment (gear, orders, buildings, research, warheads) and not running consumption, and in a good says how many of its units are. The need is reckoned every month and is not bought yet: purchases still follow the budget line.

### State for other modules

`Country.forces` is the full model, and `Country.military` is a summary computed from it every month. Changes written to `military` by an action or by the editor are carried over to the formations right after the action (`on_command`). The air force, navy and arsenal are in `forces.wings`, `fleets`, `stores`, `arsenal`; the picture of a war in `World.warfare`: `waters`, `sieges` (`level` 0–1: what fraction of the country's sea trade is cut off), `gates` (straits), `campaigns`, `wrecks`, `ladders`, `dust` (fallout in regions), `chill` (cooling, already subtracted from `climate.warming`). A blockade and closed straits raise the `damage` of sea edges in `World.network`, and `warfare.cuts` remembers how much to take off when they end.

For organisations: the event `military.city_strike` has `countries = [perpetrator, victim]`, the number of dead in its arguments and a cause; `war.civilian` adds up the victims. Nuclear programme: `arsenal.material` (fissile material 0–1) and `arsenal.signs` (0–0.9, how far the programme gives itself away to inspectors and intelligence). `military.nuke_program` is 0.6 × material + 0.4 for the design (the breakthrough `atomic_bomb`), so progress alone without the technology ends at 0.6. `ni_military::nuclear::{fear, survival, strike, obstacle, enrich}` are public.

`World.warfare.fallen` contains the wars in which one of the sides has collapsed; `ni-nations` settles them.

## Interventions (`god.*`, `crates/ni-god`)

An intervention is an ordinary command with an editor action `god.<power>`. It is accepted from an observer and an editor; in a game that is being played the server refuses it. The acting country does not matter, so `country` may be left out. `action.preview` checks the target and foretells the effects, `action.execute` carries it out, and the command goes into the log of the save, so a replay repeats it.

| Method | Result |
|---|---|
| `god.powers` | `{groups, techs, powers: [{id, group, scope, brush, fields}]}`; `scope` is regions, states, world, person or firm; a field has `type` (number, choice, good, tech, place, country, person, flag, text), its range or options, the default `value` and `optional` |
| `god.aim {target}` | `{regions, states, subject, people}`: whom the target means today |
| `god.log {limit?}` | `{deeds: [{id, date, power, params, regions, states, subject, until, ended, active, out}], active}` |

**Target.** A state may also be named in Polish or English, which is how a scenario reaches a state it founded itself. Plain data, also meant for scenario files: `{"regions": ["POL-MZ", "region:40"], "states": ["POL", "country:3"], "groups": ["bloc:EU", "coast"], "world": true, "except": ["DEU"], "subject": "leader:POL"}`. Every part is optional and they add up. Groups: `bloc:<id>`, `continent:<name>`, `regime:democratic`, `regime:other`, `income:low|middle|high` (World Bank thresholds), `neighbours:<ISO>`, `allies:<ISO>`, `enemies:<ISO>`, `nuclear`, `at_war`, and `coast`, which keeps only coastal regions of the rest. Subjects: `person:<n>`, `firm:<n>`, `leader:<ISO>`, `office:<ISO>:<office>`, `governor:<ISO>`, `heir:<ISO>`, `head:<ISO>:<party>`, `party:<ISO>:<party>`, `group:<ISO>:<kind>`, `largest:<ISO>[:<industry>]`. A short form is accepted as well: `"POL"`, `"region:40"`, `"bloc:EU"`, `"world"`, or a list of these. A power aimed at regions takes all regions of the named states; a power aimed at states takes the owners of the named regions.

**What a power touches.** A power never writes a result, only a cause that the models already read:

| Group | Entry points |
|---|---|
| people | age bands, group sizes, plant crews and savings; `birth_k` and `death_k`; mood shocks, radicalism, views |
| disease | `ni_society::plague::unleash`, compartments of the epidemic, the vaccine of the race |
| nature | the weather of the zones (`Zone::step`), `ni_climate::disaster` and `loss::toll`, `climate.warming`; plant capacity for harvests and soil |
| resources, prices | plant capacity and stocks; a price is reached through supply: capacity starts at `(1 + change)^-0.4`, then every month capacity and stocks are adjusted until the price people pay is the one asked for |
| money | the pressure on the currency (`cur.jolt`), bonds, ledger `issue` and `retire`, bank capital, share prices |
| technology | `ni_tech::venture::grant`, field levels, `theft::steal` and `receive` |
| politics, persons | `ni_politics::god` (regime, coup, revolution, election, ruler, polls), `ni_people::vitals`, `ops::die`, `press::secret_out` |
| war | `ni_nations::war` and `ni_nations::god`, `borders::impose`, formations and stocks, `nuclear::publish` |
| routes and plants | `World::strike` (`sever`: pipelines, ports, rail, roads, power lines), `World::endanger` (`peril`: a danger on the seas by the regions; with the optional `whose` it falls only on cargo to and from that state), `ni_economy::ruin::wreck` (`ruin`: the makers of one good) |
| information | `ni_people::info::rise::born`, silencing of the media |
| the map | `ni_nations::territory::queue`; borders move at the end of the month |

Effects that last are spells in `world.god.spells`. Each month `GodSystem` runs before every other system: it bends next month's weather, opens deposits, keeps the press silent, and takes back what has expired. `god.stop {deed}` ends one early.

The log marks every deed in the chronicle with the event `god.deed`, which only an observer or an editor sees. What the people of the world can see has events of its own (`god.vanished`, `god.eruption` and so on) with natural causes, so states and the press react without knowing who did it.

**Adding a power**: one line in `powers()` of the right file of `crates/ni-god/src`, a check that explains a refusal and foretells effects, a run function, texts in `data/i18n/{pl,en}/god.json` (`action.god.<id>`, `.desc`, `param.god.<id>.<field>`, `choice.<id>.<field>.<option>`, `god.effect.<key>`), refusals in `client/i18n/errors/god.json`, and a row in the test `a_year_after_every_power_the_books_still_balance`, which fails if a power is missing from it.

**Building a world** (`crates/ni-god/src/order.rs`, group politics and war). The powers a scenario needs before the first turn: `throne` (a regime led by one person, a new ruler or the present one, an heir accepted, disputed or missing), `party_new`, `party_ban`, `ballot` (an election in so many months), `policy` (one policy parameter), `ownership` (firms and services to private owners or to the state), `control` (who runs a state: the algorithm or a language model), `bloc_found`, `bloc_join`, `bloc_leave`, `bloc_end`, `sanctions`, `join_war`, `occupy`, `withdraw`, `puppet`, `patron`, `walls` (borders closed with every neighbour) and `trust`. Rebellions come from `crates/ni-god/src/conflict.rs`: `movement`, `civil_war`, `rebel_help`, `rebel_end`. They act on the first day like all the others, so there is one vocabulary for god mode, experiments and scenarios.

### Experiments (`crates/ni-server/src/lab.rs`)

`lab.start {plan: {name, years, runs, countries: [ISO], branches: [{name, steps: [{action, params, after, country?}]}]}}` runs up to six branches of the present world, each `runs` times. `after` is the month of a step, counted from the start. The first repetition keeps the seed of the world, the next ones change it, and the same seeds are used in every branch. Every state is run by the AI. Runs go one after another in the background and wait while a turn of the game is being calculated; the notification `lab` carries `{running, done, total, branch, seconds_left}` and at the end `{result, csv}` or `{error}`.

`lab.compare {family, scenarios?, years?, runs?, lang}` starts the scenarios of a family (`data/library/families.json`, listed by `scenario.list`) and the undisturbed world, each from a fresh world of the start and seed of the family, so it needs no game in progress. The second branch is a placebo: the undisturbed world in which the followed states declare a new national holiday. The world is chaotic, so this change, which should not matter, shows how large the difference between two runs is by itself. Progress, cancelling and the report are the same as for an experiment; steps that were refused are in `runs[].refused`. Without the window: `tools/build.sh run --release -p ni-server --example compare -- taiwan 5 2 <folder>` (the last optional argument: scenario ids separated by commas).

`lab.report` returns `table` (area → figure → one `{start, mean, spread, average, low, high}` per branch; `mean` is the last month, `average`, `low` and `high` cover the whole period). In a comparison every entry also has `effect`: `{points, average: {value, noise, real}, end: {…}}`. `value` is the mean over the seeds of the difference from the undisturbed world on the same seed (a share, or a difference of rates when `points`), `noise` is the root mean square of the same difference in the placebo, and `real` is true only with at least three seeds, the same sign on each and a value over three times the noise, `curves` (the same areas, `mean` and `spread` month by month), and `only`: events of importance 50 or more whose share of runs differs between branches by more than 0.4. Areas are `world`, the followed countries, `exchanges` (the index of every stock exchange in its own currency) and `currencies` (dollars for one unit). Besides the figures of a state, `world` and every followed state have `made.<industry>` (output a year at start prices: chips, electronics, cars, machinery, electrical goods, medical equipment, aircraft, arms) and `price.<good>` (1 = the price at the start), states have `sector.<sector>` (share prices of the sector, 100 at the start), and `world` has `output` (product at constant prices), `trade`, `trade_real`, `stock` and `fear`. Reports are in `saves/experiments`, with a CSV file beside each (`branch,seed,year,month,area,metric,value`).

## Models in decisions (`minds.*`, `crates/ni-server/src/minds`)

One mechanism serves every kind of actor. The rules build a briefing (only what the actor would know), a list of legal moves with the worth the rules give them, and their own choice. A model picks numbers from the list and gives a reason. Anything else (no model, limit reached, no answer in time, an answer off the list) leaves the matter to the rules, and the record says which.

- `minds.info` → `{settings, reaches[], paces[], spreads[], waiting, recorded, replay, kinds: [{kind, every, paced, ready}], named[]}` (`paced` is false for clubs, which are asked when a bill comes to a vote). `named` are the states whose controller is a model of their own (`game.new {llm}` or `editor.control`); they are asked whatever the settings say.
- `minds.set {settings}` → as above; only the host, only between turns. `settings = {on, kinds: ["state", "cabinet", "bank", "firm", "club"], reach: "none"/"named"/"neighbours"/"powers"/"all", states: [iso3], pace: "even"/"weighted"/"near", every: {kind: months}}`. It is stored in the world (`settings.minds`) and saved with it; keys, providers and the spending limit stay in the configuration of the hub. A month is the shortest step at which anybody decides, so `every` counts months; allowed values are `paces`. `reach` is about other states: `powers` are the states modelled in full (`Tier::Full`), `named` are the states of the list `states` (left out while empty, kept when another reach is chosen), `none` leaves the player's own ministers, central bank and largest companies.
- `minds.estimate {settings?}` → `{kinds: [{kind, actors, every, calls, tokens_in, tokens_out, measured, provider, price_known, usd, ranks: [{rank, actors, every, calls, provider, usd}]}], calls, usd, price_known, seconds, hands, late_months, limit, used, months_under_limit}` for one game month. The size of a question is measured on questions built from the present world; the size of an answer is an estimate from `data/llm/minds.json` until the hub has counted enough answers in this calendar month (`measured`). `seconds` is how long the answers of a month take at the mean speed measured in this calendar month with `hands` questions at a time (null until every asked kind has answered once); the player does not wait for them, see below.
- `minds.record {country?, kind?, by?: "model"/"rules", decision?, limit?}` → `{counts: {model, off, budget, silent, invalid}, differs, lost, list}`, newest first. An entry: `{id, date, country, actor, actor_name, kind, field, field_name, by, provider, differs, open, note, line, chosen[], rules[]}`, a move `{act, text, details[], reason, refused}`. For a state whose government the viewer does not see, `open` is false and only who decided, when and for whom is given. The board of a company is open to the observer and the editor, and to the government only when the state owns the company. For a company `field` is its id (`firm:12`) and `field_name` its name.
- `minds.answers` (observer and editor) → the record as answers that can be played again: `{start, seed, player, settings, states[], changes: [[date, {settings} / {model: iso3} / {rules: iso3}]], lines: [{country, kind, field, date, provider, strategy, choices: [{action, params, reason}], failed, note}]}`. `game.new {answers}` with the same seed, start and country takes the decisions from it instead of a model; a line may also name a move by its number (`option`), which is how a test or a script writes them. A missing line counts as no answer. `settings` and `states` are those of the first month; `changes` are the later ones, taken from the command log, and the replay makes them in their month. A line for `minds.staff` carries no rate, because the staff's path is worked out anew.
- **One path for every state led by a model.** A state set to a model by hand (`Controller::Llm`) and a state inside the reach are treated alike: the model chooses the moves of its government in the months it is asked, and everything the rules do every month without a choice (automatic corrections of the budget, answers to offers, the stabilisation programme, the ladder of a nuclear crisis) goes on. After an answer the rules make no moves of their own until the next question, unless the state is at war or an ultimatum is open. Without an answer they decide as usual. Only a state led by a human (`Country::played`) differs. The list handed to `Engine::step` has no effect any more.
- **Boards of companies** (`kind: "firm"`). Asked are the `firm.most` largest companies by revenue of every state within the reach and of the player's own, if their yearly revenue is at least `firm.least` of the output of the world; schools, hospitals and other public services are left out. The moves come from the code that makes them every month: `firm.invest {pace}` (a part or a multiple of the planned investment, above the plan only when cash and new credit cover it), `firm.list` (`corporate::floats`), `firm.issue {share}` (`may_raise`, with the size the rules would choose), `firm.bid {firm}` (`corporate::reach`), `firm.act {act}` (`lobby`, `finance`, `capital`: what the head of the company could do that month under `react::moves`). At most `moves.firm` moves, one of each kind. The answer is kept in `World.minds.boards` until the next question: the pace holds all that time, the other moves are carried out in the same month by the usual code, and what the board did not choose the company does not do until then. A move that found no buyer or lost its occasion is marked in the record (`refused`: “the occasion passed”). `economy.firm` has `board: {pace, until}` while a pace other than the usual holds.
- **Clubs in parliament** (`kind: "club"`, `minds/club.rs`, `ni-politics/src/clubs.rs`). Asked before a vote in the first chamber of a democratic state modelled in full, the player's own included, when the expected count is within `club.near` of the needed one, the bill touches the constitution, or its size is at least `club.size`; at most `club.bills` bills of a parliament in a month and the `club.clubs` largest clubs with `club.least` of the seats. Not asked: the party that brought the bill, the leading party about a government bill, the leading party of the player's state, the party that the player leads in opposition (`tenure.bench`), and a club that has promised its votes. `field` is `<bill>.<party>`, `actor` the party. The one move is `club.line {line: "for"/"against"/"free"}`.
  - The line is kept in `World.minds.clubs` with the text of the bill until the vote is over, and `parliament::forecast` uses it wherever the same text is counted, also in the committee and in the upper chamber. A named line has at least the strength `club.whip` on the scale of the score of a club. When it goes against what the rules would do, members weigh their whole conviction against it and not only their distance from the party, so more of them break ranks. A free vote gives every member an own vote, and nobody is listed as breaking ranks.
  - If the committee changes the bill, the line lapses and the decision says so (`refused`). If clubs that departed from the rules hold at least as many seats as the margin of the vote, the causes and events of the vote are marked with the decision of the largest of them.
- **The governor is asked once.** With ministers and banks both switched on, the governor of the player's bank gets one question (`kind: "bank"`, `field: "bank"`): exactly one move that names a rate and at most `moves.cabinet` of the other tools of the post. While a rate named by a model holds, the rules of the cabinet do not touch the rate.
- **The rules' choice of a bank** in the record is the rate the rules would have set in that very month; it is filled in when the month is worked out (`Minds::ruled`). Until then it is the staff's forecast, which is also what the model saw.
- **Marks.** A command that carries a model's move has `_mind`, the id of the decision, in its parameters, also while it waits for the leader's approval. The causes and events it makes are kept as ranges in `World.minds.marks`; A note of the economy or of the exchange carries the id in `Note.mind`. `behind_cause` and `behind_event` find the decision, also for a later event with that cause (a law that passes months later). `by_model` stands in `world.events`, `world.explain`, the changes of `explain.card` and the articles of the press.
- The push `minds {date, counts, waiting, budget}` comes after a month with questions; `counts.late` are answers from earlier months carried out now, `waiting` the questions still open; `budget` is true once per calendar month and limit, when the limit has stopped the questions.

**What a question holds.** Beside the report every kind of actor sees its own last decisions with the line it took and what did not come about (`news.past`). A move of a state or a minister carries `rules_score`, `capital`, `covert`, `money` (in words: “0.29% of GDP”), `chance`, `changes` (the articles of a law), `serves` (the aims it helps or hurts in the reckoning of the rules), `expected` (its direct effects on the figures the preview knows), `gains`, `loses` and `risks` (at most `named` of each); zeros and empty lists are left out. A move the preview refuses, or one that costs more capital or covert points than there are, is not shown. A move of a company carries its money: the investment a month, the value and the proceeds of a listing, the cash and the debt repaid of an issue, the price, revenue, profit and debt of a target and whether its owners resist. Dates stand before events. An answer has `choices` (carried out, whatever their reasons say) and `aside` (at most three moves considered and declined, never carried out); a line longer than `words` letters is cut at the end of a sentence or a word.

Older saves: `crates/ni-server/tests/minds_first.bin` and `minds_second.bin` hold the settings and the records of decisions exactly as two older versions wrote them (77 decisions each; the length of the settings as four bytes, the settings, the records). The test puts them into a whole save of the present version and plays on. A whole save of an older version is about 34 MB, so it is not kept in the repository; to check one: `NI_OLD_SAVE=<file> tools/build.sh test --release -p ni-server --test minds a_whole_save -- --ignored`.

**An answer that cannot be used** (not JSON, not the schema, an option off the list, cut off) is sent back once with the reason; after a second fault the next provider is asked and in the end the rules decide (`invalid`). Too many requests and an outage of the last provider are waited out twice (2 and 6 seconds); a refusal goes to the next provider at once. Every answer that was paid for counts towards the limit, also a refused or a cut one. The questions of the player's own state are sent first, the others by the size of the economy.

**Pace, size and price.** `settings.pace` is `even` (every seat at `every`), `weighted` or `near`. In the last two a seat has a rank: `first` for the player's own state, its neighbours by land and states with at least `pace.great` of the output of the world, `middle` for states modelled in full and those named by the player, `last` for the rest. The first are asked every `pace.first` months, the middle at `every`, the last `pace.last` times more rarely (at most every `pace.most` months) with `weighted` and never with `near`. Ministers and clubs keep their pace. A decision whose hold differs from `every` carries `hold`, the months until the next question. Seats of the last rank go to the providers in `config.small` for their task, if there are any.

Every provider has `at_once`, the most questions sent to it at the same time (8 when not set, 1 for a local server); there are as many workers as these numbers add up to. When a provider answers that there are too many requests, its number is halved for the moment and grows back with every answer. Talks, laws and the press do not wait for these places.

The rules of a question stand in its fixed part, the same for all actors of a kind; who is asked and for how many months stands above the report. A provider that keeps the beginning of a prompt can therefore reuse it. The kept part is about 700 to 900 tokens, so it saves little of a question of 3,000 to 10,000.

Questions are built when a game starts, is loaded or a turn ends, for every seat due within `ahead_months` (2) of `data/llm/minds.json`, and answered on worker threads while the player thinks; those due soonest go first. An answer is therefore based on figures up to two months old. A month waits for answers no longer than `wait_share` times what the simulation itself took for the month before (and never longer than `patience_seconds`); what is missing then is late: the rules act, nothing is written into the record yet, and the answer is carried out in the first month in which it is there, against the state of that month (a move that is no longer possible is refused as usual). After `late_months` (3) the question is given up and recorded as `silent`; a newer answer to the same seat replaces an older one, a seat with an overdue question is not asked another, and the line of a club has no later month. A late decision is recorded with the date on which it was carried out, so recorded answers give the same world. A question to a minister is withdrawn and asked again when the leader changes the rein of the post, the priorities, a pin or a standing order, or when the post changes hands. While recorded answers are played nothing is asked early, and exactly the seats with a recorded line for the month are settled, in the order of the record; a recorded move the list of that month lacks is added to it (`Answers::moves`), because it may have been chosen from the list of an earlier month. A state is not run by the rules between two answers, except in a war or under an ultimatum. The rate a bank chose holds until its next question, unless the government gives an order; “the staff's path” is the rules' own rate. A minister's choice goes through the same checks as the rules' (`_case`, referrals, orders, pins, capital kept back) with `by: "model"`, and the model's sentence is `said` in a deed and in a matter.

`compare minds <answers.json> [years] [runs] [folder]` (example in `ni-server`) runs the same world with the rules alone, with the placebo and with recorded answers, lists every decision that differed and shows what changed against the noise.

## Models in texts (`law.translate`, `talk.send`, `press.issue`, `crates/ni-server/src/{reader,dialogue,editorial}.rs`)

Every question is built from the state of the game, every answer is checked against it, and each feature works without a model. The prompts are in English (`crates/ni-llm/src/prompts.rs`), the answers in the language of the game; the numbers of the features are in `data/llm/content.json`.

**The order of a question.** What never changes comes first: the rules, the lists of `drafting::catalog` and the form of the answer are the same for every state and every text in one language, and everything about today (`drafting::present`, the report of a person, the regions of a scenario) stands in the message of the player. For Anthropic the hub puts a mark for prompt caching (`cache_control`, five minutes) after the system text of the tasks in `Task::REPEATING`; other services find the common beginning by themselves. `Usage.cached` counts, for each task, the tokens read from and written to the cache, `usd_by_task` what it cost; `price_cached` of a provider sets the price of a cached token when it differs from the usual one.

**Facts by name.** Conversations, papers and answers to “why” come in parts, and each part names the facts it rests on by their path in the report, with the direction it claims (`says`). `grounds::Ground` lets a part through only when the facts exist (a path, or words quoted from a fact), every figure in it stands in the facts it names (in speech also rounded), every name stands in the report and the direction agrees with `trend`, which the server works out from the history of the world (`data/llm/content.json`, `facts`). A figure without a trend may not be said to move. A part that names nothing is an opinion and is shown as one. What the check cannot see: a claim in words, without a figure, that names a fact which does not support it.

**Laws.** The question holds the catalogue of `ni_politics::drafting`: policies with their value today, institutions, bans, levies, benefits and limits, goods, industries, the largest companies, parties, average pay and GDP, with shares in percent and money in the currency of the state. The answer has one form per operation and names the words of the text each change comes from. `reader::interpret` drops a change whose quotation is not in the text, turns percent and money into the units of the simulation, refuses values out of range and checks every decision with a preview. What was refused goes back once with the reasons. The result: `title`, `explanation`, `ops`, `parts`, `described`, `unsupported[]`, `actions[]` (`{action, params, name, when, available, problem}`, as in `politics.plan`), `faults[]` (`{quote, why}`), `by` (provider or `rules`), `note` (why the model did not answer, or null). With no model, or when it fails, `politics.plan` reads the text.

**Conversations.** The person gets a report (`dialogue::knowledge`): character, views, ties, secrets, the figures of the own country, and by position the budget, the post in the cabinet, the wars and agreements of the own state, the company, the stories in work, the promises the leader has made and the last lines of earlier conversations. Everybody knows the main figures of the own country with their value up to a year ago (`dialogue::figures`). When parts fail the check the answer goes back once with the reasons; what still fails is left out and returned in `unfounded[]`. A line of a conversation has `parts` (`{text, kind: fact|opinion|speech, topics}`), `topics` being the cards behind it. The answer has the parts, the change of attitude, `commitments` (one form per action the person may agree to), `threat` and `leader_promised`. `leader_demands` is an ultimatum to the head of another state and becomes a pending `nations.demand` with its means and term; without a model the words of `talk.ultimatum` and `politics.plan` do the same (`dialogue::ultimatum`). `leader_offers` is money offered for a favour: when no deal comes of it, `people.talk {offered}` records a failed operation `bribe` with that person as its only insider, so the ordinary leaks can carry it to a paper, and a person who would not have taken it remembers the insult; without a model the same follows from a request with a sum that is refused. A commitment, a threat and a promise become entries in `pending` of the conversation and act after `people.confirm`; those the preview refuses come back in `refused[]` (`{summary, why}`). `politics.promise {person, ops}` records a promise to one person as a pledge with `who`; `politics.government` lists it, and a kept or broken one is remembered by that person (`data/politics/promises.json`). Sums in a conversation are in the currency of the player.

**Papers.** An issue goes out in parts asked at the same time, the front page first; the player reads the plain version until a part arrives. The question adds the cause of the event, who the people are and a few figures of the country. Parts that rest on facts make the article, parts that name none are printed apart as `opinion`, parts that fail the check are left out (`dropped[]`). When the title brings a new figure or name, or no part is left, the plain version stays and `unfounded` says why. An article written by a model has `written_by`; `note` of the issue is the reason of a failure, `writing` the number of parts a model is still working on.

**Why.** `why.ask` picks up to three topics from the words of the question (names of concepts, `why.words` of `content.json`, policies named in it) and up to four figures that act on them, takes their cards (`explain.card`) and has the model answer from these alone. `{question, parts: [{text, kind, topics}], missing, cards: [{topic, name, about, value, unit, money, good, changes}], by, note}`; `missing` says what the simulation does not model. When the question supposes a change of the law (`why.supposed`), the world is copied and played `why.ahead` months with the change and without it, on another random seed than the game, so the answer is an estimate and not a look into the future; `forecast` holds `{months, described, figures: [{topic, name, unit, money, good, without, with}], problem}` with the differences that exceed those of a decision without effects. It costs nothing in the running game and works without a model. Without a model the cards themselves are the answer; no card at all means that no figure matches.

**An address.** `speech.read` returns `{params, promises: [{quote, ops, described}], positions: [{axis, value, quote, name}], refused, by, note}`. The model only quotes promises and positions; each promise is read by `politics.draft`. `politics.address {topic, ops?, econ?, social?, auth?, foreign?}` records every change of the law in `ops` as a promise to the nation (`to` and `who` empty; `to_the_nation` of `promises.json`) and moves the line of the leading party by the mechanism of `politics.programme`, at `line` of its strength and with the same rest of six months. Without a model promises are found by the words in `speech.vows` and positions are not read.

`crates/ni-server/tests/voice/held.json` is the held-out set of laws: it was written before it was run and is never tuned on. When one of its cases goes wrong, look for the kind of fault in new texts, not for a rule that mends the case.

`cargo run --example voice laws|talks|press|cabinet|asks [case]` asks the configured provider the cases of `crates/ni-server/tests/voice` and judges the laws; `voice turns <months> <pause> <count> [off]` measures how long turns take with ministers, banks, neighbours and the press on, `voice sizes` how long the questions are; `tests/content.rs` repeats recorded answers without a network.

## Lessons (`lesson.*`, `crates/ni-server/src/lesson`)

The files are described in [LESSONS.md](LESSONS.md). One lesson can be open; a new or loaded game closes it. It is played in a game of its own in editor mode, so laws need no majority and decisions cost no political capital.

| Method | Result |
|---|---|
| `lesson.list` | `[{id, name, about, minutes, start, country, tasks, problem}]`; `problem` says why a lesson cannot be opened |
| `lesson.open {id, lang}` | prepares the world and starts the game; returns the status of the game. While it works the server pushes `lesson` `{preparing, done, total}` |
| `lesson.state` | `null` or `{id, name, about, country, at, total, began, since, task, beside, case, limits, debates, sandbox, chosen, acted, ran, track}`. `track` holds the figures month by month since `began`, the first month of the prepared world. `task` holds the texts, `choices` (with `closed`, the reason why a choice is not open now, or `null`), `figures`, `path`, `limits` and `debates`; `beside` the lines of the record as `{figure, name, named, from, points: [[month, value]], source, address, code, fetched}`; `track` the figures month by month since the lesson was opened |
| `lesson.run {choice}` | after the decision has been made with `action.execute` (nothing is needed for a choice without an action): time runs for the months of the task and the replays start. Progress comes as `turn` and `lab`. An experiment is already running from the moment a task opens (the branches that do not depend on the choice); when it ends `lab` says `{running: false, cancelled: true}` without a `result` |
| `lesson.result` | when `lab` has pushed a `result`: `{branches: [{name, placebo}], runs, months, start, refused, figures: {key: [{curve, spread, effect: {value, noise, real}, points}]}}`, one entry per branch, the first being the world without the decision |
| `lesson.next` | goes on to the next task from the world as it now is |
| `lesson.free` | ends the lesson and goes on in the same world with every system awake, in play mode |
| `lesson.leave` | ends the lesson and stops the replays |

`lab.start` takes two more fields in a plan: `watch`, figures of the probe recorded for the countries followed, and `awake`, the systems that run.

## Scenarios (`scenario.*`, `save.*`, `crates/ni-server/src/scenario`)

The file format is described in `docs/DATA.md`. Where a method takes a `scenario`, it is an identifier, `{id, mine}` (`mine: true` for the player's folder) or the whole file as an object.

| Method | Result |
|---|---|
| `scenario.list` | `{library, mine, broken: [{id, error}], folder, families}`; a family is `{id, name, about, limits, plain, start, seed, years, runs, countries, scenarios}`; an entry is `{id, mine, kind, name, about, limits, author, sources, start, seed, country, steps, moments, points}` |
| `scenario.actions` | `{actions, figures, regimes}`: what a step may do and what a condition may watch |
| `scenario.get {scenario}`, `scenario.save {scenario, replace?}`, `scenario.remove {id}` | the file; `{id}` of the saved file |
| `scenario.receive {text}` | a file or a share code read, validated and cleaned, not saved |
| `scenario.share {scenario}` | `{text, code, file}`: the file, the code and a name for the file |
| `scenario.check {scenario, seed?, lang}` | the report of a trial run on a fresh world: `{ok, failed, problems, steps: [{index, error, warnings}], moments: [{index, error, date, steps}], before, after, states, headlines}`. Nothing in the running game changes |
| `scenario.step {step, country?, lead?}` | the step in portable form (codes and offices instead of numbers) with `error` and `warnings` for the present world |
| `scenario.draft {premise, start?, lang, past?, answers?: [{question, answer}]}` | a language model turns a premise into a scenario: `{scenario, reading, choices: [{question, taken, others}], impossible: [{what, why}], sound, report, rounds, unaided, stopped, provider, past}`. To answer the questions send `past` back with `answers`. Nothing is saved or started. `scenario.actions` says in `drafting` whether a model is ready for it (task `scenario`) |
| `game.new {scenario, mode?, country?, seed?, …}` | a game after all the steps; if one fails there is no game and the error is `step <n>: <reason>` |
| `save.code {file}` | a code for a small save; a real one takes tens of megabytes, so the answer is an error with its size |
| `save.read {file, from}`, `save.write {from, piece, last}` | a save as one `.nisave` file in pieces of 6 MB (URL-safe base64 without padding); the last piece written checks the whole file and returns `{file}` |

How a premise becomes a scenario (`scenario/draft.rs`, prompt in `ni-llm/src/prompts.rs`): the model is given the premise, every power and decision a step may use with its parameters and ranges, and the facts it needs to aim them (states, regimes, blocs, wars, occupied regions, and the regions and parties of the states the premise names or that are at war). It may answer only with steps. The draft goes through the reader of files and a trial run like a file from a stranger; the reasons for every refused step go back to the model, at most four rounds in all (own estimate). What still fails is taken out and reported in `impossible`. A model on this computer gets a shorter vocabulary: interventions and laws, without the ordinary decisions, because its context is small.

Trying it: `crates/ni-server/tests/premises.json` holds premises in both languages with the steps they should lead to and answers of a stand-in model, used by `tests/draft.rs` without a network or a key. To run the same premises against the model chosen in the settings of the game and count the drafts that pass the checker unaided: `tools/build.sh run --release -p ni-server --example drafts` (optional arguments: another file, one premise id; `NI_CONFIG` points to another settings folder). This costs what the provider charges for about one to four long questions per premise.

`action.execute` in an observer or editor game also returns `step`, the same thing in portable form, which is what “record what I do” collects; null when it has no portable form. The notification `scenario` carries the moments that came: `[{date, note, steps: [{step, error?, warnings?}]}]`. `meta.scenario` holds `{id, name, about, limits, lead, since, waiting, later, told}` and is saved with the game.

A file from someone else is data. Unknown fields, a newer format, more than 256 KB, 400 steps or 60 moments, deep nesting and long texts are refused; square brackets in texts become round ones, so they cannot carry markup; only `https` sources are kept; file names are made from letters, digits and dashes; and editor actions that take paths (`editor.*`) are not available to steps.

## Stock exchange (`market.*`, `crates/ni-market`)

Money is in the ledger units of the country in `money`, like everywhere in the economy. A share price times `money.per_unit` is a price in the national currency. Shares of a company, of an owner or of a sector are fractions of 1.

- `market.exchange {country?}`: the exchange of a state. Without an exchange only `{open: false, money}`. `open, closed` (months left), `city`, `index` (100 on the first day), `total` (with dividends), `month, year, from_peak` (changes), `peak, peaked`, `value, value_gdp, pe, yield, margin, foreign, turnover, swing` (yearly volatility from 24 months), `history[]` (monthly, ends with the last month), `weeks[]`, `why[{id, text, value}]` (what moved the index in the last month), `marks[]` (big monthly moves with causes, newest first), `sectors[]`, `up[], down[], top[]` (company rows), `holders[{id, name, share}]`, `mood {outlook, trend_followers, risk_premium, usual_premium, real_yield}`, `year_count {debuts, issues, takeovers, delisted, margin_calls, raised, dividends, buybacks, foreign_flow}`, `rules{shorts, short_ban, insiders, levy, gains, foreign, closed, support{monthly, left, bank}, bought, sales[{firm, name, left, got}]}` (`shorts` is true when short selling is allowed), `sovereign` (value of the portfolio of the state).
- A company row: `id, name, country, country_name, industry, industry_name, sector, sector_name, price, value, value_usd, month, year, pe` (null without a profit), `yield, profit, revenue, debt, volume, rating, foreign, halted`.
- `market.company {firm}`: the row and `listed` (false: only the name), `city, since, shares, history[], dividends[], dividend_year, golden, fair` (price without the pressure of buyers and sellers), `free` (free float), `marks[{date, change, why[{id, text, value}]}]`, `register[{id, name, share, kind}]` (`kind`: `block`, a kind of holder or `foreign`), `depth[{price, step, buy, sell}]` (what would trade within a week before the price reaches the level), `impact` (price change for 1% of the shares bought in a week).
- `market.screen {country?, world?, search?, sector?, max_pe?, min_yield?, sort?, offset?, limit?}`: rows of companies. `sort`: `value, month, fall, year, pe, yield, volume, foreign, rating`.
- `market.world`: `index` (in dollars), `history[], fear, usual_fear, value_usd, exchanges[]`.
- `market.orders`: waiting orders of the viewer's state and of its leader: `{id, firm, name, who, who_name, buy, share, done, limit, until, paid, price, money}`.

Texts of a cause may contain links `[[entity|words]]`.

Actions (domain `finance`): `market.order {firm, side: buy|sell, share, limit?, weeks?}` (state order; `limit` is a multiple of today's price), `market.cancel {order}`, `market.float {firm, share, months?}` (privatisation through the exchange; the law `privatize` ends in the same sale), `market.golden_share {firm, on}`, `market.support {side: buy|sell, amount, months, by?: treasury|bank}` (`amount` against GDP), `market.short_ban {months}`, `market.close {months}` (0 reopens). `people.trade_shares` places a private order of the leader in the same book; it is filled over the following weeks.

Laws: bans `short_selling` and `insider_trading` (the second is in force everywhere until a law lifts it), the levy `transactions`, the policies `capital_gains_tax`, `foreign_ownership`, `capital_controls`.

Events: `market.ipo, issue, takeover, hostile_takeover, crash, boom, margin, close, reopen, short_ban, short_free, support, bank_buys, support_sells, golden, golden_end, float, floated, state_buys, state_sells`. Powers of an observer: `god.crash`, `god.mania` move the expectations and holdings of investors; the price follows in the auction.
