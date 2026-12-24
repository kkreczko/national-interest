# Protokół klient–serwer
Ramka: 4 bajty długości (big endian) + JSON UTF-8. Zapytanie `{id, method, params}`, odpowiedź `{id, ok, result|error}`, powiadomienie `{push, data}`.

Metody modułów mają postać `<moduł>.<metoda>`; każdy moduł dopisuje swoją sekcję poniżej.

**Kwoty w tekstach.** Serwer pisze kwotę jako `¤12.5¤` (miliony jednostek modelu, w szablonie `{amount:money}`). Klient pokazuje ją w walucie gracza (`I18n.local`, `I18n.amounts`), a modelom językowym trafia ona jako miliony dolarów.

## Serwer (`crates/ni-server/src/views.rs`)
| Metoda | Parametry | Wynik |
|---|---|---|
| `hello` | `token?` | wersja; przy serwerze z hasłem musi być pierwsza |
| `static.defs` | – | towary, branże, polityki, państwa, regiony, akcje z parametrami i tekstami; `start` rok tych danych, `starts` dostępne lata startu (nazwa i opis epoki w tekstach `start.<rok>` i `start.<rok>.desc`) |
| `static.era` | `start` | `{start, countries}`: lista państw z danego roku startu, w tej samej kolejności co w `static.defs` |
| `game.new` | `mode: play/observer/editor`, `start?` (rok startu, domyślnie 2027), `country`, `seed?`, `lang`, `turn_months`, `llm: {ISO: dostawca}`, `name` | status |
| `game.new` with a scenario | `programme: <id>` from `static.defs.programmes` (`[{id, country, text, points: [{pl, en}]}]`, names in the texts `programme.<id>` and `programme.<id>.desc`), `enact?` (default: true for `observer`) | status; `meta.programme = {id, country, enacted, due, later, report, after}`. The country comes from the programme. With `enact` the whole programme is decreed on day one (`report`: per point `{text, title, done: [{law: [changes]} or {action, params, name, result}, each with `error` on failure], lost, problem}`); actions waiting for a refusal sit in `later` and run after 7 months (`after`). Without `enact` the client fills Law → Programme with `text`. Only for the base start year |
| `game.join` | `name`, `country` | numer gracza |
| `game.saves`, `game.save {name}`, `game.load {file}` | | |
| `game.status` | – | data `{year, month}`, gracze, `busy`, `auto` |
| `game.settings` | `turn_months`, `interrupt`, `lang` (pl, en; zmienia język tekstów serwera) | gracz |
| `game.end_turn` | – | start liczenia; potem powiadomienia `turn` i `turn_end` |
| `game.auto` | `on`, `delay_ms` | obserwator i edytor |
| `action.preview`, `action.execute` | `action`, `params`, w edytorze też `country` | prognoza; wynik z tekstem |
| `talk.send` | `person`, `text` | wynik rozmowy |
| `law.translate` | `text` | tytuł, `ops`, opis po ludzku, `unsupported`; potem `politics.bill` |
| `press.issue` | `date?`, `country?` | gazeta; lepsza redakcja przychodzi jako `press`. Artykuł ma `photo` (`{id, name, female, face, age, country, role}` albo null) i `place` (państwo do flagi, gdy nie ma zdjęcia) |
| `world.map` | `layer`, `good?` | wartości i właściciele w kolejności regionów |
| `world.countries`, `world.country {country}`, `world.region {region}` | | |
| `world.history` | `country`, `metrics[]` | szeregi miesięczne |
| `world.explain` | `country`, `metric`, `months` | składniki „dlaczego?” |
| `world.events` | `since`, `country?`, `min` | zdarzenia z tekstem |
| `world.search` | `kinds[]`, `search`, `country?` | do 60 podmiotów `{id, name, country}` |
| `ai.options` | `country` | ruchy, które rozważa państwo |
| `llm.info`, `llm.config`, `llm.key`, `llm.test`, `llm.local`, `llm.download` | | ustawienia modeli |
| `compare.start {countries, seeds, years, start?}`, `compare.report` | | algorytm kontra model |

Powiadomienia: `game`, `players`, `turn {done,total}`, `turn_end {stopped_by}`, `press {key}`, `chat`, `ai_log`, `compare`, `error`. Po awarii tury serwer przywraca ostatni autozapis, wysyła `error`, a potem zwykłe `turn_end`.
Rok startu partii jest w `meta.start` statusu i w zapisie gry; zapis bez tego pola pochodzi z 2027 r.
Data w parametrach i zdarzeniach to liczba miesięcy od roku 0 (`rok*12 + miesiąc-1`). `game.status` podaje rok i miesiąc osobno.

## Gospodarka (`economy.*`)
Parametr `country` (kod ISO, numer albo `country:<id>`, domyślnie państwo gracza) i `lang`. Towary i branże wskazuje się identyfikatorem z danych (`steel`, `car_ind`), firmy przez `firm:<id>`, regiony przez identyfikator albo `region:<id>`. Prawie każdy element listy ma `id` i `name` (gotowy napis).

**Pieniądze.** Kwoty bez dopisku są w milionach „jednostek modelu”: 1 jednostka = 1 dolar w styczniu roku startu. Obiekt `money: {code, per_unit, fx}` pozwala je pokazać: kwota × `per_unit` = waluta kraju `code`, kwota / `fx` = dolary. Pola z końcówką `_usd` są już w milionach dolarów. Udziały, stopy i zmiany to ułamki (0,031 = 3,1%). Liczba pracowników w tysiącach. Płaca `wage` to miesięczna kwota na osobę w jednostkach, nie w milionach.

| Metoda | Parametry | Wynik |
|---|---|---|
| `economy.overview` | | `gdp, gdp_usd, gdp_real, per_person_usd, growth, inflation, expected_inflation, unemployment, natural_unemployment, labor_force, wage, wages[{id, name, value}]` (1 = poziom startowy, realnie), `gini, consumer_confidence, business_confidence, productivity_growth, sectors[{id, name, value, share}], uses[{id, name, value}], exports, imports, revenue, spending, balance, debt, debt_gdp, policy_rate, loan_rate, bond_yield, fx, reserves_usd, stock_index, shadow_share, energy_security, history{gdp_real[], cpi[]}` (24 miesiące), `shortages[{id, name, missing}]` |
| `economy.budget` | | `revenue[]` i `spending[]`: `{id, name, month, year, share}` (`share` to część PKB), `revenue_total, spending_total, balance, balance_gdp, debt, debt_gdp, yield, average_yield, interest_year, indexation_year, funding` (jaką część potrzeb rynek chce sfinansować), `collection` (ściągalność), `restraint{cut_gdp, held, deficit, limit, by_law}` (jaką część wydatków wstrzymuje ministerstwo finansów i do jakiego deficytu dąży; `by_law` = nakazuje to ustawa o limicie deficytu), `default_months`, `cash` (tylko własne państwo) |
| `economy.market` | `category?, search?, sort: demand/price/shortage/imports/exports` | `categories[{id, name}], goods[{id, name, category, price, price_change, price_real, output, demand, imports, exports, import_share, shortage, stock_weeks, world_price, capped, black_market, reserve_weeks}]`; `price` 1 = cena startowa hurtowa, `output`…`exports` to wartości roczne, `shortage` 0,1 = brakuje 10% zapotrzebowania |
| `economy.good` | `good` | to samo dla jednego towaru oraz `makers[], users[], use[{id, name, value}]` (branże, domy, państwo, inwestycje), `suppliers[]` i `buyers[]` `{id, name, usd, share, relation}`, `regions[{id, name, price, stock_weeks}], firms[], measures[]` |
| `economy.industries` | `sector?` | `sectors[], industries[{id, ref, name, sector, output, output_change, margin, profit, workers, load, cost_change, knowhow, supplied, firms}]`; `load` = wykorzystanie mocy, `supplied` = pokrycie potrzeb surowcowych |
| `economy.industry` | `industry` | jw. oraz `year` (rachunek roczny), `inputs[{id, name, share, price_change, shortage}], outputs[], regions[{id, name, output, workers}], firm_list[], concentration` (udział trzech największych) |
| `economy.firms` | `industry?, region?, ownership: private/listed/state/foreign?, search?, bankrupt?, sort: revenue/profit/loss/workers/debt/value, offset, limit` | `total, firms[{id, name, industry, industry_name, ownership, ownership_name, region, revenue, profit, workers, value, debt, bankrupt, ceo{id, name}}]` |
| `economy.firm` | `firm` (`firm:<id>`, także zagraniczna) | wiersz firmy oraz `country, money, hq, year{revenue, subsidy, inputs, energy, wages, tax, audit, interest, carbon, other, profit}` (koszty ujemne), `history[]` (zysk miesięczny, do 36), `share_price, cash, market_share, plants[{region, name, output, load, workers, profit}], owners[{id\|null, name, share}], owns[], people[{id, name, kind, strength}]` (jawne powiązania), `contracts[]` (budowy), `news[{date, title}]`; `hidden` (ukryte dochody) tylko w trybie obserwatora |
| `economy.trade` | | `exports_usd, imports_usd, exports_gdp, imports_gdp, partners[{id, name, imports_usd, exports_usd, relation, free_trade, measures}], goods[{id, name, imports_usd, exports_usd, import_share}], dependencies[{id, name, supplier, share, relation}]` (od kogo zależymy, najgroźniejsze najpierw), `contracts[], measures[]` |
| `economy.trade` | `partner` | `partner, relation, imports_usd, exports_usd, imports[{id, name, usd}], exports[], contracts[], measures[{ours, op, since}]` |
| `economy.finance` | | `central_bank{policy_rate, real_rate, neutral_rate, target, path, independence, expected_inflation, reserves_usd, reserve_months, printed, zone[]}` (`zone`: inne państwa tej samej waluty; `path`: cel przejściowy, którym bank schodzi z wysokiej inflacji do `target`; `neutral_rate` zawiera poprawkę, której bank uczy się z długo chybionej inflacji), `currency{code, name, per_usd, change, capital_inflow_usd, foreign_assets_usd}` (`change` > 0: waluta słabsza niż na starcie), `bonds{debt, debt_gdp, yield, average_yield, spread, funding, default_months, holders[]}`, `banks{equity, required, health, loans, bad_loans, bad_share, deposits, loan_rate, credit, panic, firm_debt, small_debt, household_debt}` (`health` 1 = wymagany kapitał), `stocks{index, value, top[]}` |
| `economy.monetary` | | `regime{id: float/managed/peg/board/union/adopted, name, about, anchor, band, parity, since, pressure` (0–1, siła ataku na kurs)`, overvalued` (ułamek)`, defence` (rezerwy wobec możliwego odpływu)`, members[], moving{to, name, anchor, ready}}, currency{code, name, per_usd, change}, reserves{usd, usable_usd, frozen_usd, months` (importu)`, assets[{id, name, usd, share, frozen}], intervention_usd{monthly, months, quiet}, swaps[{id, name, usd, until}], imf{total_usd, drawn_usd, owed_usd, since, deficit_limit, deficit, ok}}, bank{policy_rate, next_rate, reasons[{text, value}], ordered, ordered_months` (stopa z polecenia rządu wygasa po roku)`, target, inflation, expected_inflation, independence, real_independence, credibility, pressure, governor{id, name, stance, stance_name, hawk, loyalty}, promise{direction, until}}, balance_sheet{bonds, bonds_gdp, reserves, printed, program_gdp, program_months, reserve_requirement}, trust{foreign_savings, foreign_debt, debt_change, flight_month, deposit_freeze, digital}, regimes[{regime, name, about, anchor, months, capital, error, hurdles[]}], history{fx[], policy_rate[], inflation[], reserves_usd[]}` (24 miesiące). Obcemu państwu rezerwy pokazujemy w zaokrągleniu, a `loyalty` i `intervention_usd` są puste |
| `economy.housing` | | `flats` (tys.)`, building, started_month, finished_month, delay_months, price` (kwota za mieszkanie, mln)`, price_index, month_change, year_change, real_index, rent_index, price_rent` (cena wobec czynszu, 1 = start)`, price_income` (ile rocznych dochodów rodziny kosztuje mieszkanie)`, value, mortgages{debt, debt_gdp, loan_to_value, new_month, fixed_rate, variable_rate, average_rate, fixed_share, default_rate, losses_year, consumer_debt}, owners` (udział właścicieli)`, caution` (ostrożność rodzin)`, tools[{id, name, value, min, max}]` (polityki do zmiany ustawą)`, regions[{id, name, flats, building, finished, started, price, price_index, price_change, expected, price_income, mortgages, loan_to_value, default_rate, quality, rent}], history{price[], real_price[]}` (37 miesięcy) |
| `economy.shadow` | | `share, undeclared_work, lost_taxes, organized, transit, interdiction, black_market[], gangs[{id, name, home, influence, power, heat, goods[]}]`; własne państwo dodatkowo `markets[{id, name, street_value, exports, imports, markup, sources[]}], laundered, bribes` i `revenue` gangów. `estimate: true` oznacza zaokrąglone szacunki policji |
| `economy.crypto` | | `coins[{code, name, price, month_change, year_change, supply, market_usd, trust, privacy, mined, mining_usd, history[], ours{amount, usd}, holders[]}], policy, miners[{id, name, twh, share}], state_mining{budget_gdp, coin}` |
| `economy.projects` | | `active[]` i `finished[]`: `{index, kind, name, industry, owner, region, to, size, unit, cost, spent, progress, started, months_left, contractor, done, cancelled}` |
| `economy.project_kinds` | `region?` | katalog budów z kosztem w tym regionie: `kinds[{id, name, about, min, max, size, unit, to: required/optional/none, industry, cost, months, error?, options[]}], contractors[]`; dokładny koszt daje `action.preview` |
| `economy.energy` | | `security, electricity{demand_twh, output_twh, imports_twh, exports_twh, price_change, shortage, crypto_twh, sources[{id, name, twh, share, load, cost_change}], partners[]}, gas{demand_twh, import_share, price_change, shortage, lng_need_twh, lng_capacity_twh, suppliers[{…, open, lng}]}, oil{…}, reserves[{id, name, weeks, planned}]` |
| `economy.regions` | | `regions[{id, name, gdp, share, per_person_usd, unemployment, employed, transport, power, digital, housing, damage, occupied_by, industries[]}]`; infrastruktura: 1 = norma bogatego kraju |
| `economy.network` | `mode?, world?, brief?` | `regions` (liczba węzłów lądowych, dalej są akweny), `edges[{i, a, b, mode: road/rail/sea/pipeline_oil/pipeline_gas/power, capacity, load, damage, closed, new}]`; `load` 1 = pełna przepustowość. Z `brief: true` zamiast `edges`: `state[[i, load, szkody albo 1 gdy zamknięte]]` i `new[]` (pełne opisy krawędzi zbudowanych w grze) |

Akcje: `economy.project {kind, region?, to?, industry?, size?, count?, contractor?}` (bez `region` gra sama wybiera miejsca, gdzie potrzeba jest największa; `count` to liczba sztuk o wielkości `size`, rozłożona po regionach; wynik ma `projects[]`, a rurociągi i linie energetyczne nadal wymagają `region` i `to`), `cancel_project {project}` (`index` z listy), `reserve {good, weeks}` (ujemne uwalnia), `inspect_firm {firm}`, `rescue_firm {firm, amount, shares?}`, `rescue_bank {amount}` (część PKB), `print_money {amount}` (część PKB), `crypto_mine {coin, amount}` (część PKB rocznie, 0 kończy), `crypto_trade {coin, side: buy|sell, amount}`. Podatki, cła, dotacje, nacjonalizacja i reszta idą przez ustawy (`politics.bill`, `politics.decree`).

Pieniądz (grupa `monetary`): `economy.currency_regime {regime, anchor?, band?}`, `intervene {side: buy|sell, amount, months?, quiet?}` (część rezerw), `swap_line {country, amount}`, `imf_loan {amount}`, `set_rate {rate, free?}` (działa przy niskiej niezależności banku, `free` oddaje decyzję bankowi), `pressure_bank {direction: lower|higher, public?}`, `bond_program {side, amount, months}`, `rate_promise {direction: lower|steady|higher, months}`, `redenominate {zeros}`, `deposit_freeze {months}` (0 odmraża), `reserve_mix {asset: usd|eur|cny|gold|crypto, share}`. Kwoty swapów, pożyczek i programów to część PKB. Prezesa banku powołuje i odwołuje `politics.appoint` / `politics.dismiss`. Polityki z tej dziedziny: `reserve_requirement` (rezerwa obowiązkowa), `export_conversion` (przymusowa wymiana wpływów z eksportu), `digital_currency` (cyfrowa waluta państwa), a wcześniej istniejące to `cb_independence`, `inflation_target`, `fx_intervention`, `capital_controls`.

Mieszkania: polityki `down_payment` (wkład własny), `debt_service_limit` (rata do dochodu), `down_payment_guarantee`, `mortgage_subsidy` (dopłata do stopy), `vacancy_tax`, `spend_housing` (budowa publiczna). Limit czynszu to limit ceny towaru `housing`, a pojedyncze osiedle to `economy.project` z `kind: housing`. Zdarzenia: `housing_boom`, `housing_crash`, `mortgage_squeeze`.

Rodzaje budów: `road, rail` (mln t rocznie), `port`, `lng` (TWh rocznie), `pipeline_oil`, `pipeline_gas`, `power_line` (MW), `power_plant` (MW, `industry`: `power_coal|power_gas|power_nuclear|power_renewable`), `factory` (wartość rocznej produkcji), `housing` (tys. mieszkań), `digital` (przyrost pokrycia), `hospital` (łóżka), `university` (tys. miejsc).
Klucze napisów dla opcji: `project.*`, `unit.*`, `ownership.*`, `side.*`.

## Państwa (`nations.*`)
Parametr `country` to kod ISO albo numer; bez niego państwo gracza.

| Metoda | Wynik |
|---|---|
| `nations.relations` | lista `{country, score, trust, threat, trade, allied, war, sanctions:[nasze, ich], credibility}`; `trust` i `threat` tylko dla własnego państwa |
| `nations.treaties` | `{kind, text, members, since, until, secret}` |
| `nations.wars` | `{name, attackers, defenders, since, until, outcome, score, exhaustion, losses (tys.), civilian (tys.), front:[[region, postęp]], goal}` |
| `nations.threats` | nierozstrzygnięte ultimata `{id, from, to, demand, means, text, made, deadline, nuclear}` |
| `nations.offers` | propozycje do nas i od nas `{id, from, to, what:{kind,…}, until}` |
| `nations.accession` | bloki: `{bloc, member, progress, terms:[{text, value}]}` |
| `nations.military` | własne siły dokładnie, cudze według wywiadu |
| `nations.ai` | plan, cele i dziennik decyzji (własne państwo albo tryb obserwatora) |

Pozostałe akcje dyplomatyczne: `nations.diplomatic_ties {country, step: break|restore|expel}`, `found_bloc {name, members: [ISO] albo tekst po przecinku, kind: alliance|union}` (każde państwo decyduje samo, odmowa nie jest ostateczna), `bloc_stance {bloc, topic: green_deal|treaty|common_army|primacy|migration, stance: support|reject}`, `pledge {country, what: no_troops}`. `nations.demand` zna też `return_object` z polem `object`.

### Organizacje międzynarodowe

`nations.orgs {country}` zwraca wszystko naraz (daty jako liczba miesięcy, kwoty w mln USD):

| Pole | Zawartość |
|---|---|
| `bodies` | `{id: un|fund|trade|atom|court, name, about, members, suspended, mine: member|suspended|out, head}` |
| `council`, `next_council` | skład Rady `{country, permanent, until, group, vetoes}` i wybrani na przyszły rok |
| `agenda` | sprawy na świecie `{text, target, victim, gravity, options:[{kind, scope, yes, vetoes, passes}]}`; `options` to prognoza głosowania dla każdego środka |
| `drafts` | projekty i historia: `{id, kind, scope, target, victim, sponsor, assembly, vote_on, stage: tabled|passed|failed|vetoed|withdrawn, yes, no, unknown, passes, ballots:[{country, vote, veto, sure, why}], voting, may_veto, mine}` |
| `regimes`, `mandates` | sankcje ONZ z liczbą wykonawców, znanymi omijającymi i datą przeglądu; mandaty na użycie siły, strefę zakazu lotów i inspekcje |
| `missions` | misje pokojowe z kontyngentami, skutecznością i stratami |
| `programmes`, `loans`, `trouble` | programy Funduszu (`phase: asked|active|held|repaying|closed|refused|broken`, warunki, głosy wierzycieli), pożyczki Banku, nasze kłopoty i udział w głosach |
| `cases` | sprawy Trybunału: `stage: watch|inquiry|indicted|closed`, dowody, fakty, podejrzani |
| `atom`, `disputes`, `isolation`, `me` | inspekcje atomowe, spory handlowe, izolacja państw, nasze zaległości i status |

`vote: null` i `sure: false` oznaczają, że nasz wywiad nie zna zamiarów państwa (takie głosy liczy `unknown`; przy słabym rozpoznaniu nie ma też motywów `why`).

Akcje: `nations.resolution {country, kind: condemn|arms|sanctions|no_fly|force|peacekeeping|referral|inspections|suspend|expel|lift, scope?, forum?: council|assembly}`, `vote {draft, vote}`, `lobby {draft, country, side: for|against, means: persuade|promise|aid|pressure, share?}`, `veto_threat {draft}`, `candidacy {}`, `org {body, step: join|leave}`, `dues {step: pay|withhold}`, `regime_policy {regime, step: enforce|evade}`, `fund_program {share}`, `fund_comply {condition}`, `bank_loan {sector, share}`, `peacekeepers {mission, troops}`, `observers {step: invite|refuse}`, `inspectors {access: full|limited|expel}`, `evidence {country}`, `surrender_suspect {person}`, `trade_case {country}`.

Projekt czeka miesiąc na głosowanie. Gracz zasiadający w Radzie, który nie odda głosu, wstrzymuje się; `no` stałego członka to weto. Sankcje ONZ są zwykłymi `LawOp::Embargo` w `Country.measures` z przyczyną rezolucji, więc gospodarka stosuje je bez zmian, a `lift_sanctions` ich nie rusza. Dla innych modułów: `World.orgs.mandated(target, "no_fly"|"force", date)`, `World.orgs.isolated(c)`, `World.orgs.wanted(person)`, `World.orgs.member(body, c)`.

## Społeczeństwo (`society.*`)
`society.overview {country}`: `groups`, `stance`, `drivers` (składniki poparcia), `issues`, `unrest`. `society.population {country}`: wiek × wykształcenie, urodzenia, zgony, migracje, absolwenci.

### Wyznania (`society.faith {country}`)
`faiths[{id, name, share, start, pressure, pressure_start, grievance, extremism, main, kin[{country, name, relation}]}]` (13 wyznań z `FAITHS`, `none` to bezwyznaniowi), `practice`, `practice_start`, `tension` (wskaźnik międzywyznaniowy państwa), `tension_start`, `role` (polityka `religion_state`), `minority_rights`, `hours` (krotność godzin religii i humanistyki z `LawOp::Limit{humanities_hours}`), `churches[{faith, name, leader, leader_name, stance, stance_start, wealth, influence, captured` (tylko własne państwo)`, funding, budget}]`, `laws[{kind, text, since, cause}]` (obowiązujące zakazy, danina od kościołów, limit godzin), `sponsors[{from, name, faith, until}]` (wykryte albo własne), `attacks`, `victims`, `solidarity`, `regions[{id, name, practice, tension, tension_start, stage` (0–3: spokój, incydenty, zamieszki, przemoc)`, fled, estimated, faiths[[id, share]]}]`.
Akcje: `society.clergy {faith, method: dialogue|fund|control|repress, budget?}` (budżet roczny jako udział PKB; 0 kończy finansowanie) i tajna `society.sponsor {country, faith, budget}` (rok finansowania radykałów; wykrycie psuje stosunki).
Zdarzenia: `faith.incidents|riots|violence|clash|brink|attack|clergy_protest|believers_protest|solidarity|exodus|sponsor|sponsor_exposed|clergy_*`. `faith.brink` to sygnał dla modułu wojny domowej: `Country.society.faith.sectarian` powyżej 0,62 i rosnący.

### Zdrowie publiczne (`society.health {country}`)
`plagues[{id, name, kind, kind_name, since, known, over, endemic, origin, origin_name, lab, r0, lethality, hidden, strain, cases, dead, new, killed, countries, vaccine, maker, race[{country, name, progress}], worst[{country, name, new, dead, per_million}], regions[[region_id, nowe zakażenia na mieszkańca]]}]` — państwo ukrywające dane (`secrecy`) pokazuje obcym zaniżone liczby; `levels{borders, lockdown, testing, masks, mandate, secrecy}` (`secrecy` tylko dla siebie), `cases`, `dead`, `dead_total`, `load` (1 = pełne szpitale), `dosed`, `stock`, `appetite` (ilu da się zaszczepić), `fatigue`, `doubt`, `fear`, `compliance`, `activity` (mnożnik aktywności gospodarczej), `cost`, `research`, `orders`, `race_months` (ile miesięcy zajmie własna szczepionka), `readiness`, `ills{addiction, overdoses, resistance, resistance_start, elder_care, old_per_worker}`.
Akcje: `society.health_policy {borders?, lockdown?, testing?, masks?, mandate?, secrecy?}` (każdy stopień 0–1, podaje się tylko zmieniane) i `society.vaccines {method: research|buy|share, budget, country?}`.
Zdarzenia: `plague.alarm|leak|known|variant|variant_worse|vaccine|over|endemic|hidden_exposed|lab_exposed|overload|protest|doubt|lifted|shared|policy_*|vaccines_*`, `ills.addiction|resistance|elder`.

### Pokolenia (`society.generations {country}`)
`span` (długość rocznika w latach), `cohorts[{born, until, age[2], size, weight` (siła głosu)`, views, trust, protest, marks[{kind, name, text, weight, year, about, estimated}], foes[{country, name, feeling}], votes[{party, name, share, color}]}]`, `feelings[{country, name, feeling, relation}]` (nastawienie całego społeczeństwa), `live[{year, kind, name, weight}]` (doświadczenia przeżywane w trakcie partii).

### Refugees (`society.refuge {country}`)
People flee regions that become dangerous: fighting and city strikes (`Region.damage`), occupation, riots, religious persecution and sectarian violence (the faith module), and economic collapse. Danger counts only as the rise above the state of the region at the start of the game, so a war that is already running at the start does not restart the exodus; it is the deterioration that moves people. Those who can stay in the country go to its calmest regions, the rest cross the border.

Fields: `displaced` (internally displaced, thousands), `abroad` (our people who fled abroad), `guests` (refugees hosted here), `strain` 0–1 (social tension over hosting them), `closed` 0–1 (how tightly the border is shut to refugees), `camps` 0–1 (level of support spending), `cost` (last month's bill), `left_year`, `came_year`, `back_year` (yearly rates), `hosted[{country, name, people}]` and `ours[{country, name, people}]` (stocks by origin and by host), `danger[{region, name, danger}]` (the most dangerous regions of this country).

Where people go depends on distance, the size and wealth of the host, its `immigration` and `border_control` policies, how close its faiths are to the newcomers', the diaspora already there, and the host's own `closed` level. Hosting costs money every month (budget line `refugees`), raises `strain` the faster the arrivals are and the more distant the cultures, feeds the `why.refugees` driver of public opinion, pushes up unrest and radicalism, and changes the faith composition of the host's regions. When the danger at home falls, part of the people go back every month.

Action: `society.refugees {method: open|camps|close, budget?}` — `close` turns people back (the stream bends to the neighbours, relations with the countries they flee from worsen), `open` lifts that, `camps` sets the yearly support spending as a share of GDP.

Events: `refuge.flight`, `refuge.wave`, `refuge.strain`, `refuge.return`, `refuge.policy_open|policy_close|policy_camps`.

## Polityka wewnętrzna (`politics.*`)
Parametry `country` (kod ISO, numer albo `country:<id>`, domyślnie państwo gracza) i `lang`. Metody oznaczone (W) działają tylko dla własnego państwa. Partia w wynikach to zawsze `{id, ref, name, short, color}`, osoba `{id|null, name}`.

| Metoda | Parametry | Wynik |
|---|---|---|
| `politics.government` | | `regime, regime_name, leader, coalition[], seats, majority, president, ruler, offices[{id, name, party, person}], next_election, emergency, forming, approval, stability, legitimacy, past[]`; dla własnego państwa też `capital, capital_gain, domains[{id, name, office, delegated}], pledges[]` |
| `politics.parliament` | | nazwa izby, `seats_total, majority, constitutional, parties[], bills[]` (projekty w toku) |
| `politics.parties` | `all?` | bez `all: true` pomija partie rozwiązane, więc szukaj po `id`, nie po pozycji. Pola: `views, seats, vote, polls, relation, leader, voters[], strongholds[], governing, leads, live, founded, pending, dissolved, heir, list, former[{until, name}], origin{kind, name, founder, from[], issue, region, cause, op}, trend[]` (poparcie z 12 miesięcy), `owns[{issue, name, value}]`, `drivers[{text, value}]` (z czego bierze się poparcie), `backers[{ref, name, strength, hidden}]` (tylko znani pytającemu), `scandal, underground`; własne: `join_will, split_risk`, a `origin.op` to numer tajnej operacji |
| `politics.pressure` (W) | | miejsce na nową partię: `value` (1 = partia powstaje), `level, barrier, rising, room, threshold, parts[{text, value}], groups[{group, name, unmet, share}], region, issue, views, founders[{person, ready, readiness, confidence}]` (tylko osoby znane kontrwywiadowi lub publicznie), `underground[], waiting[]` (czekają na rejestrację) |
| `politics.bills`, `politics.bill` | `bill` | projekty; lista i szczegóły podają ten sam wynik `yes` i `chance`; pojedynczy z `ops`, `parts`, `forecast` i `exposure` albo z `result` |
| `politics.forecast` (W) | `ops` | `parts[]`, `constitutional`, `forecast`, `exposure`, `budget`, `size`, `cost`, `decree` (`null`: wymaga ustawy, liczba: strata legitymacji) |
| `politics.draft` | `text` | wersja bez modelu językowego: `title, ops, changes[], parts[], constitutional, in_force[]` (numery zmian, które już obowiązują), `problem` (tekst albo `null`), `alternatives[{ops, changes[]}]`, `unsupported[]` (fragmenty niezrozumiane) |
| `politics.plan` | `text` | rozbiera wklejony program (lista punktów, każdy w nowej linii albo z numerem) na ustawy i akcje, niczego nie wykonuje: `title` (nagłówek listy albo `null`), `points[{text, title, laws` (operacje gotowe do `politics.bill`)`, changes[], parts[], constitutional, problem, actions[{action, params, name, when: now|refused, available, problem}], condition` (np. „w razie odmowy” albo `null`)`, unsupported[]}]`. `available: false` oznacza, że gra nie ma jeszcze takiej akcji. Akcje z `when: refused` klient proponuje dopiero po odmowie |
| `politics.institutions` | | `institutions[{id, name, office, now{provider, funding, access, scope, *_name}, before, since, until, law, service` (1 = jak na starcie)`, quality, disorder, staff, morale, guaranteed, acquired_rights, covered[{group, name, value}]}]`, `rules[{id, text, since, law, world, economy, symbolic}]` (zakazy, daniny, świadczenia, limity, zasady branż), `flows[{id, name, month}]`, `black_market[{id, name, year}]`, `effects[]`, `mood[]`, `reasons[]`, `phases[]` (okresy przejściowe), `payouts[]`, `currency`; kwoty `flows`, `black_market` i `payouts` są już w mln waluty państwa |
| `politics.bricks` | | klocki do składania ustaw: `bans, levies, benefits, limits, declarations` (`{id, name, unit, side, default, rate, amount, economy, active}`), `providers, fundings, accesses, rules, penalties, conditions` (`{id, name}`), `currency`, `per_unit` |
| `politics.wishes` | `party` | czego chce partia: `[{ops, changes[], value}]` |
| `politics.offer` (W) | `bill, party` | najlepsza oferta `{params, cost}` gotowa do `politics.negotiate` albo `null` |
| `politics.laws` | | `[{id, title, date, decree, repealed, reversible, changes[]}]`; `id` idzie do `politics.repeal` |
| `politics.elections` | | `next, president_next, polls[], past[]` |
| `politics.pillars` (W) | | `pillars[{id, name, loyalty, power, why[]}], coup_risk, coup_parts[], revolt, plot, grievances[]` |
| `politics.assessment` | | `score` 0–100, `grades[{id, name, value, text}]`, `verdict`, `current_government`, `governments[]` |
| `politics.policies` | | wszystkie pokrętła: `value, shown, usual, min, max, unit, domain, decree` |
| `politics.people` | | do 80 osób, którym można powierzyć urząd |
| `politics.powers` | | `president` (zaufanie, konflikt z rządem, weta), `ruler`, `house` (druga izba), `court` (sędziowie, sprawy z przewidywanymi głosami, kandydaci na wolne miejsca), `regions` (szefowie władz, stosunki, `refuses[]`), `federal`, `strain`; brak organu to `null` |
| `politics.members` | `chamber: lower\|upper\|regions`, `bill?` | imienna lista: `complete` (czy każde miejsce ma osobę), `members[{id, name, party, region, vote, why, promised}]`; `vote` powyżej zera to głos „za” |
| `politics.stand` (W) | `person, matter` | jak dana osoba dziś zagłosuje; `matter` to `bill:12` albo `case:3` |

`forecast`: `{yes, no, needed, passes, chance, veto, override_needed, parties[{party, seats, yes, for, reasons[{text, value}]}], rebels[{person, yes, votes, text}]}`.

`parts[]` mówi uczciwie, co ustawa zrobi: `{text, world, economy, symbolic, note, effects[{id, name, value}], groups[{group, name, value}], budget, black_market}`. `world` dotyczy ludzi i państwa, `economy` gospodarki; wartości `works`, `partial`, `pending` (jeszcze bez skutku) i `none`. `symbolic: true` pokazujemy osobno od działających.

Klocki prawa w `ops` (obok dawnych `set_policy`, `tariff` itd.):
- `institution {institution, provider?: state|local|firms|nonprofit|nobody, funding?: taxes|contributions|insurance|pocket, access?: all|citizens|insured|workers|poor, scope?, months, compensation}`; brak pola znaczy „bez zmian”, `months` to okres przejściowy, `compensation` 0–1 to zwrot nabytych praw,
- `industry_rule {industry, rule: normal|open|licensed|monopoly|state|private|closed, compensation, months}`,
- `ban {subject, label, on, penalty: fine|warning|license|prison|death, enforcement 0–1, months}`; `subject` to towar albo klocek z `bans`,
- `levy {base, label, who, rate, amount}`, `benefit {who, label, amount, condition}`, `limit {matter, label, who, min?, max?, on, months}`, `declaration {matter, label, on}`.

Kwota w `benefit` to suma miesięczna na osobę, w `levy` roczna od sztuki lub osoby, obie w jednostkach modelu: kwota na ekranie podzielona przez `per_unit` z `politics.bricks`. Limit o jednostce `money` jest krotnością średniego dochodu. Temat spoza listy to `other` z własnym `label`. Serwer dokłada zmiany pochodne (np. składki i wydatki po likwidacji instytucji), więc po `politics.draft` wysyłaj zwrócone `ops`.

Akcje: `politics.bill {title, text?, ops, urgent?}`, `decree {title, text?, ops}`, `negotiate {bill, party, offer: law|office|region|bill, ops?, office?, region?, money?, other?}`, `position {bill, stance: support|neutral|oppose}`, `withdraw {bill}`, `repeal {law}`, `early_election`, `confidence_vote`, `appoint {office, person}`, `dismiss {office}`, `coalition {party, join}`, `address {topic: reform|unity|threat|apology}`, `emergency {months}` (0 kończy), `delegate {domain, on}`, `favor {pillar, budget}` (część PKB), `purge {pillar}`, `rig {scale}` (tajna). `ops` to lista `LawOp`, obiekty z `law.translate` albo zwykły tekst.

Ośrodki władzy: `sign_deal {bill, offer: law|office|region|bill, …}` (umowa z prezydentem), `nominate_judge {person}`, `pack_court {seats}`, `verdict {case, comply}`, `region_deal {region, money}`, `force_region {region}`. Pojedynczą osobę przekonuje `people.deal {person, demand: "vote", matter, amount?, against?}` albo zwykła rozmowa. Projekt ma `path {step, step_name, waiting, lower, upper, overturned, signed}`, a `forecast` dodatkowo `upper` i `president`.

Partie (grupa akcji `parties`): `found_party {person, kind, issue?, name?, against?, secret?, budget?, insiders?}` (`secret` tworzy tajną operację, `against` ustawia program pod wyborców tej partii, `budget` to część PKB), `merge {party, form: merger|list}`, `campaign {topic, region?, group?, budget?}`, `programme {axis: econ|social|auth|foreign, direction: -1..1}`, `party_leader {person}`, `rename_party {name?}`, `poach {person, offer: money|office|conviction, budget?}` (tu `budget` to kwota), `provoke_split {party, person?, budget, insiders?}` (tajna), `register {party, decision: allow|refuse|ban}`, `legalize {party}`. Działają na partię rządzącą. Podgląd podaje `effects.will`: powyżej zera druga strona się zgadza. Próg wyborczy to zwykła ustawa: polityka `election_threshold`. Numer partii jest stały; po połączeniu `heir` wskazuje następcę.

Klucze napisów dla opcji: `choice.politics.*`, `offer.*`, `stance.*`, `office.*`, `pillar.*`, `address.*`, `domain.*`, `regime.*`.

### Implementing decisions (`politics.rollouts {country}`)

A law sets the enacted value. `c.policies[...]` and `c.measures` always hold the value **in force in practice**, which approaches the enacted one as the offices do their work. The enacted value is given by `Country::enacted(data, policy)`, the full text of a measure by `delivery.full(measure)`. In `politics.policies`, `value` is the enacted value, `practice` the state in practice and `practice_shown` the state according to reports.

Returns `capacity` (0–1), `grade, grade_name, parts[{id, name, value}], digital, building` and, for your own country, `list[{law, title, since, office, office_name, minister, envoy, done, ceiling, months_left, stuck, verified, audited, priority, local, extra, cost, steps[{kind, name, from, now, to, done}], drags[{id, name, value, who, who_name}], lost, programme}]`. `done` is the degree of implementation **according to reports**: when officials are afraid, it is inflated. The true one appears after an audit (`verified`), after a leak, or to an omniscient viewer.

Actions: `politics.expedite {law, on}` (three at a time at most), `envoy {law, person?}` (without a person it dismisses), `rollout_money {law, budget}`, `inspect {law}`, `replace_staff {office}`, `digitize {budget}`, `entrust {law, on}`. The preview of a law has `forecast.rollout {months, ceiling, office, why}`.

### Health and succession (`politics.succession {country}`)

`rule, rule_name, rule_text` (how the system hands over power), `leader, deputy, deputy_title, acting, regency, heir, contest {kind, old, since, until, rivals[{who, base, base_name, force}]}`; for your own country also `clarity, backing, testament, strain, rivals[]`. `health {grade, stress, wear, away, leave, hush, open, gossip, ills[{id, name, since, grade}]}` is always visible at home, and abroad only when the illness is public.

Actions: `politics.anoint {person}`, `testament {person}`, `build_base {budget}`, `back_rival {person}`, `people.health_statement {open}` (the truth or a denial), `people.leader_leave {months}`.

## Crisis staff (`crisis.*`)

A crisis has phases and a clock counted in hours. The clock moves only with decisions, conversations and waiting. The end of the turn closes an open crisis with the staff's own decisions. In countries run by the algorithm, and in observer mode, a crisis is settled at once and the outcome goes to the chronicle as `crisis.<kind>.end.<ending>`. The start of a player's crisis is the event `crisis.<kind>.start` with an importance of at least 64, so it interrupts the turn.

| Query | Parameters | Result |
|---|---|---|
| `crisis.current` | `country` | `{open, last}`: the crisis under way and the last one closed, both in the same form or `null` |
| `crisis.history` | `country` | `past[{kind, title, ending, ending_name, tone, date, foe}]`, `precedent` (−1: known for firmness, 1: known for giving way) |

Form of a crisis: `id, kind, icon, title, brief, phase, phase_name, phase_text, hour, due, opened, stake, place` (region id from `client/map/map.json`), `foe, region, dead, channel, currency, gauges[{id, name, about, value, start}]` (`tension, edge, trust, public, intel`), `feed[{hour, text, source, source_name, sure, kind}]` (`kind`: `report, secret, rumour, result, setback`), `cast[{role, role_name, person, ref, name, face, female, age, country, calling, foreign, opinion, topics[{id, name}]}]`, `advice[{person, name, face, female, age, country, role, office, option, option_name, text}]`, `options[{id, name, about, lean, hours, capital, covert, money, blocked, sure, low, high, good[], bad[]}]`, `words[]`, `steps[]`, `stall, bluff` (a chance or `null`), `can_channel`. `calling` (and `role` in `advice`) is `officer`, `cleric` or `civilian` and only picks the portrait. After the end, `ending {id, title, text, tone, marks[{id, name, value}]}`.

`low` and `high` are the staff's estimate, not the true chance: the lower the intelligence (`intel`), the wider and the more skewed the range. The true chance (`odds`) and an adviser's honesty (`honest`) are only for an omniscient viewer.

Actions: `crisis.choose {option}`, `wait {hours}`, `talk {role, topic: ask|press|offer|threaten|reassure}` (a canned answer that depends on the person's attitude, one hour per conversation), `stall`, `bluff`, `channel`, `delegate`. In editor mode `launch {kind, foe?}` starts the chosen crisis at once. A free conversation (`people.talk`) with a participant also moves the gauges, once per phase, depending on its tone.

## Ludzie, wywiad i prasa (`people.*`)
Osoba to `person:<id>`, państwo w parametrze `country`: kod ISO, numer albo `country:<id>`. Opcjonalne `lang`. Gracz dostaje tylko to, co wie jego państwo; tryb obserwatora i edytora widzi wszystko. Skrót osoby (`brief`): `{id, name, female, face, age, country, role, roles[], position, office, party, party_name, employer, employer_name, region, status, influence, opinion, known}`. `opinion` liczy się tylko ze znanych powodów, `known` 0–1 mówi, jak pełna jest teczka.

| Metoda | Parametry | Wynik |
|---|---|---|
| `people.list` | `country, role, party (numer), status, office: true, near (podmiot), search, min_influence, sort: influence/opinion/hostile/age, offset, limit` | `{total, people[brief]}` |
| `people.person` | `person` | `brief` oraz `traits` i `traits_certainty`, `views`, `goal`, `reasons[]`, `reasons_us[]` (cudzoziemiec wobec nas), `family[{index, name, relation, adult, alive, person}]`, `secrets[{index, text, severity, public, fake}]`, `memories[]`, `ties[]`, `news[]`, `findings[]`, `watched_until`, `evidence`, `suggestions[]`; nieznane pola mają `null` |
| `people.reasons` | `person, about?` | `[{text, value, known, date, cause, cause_text}]`; wszystko, czego nie wiemy, jest zebrane w jednym wpisie z `known: false` |
| `people.network` | `entity, depth 1–3, limit` | `{root, nodes[{id, name, step, influence?, opinion?, position?}], edges[{from, to, kind, text, strength, secret}]}` |
| `people.operations` | `limit` | nasze operacje: `op, kind, text, title, words, target, status, progress, budget, note, insiders[brief + version, told, since, risky, suspicion], published, source {kind, text, people[]}` |
| `people.insider` | `person` | ocena przed wtajemniczeniem: `loyalty, integrity, greed, risky, reasons[]` |
| `people.findings` | | ustalenia wywiadu `{date, about, name, text, confidence}`; mogą być błędne albo podłożone |
| `people.services` | | zdolności, punkty, `intel[]`, `focus[]`, `watched[]`, `agents[]`, `held[]` (przekupieni i szantażowani), `agencies[]`, `prisoners[]`, `secrets[]`, `pressure` |
| `people.media` | `country` | redakcje: `owner, views, reach, quality, independence, slant, journalists[], inquiries[{story, journalist, about, op, killed, near}]` (tylko śledztwa, o których wiemy) |
| `people.newspaper` | `date?, country?` | `{date, year, month, name, articles[{outlet, media, slant, section, title, body, author, journalist, importance, event}]}`; działy `front, politics, economy, world, crime, opinion`; domyślnie zeszły miesiąc |
| `people.conversation`, `people.conversations` | `person` | `{person, talk, lines[], pending[{action, params, name, summary, preview}], suggestions[{id, text}]}`; lista ostatnich rozmów |
| `people.estimate` | `country, metric?` | szacunki o państwie: `{metryka: {name, value, low, high, confidence}}` |

`source.kind`: `none`, `certain` (tę wersję znała jedna osoba), `suspects`, `interception` (obcy wywiad, wtajemniczeni są niewinni), `victim`, `service`.

Akcje jawne: `people.arrest {person}`, `release {person}`, `reward {person, amount?}`, `punish {person, how: reprimand|dismiss}`, `talk {person, text}`, `confirm {talk, index, reject?}`, `close_talk {talk}`, `deal {person, demand: support|silence|information|resign, amount?}`, `focus {country, on}`.
Operacje (każda przyjmuje `insiders[]` i `versions: true`, czyli inną wersję dla każdego wtajemniczonego): `plan`, `trap`, `surveil`, `bribe`, `threaten`, `blackmail`, `gather`, `fabricate`, `disclose`, `intimidate`, `kidnap`, `assassinate`, `recruit`, `turn_officer`, `sabotage`, `cyberattack`, `steal_crypto`, `disinformation`, `fund_party`, `support_coup`, `kill_story`, `interrogate`; do trwającej operacji: `inform {op, person, text?}`, `abort {op}`. Prognoza zwraca `required` (kto musi wiedzieć), `success` liczone z tego, co wiemy, oraz `warnings`. Bez wskazania `insiders` wiedzą tylko osoby niezbędne. Edytor: `edit_opinion {person, about, value}`, `edit_tie {from, to, kind, strength, hidden}`.
Klucze napisów dla opcji: `demand.people.*`, `metric.*`, `sabotage.*`, `sector.*`, `method.*`, `secret.*`.

## Pogoda i klęski (`climate.*`)
Region w parametrze: kod (`POL-MZ`) albo `region:<numer>`. Państwo: kod ISO albo numer, domyślnie nasze. Kwoty są w jednostkach modelu państwa, którego dotyczą (`I18n.local(kwota, państwo)`). Pogoda, ostrzeżenia, zniszczenia i oficjalne straty są jawne. Prawdziwą liczbę ofiar przy zaniżonych danych, ocenę reakcji, wydatki, cele i zaufanie widzi tylko to państwo, obserwator i edytor. Skradzioną kwotę (`stolen`) widzi tylko obserwator, a złodzieja (`thief`) ten, kto zna jego sekret.

| Metoda | Parametry | Wynik |
|---|---|---|
| `climate.map` | `layer?` | `layers{warstwa: [wartość dla każdego regionu]}`, `marks[{disaster, kind, region, country, force}]`, `warming` (°C od 1991–2020), `warming_preindustrial`, `emissions_gt` |
| `climate.region` | `region` | `weather{temp, temp_norm, rain_mm, rain_norm_mm, soil, soil_norm, snow_mm, river, wind_kt, drought}`, `normal{temp[12], rain_mm[12], elevation_m}`, `effects{}`, `reasons[{id, value, text}]`, `past[{date, temp_anomaly, rain, drought, crops}]` (24 miesiące), `hazards[{kind, name, value, estimated}]`, `warnings[]`, `disasters[]`, `memory[]` (dawne klęski, rządzący i ocena), `works{levees, reservoirs}`, `repairs[]`, `evacuation` |
| `climate.disasters` | `country?`, `id?` | `active[]`, `ended[]` (do 60 i 40, od najważniejszych), `count{active, ended}`, `year{disasters, dead, loss_usd}` |
| `climate.preparedness` | `country?` | `kinds[{kind, name, about, level, risk, local, goal, monthly, regions[]}]`, `development`, `harvest` (zbiory wobec normy), `trust`, `yearly_cost`, `insurance_paid`, `food_reserves[{id, name, weeks}]`, `repairs[]`; dla obcych tylko zaokrąglony `level` i `risk` |
| `climate.forecast` | `country?` | `quality`, `warnings[{region, name, kind, kind_name, date, chance, force, sure, decisions[]}]`, `regions[{region, name, drought, crops, months[{date, temp, temp_norm, temp_error, rain, rain_error, drought?}]}]` |

Warstwy mapy (`climate.layer.*`): `temp` °C, `temp_anomaly` °C, `rain` mm na miesiąc, `rain_anomaly` (1 = norma), `soil` 0–1, `drought` 0–1, `crops` (1 = norma), `river` (1 = norma), `hazard` 0–1, `warning` 0–1, `damage` 0–1.

Klęska: `id, kind, name, title, country, country_name, started, ended, active, force` 0–1, `magnitude?, industry?, warned, dead, displaced` (osoby), `loss, loss_crops, currency, importance, sites[{region, name, force, dead, displaced, damage, evacuated, sick?, host}]`, `appeal, aid[{from, name, amount, currency, ours, accepted, date}]` (`accepted: null` czeka na odpowiedź), `measures, revealed, strain?{spread, lethality, sick}`. Dla nas dodatkowo `announced, tone, response{need, stock, months, met, care, troops, food, spent, foreign, acted, grade, probed}, blame, praise` oraz `decisions[{action, name, params, preview, blocked}]`: gotowe akcje z podglądem albo powodem, dla którego są niedostępne.

Akcje: `climate.evacuate {region, share}`, `army {disaster, troops}` (tysiące, 0 odwołuje), `reserves {disaster, weeks}`, `relief {disaster, budget}`, `rebuild {region, budget, months?}`, `appeal {disaster}`, `answer {disaster, country, accept}`, `aid {disaster, budget}` (klęska w innym państwie), `message {disaster, tone: truth|calm|silence}`, `quarantine {disaster, level}` (0 kończy), `investigate {disaster}`, `prepare {kind: levees|reservoirs|rescue|warning|insurance, level, region?}`. `budget` to część PKB. `disaster` to `id` klęski.

Klucze napisów: `disaster.*`, `climate.layer.*`, `climate.effect.*`, `climate.prepare.*` (opisy), `choice.prepare.kind.*`, `choice.message.tone.*`, `budget.climate`, `effect.*` (podgląd).

### Skutki pogody dla innych modułów
`World.climate.effect(region)` zwraca `Effects`; 1,0 oznacza brak wpływu, brak danych też daje 1,0. Gospodarka jeszcze ich nie czyta.

| Pole | Zakres | Znaczenie |
|---|---|---|
| `crops`, `pasture` | 0,1–1,2; 0,4–1,1 | plon upraw; pasza i hodowla |
| `hydro`, `wind`, `solar` | 0,25–1,35; 0,5–1,5; 0,5–1,4 | możliwa produkcja z wody, wiatru i słońca |
| `cooling` | 0,5–1 | możliwa moc elektrowni jądrowych i cieplnych przy niskiej lub ciepłej wodzie |
| `heating`, `air_con` | 0,3–3 | zapotrzebowanie na ogrzewanie i chłodzenie wobec normy miesiąca, w skali średniej rocznej |
| `river` | 0,2–1 | przepustowość żeglugi rzecznej |
| `infra` | 0,3–1 | chwilowe utrudnienia w czasie klęski, osobno od trwałego `Region.damage` |

## Nauka i technologie (`tech.*`)

Poziom dziedziny to rok rozwoju (2012,4 = poziom światowej czołówki z połowy 2012). W kodzie: `c.tech.year("electronics")`. Dziedziny: `TECH_FIELDS` w `crates/ni-core/src/model/tech.rs`. Dziedziny wojskowe obcych państw są zaokrąglane do 3 lat (do roku przy dobrym wywiadzie), tajne programy widać od wywiadu 0,55.

| Metoda | Parametry | Odpowiedź |
|---|---|---|
| `tech.overview` | `country?` | `fields[{id, name, about, military, year, frontier, gap, leader, focus, funds, pace{public, firms, abroad, all}, source}]`, `rank`, `score`, `prestige`, `average`, `world`, `funding{public, firms, army, policy, gdp}`, `talent`, `institutions`, `openness`, `effects[{id, name, value}]`, `licences[]`, `given[]`, `controls[]`, `controlled_by[]`, `ventures[]`; dla obcych `funding`, `focus`, `funds`, `pace` i `source` są puste |
| `tech.breakthroughs` | `country?` | `list[{id, name, about, year, stage: done|running|ready|locked, date, kind, secret, first{country, date}, holders, needs[{field, name, year, have}], after[{id, name, done}], margin, cost, months, chance, suggested, effects[], prestige, race, why}]`, `early`, `max_budget` |
| `tech.projects` | `country?` | `list[]` (megaprojekty: jak wyżej oraz `boost[{field, name, years}]`), `running[{id, kind: program|project, name, since, progress, budget, monthly, spent, cost, months_left, setbacks, chance, margin, partners[]}]`, `limit` |
| `tech.races` | `country?` | `list[{id, name, goal, goal_name, winner, stages[{id, name, first}], runners[{country, done, firsts, running, progress, margin}], can_join, why, prestige}]` |
| `tech.ranking` | `limit?` | `list[{place, country, score, average, leads[], firsts}]` |
| `tech.partners` | `field`, `country?` | `list[{country, year, gap, access, sells, fee}]`: od kogo można się uczyć i kto sprzeda licencję |

Akcje: `tech.focus {field, share}` (reszta dziedzin skaluje się proporcjonalnie; dodatkowe `shares{dziedzina: udział}` ustawia wiele naraz), `tech.strategy {strategy: balanced|industry|digital|health|green|space|military}`, `tech.program {breakthrough, budget}`, `tech.project {megaproject, budget}` (obie na trwającym programie zmieniają budżet), `tech.stop {venture}`, `tech.partner {venture, country, share}` (partner może odmówić, `success` 0 albo 1), `tech.share {country, field, months}` (0 kończy), `tech.license {country, field, months}`, `tech.control {country, level}` (0 znosi). `budget` to część PKB rocznie, najwyżej 0,03. Wysokość publicznych nakładów na badania ustala polityka `spend_research`.

Klucze napisów: `tech.field.*`, `tech.break.*`, `tech.mega.*` (z `.about`), `tech.race.*`, `tech.effect.*`, `budget.technology`.

### Skutki technologii dla innych modułów

`c.tech.effect("klucz")` zwraca mnożnik, 1,0 gdy brak wpływu lub danych. Mnożniki cywilne startują od 1,0 w pierwszym miesiącu gry i mierzą tylko odchylenie od zwykłego postępu (rok na rok) oraz nowe przełomy, więc nie dublują `tfp_trend`. Klucze `military.*` i `defense.*` są bezwzględne: zawierają też przełomy sprzed startu.

| Klucz | Znaczenie |
|---|---|
| `industry.<id>` | wydajność branży |
| `energy.efficiency` | ile usług z jednostki energii |
| `energy.nuclear`, `energy.renewable`, `energy.fusion` | wydajność elektrowni danego rodzaju |
| `energy.emissions` | emisje na jednostkę produkcji (mniej = lepiej) |
| `health`, `agri.yield`, `transport.cost` (mniej = lepiej), `space.launch`, `research.speed` | zdrowie, plony, koszt przewozu, zdolność wynoszenia, tempo badań |
| `military.land`, `.air`, `.naval`, `.missiles`, `.sensors`, `.cyber`, `defense.missile` | przewaga z opanowanych przełomów wojskowych |

`c.tech.has("atomic_bomb")` mówi, czy państwo opanowało przełom; `World.progress.firsts` kto był pierwszy, `World.progress.races` kto wygrał wyścig, `World.progress.ranking` kolejność państw.

`ni_tech::steal(w, d, kto, komu, dziedzina) -> Theft{field, gap, gain, plans, progress}` niczego nie zmienia; `ni_tech::receive(w, d, kto, &theft)` dopisuje zdobycz.

## Wojsko i wojna (`military.*`)

Szczegóły widzi właściciel sił i obserwator wszechwiedzący. Cudze liczby są szacunkiem wywiadu i mają `estimated: true`. Strony wojny numeruje indeks: 0 to napastnicy, 1 to obrońcy, i tak samo ułożone są wszystkie dwuelementowe tablice (`men`, `losses`, `supply` itd.).

| Metoda | Parametry | Wynik |
|---|---|---|
| `military.overview` | `country?` | `units`, `personnel`, `mobilization`, `arms[{arm, text, units, men}]`, `gear[{id, text, have, need, stock, shop, monthly, generation}]`, `puppets[]`; własne dodatkowo `detail{strength, training, morale, readiness, supplies, other, pool, school[], reservists, wounded, called, dead, ammo, ammo_made, ammo_used, fuel, extra_cost, budget_musd, staff, projection, reserve, front, moving, garrison, forming}` |
| `military.forces` | – | `corps[{id, name, commander, since, won, lost, units[]}]`, `officers[]` (wolni oficerowie), `staff` |
| `military.unit` | `unit` | pełny opis związku: `gear`, `need`, `generation` według klas sprzętu, dowódca |
| `military.fronts` | – | lista trwających wojen: `war`, `attackers`, `defenders`, `side` (nasza strona albo `null`), `score`, `sectors[]`, `gains[{region, side, share}]` |
| `military.battles` | `war?`, `country?` | trwające i niedawne bitwy (skrót) |
| `military.battle` | `battle`, `since?` | pole bitwy, opis niżej |
| `military.occupation` | `country?` | `region, by, owner, since, annexed, policy, population, damage`; stronom sporu `resistance, collaboration, attacks`; okupantowi `garrison, wanted, why[]` |

Odcinek frontu (`sectors[]`): `id`, `ends[2]` (region po stronie napastników i region po stronie obrońców), `names`, `holders`, `km`, `river`, `hills`, `sea` (odcinek desantowy), `side`, `posture`, `manual`, `men`, `power`, `supply`, `recon`, `air`, `blockade`, `losses`, `battle`, `works` (umocnienia), `gains`, `terrain`, `chance` (szansa natarcia) i `why[]` (składniki tej szansy).

### Pole bitwy

`military.battle` zwraca skrót (`id, war, sector, region, name, attacker, lead, side, limited, started, hour, active, men, losses, front_km, gear_lost, civilian, commanders, verdict`), a uczestnikom i obserwatorowi także:

- `field`: `width` i `depth` w kilometrach, `cols` × `rows` komórek w `cells` (wierszami, pierwszy wiersz przy y = 0), `legend` z nazwami typów (`open, forest, town, hills, water, marsh, works`), `start` (linia wyjściowa natarcia, 10 km), `tick_hours` (krok symulacji, 4 h), `limit` (najdłuższy czas w godzinach; dwa razy dłuższy, gdy dowodzi gracz), `roads` i `rivers` (listy łamanych `[[x, y]…]` w km), `gain` (przesunięcie frontu w km, które daje zdobyty teren), `breakthrough` (y, na którym natarcie przełamuje obronę), `mud`, `snow`, `fort`, `night`.
- `units[]`: jeden element to batalion lub grupa batalionów. `id` (stały numer w obrębie bitwy), `side`, `owner`, `arm`, `x`, `y`, `strength` (część etatu), `men`, `fate` (`fighting|broken|withdrawn|destroyed`), `seen` (0–1, jak dobrze widzi go przeciwnik), `hit` (dostał w ostatnim kroku), `range` w km. Własne mają też `morale, org, ammo, dug, task` (`hold|advance|support|reserve|fallback`), `goal[x, y]`, `unit` (numer związku), `name` i `order` (własny rozkaz grupy w kształcie `plans[]` albo `null`).
- Cudze oddziały pojawiają się dopiero przy `seen` ≥ 0,25, z rozmytym położeniem i zaokrągloną liczebnością. Błąd położenia jest stały dla danego oddziału i maleje do zera, gdy `seen` rośnie do 1. `hidden: true` oznacza, że czegoś jeszcze nie wykryto.
- `plans[2]`: rozkazy naszej strony `{intent: defend|assault|retreat, axis, breadth, line, commit, reserve_x, fire[x, y], air, manual}`, u przeciwnika `null`.
- `grade[2]` (zwartość), `supply[2]`, `recon`, `air[2]`, `advance_left` (ile godzin można jeszcze rozegrać), `log[{hour, text}]`.
- `outlook`: szacunek szans napastnika (0,05–0,95, co 0,05) z siły, zwartości i przesunięcia frontu; po rozstrzygnięciu `null`. Uczestnik dostaje ocenę z błędem, który rośnie przy słabym rozpoznaniu i zmienia się raz na dobę.
- `events[{hour, kind, side, from, to, at, goal, area, n}]`: co się działo w ostatniej dobie; `since` ogranicza listę do wpisów od podanej godziny. `kind`: `fire` (ogień bezpośredni), `shell` (artyleria, `area` to promień w km), `air` (nalot, `n` to stracone samoloty), `broken`, `destroyed`, `retreat`, `breach` (przełamanie linii). `from` i `to` to `id` oddziałów, `at` i `goal` – skąd i dokąd. Niewykryty strzelec ma `from` i `at` równe `null`, a przy ogniu do niewykrytego celu `goal` jest przybliżony. Zdarzeń nie ma w zapisie gry: po wczytaniu lista zaczyna się od następnego kroku.
- `planes_lost[2]`: samoloty stracone nad polem, `held`: bitwa czeka na rozkazy gracza.

Po werdykcie `units` i `field` zostają w ostatnim stanie: miesiąc, a w bitwach dowodzonych przez gracza rok. Obie strony są wtedy w pełni odkryte. Później `units` i `field.cells` są puste.

Drogi wynikają z połączeń drogowych regionu w `World.network`, a rzeka z danych regionu. Na drodze oddział idzie szybciej i mniej przeszkadza mu błoto; droga przez rzekę to most, chyba że sieć drogowa regionu jest mocno zniszczona.

Napastnik zawsze zaczyna przy y = 0 i idzie w stronę rosnącego y, niezależnie od tego, czy to strona 0, czy 1: decyduje `attacker`.

Rozkazy: `military.battle_order {battle, order, x?, y?, units?}`. `units` to lista `id` własnych oddziałów (albo napis `"3,7,12"`): rozkaz dostaje wtedy tylko ta grupa i trzyma się go niezależnie od planu całej strony, aż do `auto` z tą samą listą. Rozkaz grupowy nie wyłącza sztabu reszcie wojsk. Rozkazy `auto` i `retreat` dla całej strony kasują rozkazy grup.

| `order` | Znaczenie | Parametry |
|---|---|---|
| `axis` | natarcie wzdłuż osi | `x` |
| `line` | obrona na linii; u napastnika przerywa natarcie | `y` |
| `reserve` | odwód wchodzi do walki | `x` |
| `artillery` | skupienie ognia dalekiego zasięgu | `x`, `y` |
| `air` | wsparcie z powietrza, działa, gdy `air` > 0 | `x?`, `y?` |
| `retreat` | odwrót | – |
| `auto` | dowodzenie wraca do sztabu | – |

Pierwszy rozkaz wyłącza sztab dla tej strony (`manual`): przestaje on zmieniać oś, linię i odwody oraz sam przerywać natarcie. `military.battle_advance {battle, hours}` rozgrywa bitwę do 672 godzin (czterech tygodni) naprzód w jednej turze. Bitwa, w której gracz wydał rozkaz, nie toczy się sama: nierozstrzygnięta przechodzi na następną turę z tym samym układem wojsk, a po 13 tygodniach bez rozkazów przejmuje ją sztab. W pozostałych tydzień gry dolicza tylko brakujące godziny, a losowość zależy od ziarna bitwy i godziny, więc bitwa rozegrana ręcznie bez rozkazów kończy się tak samo jak automatyczna. Klient odświeża widok kolejnymi zapytaniami `military.battle` po każdym `battle_advance`; pozycje między krokami można interpolować po `id`.

`verdict`: `winner` (strona), `country`, `reason` (`breakthrough, ground_gained, culminated, line_held, repelled, attacker_withdrew, defender_withdrew, called_off`), `text`, `km`, `factors[]`.

### Akcje

`military.sector {sector, posture: hold|attack|limited|withdraw|staff}`, `military.deploy {corps, sector? | region?}`, `military.move {unit, sector? | region?}`, `military.staff {on}`, `military.fortify {region, share}`, `military.landing {region}`, `military.battle_order`, `military.battle_advance`, `military.raise {arm, region?}`, `military.disband {unit}`, `military.commander {corps, person}`, `military.occupation {region, policy: mild|firm|harsh}`, `military.annex {region}`, `military.release {region}`, `military.free_puppet {country}`. Mobilizacja, ćwiczenia, wojna i pokój zostają w `nations.*`; pokój ma nowy warunek `puppet` (państwo zależne).

### Lotnictwo (`military.air {country?}`)
`total.<rodzaj>{planes, generation, lost}` dla `fighter, strike, bomber, transport, scout, tanker, drone, helicopter`; `air_defense{power, launchers, interceptors, stopped}` (`stopped`: część pocisków zatrzymana w ostatnim miesiącu); `sectors[{id, war, names, side, sky[2], support[2], eyes}]` (panowanie w powietrzu, wsparcie wojsk i rozpoznanie na odcinku frontu). Tylko właściciel dostaje `wings[{id, name, craft, planes, full, generation, pilots, ready, base, base_name, range, task, tasks[], war, manual, lost}]`, `orders[{kind, n, due}]`, `stores` i `made` (miesięczna produkcja).

Zadania (`task`): `rest` odpoczynek, `cover` osłona, `support` wsparcie wojsk, `interdict` izolacja pola walki (niszczy drogi zaopatrzenia i pociągi, czyli krawędzie `World.network`), `suppress` tłumienie obrony przeciwlotniczej, `recon` rozpoznanie, `strategic` uderzenia strategiczne, `naval` walka o morze, `lift` przerzut. `wings[].tasks` podaje zadania dozwolone dla danych maszyn.

### Flota (`military.navy {country?}`)
`projection`, `lift` (ilu żołnierzy przerzuci pierwszy rzut), `total.<klasa>` dla `carrier, nuclear_sub, submarine, escort, landing, coastal`, `waters[{war, sea{id, name}, control, enemy, ours, theirs}]`, `blockades[{war, country, by, level, since}]`, `straits[{id, name, keys[], ours, mode, by, since}]`; właścicielowi `fleets[{id, name, ships, lost, crew, ready, generation, port, port_name, sea, mission, reach[{id, name}], war, manual}]` i `orders`. Akwen w akcjach to `id` z `reach`.

Zadania: `port, patrol, blockade, convoy, hunt` (polowanie na okręty podwodne), `assault` (osłona desantu). Cieśnina ma tryb `open`, `warships` (zamknięta dla obcych okrętów wojennych) albo `closed` (zamknięta także dla handlu).

### Uderzenia strategiczne (`military.strikes {country?}`)
`ours[]` i `theirs[]`: `{id, war, by, foe, target, firm, effort, manual, since, fired, stopped, planes, damage, total, civilian}` (`damage` to skutek ostatniego miesiąca, pozostałe liczby są sumą od początku kampanii); `foes[{war, country, shots, planes, stopped, targets[{id, damage}], firms[]}]` – prognoza przy użyciu wszystkich sił; `defense{shelter, dispersed, stopped, arms_damage, shield}`, `wrecks[]` (zniszczone zakłady w odbudowie), `stores` i `made` dla `cruise, ballistic, drones, guided, interceptors`.

Cele: `energy, fuel, transport, arms, firms` (można wskazać jedną firmę), `command, airfields, cities`. Naraz można prowadzić trzy kampanie.

### Siły jądrowe (`military.nuclear {country?}`)
`ours` oraz `powers[]`: `{country, estimated, intel, warheads, legs{land, sea, air, tactical}, boats, doctrine, alert 0–3, reliability, tested, shield, warning, scares}`; w `powers` także `their_answer` (ile głowic dotarłoby do nas po naszym pierwszym uderzeniu), `our_answer`, `fear` 0–1 (z parasolem sojuszników) i `threat`. Czego wywiad nie wie, jest `null`. Dalej `program{progress, material, design, obstacle}`, `rungs[{id, name}]`, `ladders[{war, who, foe, rung, step, since, used, steps, want, pressure, why[]}]`, `fallout[{region, name, level, since, by}]`, `cooling` (stopnie).

Szczeble: `calm, threat, alert, test, tactical, counterforce, cities`. `pressure` to jawna suma składników z `why` (doktryna, stawka wojny, front, przywódca, strach przed odwetem); `want` to szczebel, na który chce wejść dowództwo. Algorytm wchodzi po jednym szczeblu na miesiąc, gracz może przeskoczyć najwyżej jeden. Doktryny: `no_first_use, retaliation, escalate, warning`.

### Akcje lotnictwa, floty, uderzeń i broni jądrowej
`military.wing {wing, task, region?}`, `military.air_tasks {craft, task}`, `military.fleet {fleet, mission, sea?}` (`task` i `mission` równe `staff` oddają decyzję sztabowi), `military.strait {strait, mode}`, `military.campaign {country, target, effort, firm?}`, `military.campaign_stop {campaign}`, `military.order_planes {craft, n}`, `military.order_ships {ship, n}`, `military.stockpile {store, share}`, `military.shelters {share}`, `military.air_defense {share}`, `military.dispersal {on}`, `military.doctrine {doctrine}`, `military.alert {level}`, `military.escalate {country, rung, region?}`, `military.deescalate {country}`, `military.warheads {share}`. `nations.nuclear_strike` przyjmuje `scale`: `tactical | counterforce | strategic`.

### Wsparcie z powietrza w bitwie
`air[strona]` (0–1) to wartość `support` odcinka z chwili otwarcia bitwy, a rozkaz `air` wskazuje, gdzie spadają naloty. Osłabia je obrona przeciwlotnicza przeciwnika stojąca na polu. `recon` uwzględnia rozpoznanie lotnicze (`eyes`). Naloty i straty maszyn są w `events` (`air`) i w `planes_lost`; stracone samoloty ubywają ze skrzydeł wspierających wojska.

Mandaty ONZ: strefa zakazu lotów (`no_fly`) osłabia lotnictwo objętego nią państwa tym mocniej, im silniejsze lotnictwo mają państwa, które ją poparły. Loty mimo zakazu kosztują maszyny i stosunki (zdarzenie `military.no_fly`), więc przy silnym nadzorze sztab trzyma samoloty na ziemi. Mandat `force` zmniejsza polityczną cenę uderzeń, ale nie uderzeń w miasta.

### Stan dla innych modułów

`Country.forces` to pełny model, a `Country.military` jest liczonym z niego co miesiąc podsumowaniem. Zmiany wpisane do `military` akcją lub edytorem moduł przenosi na związki zaraz po akcji (`on_command`). Lotnictwo, flota i arsenał są w `forces.wings`, `fleets`, `stores`, `arsenal`; obraz wojny w `World.warfare`: `waters`, `sieges` (`level` 0–1: jaka część handlu morskiego państwa jest odcięta), `gates` (cieśniny), `campaigns`, `wrecks`, `ladders`, `dust` (skażenie regionów), `chill` (ochłodzenie, już odjęte od `climate.warming`). Blokada i zamknięte cieśniny podnoszą `damage` krawędzi morskich w `World.network`, a `warfare.cuts` pamięta, ile zdjąć po ich zakończeniu.

Dla organizacji: zdarzenie `military.city_strike` ma `countries = [sprawca, ofiara]`, liczbę zabitych w argumentach i przyczynę; `war.civilian` sumuje ofiary. Program jądrowy: `arsenal.material` (materiał rozszczepialny 0–1) i `arsenal.signs` (0–0,9, na ile program zdradza się inspektorom i wywiadowi). `military.nuke_program` to 0,6 × materiał + 0,4 za konstrukcję (przełom `atomic_bomb`), więc sam postęp bez technologii kończy się na 0,6. `ni_military::nuclear::{fear, survival, strike, obstacle, enrich}` są publiczne.

`World.warfare.fallen` zawiera wojny, w których jedna ze stron się załamała; rozlicza je `ni-nations`.
