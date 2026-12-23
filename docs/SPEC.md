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
