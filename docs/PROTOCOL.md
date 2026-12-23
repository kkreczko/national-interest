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
| `ai.options` | `country` | ruchy, które rozważa państwo |
| `llm.info`, `llm.config`, `llm.key`, `llm.test`, `llm.local`, `llm.download` | | ustawienia modeli |
| `compare.start {countries, seeds, years}`, `compare.report` | | algorytm kontra model |

Powiadomienia: `game`, `players`, `turn {done,total}`, `turn_end {stopped_by}`, `press {key}`, `chat`, `ai_log`, `compare`, `error`.
Data w parametrach i zdarzeniach to liczba miesięcy od roku 0 (`rok*12 + miesiąc-1`). `game.status` podaje rok i miesiąc osobno.
