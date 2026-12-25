YEARS = (2000, 2008, 2014, 2022)

EU = {2000: "AUT BEL DEU DNK ESP FIN FRA GBR GRC IRL ITA LUX NLD PRT SWE"}
EU[2008] = EU[2000] + " CYP CZE EST HUN LTU LVA MLT POL SVK SVN BGR ROU"
EU[2014] = EU[2008] + " HRV"
EU[2022] = EU[2014].replace("GBR ", "")
NATO = {2000: "BEL CAN DNK FRA DEU GRC ISL ITA LUX NLD NOR PRT ESP TUR GBR USA CZE HUN POL"}
NATO[2008] = NATO[2000] + " BGR EST LVA LTU ROU SVK SVN"
NATO[2014] = NATO[2008] + " ALB HRV"
NATO[2022] = NATO[2014] + " MNE MKD"
EURO = {2000: "AUT BEL FIN FRA DEU IRL ITA LUX NLD PRT ESP"}
EURO[2008] = EURO[2000] + " GRC SVN CYP MLT"
EURO[2014] = EURO[2008] + " SVK EST LVA"
EURO[2022] = EURO[2014] + " LTU"
SCHENGEN = {2000: "AUT BEL FRA DEU ITA LUX NLD PRT ESP GRC"}
SCHENGEN[2008] = SCHENGEN[2000] + " DNK FIN SWE NOR ISL CZE EST HUN LVA LTU MLT POL SVK SVN"
SCHENGEN[2014] = SCHENGEN[2022] = SCHENGEN[2008] + " CHE LIE"
OPEC = {2000: "DZA IDN IRN IRQ KWT LBY NGA QAT SAU ARE VEN"}
OPEC[2008] = OPEC[2000] + " AGO ECU"
OPEC[2014] = OPEC[2008].replace("IDN ", "")
OPEC[2022] = "DZA AGO COG GNQ GAB IRN IRQ KWT LBY NGA SAU ARE VEN"
SCO = {2000: "", 2008: "CHN KAZ KGZ RUS TJK UZB", 2014: "CHN KAZ KGZ RUS TJK UZB", 2022: "CHN KAZ KGZ RUS TJK UZB IND PAK"}
CSTO = {2000: "ARM BLR KAZ KGZ RUS TJK", 2008: "ARM BLR KAZ KGZ RUS TJK UZB", 2014: "ARM BLR KAZ KGZ RUS TJK", 2022: "ARM BLR KAZ KGZ RUS TJK"}
EAEU = {2000: "", 2008: "", 2014: "RUS BLR KAZ", 2022: "RUS BLR KAZ ARM KGZ"}
BRICS = {2000: "", 2008: "", 2014: "BRA RUS IND CHN ZAF", 2022: "BRA RUS IND CHN ZAF"}
FIXED = {"GCC": "ARE BHR KWT OMN QAT SAU", "G7": "CAN DEU FRA GBR ITA JPN USA", "EFTA": "CHE ISL LIE NOR", "G20": "ARG AUS BRA CAN CHN DEU FRA GBR IDN IND ITA JPN KOR MEX RUS SAU TUR USA ZAF"}

def members(year):
    out = {"EU": EU, "NATO": NATO, "EUROZONE": EURO, "SCHENGEN": SCHENGEN, "OPEC": OPEC, "SCO": SCO, "CSTO": CSTO, "EAEU": EAEU, "BRICS": BRICS}
    return {k: v[year].split() for k, v in out.items()} | {k: v.split() for k, v in FIXED.items()}

NUCLEAR = {2000: "USA RUS CHN FRA GBR IND PAK ISR", 2008: "USA RUS CHN FRA GBR IND PAK ISR PRK"}
NUCLEAR[2014] = NUCLEAR[2022] = NUCLEAR[2008]
WARHEADS = {
    2000: "USA 10500 .96,RUS 12000 .6,CHN 230 .75,FRA 470 .95,GBR 280 .94,ISR 70 .88,IND 12 .6,PAK 12 .6",
    2008: "USA 5200 .96,RUS 5200 .7,CHN 235 .8,FRA 300 .95,GBR 200 .94,ISR 80 .9,IND 65 .72,PAK 60 .68,PRK 3 .15",
    2014: "USA 4700 .96,RUS 4300 .76,CHN 250 .84,FRA 300 .96,GBR 225 .94,ISR 80 .91,IND 100 .77,PAK 110 .73,PRK 7 .3",
    2022: "USA 3700 .97,RUS 4450 .8,CHN 350 .88,FRA 290 .96,GBR 225 .93,ISR 90 .92,IND 160 .8,PAK 165 .76,PRK 20 .45",
}

OLD_MONEY = {
    "GRC": ((2000,), "GRD", "drachma grecka", "Greek drachma"), "SVN": ((2000,), "SIT", "tolar słoweński", "Slovenian tolar"),
    "CYP": ((2000,), "CYP", "funt cypryjski", "Cypriot pound"), "MLT": ((2000,), "MTL", "lira maltańska", "Maltese lira"),
    "SVK": ((2000, 2008), "SKK", "korona słowacka", "Slovak koruna"), "EST": ((2000, 2008), "EEK", "korona estońska", "Estonian kroon"),
    "LVA": ((2000, 2008), "LVL", "łat łotewski", "Latvian lats"), "LTU": ((2000, 2008, 2014), "LTL", "lit litewski", "Lithuanian litas"),
    "HRV": ((2000, 2008, 2014, 2022), "HRK", "kuna chorwacka", "Croatian kuna"), "BGR": ((2000, 2008, 2014, 2022), "BGN", "lew bułgarski", "Bulgarian lev"),
    "SLV": ((2000,), "SVC", "colón salwadorski", "Salvadoran colón"), "ECU": ((2000,), "ECS", "sucre ekwadorski", "Ecuadorian sucre"),
}
EUR_USD = {2000: 1.012, 2008: .707, 2014: .7535, 2022: .898}
RATES = {
    2000: "PRK 2.2,CUB 21,IRN 8200,ECU 25000,SRB 25,AFG 47,IRQ 1930,SYR 50,TWN 31.4,TKM 5.2,ERI 9.6,SOM 11000,SSD 2.6,SDN 2.57,ZWE 38,MMR 340,LBR 41,YEM 160,TUR .54,VEN .65,AGO 5.6,BLR .032,GHA .35,ROU 1.83,RUS 27,TJK 1.44,TLS 1,UZB 140,NGA 100,LBY .46,COD 4.5,LBN 1507.5,IDN 7100,MNG 1072,SRB 25",
    2008: "PRK 140,CUB 24,IRN 9300,SRB 53.7,IRQ 1217,SYR 50,TWN 32.4,TKM 2.85,ERI 15,SOM 25000,SSD 2.05,SDN 2.05,ZWE 30000,MMR 1250,YEM 199,VEN 2.15,LBN 1507.5,TJK 3.46,UZB 1290,ISL 62,LBY 1.22,TUR 1.17,MNG 1170,ZMB 3.8",
    2014: "PRK 8000,CUB 24,IRN 24800,SYR 143,TWN 29.8,TKM 2.85,ERI 15,SOM 1200,SSD 3.0,SDN 5.7,ZWE 1,MMR 985,YEM 215,VEN 6.3,LBN 1507.5,UKR 8.2,RUS 32.7,ARG 6.5,BLR .95,UZB 2200,IRQ 1166,LBY 1.24",
    2022: "PRK 6000,CUB 24,IRN 280000,SYR 2512,TWN 27.7,TKM 3.5,ERI 15,SOM 575,SSD 430,SDN 437,ZWE 110,MMR 1780,YEM 700,VEN 4.6,LBN 15000,UKR 27.3,RUS 74.3,ARG 103,BLR 2.55,TUR 13.3,AFG 104,UZB 10830,IRQ 1460,LBY 4.6,ETH 49.3,LKA 203,ZMB 16.7,SUR 21,LBR 145",
}
MONEY = {
    2000: {"policy_rate": "USA .055,AUT .03,BEL .03,FIN .03,FRA .03,DEU .03,IRL .03,ITA .03,LUX .03,NLD .03,PRT .03,ESP .03,GRC .0975,JPN .001,GBR .055,CHN .0325,IND .07,BRA .19,RUS .25,POL .165,CZE .0525,HUN .145,ROU .35,KOR .0475,TWN .045,MEX .17,CAN .0475,AUS .05,NZL .05,SWE .0325,NOR .055,DNK .033,CHE .02,TUR .38,ZAF .12,IDN .12,THA .015,ISR .11,CHL .05,COL .12,EGY .12,SAU .057,ARE .057,ISL .09"},
    2008: {"policy_rate": "USA .0425,AUT .04,BEL .04,FIN .04,FRA .04,DEU .04,IRL .04,ITA .04,LUX .04,NLD .04,PRT .04,ESP .04,GRC .04,SVN .04,CYP .04,MLT .04,JPN .005,GBR .055,CHN .0414,IND .0775,BRA .1125,RUS .06,POL .05,CZE .035,HUN .075,ROU .075,SVK .0425,KOR .05,TWN .034,MEX .075,CAN .0425,AUS .0675,NZL .0825,SWE .04,NOR .0525,DNK .0425,CHE .0275,TUR .1575,ZAF .11,IDN .08,THA .0325,ISR .0425,CHL .06,COL .095,EGY .0875,UKR .08,ISL .1375,SAU .04,ARE .035",
        "house_gap": "USA .25,ESP .35,IRL .45,GBR .25,GRC .15,ISL .3,LVA .45,EST .4,LTU .4,DNK .25,BGR .35,ROU .3,UKR .35,HUN .1,NLD .1,FRA .12,ITA .08,PRT .05,NZL .15,SVN .15,HRV .15,CYP .2",
        "hh_debt_gdp": "USA .98,ESP .82,IRL 1.08,GBR .92,DNK 1.3,NLD 1.1,ISL 1.1,PRT .87,CHE 1.08,AUS 1.07,NZL .9,CAN .8,SWE .68,NOR .8,KOR .7,JPN .6,DEU .62,FRA .5,ITA .38,GRC .5,LVA .42,EST .46,POL .23",
        "bank_capital": "USA .055,ESP .065,IRL .045,GBR .04,ISL .03,DEU .045,FRA .05,BEL .04,NLD .04,CHE .035,LVA .07,EST .07,LTU .07,GRC .07,ITA .07,DNK .05,PRT .06,UKR .08"},
    2014: {"policy_rate": "USA .001,AUT .0025,BEL .0025,FIN .0025,FRA .0025,DEU .0025,IRL .0025,ITA .0025,LUX .0025,NLD .0025,PRT .0025,ESP .0025,GRC .0025,SVN .0025,CYP .0025,MLT .0025,SVK .0025,EST .0025,LVA .0025,JPN .001,GBR .005,CHN .035,IND .0775,BRA .1,RUS .055,POL .025,CZE .0005,HUN .03,ROU .04,KOR .025,TWN .019,MEX .035,CAN .01,AUS .025,NZL .025,SWE .0075,NOR .015,DNK .002,CHE .0001,TUR .0775,ZAF .05,IDN .075,THA .0225,ISR .01,CHL .045,COL .0325,EGY .0825,UKR .065,ISL .06,SAU .02,ARE .01"},
    2022: {"policy_rate": "USA .001,AUT .0001,BEL .0001,FIN .0001,FRA .0001,DEU .0001,IRL .0001,ITA .0001,LUX .0001,NLD .0001,PRT .0001,ESP .0001,GRC .0001,SVN .0001,CYP .0001,MLT .0001,SVK .0001,EST .0001,LVA .0001,LTU .0001,JPN .0001,GBR .0025,CHN .022,IND .04,BRA .0925,RUS .085,POL .0175,CZE .0375,HUN .024,ROU .0175,KOR .01,TWN .011,MEX .055,CAN .0025,AUS .001,NZL .0075,SWE .0001,NOR .005,DNK .0001,CHE .0001,TUR .14,ZAF .0375,IDN .035,THA .005,ISR .001,CHL .04,COL .03,EGY .0825,UKR .09,ISL .02,ARG .38,NGA .115,PAK .0975,VNM .04,SAU .01,ARE .0015"},
    2027: {"policy_rate": "AUT .02,BEL .02,FIN .02,FRA .02,DEU .02,IRL .02,ITA .02,LUX .02,NLD .02,PRT .02,ESP .02,GRC .02,SVN .02,CYP .02,MLT .02,SVK .02,EST .02,LVA .02,LTU .02,HRV .02,BGR .02,USA .036,JPN .01,GBR .0375,CHN .014,IND .0525,BRA .14,RUS .15,POL .04,CZE .035,HUN .06,ROU .065,SWE .0175,NOR .04,DNK .016,CHE .001,TUR .33,CAN .0225,AUS .036,NZL .0225,KOR .025,MEX .07,IDN .0475,ZAF .0675,UKR .15,ISR .04,SAU .0425,ARE .0365,EGY .2,VNM .045,THA .0125,PHL .0475,MYS .0275,COL .0925,CHL .0475,TWN .02,NGA .27"},
}


def money(year):
    return {k: {x.split()[0]: float(x.split()[1]) for x in v.split(",")} for k, v in MONEY[year].items()}


NAMES = {
    "MKD": ((2000, 2008, 2014), "Macedonia", "Macedonia"), "SWZ": ((2000, 2008, 2014), "Suazi", "Swaziland"), "TUR": ((2000, 2008, 2014, 2022), "Turcja", "Turkey"),
    "CZE": ((2000, 2008, 2014), "Czechy", "Czech Republic"), "MMR": ((2000, 2008), "Birma", "Burma"), "SRB": ((2000,), "Serbia (Jugosławia)", "Serbia (Yugoslavia)"),
}

IND = """
gdp_musd AFG 3500 - - 14600
gdp_musd CUB 30500 60800 80700 -
gdp_musd PRK 12000 14500 19000 24000
gdp_musd SOM 1500 2600 - -
gdp_musd SSD 1500 13000 - -
gdp_musd SDN 11500 47000 - -
gdp_musd VAT 200 250 280 290
gdp_musd YEM - - - 21000
gdp_musd SYR 19000 50000 25000 15000
gdp_musd ERI - - - 2300
gdp_musd VEN - - 215000 -
gdp_pc_ppp AFG 900 1300 2000 2000
gdp_pc_ppp CUB 5500 8000 9000 9500
gdp_pc_ppp PRK 1100 1400 1700 1900
gdp_pc_ppp SOM 700 800 1100 1400
gdp_pc_ppp SSD 1200 2600 1900 1000
gdp_pc_ppp VAT 45000 58000 68000 80000
gdp_pc_ppp YEM 2700 4000 3400 1700
gdp_pc_ppp SYR 4800 7500 3600 3400
gdp_pc_ppp ERI - - - 1600
gdp_pc_ppp IRQ 6500 - - -
gdp_pc_ppp MCO 85000 130000 160000 210000
gdp_pc_ppp AND 33000 45000 - -
gdp_pc_ppp TWN 20400 34500 44000 60000
population VAT 800 800 850 900
population TWN 22.1e6 22.95e6 23.4e6 23.4e6
population SSD 6.1e6 8.7e6 10.6e6 10.6e6
inflation AFG .1 .12 .05 .1
inflation IRQ .05 .15 .02 .05
inflation KOS .1 .08 .01 .1
inflation SRB .55 .1 .03 .1
inflation SYR .02 .12 .25 .55
inflation PRK .08 .1 .1 .08
inflation CUB .02 .02 .01 .3
inflation SOM .1 .2 .02 .06
inflation SSD .08 .12 .02 .02
inflation YEM .08 .15 .1 .3
inflation ERI - - - .06
inflation MCO .02 .03 .01 .04
inflation VAT .02 .03 .01 .05
inflation ZWE .55 .6 .01 .6
inflation VEN .15 .27 .55 3.2
inflation SDN .12 .12 .38 3.0
growth SSD .02 .06 .01 -.01
growth SYR .025 .05 -.04 0
growth PRK .01 .01 .01 -.01
growth IRQ .06 .05 .06 .02
growth AFG .02 .08 .06 -.05
growth VEN .015 .07 .02 -.05
growth LBY .02 .055 -.02 .02
unemployment KOS .5 .45 .31 .22
unemployment IRQ .25 .17 .13 .16
unemployment SRB .125 .18 .21 .1
unemployment MKD .32 .35 .285 .155
unemployment BIH .32 .27 .275 .16
unemployment ZWE .1 .1 .06 .09
unemployment CUB .055 .017 .03 .015
unemployment PRK .05 .05 .04 .04
unemployment VAT 0 0 0 0
unemployment MCO .02 .02 .02 .02
unemployment SYR .1 .1 .16 .14
unemployment ZAF - - .245 .345
unemployment LIE .015 .025 .025 .015
unemployment AND .005 .01 .04 .025
debt_gdp USA .585 - - -
debt_gdp KOR .1 .27 .35 .48
debt_gdp AFG 1.2 .2 .07 .1
debt_gdp IRQ 3.0 1.17 .32 .6
debt_gdp BLR .18 - - -
debt_gdp KAZ .36 - - -
debt_gdp KOS .05 .05 .09 .22
debt_gdp MNE .75 - - -
debt_gdp SRB 1.9 - - -
debt_gdp AND .1 .2 - -
debt_gdp LIE 0 0 .005 .005
debt_gdp MCO 0 0 0 0
debt_gdp VAT 0 0 0 0
debt_gdp SMR .15 .2 - -
debt_gdp PRK .3 .2 .1 .06
debt_gdp CUB 1.0 .6 .6 .9
debt_gdp SOM 2.2 1.4 .9 .45
debt_gdp SSD .1 .1 .17 .5
debt_gdp YEM .65 .36 .48 .75
debt_gdp SYR 1.5 .43 .7 .9
debt_gdp ERI - - - 1.8
debt_gdp VEN .32 .26 .73 2.4
debt_gdp DJI .6 .6 - -
debt_gdp ECU .8 - - -
debt_gdp BGD .32 - - -
debt_gdp TZA .9 - - -
debt_gdp LAO 1.1 - - -
debt_gdp MNG .85 - - -
debt_gdp MWI 1.4 - - -
debt_gdp SLE 1.8 - - -
debt_gdp BFA .6 - - -
debt_gdp BLZ .5 - - -
debt_gdp TGO .85 - - -
debt_gdp STP 3.0 - - -
debt_gdp ZWE .55 - - -
debt_gdp TLS 0 - - -
debt_gdp TUV .1 - - -
debt_gdp NRU 1.5 1.5 - -
gov_rev_gdp USA .345 .315 .3 .315
gov_exp_gdp USA .34 .37 .36 .385
gov_rev_gdp CHN .13 .195 .28 .265
gov_exp_gdp CHN .16 .19 .285 .325
gov_rev_gdp TWN .235 .185 .175 .18
gov_exp_gdp TWN .25 .18 .19 .18
gov_rev_gdp LTU .365 .34 .335 .365
gov_exp_gdp LTU .4 .36 .348 .375
gov_rev_gdp SRB .36 .415 .4 .43
gov_exp_gdp SRB .37 .435 .455 .465
gov_rev_gdp BLR .42 .495 .4 .36
gov_exp_gdp BLR .43 .485 .405 .37
gov_rev_gdp KAZ .22 .285 .24 .195
gov_exp_gdp KAZ .235 .255 .215 .225
gov_rev_gdp MNE .37 .47 .43 .43
gov_exp_gdp MNE .4 .43 .47 .465
gov_rev_gdp KOS .3 .245 .24 .28
gov_exp_gdp KOS .35 .23 .27 .285
gov_rev_gdp MLT .335 .395 .39 .36
gov_exp_gdp MLT .4 .425 .415 .43
gov_rev_gdp AND .3 .33 .36 .37
gov_exp_gdp AND .3 .34 .36 .385
gov_rev_gdp UKR .33 .42 .43 .38
gov_exp_gdp UKR .345 .44 .475 .41
gov_rev_gdp RUS .345 .39 .345 .355
gov_exp_gdp RUS .325 .34 .355 .35
gov_rev_gdp PRK .6 .6 .7 .75
gov_exp_gdp PRK .6 .6 .7 .75
gov_rev_gdp CUB .45 .5 .5 .45
gov_exp_gdp CUB .48 .54 .52 .57
gov_rev_gdp SYR .26 .22 .1 .1
gov_exp_gdp SYR .27 .25 .25 .16
gov_rev_gdp IRQ .55 .52 .42 .4
gov_exp_gdp IRQ .55 .47 .45 .37
gov_rev_gdp AFG .06 .17 .24 .16
gov_exp_gdp AFG .08 .19 .25 .18
gov_rev_gdp SOM .02 .02 .03 .05
gov_exp_gdp SOM .04 .05 .05 .07
gov_rev_gdp SSD .08 .22 .28 .3
gov_exp_gdp SSD .1 .22 .32 .33
gov_rev_gdp YEM .33 .35 .24 .08
gov_exp_gdp YEM .3 .4 .29 .12
gov_rev_gdp ERI .3 .22 .18 .3
gov_exp_gdp ERI .65 .4 .2 .33
gov_rev_gdp LBY .42 .62 .55 .6
gov_exp_gdp LBY .33 .4 .7 .5
gov_rev_gdp EGY .25 .28 .24 .19
gov_exp_gdp EGY .29 .35 .37 .26
gov_rev_gdp VEN .28 .33 .3 .08
gov_exp_gdp VEN .29 .37 .42 .12
gov_rev_gdp ZWE .25 .05 .26 .16
gov_exp_gdp ZWE .42 .08 .27 .18
gov_rev_gdp IRN .22 .26 .14 .095
gov_exp_gdp IRN .2 .23 .15 .13
gov_rev_gdp IRL .36 .37 .34 .23
gov_exp_gdp IRL .325 .39 .39 .235
gov_rev_gdp SAU .33 .5 .4 .3
gov_exp_gdp SAU .37 .32 .37 .3
gov_rev_gdp ARE .34 .4 .39 .31
gov_exp_gdp ARE .33 .22 .31 .26
gov_rev_gdp QAT .4 .4 .48 .32
gov_exp_gdp QAT .33 .28 .31 .28
gov_rev_gdp KWT .56 .62 .68 .53
gov_exp_gdp KWT .4 .34 .39 .5
gov_rev_gdp BHR .3 .27 .23 .22
gov_exp_gdp BHR .26 .25 .28 .27
gov_rev_gdp OMN .39 .43 .47 .34
gov_exp_gdp OMN .36 .33 .45 .35
gov_rev_gdp VAT .9 .9 .9 .9
gov_exp_gdp VAT .95 .95 1 1
gov_rev_gdp MCO .2 .2 .19 .19
gov_exp_gdp MCO .2 .19 .18 .2
gov_rev_gdp LIE .24 .24 .24 .22
gov_exp_gdp LIE .22 .22 .24 .2
tax_gdp CHN .115 .165 .185 .19
tax_gdp USA .28 .27 .255 .27
tax_gdp IND .145 .175 .17 .175
tax_gdp TWN .13 .13 .12 .13
tax_gdp RUS .3 .34 .3 .3
tax_gdp SAU .02 .03 .03 .08
tax_gdp ARE .02 .02 .03 .05
tax_gdp QAT .03 .04 .05 .05
tax_gdp KWT .01 .01 .01 .015
tax_gdp OMN .04 .04 .03 .05
tax_gdp BHR .05 .03 .02 .04
tax_gdp IRN .06 .07 .055 .055
tax_gdp IRQ .01 .01 .01 .02
tax_gdp LBY .03 .03 .02 .02
tax_gdp NGA .05 .06 .05 .045
tax_gdp DZA .08 .08 .11 .11
tax_gdp AGO .07 .06 .07 .09
tax_gdp NOR .42 .42 .39 .41
tax_gdp KAZ .18 .2 .15 .13
tax_gdp AZE .12 .14 .13 .14
tax_gdp VEN .11 .14 .13 .05
tax_gdp COG .07 .07 .1 .08
tax_gdp GNQ .05 .02 .03 .05
tax_gdp GAB .1 .1 .12 .1
tax_gdp BRN .15 .15 .1 .02
tax_gdp PRK .05 .05 .06 .07
tax_gdp CUB .3 .3 .35 .35
tax_gdp TKM .15 .12 .12 .1
tax_gdp TLS .05 .05 .05 .05
mil_gdp PRK .25 .24 .23 .24
mil_gdp AFG .1 .025 .02 .03
mil_gdp IRQ .05 .02 .03 .025
mil_gdp SYR .055 .036 .12 .06
mil_gdp TWN .028 .022 .02 .021
mil_gdp SSD .05 .05 .08 .025
mil_gdp SOM .03 .03 .04 .06
mil_gdp KOS 0 .003 .007 .011
mil_gdp ERI .33 .2 .1 .1
mil_gdp CUB .03 .03 .03 .03
mil_gdp ARE .055 .035 .055 .055
mil_gdp QAT .04 .02 .03 .045
mil_gdp MMR .023 .035 .036 .033
mil_gdp LBY .032 .012 .06 .05
mil_gdp TKM .03 .02 .02 .02
mil_gdp VEN .015 .012 .01 .007
mil_gdp YEM .045 .04 .045 .05
mil_gdp RUS .033 .031 .039 .036
mil_gdp UKR .029 .02 .016 .032
mil_gdp SRB .055 .025 .019 .021
mil_gdp MNE .02 .018 .014 .016
mil_gdp CRI 0 0 0 0
mil_gdp PAN 0 0 0 0
mil_gdp ISL 0 0 0 .001
mil_gdp LIE 0 0 0 0
mil_gdp MCO 0 0 0 0
mil_gdp SMR 0 0 0 0
mil_gdp AND 0 0 0 0
mil_gdp VAT 0 0 0 0
mil_personnel USA 1384000 1500000 1433000 1395000
mil_personnel CHN 2470000 2185000 2333000 2035000
mil_personnel RUS 1004000 1027000 845000 900000
mil_personnel IND 1303000 1288000 1325000 1460000
mil_personnel PRK 1082000 1106000 1190000 1280000
mil_personnel KOR 683000 687000 655000 555000
mil_personnel PAK 590000 619000 643000 652000
mil_personnel TUR 610000 511000 511000 355000
mil_personnel IRN 513000 545000 523000 587000
mil_personnel UKR 304000 130000 130000 197000
mil_personnel DEU 321000 245000 183000 183000
mil_personnel FRA 294000 254000 222000 203000
mil_personnel GBR 212000 180000 169000 150000
mil_personnel ITA 250000 191000 176000 161000
mil_personnel POL 217000 121000 99000 114000
mil_personnel JPN 237000 240000 247000 247000
mil_personnel ISR 172000 177000 177000 170000
mil_personnel EGY 448000 469000 439000 439000
mil_personnel SYR 316000 293000 178000 169000
mil_personnel IRQ 429000 495000 271000 193000
mil_personnel VNM 484000 455000 482000 482000
mil_personnel TWN 376000 290000 290000 169000
mil_personnel SAU 201000 224000 234000 257000
mil_personnel ETH 352000 138000 138000 503000
mil_personnel ERI 250000 202000 202000 202000
mil_personnel MMR 429000 406000 406000 356000
mil_personnel IDN 297000 302000 396000 396000
mil_personnel BRA 288000 326000 318000 367000
mil_personnel THA 306000 307000 361000 361000
mil_personnel GRC 159000 157000 144000 143000
mil_personnel ESP 166000 149000 134000 123000
mil_personnel ROU 207000 74000 71000 72000
mil_personnel BGR 81000 41000 31000 37000
mil_personnel CZE 58000 24000 24000 27000
mil_personnel SVK 39000 17000 16000 18000
mil_personnel HUN 44000 25000 27000 34000
mil_personnel SRB 98000 24000 28000 28000
mil_personnel MNE 12000 6000 2000 2300
mil_personnel KOS 0 2500 2500 3400
mil_personnel AFG 60000 60000 185000 100000
mil_personnel SSD 80000 100000 190000 90000
mil_personnel SOM 50000 15000 11000 20000
mil_personnel SDN 95000 109000 245000 104000
mil_personnel BLR 83000 73000 48000 47000
mil_personnel SWE 53000 24000 21000 15000
mil_personnel FIN 32000 29000 22000 19000
mil_personnel NOR 27000 16000 24000 25000
mil_personnel DNK 22000 30000 17000 15000
mil_personnel NLD 52000 45000 37000 34000
mil_personnel BEL 39000 39000 31000 24000
mil_personnel CHE 28000 23000 23000 20000
mil_personnel AUT 40000 40000 23000 23000
mil_personnel PRT 45000 43000 35000 27000
mil_personnel CAN 59000 64000 66000 67000
mil_personnel LTU 13000 14000 12000 23000
mil_personnel LVA 5000 6000 5000 7500
mil_personnel EST 4800 4100 5800 7200
mil_personnel AUS 51000 55000 56000 59000
mil_personnel ARE 65000 51000 51000 63000
mil_personnel QAT 12000 12000 12000 17000
mil_personnel KWT 15000 16000 16000 18000
mil_personnel BHR 11000 8000 8000 8000
mil_personnel OMN 44000 43000 43000 43000
mil_personnel KAZ 66000 49000 39000 39000
mil_personnel CUB 58000 49000 49000 49000
mil_personnel VEN 79000 115000 115000 123000
mil_personnel LBY 65000 76000 7000 32000
mil_personnel YEM 66000 67000 67000 40000
mil_personnel PSE 35000 56000 25000 30000
mil_personnel LIE 0 0 0 0
mil_personnel AND 0 0 0 0
mil_personnel MCO 0 0 0 0
mil_personnel SMR 80 80 80 80
mil_personnel VAT 100 110 110 110
mil_personnel ISL 0 0 0 0
mil_personnel CRI 0 0 0 0
mil_personnel PAN 0 0 0 0
reserves_musd TWN 106200 270300 416800 548400
reserves_musd RUS 12460 478800 509600 630600
reserves_musd IRN 5500 70000 68000 20000
reserves_musd PRK 1000 2500 4000 3500
reserves_musd CUB 300 4000 10000 8000
reserves_musd SYR 3000 17000 2000 400
reserves_musd AFG 50 2800 7000 400
reserves_musd IRQ 1500 31500 77800 64000
reserves_musd SOM 20 30 60 250
reserves_musd SSD 20 300 400 40
reserves_musd ERI 35 50 200 190
reserves_musd YEM 1470 7700 5300 1600
reserves_musd VEN 15100 33500 21500 11000
reserves_musd ZWE 270 150 330 840
reserves_musd LBN 10500 20600 47700 33000
reserves_musd SRB 240 14200 15800 18600
reserves_musd MNE 50 670 590 1980
reserves_musd KOS 100 960 1100 1250
reserves_musd TKM 1500 13000 29000 28000
reserves_musd VAT 30 40 50 50
reserves_musd MCO 60 80 100 100
reserves_musd LIE 4000 6000 7000 7500
reserves_musd AND 200 250 300 330
reserves_musd SDN 190 1380 190 200
life_exp TWN 76.5 78.5 80 81
pop_65p TWN .084 .102 .115 .168
pop_0_14 TWN .213 .177 .145 .124
fertility TWN 1.6 1.08 1.1 .95
birth_rate TWN .0133 .0088 .0087 .0063
death_rate TWN .0057 .0061 .0068 .0083
tertiary TWN .5 .8 .84 .85
internet TWN .22 .64 .78 .91
exports_gdp TWN .47 .7 .67 .67
imports_gdp TWN .45 .64 .58 .55
rnd_gdp TWN .019 .026 .03 .037
patents TWN 9000 22000 17000 19000
internet PRK 0 0 0 .005
exports_gdp PRK .06 .09 .18 .01
imports_gdp PRK .13 .15 .22 .03
exports_gdp IRQ .7 .56 .44 .42
imports_gdp IRQ .45 .35 .33 .27
exports_gdp AFG .15 .13 .07 .1
imports_gdp AFG .4 .5 .45 .38
exports_gdp SYR .34 .3 .1 .12
imports_gdp SYR .29 .31 .3 .3
exports_gdp YEM .36 .33 .24 .1
imports_gdp YEM .33 .4 .35 .4
exports_gdp SSD .05 .65 .3 .4
imports_gdp SSD .25 .35 .3 .45
va_ind SSD .1 .55 .4 .35
va_agr SSD .6 .1 .12 .2
va_manuf SSD .02 .02 .03 .03
va_srv SSD .3 .35 .48 .45
credit_gdp SSD .02 .02 .02 .03
mktcap_gdp IRN - - - .8
gov_rev_gdp COD .05 .13 .14 -
gov_exp_gdp COD .08 .14 .14 -
gini CHN .42 .43 .4 .37
gini SAU .46 .46 .45 .43
gini TWN .33 .34 .34 .34
gini IND .33 .35 .35 .33
"""

def parse_ind():
    out = {}
    for l in IND.strip().splitlines():
        k, iso, *v = l.split()
        for y, x in zip(YEARS, v):
            if x != "-": out[y, iso, k] = float(x)
    return out

FOSSIL = """
crude_oil_twh SSD 90 230 91 90
crude_oil_twh SDN 20 45 70 38
crude_oil_twh TCD 0 87 58 72
crude_oil_twh GNQ 66 200 155 72
crude_oil_twh COG 160 145 155 160
crude_oil_twh GAB 190 140 128 110
crude_oil_twh CIV 6 27 13 15
crude_oil_twh GHA 1 1 62 90
crude_oil_twh NER 0 0 10 8
crude_oil_twh MRT 0 7 4 0
crude_oil_twh SEN 0 0 0 0
crude_oil_twh TLS 0 60 45 25
crude_oil_twh TKM 85 115 135 125
crude_oil_twh UZB 87 55 37 32
crude_oil_twh DNK 208 180 96 40
crude_oil_twh TTO 90 85 65 38
crude_oil_twh POL 8 9 11 11
crude_oil_twh TUR 32 25 28 41
crude_oil_twh PNG 45 25 20 20
crude_oil_twh BHR 105 104 113 105
crude_oil_twh PHL 1 8 6 3
crude_oil_twh CUB 31 34 34 26
crude_oil_twh UKR 43 48 32 28
crude_oil_twh SRB 10 7 14 10
crude_oil_twh HUN 21 15 8 12
crude_oil_twh NLD 28 25 14 9
crude_oil_twh DEU 36 35 31 21
crude_oil_twh SUR 7 9 9 10
crude_oil_twh PAK 32 40 49 40
crude_oil_twh NZL 22 32 24 10
crude_oil_twh MNG 0 2 11 10
crude_oil_twh MMR 6 12 10 4
natural_gas_twh MOZ 0 27 41 48
natural_gas_twh GNQ 2 60 65 58
natural_gas_twh AGO 6 7 8 55
natural_gas_twh GHA 0 0 1 22
natural_gas_twh CIV 14 15 20 24
natural_gas_twh CMR 0 1 4 24
natural_gas_twh TZA 0 5 9 20
natural_gas_twh SEN 0 0 0 0
natural_gas_twh MRT 0 0 0 0
natural_gas_twh TUN 18 20 18 15
natural_gas_twh HUN 28 24 18 15
natural_gas_twh HRV 16 19 17 7
natural_gas_twh JPN 25 37 28 23
natural_gas_twh NZL 57 43 50 40
natural_gas_twh CHL 20 18 9 11
natural_gas_twh CUB 6 11 11 9
natural_gas_twh JOR 2 2 2 2
natural_gas_twh TLS 0 0 0 40
natural_gas_twh PNG 1 1 45 120
natural_gas_twh YEM 0 3 100 3
natural_gas_twh TUR 6 10 5 4
natural_gas_twh BLR 3 2 2 1
natural_gas_twh SYR 55 58 50 30
natural_gas_twh PHL 0 35 34 28
natural_gas_twh ISR 0 32 68 195
natural_gas_twh NOR 500 960 1120 1200
natural_gas_twh ZAF 14 13 10 1
natural_gas_twh IRL 11 4 3 13
coal_twh MOZ 0 0 45 75
coal_twh BWA 6 6 10 13
coal_twh ZWE 27 12 25 25
coal_twh PRK 180 160 200 120
coal_twh AFG 0 2 8 12
coal_twh LAO 1 3 5 42
coal_twh NZL 25 36 28 20
coal_twh PHL 7 21 45 75
coal_twh GBR 215 125 80 7
coal_twh ESP 90 45 15 0
coal_twh ROU 65 75 50 38
coal_twh GRC 95 90 72 18
coal_twh BGR 52 56 60 55
coal_twh HUN 34 22 21 11
coal_twh BIH 27 45 45 45
coal_twh SRB 72 80 80 74
coal_twh KOS 14 22 20 23
coal_twh SVN 14 14 10 8
coal_twh MKD 15 15 12 9
coal_twh FRA 22 1 0 0
coal_twh NOR 5 24 13 1
coal_twh JPN 21 6 6 4
coal_twh KOR 22 15 10 5
coal_twh EST 32 40 48 28
coal_twh SVK 12 8 7 3
coal_twh PAK 14 17 14 40
"""

def parse_fossil():
    out = {}
    for l in FOSSIL.strip().splitlines():
        k, iso, *v = l.split()
        for y, x in zip(YEARS, v): out[y, iso, k] = float(x)
    return out

MINERALS = {
    "iron_ore": {2000: "AUS 16,BRA 20,CHN 10,IND 7.5,RUS 8,USA 6,UKR 5.5,CAN 3.4,ZAF 3.3,SWE 2,KAZ 1.6,VEN 1.6,IRN 1,MRT 1.1", 2008: "AUS 20,BRA 20,CHN 14,IND 13,RUS 6,USA 3,UKR 4,CAN 1.8,ZAF 3,SWE 1.3,KAZ 1.1,IRN 1.8", 2014: "AUS 34,BRA 18.5,CHN 12,IND 6,RUS 4.6,USA 2.6,UKR 3,ZAF 3.6,CAN 2,IRN 2,SWE 1.5", 2022: "AUS 36,BRA 17,CHN 11,IND 10,RUS 4,USA 1.7,UKR 3,ZAF 2.9,CAN 2.2,IRN 3,SWE 1.5"},
    "copper_ore": {2000: "CHL 35,USA 11,IDN 7.7,AUS 6.3,PER 4.2,CAN 4.8,RUS 4.3,CHN 4.5,POL 3.4,KAZ 3.3,MEX 2.8,ZMB 1.9,COD .2,IRN 1,MNG 1,BRA .2", 2008: "CHL 34.5,USA 8.5,PER 8.2,CHN 6.1,AUS 5.7,RUS 4.9,IDN 4.2,CAN 3.9,ZMB 3.5,KAZ 2.7,POL 2.8,MEX 1.6,COD 1.5,IRN 1.6,MNG .8,BRA 1.4", 2014: "CHL 31,CHN 9.3,PER 7.5,USA 7.4,COD 5.6,AUS 5.2,RUS 4,CAN 3.8,ZMB 3.9,MEX 2.8,KAZ 2.4,POL 2.3,IDN 2.1,IRN 1.2,MNG 1.4,BRA 1.6", 2022: "CHL 24,PER 11,COD 10.5,CHN 8.8,USA 5.9,IDN 4.2,AUS 3.8,RUS 4.2,ZMB 3.6,MEX 3.4,KAZ 2.6,CAN 2.5,POL 1.8,IRN 1.4,MNG 1.3,BRA 1.6"},
    "bauxite": {2000: "AUS 39,GIN 13,BRA 10.3,JAM 8.2,CHN 6.6,IND 5.5,VEN 3.2,SUR 2.7,RUS 3.1,KAZ 2.8,GRC 1.5,GUY 1.8,IDN .85,SAU 0", 2008: "AUS 30,CHN 17,BRA 11,IND 10,GIN 9,JAM 7,RUS 2.9,VEN 2.7,SUR 2.5,KAZ 2.4,IDN 4,GRC 1,SAU 0", 2014: "AUS 32,CHN 24,BRA 14.2,IND 6.8,GIN 7.2,JAM 4,RUS 2.3,KAZ 2.1,SUR 1,IDN 1,MYS 1.4,VEN .6", 2022: "AUS 27,CHN 23,GIN 23,BRA 8.5,IDN 5.5,IND 4.5,RUS 1.5,KAZ 1.2,JAM 1.5"},
    "nickel_zinc_ore": {2000: "AUS 15,CHN 14,CAN 11,PER 8.5,RUS 10,USA 6.5,MEX 4,IDN 4,CUB 1.8,IND 2,KAZ 3", 2008: "CHN 21,AUS 12,PER 10,CAN 7.5,RUS 7.5,USA 5.5,IDN 5.5,PHL 2.3,MEX 3,IND 4.5", 2014: "CHN 26,AUS 10,PER 7,IDN 4.5,PHL 9,CAN 4.5,RUS 5,USA 4.5,MEX 4,IND 4.2", 2022: "IDN 23,CHN 19,PER 7,AUS 7.5,PHL 6.5,RUS 4.8,IND 4.5,CAN 3,USA 3.6,MEX 3.6"},
    "lithium": {2000: "CHL 41,CHN 18,AUS 15,RUS 12,ARG 1.5,ZWE 5,PRT 1,USA 6,CAN 0,MLI 0,NAM 0,NGA 0,FIN 0", 2008: "CHL 42,AUS 27,CHN 13,ARG 12.5,PRT 2.8,ZWE 1.2,BRA .7,MLI 0,NGA 0,FIN 0", 2014: "AUS 42,CHL 36,ARG 10,CHN 7.3,ZWE 2.8,PRT .95,BRA .5,MLI 0,NGA 0,FIN 0", 2022: "AUS 52,CHL 25.5,CHN 14,ARG 5.5,BRA 1.7,ZWE .7,PRT .8,MLI 0"},
    "cobalt": {2000: "COD 33,AUS 17,CAN 16,ZMB 14,RUS 11,CUB 7,MAR 4,IDN 0,MDG 0,TUR 0", 2008: "COD 42,CAN 11,ZMB 10,AUS 8,RUS 8,CHN 7.9,CUB 4.3,MAR 2.3,IDN 0,MDG 0", 2014: "COD 51,CHN 5.8,CAN 5.3,RUS 5.1,AUS 4.9,CUB 3,PHL 3.7,ZMB 4.5,MDG 2.5,ZAF 2.4,IDN 1", 2022: "COD 70,IDN 5,RUS 4.7,AUS 3.1,CAN 2.1,CUB 2.2,PHL 2.4,PNG 1.6,MDG 1.6,MAR 1.4,TUR 1.4"},
    "rare_earths": {2000: "CHN 87,USA 6,IND 3.2,RUS 2.4,AUS 0,MMR 0,THA .3,NGA 0,MDG 0", 2008: "CHN 97,IND 2.2,BRA .5,MYS .3,USA 0,AUS 0,MMR 0,THA 0,NGA 0,MDG 0", 2014: "CHN 85,USA 4.5,IND 1.6,RUS 2,AUS 6,THA .7,MMR .1,NGA 0,MDG 0", 2022: "CHN 64,USA 14.5,AUS 7.5,MMR 9,THA 2.7,IND 1,RUS .9,MDG 1"},
    "uranium": {2000: "CAN 30,AUS 21.5,NER 8.3,NAM 7.7,UZB 5.8,RUS 7.2,KAZ 5.3,USA 4.4,ZAF 2.5,UKR 2.3,CHN 1.5,IND .6", 2008: "CAN 20.5,KAZ 19.5,AUS 19.2,NAM 10,RUS 8,NER 6.9,UZB 5.3,USA 3.3,UKR 1.8,CHN 1.8,ZAF 1.5", 2014: "KAZ 41,CAN 16.2,AUS 8.9,NER 7.2,NAM 5.8,RUS 5.3,UZB 4.3,USA 3.4,CHN 2.7,UKR 1.6", 2022: "KAZ 43,CAN 15,NAM 11.4,AUS 9.2,UZB 6.7,RUS 5.1,NER 4.1,CHN 3.4,IND 1.2,ZAF .4,UKR .2,USA .1"},
    "precious_metals": {2000: "ZAF 22,USA 12,AUS 10,CHN 6,CAN 6,RUS 7.5,PER 6.5,MEX 3.5,IDN 4.5,UZB 3,GHA 2.5", 2008: "CHN 10.5,ZAF 13,USA 8.5,AUS 8.5,RUS 8,PER 8,CAN 4.5,MEX 4,IDN 2.6,GHA 3,UZB 3.2", 2014: "CHN 13.5,AUS 8.3,RUS 9,USA 6.7,ZAF 7,PER 5.7,CAN 5,MEX 5.5,GHA 3.4,UZB 3", 2022: "CHN 10.5,RUS 10.3,AUS 8.8,CAN 6.5,ZAF 7.5,USA 5.2,MEX 5,PER 4.5,KAZ 3.4,GHA 3"},
}
DRUGS = {
    "opiates": {2000: "AFG 70,MMR 23,LAO 3.5,COL 1.9,MEX .4,PAK .3,VNM .1,THA .1", 2008: "AFG 92,MMR 4.5,MEX 2,LAO .2,COL .2,PAK .3", 2014: "AFG 84,MMR 9,MEX 4,LAO 1.2,COL .3,GTM .3", 2022: "AFG 85,MMR 6,MEX 7,LAO .6,COL .3,GTM .2"},
    "cocaine": {2000: "COL 76,PER 16,BOL 5", 2008: "COL 52,PER 35,BOL 13", 2014: "COL 45,PER 40,BOL 15", 2022: "COL 61,PER 27,BOL 11.5"},
}
CYBER = {2000: .12, 2008: .4, 2014: .7, 2022: .95}

PLANTS = {
    "TWN-TPE": (3242, 3242, 3242, 985), "TWN-KHH": (1902, 1902, 1902, 1902),
    "DEU-BY": (6400, 6100, 5300, 1450), "DEU-BW": (4900, 4300, 2700, 1300), "DEU-NI": (4400, 2700, 2700, 1350), "DEU-HE": (2400, 2400, 0, 0), "DEU-SH": (3400, 3400, 1410, 0),
    "LTU-VL": (0, 0, 0, 0), "LTU-SP": (2600, 1300, 0, 0),
}
SPECIAL = {
    2000: {"CHN": dict(battery_ind=.5, renewables_ind=.2, telecom_ind=.6, car_ind=.4, electronics_ind=1.1, textile_mills=2.6), "VNM": dict(electronics_ind=.3), "DNK": dict(renewables_ind=4), "KOR": dict(battery_ind=1), "POL": dict(battery_ind=.1, software_ind=.5), "IRL": dict(electronics_ind=3), "FIN": dict(electronics_ind=3)},
    2008: {"CHN": dict(battery_ind=1, renewables_ind=.8, car_ind=.7), "VNM": dict(electronics_ind=.5), "DNK": dict(renewables_ind=4), "DEU": dict(renewables_ind=3), "FIN": dict(electronics_ind=3), "POL": dict(battery_ind=.1)},
    2014: {"CHN": dict(battery_ind=1.6, renewables_ind=1.8), "POL": dict(battery_ind=.2)},
    2022: {},
}
PIPES = {
    "Nord Stream": (0, 0, 540, 540), "Nord Stream 2": (0, 0, 0, 0), "TurkStream": (0, 0, 0, 154), "TurkStream (European leg)": (0, 0, 0, 165), "Balkan Stream": (0, 0, 0, 120),
    "Blue Stream": (0, 157, 157, 157), "Samsun-Ankara": (0, 180, 180, 180), "Yamal-Europe": (200, 320, 320, 320), "Yamal-Europe (eastern section)": (300, 450, 450, 450), "Yamal-Europe (Polish section)": (200, 320, 320, 320),
    "Ukraine transit (Sudzha)": (1200, 1200, 1200, 900), "Urengoy-Pomary-Uzhhorod": (1300, 1300, 1200, 900), "Eustream": (900, 950, 900, 750), "Baumgarten": (450, 500, 500, 480), "Lanžhot": (500, 450, 350, 350), "Bereg": (120, 140, 140, 60), "Trans-Balkan Corridor": (250, 280, 260, 180),
    "Minsk-Vilnius": (110, 110, 110, 105), "Kaliningrad transit": (10, 15, 25, 25), "GIPL": (0, 0, 0, 0), "Balticconnector": (0, 0, 0, 26), "Imatra": (70, 80, 80, 80),
    "Baltic Pipe (Europipe II tie-in)": (0, 0, 0, 0), "Baltic Pipe": (0, 0, 0, 0), "Świnoujście-Lwówek": (0, 0, 0, 100), "Klaipėda-Kiemėnai": (5, 5, 10, 40), "Poland-Slovakia Interconnector": (0, 0, 0, 0), "Mallnow (reverse flow)": (0, 0, 60, 60),
    "Hermanowice": (50, 50, 50, 50), "Langeled": (0, 260, 260, 260), "Europipe and Norpipe": (450, 540, 540, 540), "BBL": (0, 150, 150, 150), "South Caucasus Pipeline (SCP)": (0, 80, 80, 240), "TANAP": (0, 0, 0, 160), "Trans Adriatic Pipeline (TAP)": (0, 0, 0, 100),
    "IGB": (0, 0, 0, 0), "BRUA": (0, 0, 0, 18), "Iași-Chișinău": (0, 0, 0, 18), "Tiraspol": (200, 200, 200, 60), "Arad-Szeged": (0, 0, 20, 28), "Krk-Hungary": (0, 0, 60, 60), "Bulgaria-Serbia Interconnector": (0, 0, 0, 0),
    "Greenstream": (0, 110, 90, 70), "Medgaz": (0, 0, 85, 105), "Tabriz-Ankara": (0, 95, 95, 95), "Iran-Armenia": (0, 5, 23, 23), "Kilis-Aleppo": (0, 0, 0, 0), "BOTAŞ (Trabzon)": (0, 5, 20, 20),
    "Power of Siberia": (0, 0, 0, 160), "Kovykta-Chayanda": (0, 0, 0, 0), "Sakhalin-Vladivostok": (0, 10, 60, 80), "China-Russia Eastern Route": (0, 0, 0, 160), "Central Asia-China": (0, 0, 350, 540), "Central Asia-Centre": (450, 480, 130, 60), "Central Asia-Centre (reverse)": (0, 0, 0, 0), "Dauletabad-Sarakhs": (0, 80, 120, 0),
    "West-East Pipeline": (0, 120, 450, 700), "West-East II": (0, 0, 300, 300), "Sichuan-East": (0, 0, 250, 250), "Shaan-Jing": (30, 150, 350, 500), "Zhejiang-Fujian": (0, 0, 40, 100), "Shaan-Jing (Inner Mongolia)": (0, 30, 100, 150), "Myanmar-China": (0, 0, 120, 120), "Hong Kong link": (0, 10, 40, 40), "Beijing network": (30, 100, 250, 400),
    "Dolphin": (0, 100, 200, 200), "Dolphin (Oman)": (0, 10, 20, 20), "Iran-Iraq": (0, 0, 0, 180), "Leviathan-Jordan": (0, 0, 0, 40), "EMG": (0, 0, 0, 60), "INGL": (0, 60, 90, 100), "INGL (north)": (0, 0, 100, 120), "INGL (Jerusalem)": (0, 0, 20, 40), "INGL (Galilee)": (0, 0, 20, 40), "Arab Gas Pipeline": (0, 60, 30, 30),
    "West African Gas Pipeline": (0, 0, 50, 50), "Sasol (ROMPCO)": (0, 60, 70, 80), "Gasbol": (120, 300, 300, 300), "Juana Azurduy": (20, 70, 200, 180), "Antonio Ricaurte": (0, 50, 50, 0), "GASENE": (60, 80, 200, 200), "Sur de Texas-Tuxpan and others": (60, 130, 280, 750), "Rockies Express": (60, 120, 400, 400),
    "Maghreb-Europe": (90, 120, 120, 0), "Maghreb-Europe (reverse)": (0, 0, 0, 0), "Dar es Salaam-Mombasa": (0, 0, 0, 0), "Pradhan Mantri Urja Ganga": (0, 0, 0, 70), "East-West Pipeline": (0, 0, 120, 120), "Kochi-Mangaluru": (0, 0, 10, 30),
    "Nizhnevartovsk-Kuzbass": (150, 200, 250, 250), "Bovanenkovo-Ukhta-Torzhok": (0, 0, 700, 1400), "Far Eastern route": (0, 0, 0, 0), "Mountain Valley and Columbia Gas": (300, 300, 350, 450), "Rover and Nexus": (150, 150, 200, 700),
}
SEGMENTS = {
    ("ROU-SM", "BGR-NC", "BRUA"): (180, 180, 180, None), ("BGR-SE", "BGR-NC", "Balkan Stream"): (180, 180, 180, None), ("BGR-NC", "BGR-NW", "Balkan Stream"): (10, 10, 10, None),
    ("TUR-TR2", "BGR-SE", "TurkStream (European leg)"): (150, 150, 150, None), ("SRB-JI", "SRB-BG", "Balkan Stream"): (30, 30, 30, None), ("SRB-BG", "SRB-VO", "Balkan Stream"): (45, 45, 45, None),
    ("SRB-VO", "HUN-DA", "Balkan Stream"): (45, 45, 45, None), ("ROU-CE", "ROU-NE", "Iași-Chișinău"): (45, 45, 45, 45), ("ROU-NE", "MDA-CE", "Iași-Chișinău"): (45, 45, 45, 45),
    ("ROU-CE", "ROU-SM", "Transgaz"): (260, 260, 260, None), ("ROU-SM", "ROU-BI", "Transgaz"): (260, 260, 260, None), ("ROU-BI", "ROU-SE", "Transgaz"): (260, 260, 260, None),
}
OIL_PIPES = {
    "Druzhba North": (580, 580, 580, 580), "Druzhba (Płock-Schwedt)": (270, 270, 270, 270), "Druzhba (Russian section)": (900, 900, 850, 800), "Druzhba South": (250, 230, 200, 190), "Druzhba South (Slovakia)": (70, 70, 70, 70), "Druzhba South (Hungary)": (90, 90, 100, 100), "Odesa-Brody": (0, 100, 100, 100),
    "Baltic Pipeline System": (0, 870, 1450, 1450), "Baltic Pipeline System 2": (0, 0, 350, 400), "Eastern Siberia-Pacific Ocean (ESPO)": (0, 0, 670, 930), "ESPO Daqing branch": (0, 0, 170, 350), "Zapolyarye-Purpe-Samotlor": (0, 0, 250, 500),
    "Caspian Pipeline Consortium": (0, 380, 380, 780), "Caspian Pipeline Consortium (Novorossiysk)": (0, 400, 400, 850), "Atasu-Alashankou": (0, 120, 230, 230), "Myanmar-China": (0, 0, 0, 255), "Baku-Tbilisi-Ceyhan": (0, 580, 580, 580), "Baku-Supsa": (80, 80, 80, 60), "Kirkuk-Ceyhan": (450, 120, 150, 260),
    "Habshan-Fujairah (ADCOP)": (0, 0, 870, 1040), "Goreh-Jask": (0, 0, 0, 200), "Keystone": (0, 0, 340, 360), "Flanagan South": (0, 0, 0, 450), "Dakota Access": (0, 0, 0, 440), "Seaway and Marketlink": (0, 0, 700, 1500), "Permian-Gulf": (500, 500, 800, 1900), "Trans Mountain": (175, 175, 175, 175),
}
SEA = {"Kerch Strait": (400, 400, 400, 60), "Suez Canal": (3000, 3800, 4200, 5000), "Bab al-Mandab": (3800, 4300, 4600, 5200), "Strait of Hormuz": None}

SEALED = {
    2000: "ARM-AZE ARM-TUR BTN-CHN ISR-LBN ISR-SYR KOR-PRK DZA-MAR ERI-ETH", 2008: "ARM-AZE ARM-TUR BTN-CHN ISR-LBN ISR-SYR KOR-PRK DZA-MAR ERI-ETH",
    2014: "ARM-AZE ARM-TUR BTN-CHN ISR-LBN ISR-SYR KOR-PRK DZA-MAR ERI-ETH", 2022: "ARM-AZE ARM-TUR BTN-CHN ISR-LBN ISR-SYR KOR-PRK DZA-MAR IND-PAK",
}
HALF = "AFG-PAK CHN-PRK CHN-IND COD-RWA EGY-ISR EGY-PSE ERI-ETH PRK-RUS SDN-SSD SAU-YEM IND-PAK"
OPENED = {"Crimean Bridge": 2018, "Øresund Bridge": 2001, "Marmaray": 2014}

TROUBLE = {
    2000: "RUS-CAU .32 .5,AFG-00 .5 .45,COD-00 .3 .45,SOM-00 .5 .5,SLE-00 .45 .4,AGO-00 .4 .45,SSD-00 .5 .5,BDI-00 .3 .4,LBR-00 .35 .3,IRQ-00 .25 .2,SRB-BG .12 .25,SRB-VO .14 .15,SRB-JI .16 .25,SRB-SZ .1 .2,KOS-PR .3 .3,KOS-MI .32 .3,BIH-FBH .2 .1,BIH-SRP .18 .12,TLS-00 .55 .2,COL-00 .08 .3,LKA-00 .15 .3,DZA-00 .1 .22,PSE-00 .1 .2,IDN-00 .05 .25,ERI-00 .2 .1,TJK-00 .2 .1,IND-JK .1 .35,RWA-00 .1 .15,COG-00 .25 .15,UGA-00 .05 .15,PHL-00 .03 .15,ECU-00 0 .4,HTI-00 .05 .2",
    2008: "IRQ-00 .4 .5,AFG-00 .4 .42,SOM-00 .5 .55,SDN-00 .18 .35,SSD-00 .35 .2,TCD-00 .15 .35,PAK-00 .05 .35,COD-00 .28 .35,LBN-00 .15 .2,KEN-00 .04 .5,PSE-00 .25 .4,RUS-CAU .15 .28,LKA-00 .15 .35,COL-00 .05 .2,CAF-00 .2 .3,MMR-00 .05 .28,ZWE-00 .1 .3,NGA-00 .03 .22,IND-JK .06 .2,YEM-00 .08 .2,GEO-00 .03 .2,BDI-00 .12 .2,CIV-00 .1 .15,LBR-00 .2 .1,SLE-00 .2 .08,TLS-00 .15 .25,THA-00 0 .18,ETH-00 .03 .2,KOS-MI .05 .12,KOS-PR .05 .12,DZA-00 .02 .15",
    2014: "SYR-00 .5 .65,IRQ-00 .2 .45,AFG-00 .32 .4,SSD-00 .35 .6,CAF-00 .3 .65,LBY-00 .2 .4,YEM-00 .1 .35,SOM-00 .42 .4,UKR-KYI .02 .6,UKR-LVI 0 .45,UKR-IVF 0 .4,UKR-TER 0 .35,UKR-VOL 0 .3,UKR-RIV 0 .28,UKR-VIN 0 .22,UKR-CHK 0 .22,THA-00 0 .35,VEN-00 0 .28,EGY-00 .04 .35,MLI-00 .15 .3,COD-00 .22 .35,NGA-00 .1 .33,PAK-00 .08 .3,TUR-TR1 0 .15,PSE-00 .2 .28,SDN-00 .15 .33,MMR-00 .05 .18,RUS-CAU .08 .18,LBN-00 .08 .25,TUN-00 0 .15,BHR-BH 0 .2",
    2022: "YEM-00 .5 .35,SYR-00 .45 .3,ETH-00 .15 .5,MMR-00 .15 .55,AFG-00 .32 .35,KAZ-00 0 .55,MLI-00 .15 .4,BFA-00 .1 .42,NER-00 .06 .25,SOM-00 .35 .38,COD-00 .2 .4,CAF-00 .25 .38,LBY-00 .25 .25,MOZ-00 .08 .25,HTI-00 .15 .5,SSD-00 .3 .35,NGA-00 .08 .33,SDN-00 .1 .45,IRQ-00 .12 .22,LBN-00 .15 .38,PSE-00 .25 .32,LKA-00 0 .28,UKR-DON .35 .2,UKR-LUH .3 .2,CUB-00 0 .22,VEN-00 .02 .2,TCD-00 .08 .22,CMR-00 .08 .22,ARM-00 .05 .2,AZE-00 .06 .05,BLR-MI 0 .12",
}

WARS = {
    2000: [
        dict(name="war.eri_eth", attackers=["ERI"], defenders=["ETH"], since="1998-05", goal="regions", targets=[], occupied=[], front={"ETH-00": .03}, score=2, exhaustion=[.35, .3], losses=[30000, 45000], civilian=3000),
        dict(name="war.congo", attackers=["RWA", "UGA", "BDI"], defenders=["COD", "AGO", "ZWE", "NAM"], since="1998-08", goal="regions", targets=[], occupied=[], front={"COD-00": .4}, score=12, exhaustion=[.3, .35], losses=[15000, 25000], civilian=1200000),
        dict(name="war.sudan", attackers=["SDN"], defenders=["SSD"], since="1983-05", goal="regions", targets=["SSD-00"], occupied=[], front={"SSD-00": .4}, score=5, exhaustion=[.5, .55], losses=[60000, 90000], civilian=1500000),
    ],
    2008: [],
    2014: [],
    2022: [
        dict(name="war.donbas", attackers=["RUS"], defenders=["UKR"], since="2014-02", goal="regions", targets=["UKR-CRI", "UKR-DON", "UKR-LUH"], occupied=["UKR-CRI"], front={"UKR-DON": .38, "UKR-LUH": .4}, score=10, exhaustion=[.12, .2], losses=[6500, 4600], civilian=3400),
        dict(name="war.yemen", attackers=["SAU", "ARE"], defenders=["YEM"], since="2015-03", goal="regime", targets=[], occupied=[], front={"YEM-00": .35}, score=2, exhaustion=[.35, .5], losses=[8000, 80000], civilian=15000),
    ],
}

FORCES = {
    2000: {"RUS": dict(equipment=150, training=.33, morale=.35), "UKR": dict(equipment=42, training=.3, morale=.35), "PRK": dict(equipment=42, training=.4), "ISR": dict(training=.85), "USA": dict(training=.88), "TWN": dict(equipment=45), "IRQ": dict(equipment=12, training=.25, morale=.3), "SRB": dict(equipment=6, training=.45, morale=.4), "BLR": dict(equipment=12), "ERI": dict(mobilization=1, morale=.6), "ETH": dict(mobilization=1, morale=.6), "AFG": dict(training=.25, morale=.55), "SSD": dict(training=.25, morale=.6), "COD": dict(training=.15, morale=.3), "RWA": dict(training=.4, morale=.6)},
    2008: {"RUS": dict(equipment=170, training=.42, morale=.48), "UKR": dict(equipment=34, training=.32, morale=.4), "PRK": dict(equipment=46, training=.4), "ISR": dict(training=.84), "USA": dict(training=.9, supplies=.7), "TWN": dict(equipment=55), "IRQ": dict(equipment=4, training=.28, morale=.35), "BLR": dict(equipment=12), "GEO": dict(training=.42), "AFG": dict(training=.2, morale=.35), "SSD": dict(training=.25, morale=.6)},
    2014: {"RUS": dict(equipment=270, training=.55, morale=.62), "UKR": dict(equipment=26, training=.26, morale=.33, supplies=.45), "PRK": dict(equipment=54, training=.4), "ISR": dict(training=.84), "USA": dict(training=.9), "TWN": dict(equipment=65), "IRQ": dict(training=.25, morale=.25), "SYR": dict(equipment=16, training=.4, morale=.45, supplies=.55, mobilization=1), "BLR": dict(equipment=12), "AFG": dict(training=.28, morale=.35), "SSD": dict(training=.25, morale=.4)},
    2022: {"RUS": dict(equipment=360, training=.55, morale=.55, supplies=.75), "UKR": dict(equipment=48, training=.62, morale=.68, supplies=.6), "PRK": dict(equipment=62, training=.4), "ISR": dict(training=.85), "USA": dict(training=.88), "TWN": dict(equipment=78), "AFG": dict(equipment=5, training=.25, morale=.6), "YEM": dict(equipment=4, training=.45, morale=.7, mobilization=1), "BLR": dict(equipment=14), "ETH": dict(mobilization=1), "MMR": dict(morale=.35)},
}
