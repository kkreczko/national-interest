# Kontrakt danych świata

Wszystko generują skrypty z `tools/` (Python: `tools/bin/venv/bin/python`), z `data/raw` do `data/world` i `client/map`. Wyniki są w gicie, surowe pliki nie. Każde źródło ma wpis w `data/SOURCES.md` (adres, licencja, co z niego bierzemy). Wartości szacunkowe: nazwa pola na liście `estimated` danego państwa.

## Państwa `Full` (57)
Europa: ALB AND AUT BLR BEL BIH BGR HRV CYP CZE DNK EST FIN FRA DEU GRC HUN ISL IRL ITA KOS LVA LTU LUX MLT MDA MNE NLD MKD NOR POL PRT ROU RUS SRB SVK SVN ESP SWE CHE UKR GBR.
Świat: USA CHN IND JPN KOR CAN BRA TUR ISR IRN SAU ARE QAT KWT BHR OMN.
Mikropaństwa LIE MCO SMR VAT dołączone jako `Simple`. Pozostałe państwa: `Simple`, jeden region każde. Terytoria zależne scalamy z państwem zwierzchnim albo pomijamy, jeśli nie mają ludności.

## `data/world/countries.json`
Lista obiektów, sortowana po `iso3`:
```
{ "iso3","iso2","name_pl","name_en","tier":"Full|Simple","continent","capital_region":"<region id>",
  "currency":{"code","name_pl","name_en","per_usd"}, "color":"#rrggbb",
  "blocs":["EU","NATO","EUROZONE","BRICS","OPEC","SCO","GCC","CSTO","EAEU","G7","G20","SCHENGEN","EFTA"],
  "nuclear": false,
  "ind": { gdp_musd, gdp_pc_ppp, population, pop_0_14, pop_65p, urban, fertility, life_exp, birth_rate, death_rate, net_migration,
    inflation, unemployment, labor_force, emp_agr, emp_ind, emp_srv, va_agr, va_ind, va_manuf, va_srv, exports_gdp, imports_gdp,
    gov_cons, priv_cons, invest, debt_gdp, tax_gdp, gov_rev_gdp, gov_exp_gdp, mil_gdp, mil_personnel, edu_gdp, health_gdp,
    tertiary, secondary, rnd_gdp, patents, hightech_exp, internet, gini, reserves_musd, growth, arable, forest, credit_gdp, mktcap_gdp,
    corruption, gov_eff, stability, rule_of_law, reg_quality, voice },
  "production": { "crude_oil_twh","natural_gas_twh","coal_twh","electricity_twh", "mix":{coal,gas,oil,nuclear,hydro,wind,solar,other} },
  "minerals": { "<good id>": udział w światowym wydobyciu 0..1 },
  "crops": { "<good id>": udział w światowej produkcji 0..1 },
  "specialties": { "<industry id>": mnożnik względem średniej dla dochodu, 0.05..8 },
  "shadow": { "share_gdp":0..1, "opiates","cocaine","cannabis","synthetic_drugs","illicit_arms": udział w światowej produkcji, "transit":0..1, "organized_crime":0..1, "cyber_offense":0..1 },
  "estimated": ["pole", ...] }
```
Wskaźniki procentowe zapisujemy jako ułamki (0.05, nie 5). Wskaźniki rządzenia (corruption … voice) przeskalowane z −2,5..2,5 na 0..1, gdzie 1 = najlepiej. Żadne pole `ind` nie jest puste: brak = szacunek z regionu świata i dochodu.

## `data/world/regions.json`
```
{ "id":"POL-SL", "iso3", "name_pl","name_en", "lat","lon", "area_km2", "population", "gdp_share", "urban",
  "city_pl","city_en","city_pop","city_lat","city_lon", "coastal":bool, "sea":"<basin id>|null", "arable":0..1 udział państwa,
  "plants_mw":{coal,gas,oil,nuclear,hydro,wind,solar,other}, "minerals":{"<good>":udział w wydobyciu państwa}, "specialties":{"<industry>":mnożnik} }
```
`population` i `gdp_share` sumują się do państwa. Kolejność w pliku = indeks regionu wszędzie (także w rastrze).

## `data/world/network.json`
`basins`: morza (id, name_pl, name_en, lat, lon). `edges`: `{a, b, mode:"road|rail|sea|pipeline_oil|pipeline_gas|power", km, capacity, name_pl?, name_en?}`; `a`/`b` to id regionu lub akwenu. `capacity`: road/rail/sea w mln t rocznie, pipeline w TWh rocznie, power w MW. Cieśniny i kanały (Bosfor, Suez, Panama, Malakka, Ormuz, Gibraltar, Bab al-Mandab, Sund) to osobne nazwane krawędzie między akwenami.

## `data/scenarios/<rok>/`
Starty historyczne: 1 stycznia 2000, 2008, 2014 i 2022. Katalog z plikiem `countries.json` jest rokiem startu; rok 2027 nie ma katalogu i czyta same dane bazowe. Pliki tworzy `tools/build_scenarios.py` (liczby) z tablic `tools/era_tables.py` (gospodarka, waluty, sieci), `tools/era_nations.py` (relacje, traktaty, embarga) i `tools/era_politics.py` (partie, ustroje, polityki). Szeregi pobiera `tools/fetch_series.py`.

Zasada nakładania: klucz najwyższego poziomu z pliku scenariusza zastępuje cały klucz bazowy, `null` go usuwa, a klucze niewymienione zostają bez zmian. Nakłada je `GameData::load_start(root, rok)`, więc każdy moduł czytający `data.countries`, `data.regions` albo `data.extra(plik)` dostaje dane epoki bez własnych zmian.

| Plik | Treść |
|---|---|
| `countries.json` | `{ISO3: łata}`: `ind` w całości, `production`, `minerals`, `crops`, `shadow`, `currency`, `blocs`, `nuclear`, `estimated`, czasem `name_*` i `specialties` |
| `regions.json` | `{region: łata}`: `occupied_by`, `plants_mw` |
| `network.json` | `{"a\|b\|tryb\|name_en": przepustowość}` |
| `politics/<ISO>.json`, `politics/defaults.json`, `politics/powers.json` | łaty plików z `data/politics` |
| `nations/setup.json` | jak `data/nations/setup.json`, dodatkowo `trouble: {region: [zniszczenia, niepokoje]}` |

Nieznane państwo, region albo połączenie w łacie przerywa wczytywanie. Ludność regionów i miast skaluje się do ludności państwa z danego roku.

**Jak liczymy.** PKB i ludność na 1 stycznia roku Y to średnia geometryczna z Y−1 i Y. Bezrobocie, dochody i wydatki państwa, PKB PPP i inne udziały: średnia z Y−1 i Y. Dług, rezerwy i giełda: koniec Y−1. Inflacja: jak w danych bazowych (grudzień Y−1 i średnia Y). Wzrost: średnia z Y−4…Y−1. Kurs: średnia z Y−1 i Y. Uprawy: średnia z trzech poprzednich lat. Luka w szeregu to interpolacja albo najbliższy rok (do 10 lat), a przy braku szeregu wartość z 2027 r. przeskalowana tak, jak zmieniła się u siedmiu podobnych państw. Każde takie pole trafia na listę `estimated`.

**Szacunki z wiedzy ogólnej, bez źródła liczbowego:** stawki podatków i pozostałe polityki, udziały w wydobyciu rud i produkcji narkotyków, liczba żołnierzy w większych armiach, sprzęt i wyszkolenie, głowice, relacje między państwami, zniszczenia i niepokoje, przepustowość rurociągów w dawnych latach, liczby dla państw bez statystyk (Korea Północna, Kuba, Somalia, Sudan Południowy, Syria, Afganistan, Irak, częściowo Wenezuela). Liczba miejsc partii i poparcie odpowiadają w przybliżeniu prawdziwym parlamentom z tej daty; nazwy partii są zmyślone, a ludzi losuje gra (puste nazwisko w pliku).

**Uproszczenia**
- Mapa jest dzisiejsza. Kosowo i Czarnogóra są osobnymi państwami już w 2000 r. (Czarnogóra z unią celną i paktem obronnym z Serbią), Timor Wschodni także.
- Sudan Południowy w 2000 r. walczy z Sudanem jako osobne państwo, w 2008 r. ma autonomię i własny rząd.
- Krym należy do Ukrainy w 2000, 2008 i 2014 r. W 2022 r. trzyma go Rosja, a front przecina obwody doniecki i ługański, które formalnie zostają przy Ukrainie.
- Wojny z przeciwnikiem niepaństwowym (Czeczenia, Irak, Afganistan, Syria, Kolumbia, Sri Lanka) to zniszczenia i niepokoje w regionach oraz niska stabilność, bo model wojny zna tylko państwa.
- Waluty po denominacji mają dzisiejszy kod i jednostkę (np. lira turecka z 2000 r. jest liczona w nowych lirach). Państwa przyjmujące euro później mają swoje dawne waluty.
- Podział PKB między regiony i specjalizacje branż są dzisiejsze, z wyjątkiem kilku branż (baterie, energia odnawialna, elektronika) w tabeli `SPECIAL`.
- Terminy wyborów to terminy ustawowe znane w dniu startu, nie późniejsze wybory przedterminowe. Chorwacja 2000 i Portugalia 2022 mają wybory w lutym zamiast w styczniu, a Korea Południowa 2008 od razu prezydenta elekta.
- Sieć ma tylko dzisiejsze gazociągi, więc przed 2020 r. część odcinków zastępuje dawne trasy (`SEGMENTS` w `era_tables.py`): Balkan Stream w Serbii gra dostawy z Węgier, BRUA i europejska nitka TurkStream dawny Korytarz Transbałkański, a Iași-Chișinău dostawy do Mołdawii.
- Na starcie model gospodarki odtwarza PKB dużych państw z dokładnością do ok. 6% (Indie w 2000 r. 11% poniżej danych). Najbiedniejsze i naftowe państwa odchylają się zwykle o 10–30%, podobnie jak w starcie 2027; najbardziej Afganistan (2008: −55%, 2014: −43%), Tadżykistan (2022: −35%), Sudan Południowy i Mongolia (2000: +80% i +73%).
- Wielonarodowe misje (ISAF, wojska w Iraku) widać tylko jako prawo do baz.

### Etap drugi: zimna wojna (notatka, bez wdrożenia)
**Mapa.** ZSRR da się złożyć z dzisiejszych regionów RUS, UKR, BLR, MDA, EST, LVA, LTU i jednoregionowych GEO, ARM, AZE, KAZ, UZB, TKM, KGZ, TJK. Jugosławia to SVN, HRV, BIH, SRB, MNE, KOS, MKD, Czechosłowacja CZE i SVK, a Jemen trzeba by podzielić na dwa. NRD to DEU-BB, MV, SN, ST, TH i wschodnia część Berlina; Berlin jest dziś jednym regionem, więc potrzebuje podziału albo umowy, że w całości należy do jednej strony.

**Model państwa.** Dziś państwo to numer w stałej liście, a region ma na stałe `iso3`. Potrzebne są:
1. lista państw zależna od roku (`countries.json` scenariusza z wpisami dodanymi i usuniętymi) oraz właściciel regionu w scenariuszu (`owner`) zamiast stałego `iso3`;
2. państwa uśpione, które mogą powstać w trakcie gry: rozpad ZSRR i Jugosławii, zjednoczenie Niemiec. Wymaga to podziału i łączenia ksiąg (`Ledger`), długu, wojska, głowic, firm i sieci;
3. dane w plikach kluczowanych kodem ISO (`politics`, `society`, `people/cultures`, `tech/levels`) dla SUN, YUG, CSK, DDR i kolory na mapie;
4. gospodarka planowa: ceny urzędowe, plan zamiast rynku, niedobory, rubel transferowy i handel w RWPG. Bez tego kalibracja państw bloku nie ma sensu;
5. bloki: Układ Warszawski, RWPG, EWG zamiast UE, COCOM jako embargo technologiczne.

**Dane.** Bank Światowy ma ludność od 1960 r., a PKB części państw także, lecz dla republik ZSRR zwykle dopiero od 1987–1990. MFW zaczyna się w 1980 r. i nie obejmuje bloku wschodniego. Dla PKB nadaje się Maddison Project Database (CC BY 4.0; ZSRR, Jugosławia i Czechosłowacja jako całość, republiki od 1990 r. i pojedyncze lata wcześniej), dla energii OWID (ZSRR do 1984 r. jako całość), dla wojska SIPRI. Budżety, bezrobocie i ceny w bloku wschodnim trzeba oszacować. Rozsądne daty: 1992 r. (mapa prawie dzisiejsza, hiperinflacja, wojna w Bośni) jako etap przejściowy, a potem 1985 i 1962 r.

## `data/climate/`
Tworzy je `tools/build_climate.py`. `regions.json`: jeden wpis na region, w kolejności `data/world/regions.json`. Tablice mają 12 miesięcy od stycznia. Wartości regionu to połowa średniej z obszaru i połowa z okolicy głównego miasta, norma 1991–2020.

| Pole | Znaczenie | Pochodzenie |
|---|---|---|
| `t`, `ts` | średnia temperatura i odchylenie rok do roku, °C | NASA POWER |
| `p`, `ps` | opad w mm na dzień i jego względna zmienność | NASA POWER |
| `w`, `ws`, `s`, `ss` | wiatr na 50 m (m/s) i promieniowanie słoneczne (MJ/m² na dobę) ze zmiennością | NASA POWER |
| `warm` | ile razy szybciej niż świat ociepla się region | trend 1981–2025 |
| `elev` | średnia wysokość, m | ETOPO |
| `low` | udział lądu poniżej 10 m | **szacunek** z rastra wysokości |
| `river` | znaczenie dużych rzek, 0–1 | **szacunek** z Natural Earth 50m |
| `quake`, `quake_max` | wstrząsy M ≥ 6 rocznie i największa możliwa siła | USGS; tło w regionach bez zapisów to **szacunek** |
| `storm`, `storm_kt`, `storm_season` | przejścia cyklonu rocznie, typowa nadwyżka wiatru ponad 64 węzły, rozkład w roku | HURDAT2, JMA |
| `storm_est` | `true`: cyklony regionu policzone wzorem z szerokości, morza i wybrzeża (Ocean Indyjski, Australia) | **szacunek** |

Ryzyka powodzi, pożaru i suszy nie ma w pliku, bo wynika z modelu: `ni-climate` liczy na starcie 120 lat pogody i z nich bierze normy gleby, rzek i progi. `patterns.json`: 48 wspólnych wzorców temperatury i opadu (EOF, wartości ×100), pamięć miesięczna każdego z nich i pamięć reszty lokalnej. Wzorce wyjaśniają 79% zmienności temperatury i 60% opadu.

## `data/society/`

### `faith.json`
Skład wyznaniowy ludności. `faiths.<id>`: rodzina wyznania (`christian`, `muslim`, `hindu`, `buddhist`, `jewish`, `folk`, `other`, `none`), `hierarchy` (jak scentralizowane, 0–1) i `zeal` (jak mocno wspólnota reaguje na sprawy obyczajowe) — **szacunki**. `laws.<zakaz>`: które wyznania trafia dana ustawa z `data/politics/matters.json` i jak mocno (`all` obejmuje wszystkie wierzące); `religion_school.main` dotyczy wyznania większościowego. `countries.<ISO>`: `share` (udziały, normalizowane w kodzie), `practice` (udział regularnie praktykujących), `tension` (napięcia międzywyznaniowe 0–1) i `past` (`none` oraz `practice` w roku `past_year`); stan na rok `year`. `regions.<id>`: nadpisanie składu, praktyki i napięć regionu. Brakujące regiony dziedziczą po państwie, brakujące państwa — po czterech najbliższych sąsiadach (wtedy w stanie gry `estimated: true`).
Pochodzenie: wszystkie liczby to **szacunki autorskie z wiedzy ogólnej**, spisane bez sięgania do spisów powszechnych i badań religijności — przed wydaniem trzeba je porównać ze źródłami (spisy, Pew, WVS/EVS, ARDA). Dla startów historycznych kod interpoluje między `past_year` a `year`.

### `plagues.json`
`templates.<id>`: `code` (przedrostek nazwy roboczej), `weight` (jak często wybierany), `r0`, `hidden` (udział zakażeń bezobjawowych), `latent` i `sick` (dni), `season` (siła sezonowości), `memory` (miesiące odporności), `mutation`, `lethal` (śmiertelność w 17 przedziałach wieku), `tropic`, `farm`, `lab` (jak chętnie powstaje w tropikach, przy hodowli i w laboratorium). `years_between`: ile lat średnio dzieli nowe choroby (model skaluje do tego sumę ryzyka świata). `active`: choroby trwające na starcie. Parametry chorób to **szacunki autorskie z wiedzy ogólnej** (rzędy wielkości dla grypy, koronawirusów, gorączek krwotocznych, zakażeń opornymi bakteriami i wirusów odzwierzęcych układu nerwowego), dobrane tak, by symulacja dawała sensowne przebiegi; nie są przepisane z żadnej publikacji.
Nakładki: `data/scenarios/2022/society/plagues.json` (COVID-19 w fazie po szczepionkach, z poziomem wyszczepienia i obostrzeniami państw) i `data/scenarios/2014/society/plagues.json` (gorączka krwotoczna w Gwinei). Liczby zakażonych, odporności i wyszczepienia w nakładkach to **szacunki autorskie z pamięci**, nieporównane ze statystykami WHO ani OWID.

### `generations.json`
`kinds.<rodzaj>`: jak doświadczenie z młodości przesuwa poglądy (`views`, cztery osie), `trust`, `protest` i `practice` — **szacunki**. `past.<ISO>`: lista `{from, to, kind, weight, pl, en, about?}`, czyli co przeżywało państwo w danych latach; `about` to ISO państwa związanego z doświadczeniem (okupant, najeźdźca, sojusznik). Kod przypisuje doświadczenie rocznikom, które miały wtedy 15–25 lat, i pomija wpisy po roku startu. Dobór i wagi wydarzeń XX i XXI wieku to **szacunki autorskie z wiedzy ogólnej o historii powszechnej**; daty bywają zaokrąglone do pełnych lat.

## `data/nations/orgs.json`

Jeden plik na wszystkie starty; stan na dany rok wynika z dat. Sekcje z kluczem roku biorą wpis najbliższy rokowi startu.

| Klucz | Zawartość | Pochodzenie |
|---|---|---|
| `permanent`, `groups`, `seats` | stali członkowie Rady, grupy regionalne ONZ i liczba miejsc obsadzanych w lata parzyste i nieparzyste | Karta NZ i praktyka wyborcza |
| `bodies.<id>.members`, `left` | data przystąpienia i wystąpienia: `un`, `fund` (MFW i Bank Światowy), `trade` (WTO), `atom` (układ o nierozprzestrzenianiu), `court` (Statut rzymski; `accepts` to państwa, które uznały jurysdykcję bez ratyfikacji) | listy członków organizacji; dla członków założycieli wpisana jest data powstania organizacji, a nie dokładna data przystąpienia |
| `council` | niestali członkowie według roku końca kadencji, także wybrani w czerwcu 2026 na lata 2027–2028 | wyniki wyborów |
| `regimes`, `missions` | sankcje Rady i misje pokojowe na starcie | rezolucje; liczebność misji zaokrąglona, wkład państw podzielony równo (**szacunek**) |
| `cases`, `atom` | sprawy Trybunału i podejrzenia wobec programów atomowych | daty publiczne; siła dowodów i podejrzeń 0–1 to **szacunek**. Akt oskarżenia obciąża fikcyjnego przywódcę państwa z gry |

## `data/tech/`

Wszystkie liczby w tym katalogu poza datami historycznymi to **szacunki autorskie** dobrane tak, by obraz świata był wiarygodny. Nie ma jednego źródła, które mierzyłoby poziom techniki państw w latach.

- `levels.json` — opóźnienie wobec światowej czołówki w latach, stan na 2027: `gap` dla 28 państw i 16 dziedzin (kolejność w `fields`). `past` to dodatkowe opóźnienie w dawnych latach (ujemne: państwo było wtedy bliżej czołówki), między latami liczone liniowo. Pozostałe państwa liczy `crates/ni-tech/src/start.rs` z danych Banku Światowego: PKB na głowę PPP, wykształcenie średnie i wyższe, sprawność rządu, jakość regulacji, nakłady na badania, wydatki wojskowe, specjalizacja branż, udział atomu w prądzie.
- `breakthroughs.json` — 76 przełomów od radaru (1935) do górnictwa planetoid. `year` i `holders` to rok pierwszego opanowania (historyczne do 2026; późniejsze są przewidywaniem autora), `first` państwo pierwsze, `needs` progi roku rozwoju, `after` wymagane wcześniejsze przełomy, `cost` w mld USD z 2027 r. (szacunek; m.in. Projekt Manhattan i program księżycowy przeliczone na dzisiejsze ceny), `months` najkrótszy czas, `risk` ryzyko nieudanej próby bez zapasu wiedzy, `prestige` sława. `kind`: `civil` rozpowszechnia się i bywa odkrywany sam po `lag` latach zapasu, `arms` i `effort` wymagają programu, ale z czasem tanieją do powszechności, `guarded` nigdy nie przychodzi sam.
- `megaprojects.json` — 18 budów, pola jak wyżej; `boost` to skok poziomu dziedziny w latach.
- `races.json` — 12 wyścigów i ich etapy (przełomy); `opens` rok, od którego wyścig jest widoczny.
- `industries.json` — dla każdej branży: `mix` z których dziedzin korzysta, `research` jaką część produkcji wydaje na badania, `gain` o ile rośnie wydajność na rok przewagi nad zwykłym postępem.

## `data/military/`

- `terrain.json` buduje `crates/ni-military/tools/build_terrain.py` (`tools/bin/venv/bin/python`, 21 s) z rastrów klienta: regionów, wysokości, wody i biomów. `regions[{id, hills, forest, town, river, low}]` w skali 0–1 i `borders[[a, b, km, rzeka, wzniesienia]]` dla 1359 wspólnych granic. Zabudowa pochodzi z gęstości zaludnienia, mokradła z nizin i wody. To szacunek: lasy na stepie bywają zawyżone (np. RUS-BEL), a długość granicy liczona jest z rastra.
- `arms.json`: `gear[]` – klasy sprzętu z ceną jednostkową (mln USD), towarem w gospodarce, udziałem w zakupach, miesięcznym zużyciem i siłą ognia; `arms[]` – etat brygady według rodzaju wojsk. Ceny, udziały i etaty to szacunki na podstawie typowych brygad, dobrane do wyniku symulacji.
- `orders.json`: `mixes` – skład wojsk według szkoły organizacji; `countries` – część lądowa, opóźnienie generacji sprzętu wobec poziomu technologii `land` w latach, liczba czołgów, bwp, dział, wyrzutni i zestawów plot. w linii oraz w magazynach. Liczby zaokrąglone, z pamięci publicznych zestawień, więc traktuj je jako szacunek na początek 2027 roku; używane są tylko przy starcie nie dalej niż 8 lat od `year`. Państwa spoza listy dostają siły z liczebności, wydatków i zamożności. `occupations` – początek, aneksja, opór i współpraca w regionach okupowanych na starcie; opór i współpraca to szacunek.
- `air.json`, `navy.json`, `strategic.json` mają wartości dla pięciu startów (`starts`: 2000, 2008, 2014, 2022, 2027); każda lista liczb idzie w tej kolejności. To zaokrąglone szacunki autorskie z pamięci publicznych zestawień (IISS Military Balance, FlightGlobal, SIPRI, FAS), bez pobierania plików; przed wydaniem warto je porównać ze źródłami.
  - `air.json`: `roles[]` – cena (mln USD), zasięg (km), siła w powietrzu i przeciw celom naziemnym, zużycie i podatność na straty; `countries.<ISO>` – `planes` według rodzaju, `skill` (wyszkolenie), `lag` (o ile lat maszyny są starsze od technologii `air`). Państwa spoza listy dostają siły z budżetu.
  - `navy.json`: `ships[]` – cena, siła na wodzie i pod wodą, zdolność przerzutu (żołnierzy na okręt), miesiące budowy; `countries.<ISO>` z `ports` (udział floty w regionie); `straits[]` – para akwenów `edge`, państwa z kluczem `keys`, `warships` to lata startu, w których cieśnina jest zamknięta dla obcych okrętów wojennych.
  - `strategic.json`: `stores[]` – cena, zasięg, siła i trudność zestrzelenia pocisków, `year` rok dojrzałości technologii; `targets[]` – ile ofiar cywilnych (`civil`) i oburzenia (`odium`) niesie rodzaj celu; `countries` – zapasy; `nuclear` – podział głowic na nośniki, okręty na patrolu, doktryna, przyrost głowic rocznie; `programs` – zaawansowanie niejawnych programów jądrowych (0–1).

Amunicja liczona jest w miesiącach walki brygady, jeden kosztuje 15 mln USD (szacunek). Straty dzielą się na 30% poległych, 45% rannych wracających do służby i 25% trwale utraconych lub wziętych do niewoli (szacunek).

## `client/map/`
- `regions.png`: raster indeksów regionów, RGB = indeks+1 w 24 bitach (0 = woda), odwzorowanie Millera, bez wygładzania; `regions_europe.png`: to samo dla wycinka Europy w wyższej rozdzielczości.
- `height.png` (16 bit), `height_europe.png`: rzeźba z ETOPO 2022; `water.png`: rzeki i jeziora.
- `map.json`: wymiary, zakres, wzór odwzorowania, środki etykiet państw i regionów w pikselach, wielokąty granic uproszczone do linii (`borders_country`, `borders_region`), miasta, linie dróg i kolei uproszczone do rysowania.
Maks. wymiar tekstury 8192.
