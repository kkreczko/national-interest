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

## `client/map/`
- `regions.png`: raster indeksów regionów, RGB = indeks+1 w 24 bitach (0 = woda), odwzorowanie Millera, bez wygładzania; `regions_europe.png`: to samo dla wycinka Europy w wyższej rozdzielczości.
- `height.png` (16 bit), `height_europe.png`: rzeźba z ETOPO 2022; `water.png`: rzeki i jeziora.
- `map.json`: wymiary, zakres, wzór odwzorowania, środki etykiet państw i regionów w pikselach, wielokąty granic uproszczone do linii (`borders_country`, `borders_region`), miasta, linie dróg i kolei uproszczone do rysowania.
Maks. wymiar tekstury 8192.
