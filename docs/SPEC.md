# National Interest: specyfikacja techniczna

Źródło wymagań: `docs/PLAN.md`. Ten plik opisuje, jak je realizujemy. Kod i identyfikatory po angielsku, teksty gry w `data/i18n/{pl,en}/`.

## 1. Podział
| Katalog | Rola |
|---|---|
| `crates/ni-core` | model świata, księga, rejestr systemów i akcji, pętla czasu, zapis, odtwarzanie |
| `crates/ni-economy` | rynki, firmy, banki, budżet, waluty, handel, logistyka, szara strefa, krypto |
| `crates/ni-society` | demografia, praca, poglądy, nastroje, zdrowie, edukacja, migracje, protesty |
| `crates/ni-politics` | ustroje, partie, parlament, ustawy, wybory, rząd, pucze |
| `crates/ni-people` | postacie, sieć interesów, reakcje, wywiad, operacje tajne, prasa |
| `crates/ni-nations` | AI państw, dyplomacja, sankcje, wojna v1 |
| `crates/ni-climate` | pogoda, klęski, zarządzanie kryzysowe, przygotowanie na klęski |
| `crates/ni-llm` | dostawcy modeli, kolejka, schematy odpowiedzi, szablony zapasowe |
| `crates/ni-server` | serwer TCP, sesje, widoki, zapisy, tryb wsadowy bez okna |
| `client/` | Godot 4.6, GDScript, tylko wyświetla i wysyła decyzje |
| `data/` | dane gry (wersjonowane), `data/raw` pobrane źródła (poza gitem) |
| `tools/` | skrypty danych w Pythonie |

Klient łączy się przez TCP z serwerem lokalnym. Nie współdzieli z nim kodu, więc multiplayer to ten sam protokół.

## 2. Czas
- Rok = 12 miesięcy = 48 tygodni gospodarczych (4 na miesiąc). Start: styczeń 2027.
- Tydzień: produkcja, płace, handel, transport, rynek, konsumpcja.
- Miesiąc: fiskus, banki, demografia, poglądy, polityka, ludzie, operacje, prasa, dyplomacja, wojna, AI.
- Tura gracza = 1, 3, 6 lub 12 miesięcy; ważne zdarzenie przerywa turę po miesiącu.

## 3. Zasady, których nie wolno złamać
1. **Pieniądz tylko przez `Ledger`.** Każde państwo ma własną księgę w swojej walucie (i64, jednostka = 1 USD z 01.2027). Suma sald = wyemitowany pieniądz. Kredyt i bank centralny to jedyne miejsca emisji.
2. **Płatność zagraniczna** idzie przez konto `FxDealer` w obu księgach. Jego saldo to pozycja zagraniczna danej waluty i napędza kurs.
3. **Towary tylko przez `Stock`** z rejestrem źródeł (produkcja, import) i ujść (zużycie, eksport, straty). Test bilansu działa co tydzień.
4. **Losowość tylko z `Ctx::rng(tag)`.** Ten sam start i te same polecenia dają ten sam świat. Bez `HashMap` w iteracji, bez zegara systemowego.
5. **Świat zmieniają tylko systemy i polecenia.** Każde polecenie (gracza, AI, modelu, edytora) trafia do dziennika i wystarcza do odtworzenia partii. Odpowiedź modelu jest poleceniem, nigdy ukrytym wejściem.
6. **Każda ważna zmiana ma przyczynę** (`Cause`) i wpis w `Explain`. Z tego powstaje „dlaczego?”.
7. **Bez ukrytych hamulców.** Ograniczenia tylko fizyczne lub instytucjonalne.
8. **Wiedza jest częściowa.** Wszystko, co widzi gracz, AI lub model, przechodzi przez `Knowledge` danego państwa.
9. Nazwy ludzi i firm są fikcyjne.

## 4. Model świata (`ni-core::model`)
- `World`: data, ustawienia, `countries`, `regions`, `people`, `ties`, `network`, `trade`, `relations`, `crypto`, `crime`, `ops`, `causes`, `events`, `impacts`, `press`.
- `Country`: definicja, `econ`, `society`, `politics`, `services`, `military`, `policies`, `ai`. Poziom `Full` (ok. 57) albo `Simple` (reszta świata, jeden region, jedna mała kadra).
- Krok tygodniowy państw liczy się równolegle, bo każde ma własną księgę, rynek i firmy. Handel między państwami jest fazą wspólną.

### Gospodarka
- Ilość towaru: jednostka = 1 mln USD w cenach bazowych. Cena 1,0 = cena bazowa w walucie lokalnej znormalizowanej do 1 USD ze startu; `fx_display` służy tylko do wyświetlania.
- Zakład (`Plant`) = region × branża × właściciel. Właściciel to nazwana firma albo zbiorczy sektor małych firm.
- Handel dwustronny: udziały dostawców reagują na cenę z cłem i transportem, mają bezwładność, znają sankcje i kontrakty.
- Trasy liczone na sieci drogowej, kolejowej, morskiej, rurociągowej i energetycznej; przepustowość ogranicza dostawy i podnosi koszt.

### Społeczeństwo
- Region ma strukturę wieku × wykształcenia oraz 10 grup społecznych z liczebnością, dochodem, kontem, poglądami, poparciem i radykalizmem.
- Poglądy: 4 osie od −1 do 1: `econ` (lewica–prawica), `social` (postęp–tradycja), `auth` (wolność–porządek), `foreign` (otwartość–suwerenizm). Te same osie mają partie, ludzie, media i ustawy.

### Ludzie i interesy
- `Tie { from, to, kind, strength, hidden, since }` łączy dowolne `EntityRef`: osobę, firmę, partię, media, służbę, grupę społeczną, grupę przestępczą, państwo.
- `Impact { target, magnitude, money, cause }` to skutek decyzji dla podmiotu. System ludzi rozprowadza go po powiązaniach, a każda osoba zapisuje wspomnienie i zmienia nastawienie do sprawcy.
- Tajny plan ma jawną dla gracza listę wtajemniczonych. Przeciek wymaga motywu i dojścia do dziennikarza. Przy jednej wtajemniczonej osobie źródło jest pewne.

## 5. Systemy i akcje
System implementuje `System` (`init`, `week`, `month`, `year`, `actions`, `apply`, `preview`). Rejestruje akcje jako `ActionDef`: id, dziedzina, jawność, koszt, parametry. Z tej samej definicji powstaje formularz w kliencie, lista ruchów AI i schemat dla modelu.

Ustawa to lista `LawOp` (zmiana parametru polityki, cło, embargo, dotacja, zakaz lub legalizacja towaru, nacjonalizacja, program, zmiana ustroju). Parametry polityk są w `data/policies.json`; systemy czytają je po id.

## 6. Protokół
Ramka: 4 bajty długości (big endian) i JSON w UTF-8. Zapytanie `{id, method, params}`, odpowiedź `{id, ok, result|error}`, powiadomienie `{push, data}`. Lista metod: `docs/PROTOCOL.md`.

## 7. Zapis
Migawka świata (postcard + zstd) i dziennik poleceń od startu. Edytor cofa do dowolnej migawki i tworzy gałąź.

## 8. Jakość
- `cargo test --workspace` przechodzi zawsze; testy bilansu, powtarzalności i scenariusze z planu.
- Kod bez `unwrap` na danych z zewnątrz (sieć, zapis, model).
- Moduły rozwijane równolegle zmieniają tylko swój crate, swój plik w `ni-core/src/model/` i swój plik tłumaczeń. Zmiana wspólnego kontraktu wymaga dopisania w tym pliku.

## 9. Kontrakty między modułami
Moduł **zapisuje** tylko swoje pola, resztę czyta. Wyjątki są wypisane. Kolejność systemów: economy, society, politics, people, nations, climate. `init` leci w tej samej kolejności, więc moduł może korzystać z tego, co wypełniły wcześniejsze.

| Moduł | Zapisuje |
|---|---|
| economy | `econ`, `firms` (poza `ceo`, `owners` osób), `Region.econ`, `trade`, `network` (obciążenie, budowy), `crypto` (kurs, kopalnie), `gangs`, dochody grup (`income`, `spending`, `debt`), `pending_ops` |
| society | `Region.pop`, `Group.{size,views,approval,mood,radicalism,fear}`, `Region.unrest`, `society` |
| politics | `politics`, `policies` i `measures` (przez `laws::enact`), `Group.party_support` |
| people | `people`, `ties`, `services`, `ops`, `media`, `talks`, `impacts` (opróżnia), `firms.ceo` i właściciele-osoby; skutki operacji: `network.damage`, `crypto.holdings` |
| nations | `diplomacy`, `wars`, `military`, `ai`, `Region.{damage,occupied_by}`, decyzje AI (`Brain`) |
| climate | `climate`; przy klęskach także `Region.{damage,unrest}`, zgony w `pop.ages`, `network.damage`, rezerwy i zapasy żywności, `military.readiness`, `services.pressure.scandal`, stosunki po pomocy, sekrety i majątek osób kradnących pomoc, `econ.x.month_budget` (pozycja `climate`) |

**Politycy i dane startowe.** `data/politics/<ISO3>.json` zawiera ustrój, partie, liderów i ręcznie wpisane wartości polityk; polityki i ustrój wczytuje już `genesis`, więc economy i society widzą je w `init`. `politics` w swoim `init` wypełnia partie z `leader_name`, `presidency.name`, `ruler.name` i `portfolio` (teka → partia). `people` w swoim `init` tworzy te postacie i może wpisać ich numery do `Party.leader`, `government.leader`, `presidency.person`, `ruler.person` i `offices`; czego nie wpisze, dobierze `politics` w pierwszym miesiącu z istniejących postaci. Potem o urzędach decyduje `politics`, które przy powołaniu ustawia też `Person.office` (jedyny wyjątek od „people zapisuje people”). `politics.grievances` to żal grup po zmianach prawa, do odczytu przez society.

**Ustawa → skutki.** `politics` sprawdza tekst przez `laws::validate`, a w podglądzie i przy głosowaniu pyta `ctx.exposure(...)`, kto zyska, a kto straci. Po uchwaleniu woła `laws::enact` i zamienia te same ekspozycje na `World::impact`. Moduły liczą ekspozycję w swojej dziedzinie w `System::exposure`: economy (firmy, branże, grupy przez podatki, ceny i dotacje), society (grupy przez świadczenia i prawa), politics (partie), people (media, służby, gangi).

**Skutki trwałe.** Gdy polityka dalej uderza w podmiot (np. kontrole skarbowe co miesiąc zabierają firmie zysk), moduł liczący wysyła `impact` z tą samą przyczyną. Economy porównuje zysk firmy z jej średnią i przy zmianie ponad 10% wskazuje najważniejszą przyczynę z `Explain` lub środka.

**Zdarzenia.** Teksty: `event.<key>.title`, `event.<key>.body`. Każdy moduł trzyma teksty w `data/i18n/pl/<moduł>.json` i `data/i18n/en/<moduł>.json`; test modułu sprawdza, że każdy użyty klucz istnieje w obu językach (`GameData::has_text`). Klucze: `action.*`, `event.*`, `cause.*`, `why.*`, `warn.*`, `result.*`, `metric.*`. W parametrach podmiot zapisujemy jako `EntityRef`, a klucz tekstu jako "#klucz".

**Ważność zdarzeń 0..100:** 20 lokalne, 40 krajowe, 60 duży kryzys, 80 wojna lub upadek rządu, 95 broń atomowa.

**Cele AI** (`Candidate.value`, około −1..1): growth, stability, power, security, prestige, ideology, survival, wealth.

**Nastawienie.** Osoby trzymają nastawienie do rządu w `opinion[Country(c)]`, a do konkretnych ludzi w `opinion[Person(p)]`.

**Akcje** (przedrostek = moduł): 
- `economy.*`: budowa (project), zapasy strategiczne, ratowanie firmy lub banku, emisja pieniądza, wydobycie i sprzedaż krypto przez państwo.
- `society.*`: kampania społeczna, pomoc doraźna, tłumienie lub uspokojenie protestów.
- `politics.*`: ustawa (bill), rozporządzenie (decree), negocjacje głosów, wybory przedterminowe, powołanie i odwołanie, koalicje, orędzie, stan wyjątkowy, delegowanie ministrom.
- `people.*`: rozmowa i jej skutki (oferta, groźba, przekupstwo), oraz tajne: inwigilacja, szantaż, kompromat (zdobyty lub fałszywy, publicznie lub rodzinie), zastraszanie, porwanie, zabójstwo, aresztowanie, werbunek agenta, wtajemniczanie, pułapka na źródło przecieku, wstrzymanie artykułu, sabotaż, cyberatak, kradzież krypto, dezinformacja, finansowanie obcej partii, wsparcie puczu.
- `nations.*`: traktaty, kontrakty handlowe, sankcje, pomoc, żądania i groźby (także atomowe), wypowiedzenie wojny, pokój, mobilizacja, ćwiczenia, uderzenie jądrowe.
- `climate.*`: ewakuacja, wojsko do pomocy, rezerwy żywności, pieniądze dla poszkodowanych, odbudowa, pomoc zagraniczna, komunikat, kwarantanna, komisja śledcza, przygotowanie na klęski.

**Zapytania** (`System::query`): każdy moduł udostępnia dane swoich paneli jako `<moduł>.<metoda>`; opis w `docs/PROTOCOL.md`. Zawsze respektuje `Viewer`.

## 10. Praca równoległa
Każdy buduje i testuje tylko swój crate: `CARGO_TARGET_DIR=target/<moduł> cargo test -p ni-<moduł>`. Commit wyłącznie własnych ścieżek: `git add <ścieżki> && git commit -m "…" -- <ścieżki>`. Potrzebna zmiana w `ni-core`: wolno dodawać pola w swoim pliku `model/<moduł>.rs` (i ich wartości startowe w `genesis.rs`) oraz pomocnicze funkcje; nie wolno zmieniać znaczenia istniejących. Każdą taką zmianę sprawdź przez `cargo check -p ni-core` przed zapisaniem commita.

**Ludzie dla innych modułów.** `services.pressure` (0..1, zapisuje people): `strike`, `protest`, `support`, `capital_flight`, `scandal`, `conspiracy` z listą `conspirators` i obcym `backer`; czytają politics, society i nations. Nastawienie zmienia się wyłącznie przez wspomnienia (`impact` na dowolny podmiot dociera do ludzi po powiązaniach) i co miesiąc liczy się od nowa, więc wpis wprost do `Person.opinion` zniknie. `impact` na partię z `money` oznacza darowiznę. Po dymisji, aresztowaniu i śmierci `Person.office` jest puste, a następcę powołuje politics. Zdarzenia `people.*` mają w parametrach `actor` (sprawca) i `target` lub `victim` tylko wtedy, gdy sprawca jest publicznie znany. Kapitulacja oficera to zdarzenie `people.officer_surrendered` i `impact` na `Agency(c, 6)`. Sabotaż podnosi `network.edges[].damage` albo zmniejsza `plant.capacity`. Podłożone dane to ustalenie `finding.people.metric` o danym państwie z parametrami `id` (metryka) i `value`; uwzględnia je `ni_people::estimate`.

**Rodzaje programów** (`LawOp::Program.kind`; `target` to grupa społeczna, branża lub pusty tekst). Economy płaci budżet (płace i zakupy we właściwych branżach), society liczy skutki: `stem_women` (dziewczyny na politechniki), `stem`, `vocational`, `family`, `health`, `anti_drug`, `integration`, `housing`, `jobs`, `culture`, `patriotism`, `veterans`, `digital`, `poverty`.
