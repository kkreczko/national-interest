# Źródła danych świata

Surowe pliki leżą w `data/raw/` (poza repozytorium). Wskaźniki Banku Światowego pobiera `tools/fetch_wb.py`, dane MFW, Eurostatu, FAO i EBC `tools/fetch_extra.py`; pliki Natural Earth, OWID, WRI i ETOPO trzeba pobrać z adresów w tabeli do `ne/`, `energy/` i `relief/`. Przetwarzają je kolejno `tools/build_countries.py`, `tools/build_regions.py`, `tools/build_network.py`, `tools/build_map.py`; wynik sprawdza `tools/validate_world.py`.

| Źródło | Adres | Licencja | Co bierzemy |
|---|---|---|---|
| World Bank, World Development Indicators i Worldwide Governance Indicators | https://data.worldbank.org | CC BY 4.0 | wskaźniki `ind`: demografia, praca, struktura gospodarki, handel, budżet, wojsko, oświata, zdrowie, rządzenie; połowy ryb |
| Międzynarodowy Fundusz Walutowy, World Economic Outlook (DataMapper) | https://www.imf.org/external/datamapper | dozwolone użycie z podaniem źródła (warunki MFW) | PKB, inflacja, bezrobocie, dług, dochody i wydatki państwa, prognozy na 2026 i 2027 |
| Eurostat (`nama_10r_3gdp`, `demo_r_pjanaggr3`) | https://ec.europa.eu/eurostat | wolne użycie z podaniem źródła (decyzja Komisji 2011/833/UE) | PKB i ludność NUTS 3: podział państw Europy na regiony |
| Europejski Bank Centralny, kursy referencyjne z 23.12.2026 | https://www.ecb.europa.eu/stats/eurofxref | wolne użycie z podaniem źródła | kursy walut |
| Our World in Data, Energy | https://github.com/owid/energy-data | CC BY 4.0 (dane źródłowe: Ember, Energy Institute) | wydobycie paliw, produkcja prądu, miks |
| World Resources Institute, Global Power Plant Database 1.3 | https://datasets.wri.org | CC BY 4.0 | rozmieszczenie elektrowni w regionach (stan do 2021, dalej poprawki ręczne) |
| FAOSTAT | https://www.fao.org/faostat | CC BY 4.0 | uprawy, zwierzęta, drewno: udziały państw |
| Natural Earth 10m i 50m | https://www.naturalearthdata.com | domena publiczna | granice, jednostki administracyjne, miasta, drogi, koleje, porty, rzeki, jeziora, lodowce, tereny zabudowane |
| NASA, Blue Marble Next Generation (lipiec) | https://visibleearth.nasa.gov/collection/1484/blue-marble | domena publiczna | barwy lądu na mapie |
| NOAA NCEI, ETOPO 2022 (60 sekund) | https://www.ncei.noaa.gov/products/etopo-global-relief-model | domena publiczna, doi:10.25921/fd45-gt74 | rzeźba terenu |

## Grafika i czcionki

| Źródło | Adres | Licencja | Co bierzemy |
|---|---|---|---|
| MakeHuman: siatka bazowa, kształty, włosy, ubrania, skóry | https://github.com/makehumancommunity/makehuman-assets, https://files.makehumancommunity.org | CC0 | modele ludzi do portretów; obraz końcowy rysują `tools/portraits/*` |
| flag-icons | https://github.com/lipis/flag-icons | MIT (`client/assets/flags/LICENSE.txt`) | flagi państw |
| Alegreya, Alegreya Sans | https://github.com/huertatipografica | SIL OFL 1.1 | czcionki |

Ikony, ramki, papier i medaliony powstają w `tools/ui_art.py`.

Stan sieci i organizacji pod koniec 2026 sprawdzony w doniesieniach prasowych (tylko fakty): Al Jazeera (wyjście ZEA z OPEC, 1.05.2026), Euronews i Cyprus Mail (Cypr poza Schengen), The Moscow Times (Przyjaźń, TurkStream), UKMTO przez Gulf News i Lloyd's List (Ormuz), DeepState (zasięg okupacji Ukrainy).

## Co jest szacunkiem

Pole `estimated` każdego państwa wymienia wskaźniki, które nie pochodzą wprost ze źródła. Ponadto:

- **Poziom na styczeń 2027.** PKB z MFW w walucie krajowej przeliczone po kursie z grudnia 2026 (waluty z kursem sztywnym: kurs oficjalny), ludność doszacowana prognozą przyrostu.
- **Podatki.** `tax_gdp` obejmuje składki społeczne (co najmniej 85% dochodów państwa), bo definicja Banku Światowego je pomija.
- **Tożsamość PKB.** Spożycie, inwestycje i handel przeskalowane tak, by sumowały się do 1.
- **Ręcznie dla państw bez sprawozdawczości** (Korea Północna, Kuba, Syria, Erytrea, Afganistan, Jemen, Somalia, Sudan Południowy, Wenezuela, mikropaństwa) i dla Tajwanu.
- **Regiony poza Eurostatem** (USA, Kanada, Rosja, Ukraina, Chiny, Indie, Brazylia, Japonia, Korea, Iran, Zatoka Perska i inne): ludność i PKB na osobę wpisane ręcznie według rzędu wielkości ze statystyk krajowych, skalowane do sumy państwa.
- **Specjalizacje branż, udziały w kopalinach, podział kopalin na regiony, szara strefa, narkotyki, broń, przestępczość i cyberofensywa**: szacunki autora na podstawie ogólnej znajomości raportów USGS, World Nuclear Association, UNODC, Global Organized Crime Index i Europolu, a nie import ich danych.
- **Elektrownie**: moc państwa wynika z produkcji i typowego wykorzystania, regiony z bazy WRI; nowe wiatraki i panele rozłożone według powierzchni i ludności.
- **Sieć**: przebieg granic i przejść z Natural Earth. Przepustowości dróg i kolei to model skalowany do krajowych przewozów, portów i rurociągów to rząd wielkości wpisany ręcznie.

## Format mapy i pola dodatkowe

- `client/map/height*.png` ma 16 bitów rozłożonych na dwa kanały RGB: metry = R·256 + G − 12000. Godot 4.6 zmniejsza szare PNG 16-bitowe do 8 bitów, stąd ten zapis. Ląd co 2 m, dno co 50 m; każdy piksel lądu ma wysokość dodatnią.
- `water*.png`: R = rzeki, G = jeziora.
- Lewa krawędź mapy świata leży na 168,5° W (Cieśnina Beringa), żeby nie przecinać Rosji; długości mniejsze od tej wartości zawija się o 360°. Wzór jest w `map.json` (`projection`).
- Punkty w `map.json` są w pikselach `regions.png`; `europe.rect` to położenie wycinka Europy w tych pikselach. `coast` to dodatkowe linie brzegowe.
- Duże jeziora (m.in. Wielkie Jeziora, Bajkał, Ładoga) mają w rastrze regionów wartość 0.
- W `network.json` krawędzie mogą mieć `status` (`closed`, `offline`, `construction`, `restricted`, `reduced`, `disrupted`), `design` (przepustowość projektowa nieczynnego rurociągu) i `capacity_now` (Ormuz: przepustowość w grudniu 2026, gdy `capacity` to poziom normalny).
- `occupied_by` w `regions.json`: Krym, obwód doniecki i ługański. Zajęte części obwodów zaporoskiego i chersońskiego nie są wydzielone.
