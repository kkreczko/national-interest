# Źródła danych świata

Surowe pliki leżą w `data/raw/` (poza repozytorium). Wskaźniki Banku Światowego pobiera `tools/fetch_wb.py`, a ich szeregi od 1995 r. dla startów historycznych `tools/fetch_series.py` (do `wb_series/`); dane MFW, Eurostatu, FAO i EBC `tools/fetch_extra.py`; pliki Natural Earth, OWID, WRI i ETOPO trzeba pobrać z adresów w tabeli do `ne/`, `energy/` i `relief/`. Przetwarzają je kolejno `tools/build_countries.py`, `tools/build_regions.py`, `tools/build_network.py`, `tools/build_map.py`; wynik sprawdza `tools/validate_world.py`.

| Źródło | Adres | Licencja | Co bierzemy |
|---|---|---|---|
| World Bank, World Development Indicators i Worldwide Governance Indicators | https://data.worldbank.org | CC BY 4.0 | wskaźniki `ind`: demografia, praca, struktura gospodarki, handel, budżet, wojsko, oświata, zdrowie, rządzenie; połowy ryb; szeregi 1995–2024 i kursy walut (`PA.NUS.FCRF`) dla startów 2000–2022 |
| Międzynarodowy Fundusz Walutowy, World Economic Outlook (DataMapper) | https://www.imf.org/external/datamapper | dozwolone użycie z podaniem źródła (warunki MFW) | PKB, inflacja, bezrobocie, dług, dochody i wydatki państwa, prognozy na 2026 i 2027; historia dla startów 2000–2022 |
| Eurostat (`nama_10r_3gdp`, `demo_r_pjanaggr3`) | https://ec.europa.eu/eurostat | wolne użycie z podaniem źródła (decyzja Komisji 2011/833/UE) | PKB i ludność NUTS 3: podział państw Europy na regiony |
| Europejski Bank Centralny, kursy referencyjne z 23.12.2026 | https://www.ecb.europa.eu/stats/eurofxref | wolne użycie z podaniem źródła | kursy walut |
| Our World in Data, Energy | https://github.com/owid/energy-data | CC BY 4.0 (dane źródłowe: Ember, Energy Institute) | wydobycie paliw, produkcja prądu, miks |
| World Resources Institute, Global Power Plant Database 1.3 | https://datasets.wri.org | CC BY 4.0 | rozmieszczenie elektrowni w regionach (stan do 2021, dalej poprawki ręczne) |
| FAOSTAT | https://www.fao.org/faostat | CC BY 4.0 | uprawy, zwierzęta, drewno: udziały państw |
| Natural Earth 10m i 50m | https://www.naturalearthdata.com | domena publiczna | granice, jednostki administracyjne, miasta, drogi, koleje, porty, rzeki, jeziora, lodowce, tereny zabudowane |
| NASA, Blue Marble Next Generation (lipiec) | https://visibleearth.nasa.gov/collection/1484/blue-marble | domena publiczna | barwy lądu na mapie |
| NOAA NCEI, ETOPO 2022 (60 sekund) | https://www.ncei.noaa.gov/products/etopo-global-relief-model | domena publiczna, doi:10.25921/fd45-gt74 | rzeźba terenu |
| NASA POWER (MERRA-2, CERES SRB), miesięczne pola w zasobniku S3 `nasa-power` | https://power.larc.nasa.gov, https://registry.opendata.aws/nasa-power | CC BY 4.0 (plik licencji w zasobniku) | temperatura, opad, wiatr i nasłonecznienie: norma 1991–2020, zmienność i wzorce 1981–2025 |
| USGS, katalog trzęsień ziemi (FDSN) | https://earthquake.usgs.gov/fdsnws/event/1 | domena publiczna | wstrząsy M ≥ 5,5 z lat 1965–2024: częstość i największa siła w regionie |
| NOAA NCEI/WDS, Significant Earthquake Database | https://www.ngdc.noaa.gov/hazel, doi:10.7289/V5TD9V7K | domena publiczna | trzęsienia z co najmniej 10 ofiarami od 1965: tylko do sprawdzenia częstości w testach |
| NOAA NHC, HURDAT2 (Atlantyk, wschodni Pacyfik) | https://www.nhc.noaa.gov/data | domena publiczna | tory i siła huraganów |
| Japan Meteorological Agency, RSMC Tokyo best track | https://www.jma.go.jp/jma/jma-eng/jma-center/rsmc-hp-pub-eg/besttrack.html | Public Data License 1.0, dane przetworzone przez autora gry | tory i siła tajfunów |
| CRED/UNDRR, The human cost of disasters 2000–2019 | https://www.undrr.org/publication/human-cost-disasters-overview-last-20-years-2000-2019 | tylko fakty | liczby do porównania w testach: 7348 klęsk, 1,23 mln ofiar, 3254 powodzie, 2034 burze |

Klimat: `tools/bin/venv/bin/python -I tools/fetch_climate.py` pobiera ok. 323 MB do `data/raw/climate/`, `tools/bin/venv/bin/python -I tools/build_climate.py` tworzy `data/climate/*.json` (ok. 16 s). Oprócz bibliotek innych skryptów potrzebny jest `numcodecs`. Bazy IBTrACS nie używamy, bo serwer NCEI nie zezwala automatom na katalog `/data`; JTWC odrzuciło pobieranie.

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
- **Klimat i zagrożenia**: cyklony na Oceanie Indyjskim i koło Australii (`storm_est`), znaczenie rzek (`river`), udział nizin (`low`) i tło sejsmiczne regionów bez zapisanych wstrząsów są ze wzorów, a nie z katalogów. Skala strat w klęskach jest dobrana tak, by częstość i liczba ofiar w świecie gry były bliskie danym historycznym.

## Format mapy i pola dodatkowe

- `client/map/height*.png` ma 16 bitów rozłożonych na dwa kanały RGB: metry = R·256 + G − 12000. Godot 4.6 zmniejsza szare PNG 16-bitowe do 8 bitów, stąd ten zapis. Ląd co 2 m, dno co 50 m; każdy piksel lądu ma wysokość dodatnią.
- `water*.png`: R = rzeki, G = jeziora.
- Lewa krawędź mapy świata leży na 168,5° W (Cieśnina Beringa), żeby nie przecinać Rosji; długości mniejsze od tej wartości zawija się o 360°. Wzór jest w `map.json` (`projection`).
- Punkty w `map.json` są w pikselach `regions.png`; `europe.rect` to położenie wycinka Europy w tych pikselach. `coast` to dodatkowe linie brzegowe.
- Duże jeziora (m.in. Wielkie Jeziora, Bajkał, Ładoga) mają w rastrze regionów wartość 0.
- W `network.json` krawędzie mogą mieć `status` (`closed`, `offline`, `construction`, `restricted`, `reduced`, `disrupted`), `design` (przepustowość projektowa nieczynnego rurociągu) i `capacity_now` (Ormuz: przepustowość w grudniu 2026, gdy `capacity` to poziom normalny).
- `occupied_by` w `regions.json`: Krym, obwód doniecki i ługański. Zajęte części obwodów zaporoskiego i chersońskiego nie są wydzielone.
