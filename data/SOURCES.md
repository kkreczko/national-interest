# World data sources

The raw files live in `data/raw/` (outside the repository). World Bank indicators are downloaded by `tools/fetch_wb.py`, and their series from 1995 for the historical starts by `tools/fetch_series.py` (into `wb_series/`); IMF, Eurostat, FAO and ECB data by `tools/fetch_extra.py`; the Natural Earth, OWID, WRI and ETOPO files have to be downloaded from the addresses in the table into `ne/`, `energy/` and `relief/`. They are processed in turn by `tools/build_countries.py`, `tools/build_regions.py`, `tools/build_network.py`, `tools/build_map.py`; the result is checked by `tools/validate_world.py`.

| Source | Address | Licence | What we take |
|---|---|---|---|
| World Bank, World Development Indicators and Worldwide Governance Indicators | https://data.worldbank.org | CC BY 4.0 | `ind` indicators: demography, labour, structure of the economy, trade, budget, armed forces, education, health, governance; fish catches; 1995–2024 series and exchange rates (`PA.NUS.FCRF`) for the 2000–2022 starts |
| International Monetary Fund, World Economic Outlook (DataMapper) | https://www.imf.org/external/datamapper | use permitted with attribution (IMF terms) | GDP, inflation, unemployment, debt, government revenue and spending, forecasts for 2026 and 2027; history for the 2000–2022 starts |
| Eurostat (`nama_10r_3gdp`, `demo_r_pjanaggr3`) | https://ec.europa.eu/eurostat | free use with attribution (Commission Decision 2011/833/EU) | NUTS 3 GDP and population: the split of European states into regions |
| European Central Bank, reference rates of 23.12.2026 | https://www.ecb.europa.eu/stats/eurofxref | free use with attribution | exchange rates |
| Our World in Data, Energy | https://github.com/owid/energy-data | CC BY 4.0 (source data: Ember, Energy Institute) | fuel extraction, electricity generation, mix |
| World Bank, World Development Indicators, series on health (SH.*, SN.ITK.DEFC.ZS, EN.ATM.PM25.MC.M3; source data: WHO, UNICEF, UN IGME, UNAIDS, FAO, IDF) | https://data.worldbank.org | CC BY 4.0 | `data/society/health.json`: shares of deaths by class, suicide, under-five mortality, smoking, alcohol, air, diabetes, vaccination, HIV, tuberculosis, malaria, undernourishment, staff, water, out-of-pocket payments |
| Our World in Data, daily per capita caloric supply and life expectancy (source data: FAO, UN WPP) | https://ourworldindata.org | CC BY 4.0 | `kcal` in `data/society/health.json`; the record of life expectancy used to check the model |
| World Resources Institute, Global Power Plant Database 1.3 | https://datasets.wri.org | CC BY 4.0 | location of power plants in regions (state until 2021, manual corrections after that) |
| World Bank, financial sector indicators `CM.MKT.*` (World Federation of Exchanges) | https://data.worldbank.org | CC BY 4.0 | number of listed companies, turnover, size of the market against GDP, yearly change of the index, 1975–2025: `data/economy/exchanges.json` and the benchmarks of the stock market |
| Robert Shiller, *Irrational Exuberance* data, in the edition of the Frictionless Data project | https://github.com/datasets/s-and-p-500 | ODC-PDDL 1.0 | monthly prices, dividends, earnings, consumer prices and bond yields of the United States since 1871: benchmarks of the stock market only, nothing of it is in the game files |
| Taiwan, Ministry of the Interior, Demographic Quarterly, autumn 2026 | https://www.ris.gov.tw/documents/data/5/2/DemographicQuarterly_Autumn2026.pdf | Open Government Data License 1.0 | population of counties at the end of July 2026 |
| Taiwan, DGBAS, 2021 Industry and Service Census, establishments by county | https://data.gov.tw/en/datasets/10905 | Open Government Data License 1.0 | production value by county and sector, from which the GDP shares of regions and their specialisations are made |
| Taiwan Stock Exchange, fact books 2008, 2014, 2015, 2022, 2023 and 2026 | https://www.twse.com.tw/downloads/zh/about/company/factbook/2026/0.0101.html | facts only | listed companies, capitalisation, turnover, shareholding by type of investor |
| TSMC, list of fabs | https://www.tsmc.com/english/aboutTSMC/TSMC_Fabs | facts only | location of leading foundries (the firm in the game is fictional) |
| TrendForce, foundry market press releases | https://www.trendforce.com/presscenter/news/20260312-12965.html | facts only | share of the leading foundry |
| FAOSTAT | https://www.fao.org/faostat | CC BY 4.0 | crops, livestock, timber: shares of states |
| Natural Earth 10m and 50m | https://www.naturalearthdata.com | public domain | borders, administrative units, cities, roads, railways, ports, rivers, lakes, glaciers, built-up areas |
| NASA, Blue Marble Next Generation (July) | https://visibleearth.nasa.gov/collection/1484/blue-marble | public domain | land colours on the map |
| NOAA NCEI, ETOPO 2022 (60 arc-seconds) | https://www.ncei.noaa.gov/products/etopo-global-relief-model | public domain, doi:10.25921/fd45-gt74 | relief |
| NASA POWER (MERRA-2, CERES SRB), monthly fields in the S3 bucket `nasa-power` | https://power.larc.nasa.gov, https://registry.opendata.aws/nasa-power | CC BY 4.0 (licence file in the bucket) | temperature, precipitation, wind and insolation: 1991–2020 normal, variability and 1981–2025 patterns |
| USGS, earthquake catalogue (FDSN) | https://earthquake.usgs.gov/fdsnws/event/1 | public domain | M ≥ 5.5 earthquakes of 1965–2024: frequency and largest magnitude in a region |
| NOAA NCEI/WDS, Significant Earthquake Database | https://www.ngdc.noaa.gov/hazel, doi:10.7289/V5TD9V7K | public domain | earthquakes with at least 10 deaths since 1965: only to check frequency in tests |
| NOAA NHC, HURDAT2 (Atlantic, eastern Pacific) | https://www.nhc.noaa.gov/data | public domain | hurricane tracks and strength |
| Japan Meteorological Agency, RSMC Tokyo best track | https://www.jma.go.jp/jma/jma-eng/jma-center/rsmc-hp-pub-eg/besttrack.html | Public Data License 1.0, data processed by the game's author | typhoon tracks and strength |
| CRED/UNDRR, The human cost of disasters 2000–2019 | https://www.undrr.org/publication/human-cost-disasters-overview-last-20-years-2000-2019 | facts only | numbers to compare against in tests: 7348 disasters, 1.23 million deaths, 3254 floods, 2034 storms |
| Uppsala Conflict Data Program: UCDP/PRIO Armed Conflict Dataset 26.1, Battle-Related Deaths 26.1, One-sided Violence 26.1, Conflict Termination 4-2024 | https://ucdp.uu.se/downloads | CC BY 4.0 | numbers to compare against and the hazard of a conflict coming back by the way it ended (`ends.rs`): begun, size, length, outcome, share with foreign troops, 1946–2025. No file of theirs is in the repository |
| UNHCR, Refugee Data Finder (population API) | https://api.unhcr.org/population/v1 | CC BY 4.0 | refugees and internally displaced by country of origin 1989–2025, set against the UCDP deaths: people displaced per death, share who go abroad, share still displaced 5 and 10 years after a war (`refuge.rs`) |
| Correlates of War: Militarized Interstate Disputes 5.0, Inter-State War Data 4.0 | https://correlatesofwar.org/data-sets | free for research with citation | numbers to compare against: deadly disputes between states a decade, how often the same pair clashes again, length and deaths of wars 1946–2014 |

Climate: `tools/bin/venv/bin/python -I tools/fetch_climate.py` downloads about 323 MB into `data/raw/climate/`, `tools/bin/venv/bin/python -I tools/build_climate.py` creates `data/climate/*.json` (about 16 s). Besides the libraries of the other scripts it needs `numcodecs`. We do not use the IBTrACS database, because the NCEI server does not allow automated clients into the `/data` directory; JTWC refused the download.

## Graphics and fonts

| Source | Address | Licence | What we take |
|---|---|---|---|
| MakeHuman: base mesh, shapes, hair, clothes, skins | https://github.com/makehumancommunity/makehuman-assets, https://files.makehumancommunity.org | CC0 | models of people for portraits; the final image is drawn by `tools/portraits/*` |
| flag-icons | https://github.com/lipis/flag-icons | MIT (`client/assets/flags/LICENSE.txt`) | state flags |
| Alegreya, Alegreya Sans | https://github.com/huertatipografica | SIL OFL 1.1 | fonts |

Icons, frames, paper and medallions are made by `tools/ui_art.py`.

The state of the network and of organisations at the end of 2026 was checked against press reports (facts only): Al Jazeera (the UAE leaving OPEC, 1.05.2026), Euronews and Cyprus Mail (Cyprus outside Schengen), The Moscow Times (Druzhba, TurkStream), UKMTO via Gulf News and Lloyd's List (Hormuz), DeepState (extent of the occupation of Ukraine).

## What is an estimate

The `estimated` field of every state lists the indicators that do not come straight from a source. In addition:

- **Level for January 2027.** IMF GDP in national currency converted at the December 2026 rate (currencies with a fixed rate: the official rate), population extended with a growth forecast.
- **Taxes.** `tax_gdp` includes social contributions (at least 85% of government revenue), because the World Bank definition leaves them out.
- **GDP identity.** Consumption, investment and trade are rescaled so that they add up to 1.
- **By hand for states without reporting** (North Korea, Cuba, Syria, Eritrea, Afghanistan, Yemen, Somalia, South Sudan, Venezuela, microstates) and for Taiwan.
- **Regions outside Eurostat** (USA, Canada, Russia, Ukraine, China, India, Brazil, Japan, Korea, Iran, the Persian Gulf and others): population and GDP per person entered by hand by order of magnitude from national statistics, scaled to the state's total.
- **Taiwan**: GDP of the six regions is national value added per sector split by the census production of counties, with agriculture, public services and imputed rents by population. The split of chip capacity (about 39% Hsinchu–Taoyuan, 40% the south, 18% the centre, 3% the north) is read from the list of plants and is an estimate, and so are port and rail capacities, the farmland split, the owners of homes and the shares of trading partners. The leading foundry's share of the industry (24% in 2000, 26% in 2008, 36% in 2014, 42% in 2022, 58% in 2027) is an estimate from its revenue against the output of the whole industry, as remembered. Seats are those of the Legislative Yuan after the elections of 1998, January 2008, 2012, 2020 and 2024, polls of 2026 are rounded, tax rates and laws are from memory. Dates of recognition by other states are from memory of public lists.
- **Industry specialisations, shares in minerals, the split of minerals between regions, the shadow economy, drugs, arms, crime and cyber offence**: the author's estimates based on general familiarity with the reports of USGS, the World Nuclear Association, UNODC, the Global Organized Crime Index and Europol, not an import of their data.
- **Power plants**: a state's capacity follows from generation and typical utilisation, regions from the WRI database; new wind turbines and panels are spread by area and population.
- **Network**: the course of borders and crossings from Natural Earth. Road and rail capacities are a model scaled to national freight, port and pipeline capacities are an order of magnitude entered by hand.
- **Armed movements, disputes between states, excluded groups (`data/conflict/`)**: written by hand from general knowledge of the literature (UCDP, EPR, ICOW, MID), as orders of magnitude; no file of those projects was used for this list. How each finished conflict ended (`end`) is also by hand. The coefficients of onset are fitted to this list, so they inherit its errors.
- **Climate and hazards**: cyclones in the Indian Ocean and around Australia (`storm_est`), the importance of rivers (`river`), the share of lowlands (`low`) and the seismic background of regions without recorded earthquakes come from formulas, not catalogues. The scale of disaster losses is chosen so that the frequency and death toll in the game world are close to historical data.
- **Committees of inquiry (`data/politics/inquiries.json`)**: the minority shares come from constitutions and rules of procedure as remembered (Germany art. 44, Portugal art. 178, Austria since 2015, Latvia art. 26, Slovenia art. 93, Brazil art. 58, Greece art. 68 since 2019, Lithuania by statute) and were not checked one by one; countries missing from the list are treated as needing a majority. `motion`, `quiet` and `months` are fitted. Target numbers: Z. Szabó, *Prerequisites of a parliamentary inquiry as a minority right* (Austrian parliament, 2023): Germany 47 inquiries 1949–2020, Portugal 48 in 1993–2019, Slovenia 35 in 1992–2022, Hungary 43 in 1994–2022, Lithuania 77 in 1998–2020, that is 0.7 to 3.5 a year, of which the author counts 74 to 82 per cent as successful in Germany, Portugal and Lithuania and 26 in Slovenia and Hungary; Bundestag Datenhandbuch 8.9: 22 in 1990–2025 (0.6 a year), median 19 months; Polish Sejm: 13 since 2003 (0.6 a year).

## Map format and additional fields

- `client/map/height*.png` has 16 bits spread over two RGB channels: metres = R·256 + G − 12000. Godot 4.6 reduces 16-bit grey PNGs to 8 bits, hence this encoding. Land every 2 m, sea floor every 50 m; every land pixel has a positive height.
- `water*.png`: R = rivers, G = lakes.
- The left edge of the world map lies at 168.5° W (the Bering Strait), so as not to cut through Russia; longitudes smaller than this are wrapped by 360°. The formula is in `map.json` (`projection`).
- Points in `map.json` are in `regions.png` pixels; `europe.rect` is the position of the European cut-out in those pixels. `coast` holds additional coastlines.
- Large lakes (among others the Great Lakes, Baikal, Ladoga) have the value 0 in the region raster.
- In `network.json` edges can have `status` (`closed`, `offline`, `construction`, `restricted`, `reduced`, `disrupted`), `design` (design capacity of an idle pipeline) and `capacity_now` (Hormuz: capacity in December 2026, when `capacity` is the normal level).
- `occupied_by` in `regions.json`: Crimea, the Donetsk and Luhansk oblasts. The occupied parts of the Zaporizhzhia and Kherson oblasts are not separated out.
