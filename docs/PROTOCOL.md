# Protokół klient–serwer
Ramka: 4 bajty długości (big endian) + JSON UTF-8. Zapytanie `{id, method, params}`, odpowiedź `{id, ok, result|error}`, powiadomienie `{push, data}`.

Metody modułów mają postać `<moduł>.<metoda>`; każdy moduł dopisuje swoją sekcję poniżej.

## Serwer (`crates/ni-server/src/views.rs`)
| Metoda | Parametry | Wynik |
|---|---|---|
| `hello` | `token?` | wersja; przy serwerze z hasłem musi być pierwsza |
| `static.defs` | – | towary, branże, polityki, państwa, regiony, akcje z parametrami i tekstami |
| `game.new` | `mode: play/observer/editor`, `country`, `seed?`, `lang`, `turn_months`, `llm: {ISO: dostawca}`, `name` | status |
| `game.join` | `name`, `country` | numer gracza |
| `game.saves`, `game.save {name}`, `game.load {file}` | | |
| `game.status` | – | data `{year, month}`, gracze, `busy`, `auto` |
| `game.settings` | `turn_months`, `interrupt` | gracz |
| `game.end_turn` | – | start liczenia; potem powiadomienia `turn` i `turn_end` |
| `game.auto` | `on`, `delay_ms` | obserwator i edytor |
| `action.preview`, `action.execute` | `action`, `params`, w edytorze też `country` | prognoza; wynik z tekstem |
| `talk.send` | `person`, `text` | wynik rozmowy |
| `law.translate` | `text` | tytuł, `ops`, opis po ludzku, `unsupported`; potem `politics.bill` |
| `press.issue` | `date?`, `country?` | gazeta; lepsza redakcja przychodzi jako `press` |
| `world.map` | `layer`, `good?` | wartości i właściciele w kolejności regionów |
| `world.countries`, `world.country {country}`, `world.region {region}` | | |
| `world.history` | `country`, `metrics[]` | szeregi miesięczne |
| `world.explain` | `country`, `metric`, `months` | składniki „dlaczego?” |
| `world.events` | `since`, `country?`, `min` | zdarzenia z tekstem |
| `world.search` | `kinds[]`, `search`, `country?` | do 60 podmiotów `{id, name, country}` |
| `ai.options` | `country` | ruchy, które rozważa państwo |
| `llm.info`, `llm.config`, `llm.key`, `llm.test`, `llm.local`, `llm.download` | | ustawienia modeli |
| `compare.start {countries, seeds, years}`, `compare.report` | | algorytm kontra model |

Powiadomienia: `game`, `players`, `turn {done,total}`, `turn_end {stopped_by}`, `press {key}`, `chat`, `ai_log`, `compare`, `error`.
Data w parametrach i zdarzeniach to liczba miesięcy od roku 0 (`rok*12 + miesiąc-1`). `game.status` podaje rok i miesiąc osobno.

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

## Społeczeństwo (`society.*`)
`society.overview {country}`: `groups`, `stance`, `drivers` (składniki poparcia), `issues`, `unrest`. `society.population {country}`: wiek × wykształcenie, urodzenia, zgony, migracje, absolwenci.

## Polityka wewnętrzna (`politics.*`)
Parametry `country` (kod ISO, numer albo `country:<id>`, domyślnie państwo gracza) i `lang`. Metody oznaczone (W) działają tylko dla własnego państwa. Partia w wynikach to zawsze `{id, ref, name, short, color}`, osoba `{id|null, name}`.

| Metoda | Parametry | Wynik |
|---|---|---|
| `politics.government` | | `regime, regime_name, leader, coalition[], seats, majority, president, ruler, offices[{id, name, party, person}], next_election, emergency, forming, approval, stability, legitimacy, past[]`; dla własnego państwa też `capital, capital_gain, domains[{id, name, office, delegated}], pledges[]` |
| `politics.parliament` | | nazwa izby, `seats_total, majority, constitutional, parties[], bills[]` (projekty w toku) |
| `politics.parties` | | `views, seats, vote, polls, relation, leader, voters[], strongholds[], governing, leads`, własne: `join_will` |
| `politics.bills`, `politics.bill` | `bill` | projekty; pojedynczy z `ops`, `forecast` i `exposure` albo z `result` |
| `politics.forecast` (W) | `ops` | `forecast`, `exposure`, `budget`, `size`, `cost`, `decree` (`null`: wymaga ustawy, liczba: strata legitymacji) |
| `politics.draft` | `text` | wersja bez modelu językowego: `title, ops, changes[], unsupported[]` |
| `politics.wishes` | `party` | czego chce partia: `[{ops, changes[], value}]` |
| `politics.offer` (W) | `bill, party` | najlepsza oferta `{params, cost}` gotowa do `politics.negotiate` albo `null` |
| `politics.laws` | | `[{id, title, date, decree, repealed, reversible, changes[]}]`; `id` idzie do `politics.repeal` |
| `politics.elections` | | `next, president_next, polls[], past[]` |
| `politics.pillars` (W) | | `pillars[{id, name, loyalty, power, why[]}], coup_risk, coup_parts[], revolt, plot, grievances[]` |
| `politics.assessment` | | `score` 0–100, `grades[{id, name, value, text}]`, `verdict`, `current_government`, `governments[]` |
| `politics.policies` | | wszystkie pokrętła: `value, shown, usual, min, max, unit, domain, decree` |
| `politics.people` | | do 80 osób, którym można powierzyć urząd |

`forecast`: `{yes, no, needed, passes, chance, veto, override_needed, parties[{party, seats, yes, for, reasons[{text, value}]}], rebels[{person, yes, votes, text}]}`.

Akcje: `politics.bill {title, text?, ops, urgent?}`, `decree {title, text?, ops}`, `negotiate {bill, party, offer: law|office|region|bill, ops?, office?, region?, money?, other?}`, `position {bill, stance: support|neutral|oppose}`, `withdraw {bill}`, `repeal {law}`, `early_election`, `confidence_vote`, `appoint {office, person}`, `dismiss {office}`, `coalition {party, join}`, `address {topic: reform|unity|threat|apology}`, `emergency {months}` (0 kończy), `delegate {domain, on}`, `favor {pillar, budget}` (część PKB), `purge {pillar}`, `rig {scale}` (tajna). `ops` to lista `LawOp`, obiekty z `law.translate` albo zwykły tekst.

Klucze napisów dla opcji: `offer.*`, `stance.*`, `office.*`, `pillar.*`, `address.*`, `domain.*`, `regime.*`.
