"""Parametry polityk państwa -> data/policies.json.
id | pl | en | dziedzina | jednostka (rate=ułamek, gdp=ułamek PKB, level=0..1, bool, years, wage=krotność mediany) | min | max | domyślna | osie przy wzroście: econ,social,auth,foreign | podstawa (law=ustawa, decree=rozporządzenie)
Osie: econ + = prawica gospodarcza, social + = tradycja, auth + = porządek/państwo silne, foreign + = suwerenizm.
"""
import json, pathlib
D = pathlib.Path(__file__).resolve().parent.parent / "data"
P = """
income_tax_low|podatek dochodowy: niskie dochody|income tax: low incomes|tax|rate|0|0.6|0.12|0.1,0,0,0|law
income_tax_mid|podatek dochodowy: średnie dochody|income tax: middle incomes|tax|rate|0|0.7|0.2|-0.2,0,0,0|law
income_tax_high|podatek dochodowy: wysokie dochody|income tax: high incomes|tax|rate|0|0.9|0.32|-0.8,0,0,0|law
social_contributions|składki społeczne|social contributions|tax|rate|0|0.5|0.22|-0.3,0,0,0|law
corporate_tax|podatek od firm|corporate tax|tax|rate|0|0.6|0.2|-0.6,0,0,0|law
vat|VAT|VAT|tax|rate|0|0.35|0.18|0.2,0,0,0|law
vat_food|VAT na żywność|VAT on food|tax|rate|0|0.3|0.06|0.3,0,0,0|law
excise_fuel|akcyza na paliwa|fuel excise|tax|rate|0|1.5|0.35|-0.1,-0.2,0,0|law
excise_alcohol_tobacco|akcyza na alkohol i tytoń|alcohol and tobacco excise|tax|rate|0|3|0.6|-0.1,0.1,0.2,0|law
property_tax|podatek od nieruchomości|property tax|tax|rate|0|0.05|0.006|-0.6,0,0,0|law
wealth_tax|podatek majątkowy|wealth tax|tax|rate|0|0.05|0|-1,0,0,0|law
capital_gains_tax|podatek od zysków kapitałowych|capital gains tax|tax|rate|0|0.6|0.18|-0.6,0,0,0|law
bank_levy|podatek bankowy|bank levy|tax|rate|0|0.02|0.002|-0.5,0,0,0|law
resource_royalty|opłata od wydobycia|resource royalty|tax|rate|0|0.9|0.15|-0.4,0,0,0.2|law
carbon_tax|podatek węglowy|carbon tax|tax|rate|0|3|0.1|-0.3,-0.5,0,-0.3|law
windfall_tax|podatek od nadmiarowych zysków|windfall tax|tax|rate|0|0.9|0|-0.8,0,0.1,0|law
audit_large|kontrole skarbowe dużych firm|tax audits of large companies|tax|level|0|1|0.35|-0.5,0,0.3,0|decree
audit_small|kontrole skarbowe małych firm|tax audits of small businesses|tax|level|0|1|0.3|-0.2,0,0.4,0|decree
tariff_general|cło ogólne|general tariff|trade|rate|0|1|0.04|-0.3,0,0,0.8|law
export_controls|kontrola eksportu technologii|technology export controls|trade|level|0|1|0.2|-0.1,0,0.3,0.5|decree
capital_controls|kontrola przepływu kapitału|capital controls|trade|level|0|1|0.1|-0.6,0,0.4,0.6|law
foreign_ownership|dostęp obcego kapitału|foreign ownership openness|trade|level|0|1|0.75|0.5,-0.1,-0.1,-0.8|law
pension_level|poziom emerytur|pension level|welfare|wage|0|1|0.45|-0.4,0.1,0,0|law
retirement_age|wiek emerytalny|retirement age|welfare|years|50|75|65|0.5,0,0,0|law
unemployment_benefit|zasiłek dla bezrobotnych|unemployment benefit|welfare|wage|0|1|0.3|-0.6,0,0,0|law
child_benefit|świadczenia na dzieci|child benefit|welfare|wage|0|0.6|0.07|-0.4,0.3,0,0|law
social_assistance|pomoc społeczna|social assistance|welfare|wage|0|0.6|0.12|-0.7,0,0,0|law
minimum_wage|płaca minimalna|minimum wage|labor|wage|0|0.9|0.45|-0.6,0,0,0|law
labor_protection|ochrona pracowników|labour protection|labor|level|0|1|0.5|-0.7,0,0,0|law
union_rights|prawa związków zawodowych|trade union rights|labor|level|0|1|0.55|-0.6,-0.1,-0.4,0|law
working_week|tydzień pracy|working week|labor|years|28|60|40|0.6,0,0.1,0|law
public_wages|płace w sektorze publicznym|public sector pay|labor|wage|0.4|2|1|-0.3,0,0,0|decree
spend_education|wydatki na edukację|education spending|spending|gdp|0|0.15|0.045|-0.3,-0.2,0,0|law
spend_health|wydatki na zdrowie|health spending|spending|gdp|0|0.18|0.055|-0.4,0,0,0|law
spend_infrastructure|wydatki na infrastrukturę|infrastructure spending|spending|gdp|0|0.12|0.02|-0.1,0,0,0|law
spend_research|wydatki na naukę|public research spending|spending|gdp|0|0.05|0.007|0,-0.2,0,0|law
spend_military|wydatki na wojsko|military spending|spending|gdp|0|0.45|0.02|0.1,0.2,0.4,0.3|law
spend_police|wydatki na policję i sądy|police and courts spending|spending|gdp|0|0.08|0.017|0.1,0.2,0.5,0|law
spend_intelligence|wydatki na służby specjalne|intelligence spending|spending|gdp|0|0.03|0.0015|0,0.1,0.5,0.2|decree
spend_administration|wydatki na administrację|administration spending|spending|gdp|0|0.12|0.03|-0.2,0,0.1,0|law
spend_culture|wydatki na kulturę|culture spending|spending|gdp|0|0.03|0.006|-0.2,-0.2,0,0|law
spend_housing|budownictwo społeczne|social housing|spending|gdp|0|0.05|0.004|-0.7,0,0,0|law
spend_foreign_aid|pomoc zagraniczna|foreign aid|spending|gdp|0|0.03|0.002|-0.2,-0.3,-0.1,-0.8|decree
subsidy_farming|dopłaty dla rolnictwa|farm subsidies|industry|gdp|0|0.05|0.005|-0.3,0.3,0,0.2|law
subsidy_energy|dopłaty do energii|energy subsidies|industry|gdp|0|0.12|0.004|-0.5,0,0,0|law
subsidy_industry|wsparcie przemysłu|industrial support|industry|gdp|0|0.05|0.004|-0.3,0,0.1,0.4|law
subsidy_hightech|wsparcie nowych technologii|high-tech support|industry|gdp|0|0.04|0.002|-0.1,-0.2,0,0|law
subsidy_renewables|wsparcie odnawialnych źródeł|renewables support|industry|gdp|0|0.03|0.002|-0.3,-0.5,0,-0.2|law
business_regulation|regulacje gospodarcze|business regulation|industry|level|0|1|0.45|-0.7,0,0.2,0|law
environment_regulation|normy środowiskowe|environmental standards|industry|level|0|1|0.45|-0.4,-0.5,0,-0.2|law
antitrust|ochrona konkurencji|antitrust enforcement|industry|level|0|1|0.45|-0.4,0,0,0|law
nuclear_power|zgoda na energetykę jądrową|nuclear power allowed|industry|bool|0|1|1|0.1,0.1,0,0|law
crypto_policy|swoboda kryptowalut|cryptocurrency freedom|finance|level|0|1|0.6|0.6,-0.1,-0.5,0|law
bank_capital|wymogi kapitałowe banków|bank capital requirements|finance|rate|0|0.3|0.105|-0.4,0,0,0|law
cb_independence|niezależność banku centralnego|central bank independence|finance|level|0|1|0.8|0.4,-0.1,-0.4,0|law
inflation_target|cel inflacyjny|inflation target|finance|rate|0|0.2|0.025|-0.2,0,0,0|decree
deposit_guarantee|gwarancje depozytów|deposit guarantee|finance|level|0|1|0.8|-0.2,0,0,0|law
fx_intervention|obrona kursu waluty|currency defence|finance|level|0|1|0.15|-0.2,0,0.1,0.4|decree
press_freedom|wolność prasy|press freedom|rights|level|0|1|0.7|0,-0.3,-1,0|law
state_media|kontrola mediów publicznych|state media control|rights|level|0|1|0.3|-0.1,0.2,0.8,0.2|law
propaganda|propaganda rządowa|government propaganda|rights|level|0|1|0.15|0,0.1,0.8,0.3|decree
assembly_rights|wolność zgromadzeń|freedom of assembly|rights|level|0|1|0.75|0,-0.2,-1,0|law
surveillance|inwigilacja obywateli|citizen surveillance|rights|level|0|1|0.25|0,0.2,1,0.1|law
judicial_independence|niezależność sądów|judicial independence|rights|level|0|1|0.7|0,-0.1,-0.9,-0.2|law
internet_control|kontrola internetu|internet control|rights|level|0|1|0.15|-0.1,0.2,1,0.3|law
gun_rights|dostęp do broni|gun rights|rights|level|0|1|0.2|0.3,0.5,-0.2,0.1|law
abortion_access|dostęp do aborcji|abortion access|society|level|0|1|0.7|0,-1,-0.2,0|law
same_sex_rights|prawa par jednopłciowych|same-sex couples' rights|society|level|0|1|0.6|0,-1,-0.2,0|law
gender_equality|programy równości płci|gender equality programmes|society|level|0|1|0.5|-0.2,-0.7,0,0|law
religion_state|rola religii w państwie|role of religion in the state|society|level|0|1|0.2|0,1,0.3,0.2|law
minority_rights|prawa mniejszości|minority rights|society|level|0|1|0.6|-0.1,-0.7,-0.3,-0.4|law
immigration|otwartość na imigrację|immigration openness|society|level|0|1|0.4|0.1,-0.6,-0.1,-1|law
integration_programs|integracja imigrantów|immigrant integration|society|level|0|1|0.4|-0.3,-0.4,0,-0.4|decree
drug_policy|surowość wobec narkotyków|drug policy severity|society|level|0|1|0.6|0,0.6,0.6,0|law
cannabis_legal|legalna marihuana|legal cannabis|society|bool|0|1|0|0.1,-0.7,-0.4,0|law
alcohol_control|ograniczenia alkoholu|alcohol restrictions|society|level|0|1|0.25|0,0.4,0.4,0|law
education_compulsory|obowiązek szkolny do wieku|compulsory schooling until age|education|years|10|19|17|-0.2,-0.1,0.1,0|law
tuition_fees|czesne na studiach|university tuition fees|education|level|0|1|0.2|0.6,0,0,0|law
engineering_focus|nacisk na kierunki techniczne|focus on engineering studies|education|level|0|1|0.3|0.1,0,0,0|decree
vocational_focus|szkolnictwo zawodowe|vocational schooling|education|level|0|1|0.4|0,0,0,0|decree
private_healthcare|udział prywatnej medycyny|private healthcare share|health|level|0|1|0.3|0.7,0,0,0|law
public_health|profilaktyka i szczepienia|prevention and vaccination|health|level|0|1|0.5|-0.2,-0.2,0.2,0|decree
conscription|pobór do wojska|conscription|security|level|0|1|0.1|-0.1,0.4,0.7,0.4|law
police_powers|uprawnienia policji|police powers|security|level|0|1|0.4|0,0.3,0.9,0|law
sentencing|surowość kar|severity of sentencing|security|level|0|1|0.45|0.1,0.5,0.7,0|law
anticorruption|walka z korupcją|anti-corruption enforcement|security|level|0|1|0.4|0,0,-0.1,0|law
organized_crime_focus|walka z przestępczością zorganizowaną|organised crime enforcement|security|level|0|1|0.45|0,0.2,0.4,0|decree
cyber_defense|cyberobrona|cyber defence|security|level|0|1|0.4|0,0,0.1,0.1|decree
border_control|kontrola granic|border control|security|level|0|1|0.45|0,0.3,0.5,0.7|decree
party_restrictions|ograniczenia dla partii|restrictions on parties|system|level|0|1|0.1|0,0.1,1,0|law
election_fairness|uczciwość wyborów|election fairness|system|level|0|1|0.8|0,-0.1,-1,-0.1|law
decentralization|decentralizacja|decentralisation|system|level|0|1|0.45|0.1,-0.1,-0.5,0|law
executive_power|władza wykonawcza|executive power|system|level|0|1|0.5|0,0.1,0.9,0.1|law
lobbying_transparency|jawność lobbingu|lobbying transparency|system|level|0|1|0.4|-0.3,0,-0.2,0|law
party_funding_limits|limity finansowania partii|party funding limits|system|level|0|1|0.5|-0.4,0,0,0|law
""".strip().splitlines()
out = []
for l in P:
    i, pl, en, dom, unit, lo, hi, df, ax, basis = l.split("|")
    lo, hi, df = map(float, (lo, hi, df)); ax = [float(x) for x in ax.split(",")]; assert lo <= df <= hi and len(ax) == 4, i
    out.append(dict(id=i, name_pl=pl, name_en=en, domain=dom, unit=unit, min=lo, max=hi, default=df, axes=ax, basis=basis))
assert len({p["id"] for p in out}) == len(out)
(D / "policies.json").write_text(json.dumps(out, ensure_ascii=False, indent=0)); print(len(out), "parametrów")
