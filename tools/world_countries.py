"""Ręczne profile państw: waluta, bloki, specjalizacje, szara strefa, udziały w wydobyciu i w rynkach nielegalnych.
Wiersz P: iso3|waluta|bloki|specjalizacje (mnożnik względem średniej dla dochodu)|szara strefa w PKB;tranzyt;przestępczość zorganizowana;zdolność cyberofensywna
Bloki: E=EU N=NATO Z=EUROZONE B=BRICS O=OPEC S=SCO C=GCC T=CSTO A=EAEU 7=G7 2=G20 H=SCHENGEN F=EFTA. Stan na grudzień 2026
(ZEA poza OPEC od 1.05.2026, Bułgaria w strefie euro od 1.01.2026, Cypr jeszcze poza Schengen; Armenia zawiesiła udział w CSTO, więc pominięta).
"""
from world_regions import ALIAS, GALIAS
BLOC = dict(E="EU", N="NATO", Z="EUROZONE", B="BRICS", O="OPEC", S="SCO", C="GCC", T="CSTO", A="EAEU", H="SCHENGEN", F="EFTA") | {"7": "G7", "2": "G20"}
NUCLEAR = "USA RUS CHN FRA GBR IND PAK ISR PRK".split()
FULL = """ALB AND AUT BLR BEL BIH BGR HRV CYP CZE DNK EST FIN FRA DEU GRC HUN ISL IRL ITA KOS LVA LTU LUX MLT MDA MNE NLD MKD NOR POL PRT ROU RUS SRB SVK SVN ESP SWE CHE UKR GBR
USA CHN IND JPN KOR CAN BRA TUR ISR IRN SAU ARE QAT KWT BHR OMN""".split()
P = """
ALB|ALL|N|clo 4,hosp 2.4,nonf 1.5,metal 1.3,constr 1.6,cem 1.6,refi .3,pren 2,biz 1.1,car .05,parts .6,aero .05,chip .05,elec .2,pharma .2,mach .3,steel .6,arms .3,bat .05,food .9,hort 1.7,drcrop 1|.29;.65;.6;.12
AND|EUR||hosp 4,retail 2.6,fin 2,tob 3,constr 1.2,re 1.5,car .05,steel .05,mach .1,petro .05,refi .05,chip .05,elec .1,pharma .1,text .1,paper .1,aero .05,arms .05,bat .05|.13;.3;.25;.05
AUT|EUR|EZH|mach 2,steel 2.4,hosp 1.9,paper 2,saw 2.4,tre 1.8,parts 1.7,eleq 1.5,pren 1.6,car 1,chip 1.2,pharma 1.2,furn 1.4,refi .7,appl 1.2,glass 1.3,bev 1.5,soft .9,fin .9,arms .8,adva .2,text 1|.07;.35;.4;.35
BLR|BYN|STA|salt 1,fert 6,refi 2.4,mach 2.2,car 1.4,appl 2,soft 1.3,tob 2,meat 2.4,live 2.2,saw 2,furn 2.4,text 2,clo 1.6,glass 1.6,arms 2,adva .8,fin .6,media .6,hosp .5,chip .8,pharma .8,tre 1.2,petro 1.4,parts 1|.3;.45;.45;.5
BEL|EUR|ENZH|pharma 3,petro 3,refi 1.8,steel 1.8,freight 1.5,food 1.4,bev 1.6,text 1.4,glass 1.4,car .8,parts .8,biz 1.3,chip .8,med 1,fert 2,metal 2.5,mach .9,arms 1.4,adva .5,aero .8,pub 1.1,hosp .8|.15;.55;.5;.4
BIH|BAM||steel 2,alu 2,furn 2.6,saw 2.6,arms 3,parts 1.4,pcoal 1.6,refi .3,clo 1.8,chip .05,elec .1,pharma .6,aero .1,car .2,soft .7,metal 1.6,hosp 1|.3;.6;.6;.12
BGR|EUR|ENZH|arms 4,metal 4,refi 1.7,clo 2,hosp 1.4,soft 1.3,food 1.1,glass 1.6,pharma 1.2,parts 1.4,car .2,eleq 1.4,fert 1.7,tob 2,chip .4,mach 1,elec .8,fin .9,aero .2,adva .2,biz 1.2,tre .9|.28;.55;.55;.25
HRV|EUR|ENZH|hosp 3.6,tre 2.2,pharma 1.3,food 1.3,refi .9,cem 1.7,saw 1.8,fert 1.6,soft 1,car .1,parts .9,steel .3,chip .1,elec .4,mach .8,aero .1,eleq 1.3,petro .3,arms 1.2,text .7,freight 1.1|.25;.55;.5;.2
CYP|EUR|EZ|fin 2.2,hosp 2.4,freight 2.4,soft 1.7,biz 1.7,re 1.3,constr 1.3,pharma 1.2,car .05,steel .05,mach .1,chip .05,elec .1,refi .05,petro .05,aero .05,arms .1,paper .1,bat .05,parts .05,food .9,alu .05,tre .2|.2;.55;.5;.25
CZE|CZK|ENH|car 4.5,parts 3.4,mach 2.2,eleq 2,elec 2,steel 1.4,tre 1.9,glass 2.2,arms 3,appl 1.2,med 1.2,furn 1.2,petro 1.1,refi .8,pharma .7,soft 1.1,fin .8,chip .8,bev 1.4,aero 1.1,adva .5,hosp .7,text 1.3,bat .3|.13;.4;.45;.35
DNK|DKK|ENH|pharma 5.5,renew 5,freight 2.4,meat 2.4,live 2.2,food 1.6,med 1.8,furn 1.2,mach 1.4,fish 2,soft 1.2,car .05,parts .3,steel .2,refi .9,chip .2,cem .9,tre .6,alu .1,petro .6,adva .3,arms .4,aero .2,bev 1.5,biz 1.1,clo 1.1|.1;.35;.35;.5
EST|EUR|ENZH|soft 2.4,saw 4,furn 2.4,eleq 1.6,elec 1.6,freight 1.4,refi .1,coal 1,pcoal 1.5,car .05,parts 1.1,chip .1,steel .1,pharma .3,aero .1,mach .9,arms .9,hosp .9,text 1.1,paper .7,fin .9|.19;.45;.4;.6
FIN|EUR|ENZH|paper 6,saw 4,fore 4,mach 2,tele 1.2,elec 1.8,steel 1.7,metal 3,refi 1.5,tre 2.4,eleq 1.7,soft 1.4,bmat 2.4,med 1.5,car .5,parts .4,chip .5,pharma .8,text .4,clo .3,adva .4,arms 1.6,aero .3,petro 1.1,res 1.2,hosp .7|.1;.3;.3;.5
FRA|EUR|ENZH72|aero 5,adva 3,bev 2.4,hchem 2.4,pharma 1.5,nfuel 4,pnuc 1.5,food 1.2,tre 1.7,car .8,parts .9,chip .8,hosp 1.2,clo 1.2,steel .8,mach .7,elec .6,appl .6,media 1.1,biz 1.2,fin .9,soft 1,grain 1.6,glass 1.2,arms 1.7,petro 1,refi .8,health 1.1,pub 1.1,furn .7,text .7|.13;.55;.58;.75
DEU|EUR|ENZH72|car 3.4,parts 2.4,mach 2.5,eleq 2,petro 1.8,pharma 1.4,med 1.8,steel 1.4,chip 1.3,tre 1,aero 1.3,appl 1.3,arms 2,adva 1.2,refi .9,elec .9,paper 1.4,glass 1.3,food 1,renew 1.1,bat 1,fin .8,soft 1,hosp .7,clo .5,text .7,hchem 1.2,media .9,fish .2,health 1.1,metal 1.3,advm 1.7|.1;.5;.52;.62
GRC|EUR|ENZH|hosp 3.2,freight 3.4,refi 3.6,alu 3,hort 2.4,food 1.4,pharma 1.2,cem 1.7,tob 1.6,cash 1.5,fish 1.8,tre 1,car .05,parts .1,steel 1,mach .4,chip .1,elec .2,aero .5,soft .8,metal 1.8,clo .8,petro .4,arms 1,adva .4,eleq .9,re 1.2|.21;.6;.52;.3
HUN|HUF|ENH|car 4.4,parts 3.2,bat 8,elec 2.4,pharma 1.8,med 1.4,eleq 2,food 1.2,refi 1.2,petro 1.6,appl 1.6,grain 1.7,mach 1.2,chip .6,steel .4,aero .3,arms 1.6,hosp .9,soft 1.1,glass 1.2,tre .5,rub 1,fin .8|.21;.5;.45;.35
ISL|ISK|NHF|fish 8,alu 8,hosp 2.6,pren 3,pass 2.2,soft 1.2,pharma 1,med 1.4,car .05,parts .05,steel .05,mach .3,refi .05,petro .05,chip .05,elec .1,aero .05,text .1,arms .05,paper .1,bat .05,metal .5|.12;.15;.2;.15
IRL|EUR|EZ|pharma 8,soft 5,med 4,chip 3.4,fin 1.8,elec 1.6,meat 2.4,live 2.6,food 1.6,bev 1.8,pass 1.7,biz 1.7,car .05,parts .2,steel .05,mach .4,refi .3,petro .5,aero .4,tre .1,alu .6,paper .2,text .2,clo .1,furn .3,arms .05,constr .8,hchem 1.6,re .7|.09;.35;.45;.3
ITA|EUR|ENZH72|clo 3.6,mach 2.4,furn 2.4,text 2.4,food 1.4,bev 1.8,pharma 1.4,appl 1.8,glass 2.2,steel 1.7,car .8,parts 1.4,tre 1.9,aero 1.1,adva 1.7,arms 1.7,hosp 1.5,refi 1.2,hort 1.9,med 1.1,chip .5,elec .4,soft .7,fin .9,paper 1.4,hchem 1.5,petro .9,eleq 1.3,metal 1.2,tob .8|.2;.6;.68;.55
KOS|EUR||constr 1.7,food 1.1,metal 2,pcoal 2,furn 1.4,soft 1.3,biz 1,clo .9,car .05,steel .4,aero .05,chip .05,elec .05,pharma .05,mach .2,refi .05,petro .05,arms .05,bat .05,tre .05,hosp 1.2,retail 1.3|.33;.55;.58;.08
LVA|EUR|ENZH|saw 6,fore 5,furn 1.8,freight 1.7,pharma 1.2,food 1.2,soft 1.3,fin .9,glass 1.6,car .05,parts .6,steel .4,refi .05,chip .1,elec .8,mach .7,aero .1,arms .8,fish 2,tre .6,text .9,cem 1.2,petro .2|.21;.5;.45;.4
LTU|EUR|ENZH|furn 4,refi 3.4,fert 4,freight 2.8,food 1.6,med 1.7,soft 1.3,saw 2,petro 1.2,fin 1,parts 1,text 1.4,clo 1.2,car .05,steel .1,chip .2,elec 1,mach .8,aero .3,arms .9,tob 1.5,meat 1.4,cem 1.2,tre .8,grain 2|.23;.5;.45;.42
LUX|EUR|ENZH|fin 7,steel 2.4,biz 2,soft 1.4,freight 1.7,pass 1.4,tele 1.4,glass 1.5,parts .5,car .05,mach .4,refi .05,petro .4,chip .05,elec .1,pharma .1,aero .2,text .8,clo .05,furn .1,food .3,arms .05,bat .05,hosp .6,re 1,retail 1.5|.08;.35;.4;.3
MLT|EUR|EZH|hosp 2.2,media 5,soft 2.4,fin 2,biz 2.2,chip 1.6,pharma 1.6,freight 1.4,pass 1.6,car .05,steel .05,mach .2,refi .05,petro .1,elec .6,aero .8,text .1,tre .6,arms .05,paper .5,food .5,bat .05,constr 1.1,hort .5|.2;.5;.5;.3
MDA|MDL||bev 4,parts 3.4,clo 3,food 1.6,hort 2.2,soft 1.8,grain 1.7,furn 1.5,text 1.4,constr 1.2,car .05,steel .5,aero .05,chip .05,elec .2,pharma .5,mach .4,refi .05,petro .05,arms .1,tre .1,cem 1.4,bat .05,fin .9|.4;.65;.6;.15
MNE|EUR|N|hosp 4.4,constr 1.6,alu 1,pren 1.7,pcoal 1.4,bev 1.6,re 1.4,car .05,steel .4,mach .1,chip .05,elec .05,pharma .2,aero .05,refi .05,petro .05,parts .05,arms .5,tre .3,text .1,bat .05,food .7,saw 1.7|.32;.7;.66;.1
NLD|EUR|ENZH|mach 1.9,med 2.4,chip 2,hort 4,refi 3,petro 2.6,freight 2,food 1.7,meat 1.7,live 1.7,biz 1.5,fin 1.3,soft 1.4,tre 1.4,car .3,parts .5,pharma 1,steel 1,elec 1,eleq .8,aero .5,media 1.2,arms .4,adva .4,retail 1.2,hosp .7,bev 1.2,tob 1.5,text .5,health 1.1,renew .7,fert 1.7|.09;.75;.55;.72
MKD|MKD|N|parts 6,clo 3,metal 3,steel 2,eleq 3,tob 3,nonf 2,hort 1.6,soft 1.2,car .1,chip .05,elec .3,aero .05,pharma 1.2,mach .9,refi .1,petro .3,arms .8,furn 1.4,constr 1.1,hosp .8,food 1,bat .05|.31;.6;.58;.12
NOR|NOK|NHF|fish 7,alu 6,tre 2.8,pren 3,metal 2.4,refi 1.2,petro 1,mach .9,soft 1,fert 3,freight 1.6,car .05,parts .3,chip .1,elec .5,pharma .4,steel .4,clo .05,text .2,adva .9,arms 1,aero .1,saw 1,food .9,hosp .7,furn .7,fin .8,constr 1.1,pub 1.2,health 1.2|.13;.3;.35;.5
POL|PLN|ENH2|furn 4,bat 6,parts 2.4,car 1.5,appl 4.4,meat 2.4,food 1.6,tob 3,steel .9,coal 1.4,hort 1.9,freight 2.2,mach 1.1,tre 1.8,cem 1.8,glass 1.7,saw 1.9,eleq 1.5,metal 1.6,refi 1.2,biz 1.2,soft 1.1,aero 1.1,chip .15,pharma .6,elec 1.4,arms 2,adva .5,fin .8,hosp .6,paper 1.4,fert 2,hchem 1.6,bev 1.3,retail 1.2,constr 1.1,clo .9|.2;.5;.45;.42
PRT|EUR|ENZH|hosp 2.4,clo 3.4,text 2.6,paper 3,saw 2.6,parts 1.8,car 1.3,glass 2.4,furn 1.5,bev 1.7,refi 1.1,metal .6,soft 1.1,pren 1.7,fish 1.4,pharma .7,mach .8,chip .6,elec .7,aero .7,steel .7,cem 1.5,adva .1,arms .5,re 1.2,biz 1.1,rub 1|.18;.65;.45;.28
ROU|RON|ENH|car 3,parts 3.6,soft 1.8,refi 1.5,clo 1.8,grain 2.4,furn 1.7,saw 2,steel 1,alu 1.8,tre 1.7,appl 1.5,mach .9,elec .7,chip .1,pharma .7,aero .9,arms 1.4,adva .4,food 1.1,fert 1,hosp .7,constr 1.2,tob 1.7,bev 1.3,eleq 1.4,text 1,retail 1.2|.28;.5;.47;.35
RUS|RUB|BSTA2|refi 2.6,steel 3,arms 7,adva 6,fert 5,nfuel 8,metal 4,alu 4,aero 1.6,grain 2.4,petro 1.1,pnuc 1.7,tre 2,saw 1.7,fore 2,mach .8,car .6,parts .5,chip .3,elec .3,pharma .5,med .4,clo .4,appl .7,soft .8,fin .8,hosp .6,food 1.1,meat 1.3,paper .9,cem 1.2,media .7,robo 1,text .4,freight 1.5,pub 1.2,retail 1.1,constr 1.1,bat .2,renew .2|.35;.7;.75;.96
SRB|RSD||parts 3.6,car 1.6,metal 4,steel 2,arms 5,food 1.6,refi 1.4,soft 1.6,tob 3,furn 1.4,clo 1.5,rub 1,eleq 2.6,mach 1.2,appl 1.7,pharma .9,grain 1.9,hort 2,petro 1.2,constr 1.4,chip .1,elec .5,aero .8,hosp .6,adva .3,pcoal 1.7,tre .5|.26;.6;.65;.25
SVK|EUR|ENZH|car 8,parts 3.6,steel 3.4,elec 1.8,mach 1.5,refi 1.5,appl 1.7,alu 1.4,arms 2.4,eleq 1.7,pnuc 1.6,petro .8,tre .9,furn 1.3,paper 1.2,glass 1,soft .9,fin .7,chip .3,pharma .2,aero .2,adva .1,hosp .6,food .7,text .8,constr 1.2,clo .9|.15;.45;.45;.25
SVN|EUR|ENZH|pharma 5,car 1.6,parts 2.6,eleq 2.4,appl 4,mach 1.6,alu 1.8,steel 1.7,furn 1.4,saw 1.8,paper 1.4,med 1.1,freight 1.5,hosp 1,refi .05,chip .3,elec .6,aero .3,text 1.1,petro .9,arms .6,adva .05,soft .8,fin .7,rub 1|.22;.5;.4;.25
ESP|EUR|ENZH2|hosp 2.8,car 1.8,parts 1.3,hort 3.4,food 1.5,meat 2,glass 2.2,renew 2.4,refi 1.6,petro 1.2,pharma 1.2,tre 1.8,aero 1.2,adva .9,clo 1.3,cem 1.2,bev 1.6,fish 1.8,steel 1.2,mach .7,chip .15,elec .3,soft .9,fin .8,metal 1.3,re 1.2,arms 1,pren 1.4,appl .9,paper 1.1,text .9,med .5,eleq .9|.17;.75;.58;.5
SWE|SEK|ENH|car 2.6,parts 1.7,trucks 1,paper 4.4,saw 3.4,fore 3.6,steel 1.8,mach 1.9,pharma 2,tele 1.4,elec 2,soft 1.8,media 1.4,adva 2.4,arms 3,med 1.2,refi 1.3,eleq 1.2,chip .3,aero 1.6,furn 1.1,petro .8,res 1.4,hosp .7,text .4,clo .6,food .7,metal 1.4,pnuc 1.4,alu .6,biz 1.1|.1;.4;.55;.55
CHE|CHF|HF|pharma 6,fin 2.4,med 5,mach 1.6,food 1.4,tob 2,retail 1.3,biz 1.1,eleq 1.2,hosp .9,adva .5,arms 1.2,chip .7,elec 1,soft 1.1,metal 3,res 1.6,car .05,parts .2,steel .3,refi .2,petro 1.3,aero .8,text .5,clo .4,paper .4,tre .6,health 1.2,pass 1.1,cem .9,bev 1|.07;.4;.45;.5
UKR|UAH||grain 6,arms 7,adva 2,steel 4,food 2.2,soft 2.4,mach .8,nfuel 1,pnuc 2.6,fert .8,refi .3,oils 1,hort 1.6,tre .9,aero 1.4,petro .4,car .1,parts 1.4,clo 1.1,chip .1,elec .3,pharma 1,cem 1.3,saw 1.6,furn 1.6,tob 1.6,hosp .5,pub 1.8,health 1,constr .9,metal .4,alu .05,eleq 1,freight 1.3,fin .8,bat .1|.35;.6;.65;.82
GBR|GBP|N72|fin 2,biz 1.7,aero 4,adva 2.6,pharma 1.4,soft 1.6,media 1.8,bev 1.8,edu 1.3,car .9,parts .6,mach .6,steel .4,refi .8,petro .7,tre .8,chip .2,elec .4,med .9,arms 1.4,nfuel 2,text .5,clo .6,furn .8,food .9,hort .5,res 1.2,eleq .6,appl .4,metal .8,alu .2,re 1.2,hosp 1,health 1.1,fert .4,glass .7,bat .3|.1;.6;.57;.88
USA|USD|N72|soft 1.8,adva 4,aero 3.4,pharma 1.5,chip 1.6,media 1.8,fin 1.4,health 1.4,biz 1.2,med 1.5,refi 1.6,petro 1.4,arms 2,res 1.4,car 1,parts .8,mach .8,grain 2.4,live 1.4,meat 1.4,elec .9,steel .6,tre .5,alu .3,text .4,clo .3,furn .8,appl .7,paper 1.1,nfuel 1,renew .8,bat 1,edu 1.1,retail 1.1,glass .7,fert 1.2,cem .7,hosp .8,metal .5,hort 1.1,robo 1,advm 1.4,saw 1.2,re 1.1|.07;.7;.57;1
CHN|CNY|BS2|elec 4.4,steel 4,alu 5,metal 4,bat 7,bmat 7,renew 8,car 2,parts 1.8,mach 2.4,eleq 3,appl 3.6,tre 3.4,text 3.6,clo 2,chip 2,cem 4,glass 3.4,petro 2.4,fert 2.2,furn 1.8,med 1.1,pharma 1.1,refi 1.4,arms 2,adva 1.6,aero .5,advm 2.2,paper 1.6,constr 1.6,hchem .9,tele 1,soft 1.3,fin 1.2,food 1.1,tob 3,hosp .6,biz .7,media .6,health .7,res 1.4,re .8,retail .9,fish 2,hort 1.8,cfeit 4,nfuel 1|.13;.5;.66;.97
IND|INR|BS2|soft 6,pharma 4,refi 3.4,steel 2.4,text 3,clo 1.4,car 2,parts 2.2,mach 1.1,fert 2.4,biz 2.6,cem 2,petro 1.4,elec 1.4,chip .3,tele 1.4,arms 1.6,adva 2.4,aero .6,metal 1.2,alu 2.2,renew 1.8,food 1,fin 1.4,live 1.6,hchem 1.4,glass 1.2,med .8,paper .8,nfuel .8,tre .6,bat .3,cash 1.8,rice 1.6,media 1.2,hosp .6,appl .9,furn .5,eleq 1.4,constr 1.2,res 1,tob 1.4,pub .9,cfeit 1.5|.4;.6;.58;.68
JPN|JPY|72|car 4,parts 3,mach 2.6,chip 2.4,elec 1.4,robo 1,steel 3,bat 2.4,advm 3,eleq 1.8,med 1.4,tre 2.2,petro 1.4,pharma 1,refi 1.1,food 1.2,media 1.1,aero .5,adva 1,arms .5,glass 1.4,metal 1.6,alu .3,fish 1.4,rice 2.4,furn .4,clo .4,text .7,appl .7,soft .9,fin .8,hosp .8,health 1.1,res 1.4,constr 1.1,retail 1.2,hchem 1.1,paper 1.3,tob 1.2,renew .4|.09;.3;.46;.58
KOR|KRW|2|chip 8,elec 3.6,car 3.6,parts 3,tre 7,bat 6,steel 3.6,petro 4,refi 3,appl 2.4,mach 2,eleq 2,advm 2.4,bmat 4,adva 2,arms 3.4,hchem 1.6,pharma .9,med 1,media 1.4,text 1.2,clo .8,aero .5,res 1.8,constr 1.1,glass 1.3,soft 1,fin .9,hosp .7,food .8,metal 2.2,furn .5,nfuel 1.4,rice 2,tele 1.1,paper 1,renew .8,biz .7|.2;.3;.42;.68
CAN|CAD|N72|saw 2.4,fore 2.6,refi 1.3,alu 3.4,paper 1.8,car 1,parts 1.1,aero 1.7,grain 3,fin 1.4,re 1.5,soft 1.2,nfuel 2,fert 1.6,mach .6,steel .7,metal 1.4,pharma .7,media 1.1,food 1,petro .8,chip .2,elec .3,med .4,tre .7,adva .4,arms .8,bat .4,edu 1.1,health 1.1,constr 1.2,text .3,clo .3,furn .8,appl .3,hosp .7,live 1.6,meat 1.3|.12;.55;.52;.55
BRA|BRL|B2|grain 5,live 4,meat 3.4,cash 4,food 1.7,steel 1.8,paper 3,refi 2,aero 1.6,car 1,parts 1,petro .9,fert .6,mach .8,fin 1.5,cem 1.2,alu 1.2,metal .8,tob 1.6,clo 1,text 1,pharma .9,hchem 1.6,soft .7,media 1.1,arms .9,adva .4,chip .1,elec .6,appl 1,furn .9,tre .5,pren 1.6,saw 1.3,eleq .8,hosp .7,pub 1.2,bev 1.4,med .3,renew .7,nfuel .4|.33;.85;.7;.4
TUR|TRY|N2|clo 4,text 4.4,appl 3.4,car 2.2,parts 1.7,steel 3.6,cem 3.4,arms 4,adva 2.4,hosp 1.8,constr 1.4,furn 2,food 1.6,glass 2.4,refi 1.3,hort 2.6,mach 1.2,alu 1,tre 1.4,eleq 1.6,petro 1,pharma .7,chip .05,elec .4,aero .6,soft .7,fin 1,retail 1.4,freight 1.8,media .8,tob 1.6,paper 1,hchem 1.1,med .4,fert 1.1,metal 1,cash 1.5,cfeit 2.4|.3;.9;.72;.55
ISR|ILS||soft 4.4,chip 3,adva 5,med 2,arms 3,pharma 1.2,elec 1.6,aero 1.4,res 2.4,fert 2.4,hort 1.4,refi 1.4,petro 1,fin .9,eleq .5,car .05,parts .1,steel .1,mach .6,tre .1,text .3,clo .2,appl .1,alu .05,food .8,hosp .5,constr 1.1,re 1.2,paper .3,furn .5,pub 1.1,hort .9,bat .1,renew .5|.17;.4;.48;.93
IRN|IRR|BSO|petro 3,refi 2.4,steel 3.4,car 1.8,parts 1.5,cem 3,fert 2,arms 3,adva 2.4,nfuel 2,hort 2.8,metal 2,alu 1.4,pharma .8,glass 1.8,food 1.1,text .7,appl .9,mach .7,constr 1.1,chip .05,elec .1,soft .5,fin .6,hosp .4,aero .1,media .4,tre .3,med .3,biz .5,tele .9,smug 2|.36;.9;.72;.8
SAU|SAR|OC2|petro 5,refi 3,hosp 1.1,constr 1.5,cem 1.8,alu 2.4,fert 3,steel 1,fin .9,car .05,parts .1,mach .2,chip .05,elec .05,pharma .2,aero .1,adva .3,arms .5,text .1,clo .1,food .7,soft .5,pub 1.8,edu 1.4,tele 1.2,media .3,hort .5,water 1.6,appl .3,tre .2,paper .5,furn .4,retail 1,biz .6|.15;.4;.52;.45
ARE|AED|BC|alu 6,refi 2.4,freight 2.4,pass 4,hosp 2.4,fin 1.4,re 1.6,constr 1.6,petro 1.7,retail 1.8,cem 1.7,steel .9,arms 1,adva .4,soft .8,biz 1.2,car .05,parts .1,mach .3,chip .05,elec .1,pharma .3,aero .3,text .2,clo .5,food .8,glass 1,media .7,metal 1.6,tre .4,smug 2.4,appl .2,tele 1|.14;.85;.6;.5
QAT|QAR|C|petro 3,fert 6,alu 2.4,refi 1.6,constr 1.4,pass 3.4,fin 1,steel 1,media .8,hosp .9,car .05,parts .05,mach .1,chip .05,elec .05,pharma .05,aero .05,arms .05,adva .05,text .05,clo .05,food .3,soft .4,appl .05,paper .1,furn .1,pub 1.3,cem .8,tre .1|.12;.4;.45;.3
KWT|KWD|OC|refi 4,petro 2,pub 1.9,fin 1.2,constr .9,fert 1.4,car .05,parts .05,mach .1,chip .05,elec .05,pharma .05,aero .05,arms .05,adva .05,text .05,clo .1,food .6,soft .3,appl .05,steel .4,alu .1,paper .2,hosp .5,health 1,edu 1.3,tre .1,re 1.1|.17;.45;.45;.15
BHR|BHD|C|alu 8,fin 3,refi 4,petro 1.7,steel 1.6,fert 2,constr 1.2,hosp 1.2,car .05,parts .05,mach .2,chip .05,elec .05,pharma .1,aero .05,arms .05,adva .05,text .4,clo .3,food .5,soft .7,appl .1,tele 1.2,tre 1,paper .3,pub 1.1|.16;.4;.45;.15
OMN|OMR|C|refi 3,petro 3,alu 2.6,fert 3.4,steel 2.4,cem 1.4,freight 1.5,fish 2,constr 1.2,car .05,parts .1,mach .2,chip .05,elec .1,pharma .1,aero .05,arms .05,adva .05,text .1,clo .1,food .6,soft .4,hosp .8,glass 1,pub 1.5,metal .8,tre .5,fin .7|.18;.5;.42;.15
LIE|CHF|HF|fin 5,med 4,mach 4,biz 2,food 1,car .05,refi .05,steel .3,chip .3,elec 1,pharma .8,parts 3,aero .05|.05;.2;.2;.05
MCO|EUR||fin 5,re 4,hosp 4,biz 2.4,retail 1.6,hchem 1,car .05,refi .05,steel .05,mach .1,chip .05,elec .1,aero .05,pharma .5|.05;.3;.35;.05
SMR|EUR||fin 2,hosp 2,furn 2,glass 2.4,mach 1.5,retail 1.8,pharma .8,car .05,refi .05,steel .05,chip .05,aero .05|.08;.3;.3;.05
VAT|EUR||hosp 6,media 5,pub 4,edu 3,fin 2,car .05,refi .05,steel .05,mach .05,chip .05,elec .05,aero .05,pharma .05,grain .05,constr .5|.02;.1;.15;.05
AFG|AFN||live 2,hort 2.4,text 1.4,soft .05,chip .05,car .05,parts .05,aero .05,elec .05,pharma .05,med .05,mach .05,refi .05,petro .05,steel .1,adva .05,arms .2,fin .15,tele .8,edu .5,health .7,media .3,hosp .3,tre .05,bat .05,renew .05,nfuel .05,advm .05,biz .3,freight 1.2,cem .4,smug 5,dcrop 2|.6;.9;.74;.05
AGO|AOA|O|refi .3,cem 1.2,bev 1.6,fish 1.4,constr 1.4,car .05,chip .05,elec .05,aero .05,pharma .05,mach .05,soft .2,steel .3,arms .05,clo .3,petro .05,fin .6|.42;.55;.55;.08
ARG|ARS|2|grain 6,live 4,food 2.4,meat 2.4,bev 2,car 1.4,parts 1,steel 1.3,refi 1.6,petro 1,soft 1.4,pharma 1.2,nfuel 1.4,alu 1.4,mach .7,chip .1,elec .4,aero .3,arms .3,media 1.2,text .9,clo .9,appl 1,hosp .8,fert .7,adva .1,tob 1|.3;.6;.52;.35
ARM|AMD|A|soft 4,metal 3,gold 1,bev 3,tob 3,constr 1.4,food 1.2,hosp 1.4,clo 1,car .05,chip .3,elec .1,aero .1,refi .05,petro .05,steel .3,mach .2,pharma .4,arms .8,fin 1.2|.33;.5;.45;.25
ATG|XCD||hosp 7,re 1.6,constr 1.4,pass 2,edu 1.3,car .05,steel .05,mach .05,chip .05,elec .05,refi .05,pharma .05,aero .05,petro .05,text .05|.27;.6;.4;.03
AUS|AUD|2|fin 1.3,edu 1.5,re 1.4,live 2.4,meat 1.8,grain 2.6,alu 2.4,metal 1.7,constr 1.3,health 1.2,soft 1,bev 1.4,refi .3,steel .5,car .05,parts .2,mach .3,chip .05,elec .1,pharma .7,aero .3,petro .3,tre .4,adva .4,arms .7,med .7,text .1,clo .1,hosp .9,food 1,cem .7,paper .4,biz 1.1|.09;.5;.5;.68
AZE|AZN||refi 1.4,petro 1.5,alu 1.2,cash 1.5,constr 1.4,cem 1.6,text .7,food .9,car .05,parts .05,chip .05,elec .05,aero .05,pharma .05,mach .2,steel .5,arms .6,soft .3,hosp .8,fin .6,fert 1.2|.42;.65;.55;.35
BDI|BIF||cash 4,live 1.2,bev 2,soft .05,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,fin .5,hosp .4|.4;.45;.5;.02
BEN|XOF||cash 8,freight 1.8,retail 1.4,food 1,smug 3,soft .3,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .2,text .8|.45;.75;.55;.05
BFA|XOF||cash 7,live 1.8,gold 1,soft .2,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,text .4,bev 1|.4;.65;.6;.03
BGD|BDT||clo 8,text 6,rice 2.6,live 1.2,fish 2.4,pharma 1.6,cem 1.4,tob 1.5,steel 1,soft .7,food 1,glass 1,tre 1.4,elec .2,appl .8,car .05,parts .1,mach .2,chip .05,aero .05,refi .3,petro .1,constr 1.3,arms .1,hosp .4|.33;.6;.52;.2
BHS|BSD||hosp 8,fin 3,re 1.6,pass 1.6,car .05,steel .05,mach .05,chip .05,elec .05,refi .05,pharma .05,aero .05,petro .2,text .05|.25;.8;.5;.05
BLZ|BZD||hosp 5,cash 3,hort 2.4,fish 2,bev 1.4,car .05,steel .05,mach .05,chip .05,elec .05,refi .05,pharma .05,aero .05,petro .05,biz 1.4|.4;.75;.52;.03
BOL|BOB||metal 3,grain 2.4,food 1.3,gas 1,cem 1.3,refi 1,smug 2,soft .2,chip .05,car .05,aero .05,elec .05,pharma .3,mach .1,steel .5,petro .1,clo .8,hosp .7|.55;.75;.58;.1
BRB|BBD||hosp 5,fin 2.4,bev 2,biz 1.4,edu 1.3,car .05,steel .05,mach .05,chip .05,elec .1,refi .05,pharma .3,aero .05,petro .05|.3;.6;.4;.03
BRN|BND||refi 7,petro 5,fert 3,pub 1.8,car .05,steel .1,mach .05,chip .05,elec .05,pharma .05,aero .05,clo .1,hosp .5,fin .6|.24;.25;.3;.08
BTN|BTN||pren 7,hosp 1.5,cem 2.4,steel 2.4,constr 1.6,hort 1.4,soft .4,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,pub 1.6|.2;.25;.25;.03
BWA|BWP||salt 1,live 1.5,hosp 1.4,pub 1.8,fin 1,constr 1,soft .4,chip .05,car .05,parts .5,aero .05,elec .05,pharma .05,mach .1,refi .05,petro .05,steel .1,food .7|.26;.45;.42;.05
CAF|XAF||fore 3,saw 2,live 2,cash 1.4,soft .05,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,fin .3,tele .5|.45;.6;.68;.02
CHL|CLP||metal 5,hort 3.4,paper 3.4,fish 6,bev 2.4,saw 2.4,fin 1.2,pren 1.7,food 1.4,refi .8,bmat 3,car .05,parts .2,mach .4,chip .05,elec .1,aero .1,pharma .5,petro .3,steel .4,soft .9,clo .3,text .3,arms .2,hosp .8|.24;.55;.52;.25
CIV|XOF||cash 8,rubber 1,refi 2.4,food 1.7,cem 1.2,fin 1,freight 1.3,soft .5,chip .05,car .05,aero .05,elec .05,pharma .1,mach .1,petro .3,steel .3,text .6|.38;.75;.56;.08
CMR|XAF||cash 3,fore 3,saw 2.4,alu 1.7,food 1.1,bev 1.7,refi .3,cem 1,soft .5,chip .05,car .05,aero .05,elec .05,pharma .1,mach .1,petro .1,steel .4|.4;.65;.6;.08
COD|CDF||metal 6,live .7,bev 1,cem .6,fore 1.6,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,fin .4,tele .8|.48;.75;.75;.05
COG|XAF|O|refi 1,fore 3,saw 2,petro .1,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,steel .1,bev 1.2|.45;.55;.5;.03
COL|COP||cash 4,hort 2.4,refi 1.4,food 1.2,bev 1.5,clo 1.2,text 1,cem 1.3,petro .8,pharma .7,hosp 1.1,soft .8,media 1,car .6,parts .3,mach .3,chip .05,elec .2,aero .1,steel .5,arms .5,furn .7,appl .7,dcrop 6,smug 3|.35;.95;.79;.3
COM|KMF||cash 3,fish 2,hort 1.4,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,retail 1.4|.4;.4;.35;.02
CPV|CVE||hosp 5,fish 3,pass 1.7,clo 1,soft .7,chip .05,car .05,aero .05,elec .05,pharma .3,mach .05,refi .05,petro .05,steel .05,re 1.4|.33;.65;.35;.03
CRI|CRC||med 8,hort 4,cash 2.4,soft 2.4,biz 2.4,hosp 1.7,elec .5,food 1.2,car .05,parts .2,mach .2,chip .4,aero .3,pharma .6,refi .05,petro .2,steel .2,tre .05,pren 1.8|.25;.8;.55;.15
CUB|CUP||tob 5,health 2.4,edu 1.8,pharma 1.6,cash 1.5,hosp 1.4,bev 1.6,metal 1.7,refi 1,pub 1.7,soft .2,chip .05,car .05,aero .05,elec .1,mach .2,petro .1,steel .3,fin .4,media .5|.35;.35;.33;.35
DJI|DJF||freight 5,fin 1.3,constr 1.4,live 1,soft .3,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,food .3|.33;.65;.45;.03
DMA|XCD||hosp 3,edu 2.4,hort 2.4,hchem 1.4,car .05,steel .05,mach .05,chip .05,elec .05,refi .05,pharma .05,aero .05,petro .05|.28;.6;.35;.02
DOM|DOP||hosp 4,med 5,tob 5,clo 1.8,constr 1.6,cash 2,eleq 2,food 1.2,refi .4,bev 1.6,car .05,parts .1,mach .1,chip .05,elec .1,aero .05,pharma .5,petro .2,steel .7,soft .4,cem 1.6|.32;.8;.55;.1
DZA|DZD|O|refi 2,petro .6,fert 2.4,cem 2,steel 1.6,constr 1.6,pub 1.6,food .9,appl 1,car .1,parts .1,chip .05,elec .2,aero .05,pharma .7,mach .3,soft .2,hosp .3,arms .5,fin .6,clo .3|.3;.6;.47;.3
ECU|USD||hort 6,fish 8,cash 3,refi 1.1,food 1.7,saw 1.3,constr 1,cem 1.1,car .2,parts .1,chip .05,elec .1,aero .05,pharma .3,mach .1,petro .1,steel .5,soft .4,smug 3|.35;.98;.75;.1
EGY|EGP|B|refi 1.8,fert 5,cem 3,steel 2.6,hosp 1.6,text 1.8,clo 1.3,constr 1.8,hort 2.4,freight 2.4,petro 1.1,alu 1.7,glass 1.8,appl 1.4,food 1.2,car .3,parts .4,pharma 1,mach .4,chip .05,elec .5,aero .1,arms 1.3,soft .8,tele 1.2,re 1.5,media 1,fin .7,tob 1.5|.36;.6;.55;.35
ERI|ERN||nonf 2,live 1.4,fish 1,pub 1.8,soft .05,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,fin .4,bev 1.4|.4;.5;.45;.05
ETH|ETB|B|cash 4,live 2,grain 1.4,constr 2,pass 4,clo .7,cem 1.2,hort 1.8,food .8,soft .2,chip .05,car .1,aero .05,elec .1,pharma .1,mach .1,refi .05,petro .05,steel .4,pren 2|.38;.55;.55;.15
FJI|FJD||hosp 5,cash 2,bev 2.4,fish 2,clo 1,pass 2.4,soft .4,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .1,edu 1.2|.3;.45;.4;.04
FSM|USD||fish 8,pub 2.6,edu 1.8,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.25;.25;.25;.02
GAB|XAF|O|refi 1,saw 5,fore 5,metal 1.4,constr 1.1,soft .3,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,petro .1,steel .1,clo .05,pub 1.4|.4;.45;.47;.05
GEO|GEL||hosp 3.4,bev 4,hort 1.6,steel 1.8,fert 1.8,freight 2,constr 1.6,fin 1.4,soft 1.6,retail 1.6,car .1,parts .2,chip .05,elec .05,aero .5,pharma .8,mach .2,refi .2,petro .1,arms .5,clo .9|.4;.65;.48;.25
GHA|GHS||cash 6,gold 1,food .8,refi .5,alu .5,cem 1,constr 1.4,soft .8,fin .9,tele 1.4,edu 1.2,chip .05,car .1,aero .05,elec .05,pharma .5,mach .05,petro .1,steel .6|.4;.65;.55;.1
GIN|GNF||rice 1.7,live 1,fish 1,constr 1,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,alu .05|.42;.7;.57;.03
GMB|GMD||hosp 2.4,fish 2,hort 1,cash 1.4,soft .3,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,smug 2|.42;.65;.45;.03
GNB|XOF||cash 7,fish 2.4,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,smug 4|.45;.9;.55;.02
GNQ|XAF|O|petro 1.4,refi .1,fore 2,constr 1,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,steel .05,clo .05,pub 1.4|.38;.45;.47;.03
GRD|XCD||hosp 3.4,edu 5,cash 2,constr 1.4,car .05,steel .05,mach .05,chip .05,elec .05,refi .05,pharma .05,aero .05,petro .05|.27;.6;.33;.02
GTM|GTQ||clo 2.4,cash 5,hort 2.4,food 1.5,steel .8,retail 1.6,pharma .8,bev 1.4,soft .6,car .05,parts .1,mach .1,chip .05,elec .1,aero .05,refi .05,petro .5,glass 1,biz 1|.42;.92;.68;.12
GUY|GYD||oil 1,rice 5,cash 3,constr 2.4,fore 1.4,refi .05,fish 2,car .05,steel .05,mach .05,chip .05,elec .05,pharma .05,aero .05,petro .05,soft .2,hosp .6|.3;.75;.5;.03
HND|HNL||clo 5,cash 5,hort 2.4,parts 3,text 2,food 1.2,steel .5,tob 2,soft .4,car .05,mach .05,chip .05,elec .1,aero .05,refi .05,petro .1,pharma .3,fish 3,smug 2|.4;.96;.71;.08
HTI|HTG||clo 6,cash 1.4,hort 1.4,soft .05,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .1,fin .4,hosp .3,smug 4|.55;.9;.72;.02
IDN|IDR|B2|metal 8,cash 5,rubber 1,food 2,paper 3,clo 1.4,text 1.6,steel 1.7,cem 1.7,refi 1,fert 2,tob 5,car 1.4,parts 1,furn 1.4,bat 1,bmat 4,saw 2.4,fish 4,constr 1.8,petro .9,appl .9,elec .4,chip .1,mach .4,aero .2,soft .7,fin .8,pharma .8,hosp .7,tre .8,adva .2,arms .8,eleq .8,tele 1.3,hchem 1.2|.27;.5;.6;.3
IRQ|IQD|O|refi 1.8,pub 2,constr 1.4,cem 1.6,food .5,petro .3,fert .5,soft .1,chip .05,car .05,parts .05,aero .05,elec .05,pharma .1,mach .05,steel .4,arms .2,text .1,clo .2,fin .3,hosp .5,smug 3|.38;.75;.71;.15
JAM|JMD||hosp 4,alu 1,bev 2,cash 2,food 1.1,biz 1.7,fin 1.3,soft .6,car .05,mach .05,chip .05,elec .05,aero .05,refi .7,petro .05,pharma .1,steel .05,clo .2|.35;.9;.58;.1
JOR|JOD||fert 6,pharma 3,clo 4,hosp 2,health 1.4,soft 1.6,refi 1,cem 1.4,petro .6,car .05,parts .1,mach .3,chip .05,elec .1,aero .3,steel .8,food 1.1,fin 1.4,edu 1.2,arms .7,freight 1.4,pub 1.4|.25;.6;.45;.3
KAZ|KZT|SAT|metal 6,steel 1.7,grain 2.6,refi 1.4,nfuel 5,alu 1.5,constr 1.3,freight 2,petro .4,fert 1,car .7,parts .2,mach .4,chip .05,elec .05,aero .05,pharma .2,soft .5,food .9,hosp .5,fin .7,tre 1.2,clo .1,live 1.5,media .4,retail 1.4|.32;.65;.55;.35
KEN|KES||cash 5,hort 3,soft 1.6,fin 1.6,tele 2.4,hosp 1.4,cem 1.3,food 1.2,pren 2.4,clo 1,bev 1.4,edu 1.3,steel .5,refi .05,car .2,parts .1,chip .05,elec .1,aero .1,pharma .8,mach .1,petro .2,live 1.4|.34;.75;.65;.2
KGZ|KGS|STA|gold 1,metal 5,clo 3,live 2.4,hort 1.4,pren 2.4,constr 1.4,retail 1.6,soft .7,chip .05,car .1,aero .05,elec .05,pharma .05,mach .1,refi .6,petro .05,steel .05,smug 3|.4;.8;.55;.15
KHM|KHR||clo 8,rice 3.4,furn 1,parts 1.2,rubber 1,hosp 2.4,constr 1.7,cash 1.4,soft .2,chip .05,car .2,aero .05,elec .2,pharma .1,mach .05,refi .05,petro .05,steel .05,fin 1.2,renew 1.4,media .8|.45;.7;.68;.45
KIR|AUD||fish 8,pub 2.4,cash 1.4,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.25;.2;.2;.02
KNA|XCD||hosp 3.4,fin 3,edu 2.4,eleq 2,constr 1.6,car .05,steel .05,mach .05,chip .05,elec .4,refi .05,pharma .05,aero .05,petro .05|.25;.6;.35;.03
LAO|LAK||pren 8,nonf 2,cash 1.5,rubber 1,saw 1.5,clo 1.2,paper 1.4,rice 2.4,cem 1.6,soft .1,chip .05,car .05,aero .05,elec .3,pharma .1,mach .05,refi .2,petro .05,steel .5,smug 3,media .6|.35;.85;.62;.1
LBN|LBP||fin 1,retail 1.7,hosp 1.8,food 1.4,health 1.4,edu 1.4,hort 1.7,bev 1.4,cem 1.4,media 1.4,soft 1,clo .8,car .05,parts .05,mach .3,chip .05,elec .05,aero .05,refi .05,petro .1,steel .1,pharma .8,smug 3|.45;.7;.6;.35
LBR|LRD||rubber 1,cash 5,iron 1,gold 1,fish 1.4,freight 1.4,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.45;.7;.55;.02
LBY|LYD|O|refi 1.4,petro .5,fert 1.4,pub 2.2,cem .8,steel .6,constr 1,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,food .4,hosp .2,fin .4,smug 5,clo .05|.4;.85;.7;.15
LCA|XCD||hosp 6,hort 1.6,bev 1.4,car .05,steel .05,mach .05,chip .05,elec .1,refi .05,pharma .05,aero .05,petro .05|.28;.7;.42;.02
LKA|LKR||clo 7,cash 5,rubber 1,hosp 2.2,soft 1.5,rice 2,fish 1.6,parts .5,refi .5,food 1.1,car .05,mach .2,chip .05,elec .2,aero .05,pharma .3,steel .3,petro .05,glass 1.4,tele 1.1,bev 1.4,tre .8|.35;.65;.5;.15
LSO|LSL||clo 8,text 5,live 1.7,elec .4,hosp .5,soft .2,chip .05,car .05,aero .05,pharma .05,mach .05,refi .05,petro .05,steel .05,pub 1.8|.32;.45;.5;.02
MAR|MAD||car 5,parts 5,fert 7,hort 3,clo 3.4,text 1.6,hosp 2.2,aero 4,fish 3.4,food 1.4,eleq 2.4,cem 1.7,pren 1.7,biz 1.3,refi .05,chip .3,elec .5,pharma .8,steel .7,mach .3,petro .4,arms .2,soft .8,fin 1.3,freight 1.5,constr 1.3,dcrop 5,smug 2.4|.32;.8;.47;.3
MDG|MGA||cash 7,clo 4,metal 5,fish 3,rice 2.6,hosp 1,soft .7,chip .05,car .05,aero .05,elec .05,pharma .1,mach .05,refi .05,petro .05,steel .05,biz 1|.42;.6;.6;.03
MDV|MVR||hosp 8,fish 5,constr 1.8,pass 2,re 1.3,car .05,steel .05,mach .05,chip .05,elec .05,refi .05,pharma .05,aero .05,petro .05,soft .2,clo .05|.25;.45;.42;.03
MEX|MXN|2|car 5,parts 5,appl 4,elec 3,med 3,eleq 3,steel 1.8,mach 1,aero 1.5,food 1.4,bev 2.4,hort 2.6,refi 1.1,petro .8,cem 1.6,glass 1.6,hosp 1.8,clo 1.2,tre .6,metal 1.5,retail 1.5,pharma .7,soft .5,fin .8,media 1,chip .3,arms .2,adva .05,bat .3,dlab 6,dcrop 3,smug 4,cfeit 2,meat 1.3|.3;.97;.77;.35
MHL|USD||fish 7,pub 2.4,freight 4,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.25;.3;.25;.02
MLI|XOF||gold 1,cash 6,live 2.4,rice 2.4,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,text .3|.42;.8;.63;.03
MMR|MMK||rice 3,clo 5,fish 2,metal 1.6,cash 1,saw 1.4,hort 1.4,soft .1,chip .05,car .1,aero .05,elec .2,pharma .1,mach .1,refi .2,petro .1,steel .4,arms 1,hosp .2,fin .5,dcrop 8,dlab 8,smug 5,media .5|.5;.9;.81;.2
MNG|MNT||live 4,coal 1,metal .7,clo 1.4,cem 1,constr 1.2,refi .05,soft .5,chip .05,car .05,aero .05,elec .05,pharma .1,mach .05,petro .05,steel .4,text 1|.25;.45;.42;.08
MOZ|MZN||alu 8,cash 2,gas 1,fish 1.6,pren 2,cem .9,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .1|.42;.8;.63;.04
MRT|MRU||fish 7,live 2.4,iron 1,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .2|.35;.6;.47;.03
MUS|MUR||hosp 3.4,fin 2.4,clo 4,text 2,cash 1.5,biz 2,soft 1.4,food 1.4,fish 3,med 1.2,car .05,parts .05,mach .1,chip .05,elec .05,aero .05,refi .05,petro .05,steel .1,pharma .3|.22;.5;.4;.06
MWI|MWK||cash 4,tob 3,grain 1.7,hort 1,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.4;.5;.5;.02
MYS|MYR||chip 8,elec 5,petro 2.4,refi 1.7,rubber 1,cash 4,food 1.6,furn 2,med 1.5,appl 1.7,alu 2,renew 3,eleq 2,cem 1.2,car 1,parts .9,mach .9,pharma .3,steel 1.2,aero .6,fin 1,soft 1,hosp 1.2,clo .5,text .7,tre .8,adva .1,arms .1,constr .9,saw 1.8,glass 1.4,tele 1.2|.28;.6;.58;.3
NAM|NAD||fish 5,live 1.6,metal 2.4,uran 1,hosp 1.3,bev 1.6,pub 1.7,soft .3,chip .05,car .1,aero .05,elec .05,pharma .05,mach .1,refi .05,petro .05,steel .05,food .9|.27;.5;.45;.04
NER|XOF||live 3,grain 1.8,uran 1,soft .05,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .8,petro .05,steel .05,clo .05|.45;.8;.6;.02
NGA|NGN|O|refi 1.8,petro 1.4,cem 2,media 4,fert 2.4,tele 2.4,soft 1.1,food 1,fin .8,bev 1.4,live 1,cash 1.4,car .1,parts .05,chip .05,elec .1,aero .05,pharma .5,mach .05,steel .4,text .3,clo .8,arms .2,retail 1.5,smug 4,constr .8|.5;.85;.73;.3
NIC|NIO||clo 5,parts 4,cash 4,live 2.6,meat 3,gold 1,tob 4,fish 2.4,soft .2,car .05,mach .05,chip .05,elec .05,aero .05,refi .7,petro .05,pharma .1,steel .05|.42;.85;.6;.08
NPL|NPR||hosp 1.6,pren 5,rice 2,text 1.4,cem 1.7,constr 1.5,cash 1,steel .7,soft .8,chip .05,car .05,aero .05,elec .05,pharma .6,mach .05,refi .05,petro .05,edu 1.4|.38;.55;.5;.08
NRU|AUD||pub 3,fish 4,soft .05,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.2;.2;.2;.02
NZL|NZD||live 6,meat 8,hort 2.6,fore 4,saw 2,bev 1.7,fish 2,hosp 1.2,food 1.4,re 1.4,alu 1.8,edu 1.2,soft 1.1,paper 1,refi .05,car .05,parts .1,mach .5,chip .05,elec .2,pharma .3,aero .2,steel .4,petro .3,med 1,arms .1,pren 2|.1;.35;.35;.35
PAK|PKR|S|text 7,clo 5,rice 2.6,grain 1.6,cash 3,live 2.6,cem 2,fert 2.4,soft 1.2,med 1,refi .8,steel 1,arms 3,adva 2.4,nfuel 1,appl 1,pharma 1.2,food 1.2,car .5,parts .3,mach .3,chip .05,elec .4,aero .3,petro .4,tele 1.3,constr .8,fin .6,hosp .5,smug 3,hort 1.4|.4;.8;.64;.55
PAN|PAB||freight 8,fin 2.4,retail 2,constr 1.8,re 1.4,hosp 1.1,pass 2.4,biz 1.4,fish 1.8,hort 1.4,car .05,parts .05,mach .05,chip .05,elec .05,aero .1,refi .05,petro .05,steel .1,pharma .1,soft .5,clo .05|.45;.95;.68;.08
PER|PEN||metal 6,nonf 1,hort 4,fish 5,clo 1.6,text 1.4,food 1.4,refi 1.3,cem 1.3,cash 2.4,gold 1,hosp 1,car .05,parts .1,mach .2,chip .05,elec .05,aero .05,pharma .3,petro .3,steel .7,soft .4,tele 1.1,dcrop 4,smug 2|.5;.9;.64;.2
PHL|PHP||biz 5,chip 5,elec 1.8,soft 2,hort 2.4,cash 1.4,fish 2,food 1.6,rice 1.7,retail 1.5,eleq 2,constr 1.4,cem 1.2,bev 1.5,clo .6,car .5,parts .8,mach .2,aero .4,refi .3,petro .3,pharma .5,steel .6,tre 1,hosp 1.2,tele 1.3,tob 1.6,arms .1,saw .4|.32;.6;.68;.25
PLW|USD||hosp 5,fish 3,pub 2,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.2;.3;.3;.02
PNG|PGK||gas 1,gold 1,cash 4,fish 3.4,fore 4,refi .6,saw 1,metal .4,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,petro .05,steel .05|.4;.6;.6;.04
PRK|KPW||arms 8,adva 8,steel 1.4,coal 1,cem 1.8,text 1.4,clo 1.4,mach .7,rice 2,fert .8,nfuel 3,fish 1.4,pub 2.4,soft .6,chip .05,car .1,aero .1,elec .1,pharma .1,refi .1,petro .1,fin .2,hosp .2,media .5,retail .6,dlab 3,cfeit 3|.45;.6;.57;.88
PRY|PYG||grain 7,meat 4,live 4,pren 8,food 1.4,parts 1.4,clo 1,retail 1.5,cash 1.4,tob 2.4,soft .3,car .05,mach .1,chip .05,elec .05,aero .05,pharma .7,refi .05,petro .1,steel .3,dcrop 5,smug 6|.45;.92;.75;.08
PSE|ILS||hort 1.7,constr 1,retail 1.5,food 1.2,furn 1.4,edu 1.6,health 1.5,soft 1,clo .7,pharma .6,glass 1.5,car .05,chip .05,elec .05,aero .05,mach .05,refi .05,petro .05,steel .05,hosp .4,arms .4|.42;.45;.48;.3
RWA|RWF||cash 2.4,hosp 1.8,constr 1.8,pass 2.4,soft .9,gold 1,food .9,biz 1.2,chip .05,car .1,aero .05,elec .1,pharma .1,mach .05,refi .05,petro .05,steel .2,pub 1.3|.35;.45;.42;.1
SDN|SDG||gold 1,live 3,cash 2,oils 1,hort 1.2,refi .3,food .5,soft .05,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,petro .05,steel .05,arms 1,smug 4,fin .3,hosp .1|.5;.8;.67;.1
SEN|XOF||fish 4,fert 4,refi 1.6,cash 1.6,tele 1.7,cem 1.6,food 1.2,hosp 1.1,soft .8,gold 1,chip .05,car .1,aero .05,elec .05,pharma .2,mach .05,petro .3,steel .3,constr 1.3|.4;.65;.5;.08
SGP|SGD||chip 8,fin 3,refi 6,petro 4,freight 4,pharma 3,med 3,elec 2.4,soft 1.7,biz 1.9,mach 1.6,aero 1.6,tre 1.2,pass 1.8,car .05,parts .1,steel .05,text .05,clo .05,furn .1,food .5,res 1.4,hosp .9,media .9,adva .5,arms .6,re .8,cem .05,grain .05,hort .05|.1;.55;.35;.6
SLB|SBD||fore 8,fish 5,cash 2,gold 1,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.33;.35;.42;.02
SLE|SLE||iron 1,rice 2.6,cash 2,fish 2,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,smug 2|.45;.75;.55;.02
SLV|USD||clo 5,text 3,cash 2,food 1.4,biz 1.4,retail 1.5,hosp 1.6,fin 1.2,pharma .6,paper 1.4,car .05,parts .3,mach .05,chip 1,elec .2,aero .8,refi .05,petro .4,steel .3,soft .6|.4;.75;.5;.1
SOM|SOS||live 5,fish 1.4,hort 1,tele 2.4,fin .6,soft .05,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,smug 4|.5;.7;.68;.04
SSD|SSP||live 3,oil 1,soft .05,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,fin .2,hosp .2,clo .05|.5;.55;.63;.02
STP|STN||cash 6,fish 2,hosp 1.8,pub 1.7,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.35;.45;.28;.02
SUR|SRD||gold 1,rice 4,hort 1.4,fish 2,fore 3,saw 2,refi 2,car .05,mach .05,chip .05,elec .05,aero .05,petro .05,pharma .05,steel .05,soft .3|.35;.85;.55;.03
SWZ|SZL||cash 6,food 5,clo 4,saw 2.4,paper 1.4,bev 3,soft .2,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .4,steel .05,appl 1.5|.35;.5;.52;.02
SYC|SCR||hosp 7,fish 8,fin 1.7,re 1.4,tele 1.3,car .05,mach .05,chip .05,elec .05,aero .05,refi .05,petro .05,pharma .05,steel .05,food 1.5|.25;.65;.42;.03
SYR|SYP||hort 2.4,live 2,cash 1.4,text 1.7,clo 1.6,food 1.2,refi .8,cem 1.2,constr 1.3,fert .5,soft .2,chip .05,car .05,aero .05,elec .05,pharma .7,mach .1,petro .05,steel .4,fin .4,arms .5,dlab 3,smug 5|.5;.85;.66;.15
TCD|XAF||live 5,cash 2,oil 1,soft .05,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .8,petro .05,steel .05,clo .05|.45;.65;.57;.02
TGO|XOF||freight 3,cash 3,cem 2.4,fert 1,retail 1.4,fin 1.4,soft .3,chip .05,car .05,aero .05,elec .05,pharma .1,mach .05,refi .05,petro .2,steel .6|.4;.7;.52;.04
THA|THB||car 5,parts 4,hosp 3.4,elec 3.4,rubber 1,rice 3,food 2.6,appl 5,cash 4,petro 2.6,refi 2.2,fish 2.2,furn 1,clo 1.2,text 1.3,cem 1.7,chip 1.2,mach 1.2,meat 1.5,eleq 1.6,steel .9,pharma .5,med 1.2,aero .3,soft .4,fin .9,tre .4,paper 1.1,glass 1.4,arms .3,adva .05,tele 1,retail 1.3,bat .7,smug 2|.42;.85;.62;.25
TJK|TJS|ST|alu 5,pren 4,cash 3,hort 1.4,metal 2.4,live 1.4,cem 2,text 1,soft .2,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .1,petro .05,steel .05,smug 5|.4;.95;.58;.08
TKM|TMT||petro 2.4,fert 3,refi 2.4,cash 4,text 3.4,constr 1.6,cem 1.2,pub 1.6,soft .05,chip .05,car .05,aero .05,elec .05,pharma .05,mach .1,steel .2,hosp .1,fin .3|.35;.65;.5;.08
TLS|USD||cash 2.4,pub 2.4,constr 1.2,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.35;.4;.4;.03
TON|TOP||hort 2.4,fish 2,hosp 2,constr 1.5,pub 1.7,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.25;.4;.35;.02
TTO|TTD||petro 7,gas 1,fert 8,steel .3,fin 1.3,bev 1.6,food 1.2,refi .1,car .05,parts .05,mach .1,chip .05,elec .05,aero .05,pharma .1,soft .4,hosp .5,cem 1.4,smug 1.6|.32;.8;.57;.05
TUN|TND||parts 5,clo 5,eleq 5,hosp 1.7,fert 3.4,food 1.4,text 2,aero 3,hort 2.4,elec 1.7,soft 1.4,cem 1.4,pharma 1,refi .5,car .1,mach .6,chip .1,petro .5,steel .6,furn 1,edu 1.2,smug 2|.34;.6;.45;.2
TUV|AUD||pub 3,fish 7,media 3,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.2;.15;.15;.02
TWN|TWD||chip 8,elec 5,petro 2,mach 1.9,refi 1.2,appl .5,eleq 2,steel 1.6,med 1,text 1.7,parts 1.2,car .6,tre .8,bmat 1.6,bat .7,adva 1.6,arms 1.6,aero .4,pharma .4,glass 1.4,advm 2.4,soft .7,fin 1.1,hosp .7,constr .7,food .7,clo .3,furn .5,paper 1,metal 1.4,hchem .9,res 1.6,retail 1.1,alu .2|.24;.35;.45;.72
TZA|TZS||cash 3,gold 1,hosp 2.4,live 1.7,constr 2,cem 1.4,rice 1.6,food .9,freight 1.4,soft .3,chip .05,car .05,aero .05,elec .05,pharma .1,mach .05,refi .05,petro .05,steel .4|.42;.75;.55;.05
UGA|UGX||cash 5,hort 2,live 1.4,fish 2,gold 1,food 1,bev 1.4,constr 1.3,tele 1.4,soft .4,chip .05,car .05,aero .05,elec .05,pharma .2,mach .05,refi .05,petro .05,steel .6|.36;.7;.63;.08
URY|UYU||live 7,meat 5,paper 7,soft 3,grain 4,fore 4,food 1.7,hosp 1.5,fin 1,rice 5,saw 1.6,refi .8,car .1,parts .6,mach .1,chip .05,elec .05,aero .05,pharma .8,petro .3,steel .1,bev 1.4,re 1.2,pren 1.8|.24;.7;.45;.15
UZB|UZS|S|cash 6,text 5,gold 1,car 4,parts 1.2,metal 4,fert 2.4,hort 3,cem 2,clo 2.4,constr 1.5,appl 1.4,refi .5,petro 1.6,eleq 1.5,soft .7,chip .05,elec .1,aero .1,pharma .4,mach .5,steel .7,hosp .7,fin .7,live 1.6|.42;.8;.55;.2
VCT|XCD||hosp 3,hort 2.4,food 1.4,constr 1.6,car .05,steel .05,mach .05,chip .05,elec .05,refi .05,pharma .05,aero .05,petro .05|.3;.75;.42;.02
VEN|VES|O|refi 1.8,petro .7,steel .4,alu .4,fert .8,food .7,bev 1.1,car .05,parts .05,chip .05,elec .05,aero .05,pharma .2,mach .05,soft .3,fin .4,media .5,arms .2,gold 1,smug 6,cash .9|.5;.95;.69;.2
VNM|VND||elec 8,clo 6,furn 5,text 3,rice 3.4,cash 5,fish 4.4,steel 1.8,cem 3.4,appl 2.4,eleq 2.6,saw 2,rubber 1,chip 1.2,refi 1,food 1.4,med .8,mach .7,parts 1.2,car .8,renew 2.4,tre .9,petro .7,pharma .4,aero .05,soft 1,hosp 1.1,constr 1.3,fert 1.6,arms .7,fin .8,paper 1,tob 1.7,plast 1|.3;.65;.62;.45
VUT|VUV||hosp 4,cash 2,fish 2,fin 1.4,constr 1.4,soft .1,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05|.3;.4;.35;.02
WSM|WST||hosp 2.6,fish 2,cash 1.4,hort 1.4,soft .2,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,refi .05,petro .05,steel .05,parts .1|.28;.35;.35;.02
YEM|YER||live 1.7,hort 1.7,fish 1.7,refi .4,cem .7,soft .05,chip .05,car .05,aero .05,elec .05,pharma .05,mach .05,petro .05,steel .05,arms 1,fin .3,smug 5|.5;.8;.65;.2
ZAF|ZAR|B2|metal 6,steel 1.7,car 2.6,parts 1.5,refi 1.2,petro 1.6,hort 2,bev 1.8,fin 1.9,paper 1.7,alu 3.4,arms 2,adva .9,food 1.1,pcoal 2,coal 1,mach .8,aero .3,pharma .6,chip .05,elec .1,soft .9,media 1.1,clo .4,hosp .8,nfuel .4,retail 1.3,cem .9,hchem 1.2,tre .5,biz 1.1,smug 2|.27;.8;.74;.35
ZMB|ZMW||metal 8,cash 1.6,grain 1.4,pren 2.6,cem 1.3,constr 1.2,soft .2,chip .05,car .05,aero .05,elec .05,pharma .05,mach .1,refi .3,petro .05,steel .5,food .9|.38;.55;.52;.04
ZWE|ZWG||tob 4,cash 4,metal 4,gold 1,crit 1,live 1.4,steel 1.6,edu 1.3,food .9,soft .3,chip .05,car .05,aero .05,elec .05,pharma .2,mach .1,refi .05,petro .05,bev 1.3|.55;.65;.6;.08
""".strip()
# Udziały w światowym wydobyciu w procentach (USGS Mineral Commodity Summaries 2025-26, World Nuclear Association; z pamięci autora, zaokrąglone).
# Złożone towary liczone wartościowo: nikiel+cynk+ołów, złoto+srebro+platynowce, potas+fosforyty+sól.
MINERALS = {
"uranium": "KAZ 39,CAN 24,NAM 12,AUS 8,UZB 7,RUS 5,CHN 3,NER 1,IND .9,USA .6,ZAF .3,UKR .5,PAK .07,IRN .05,BRA .1,HUN .01,ROU .01",
"iron_ore": "AUS 37,BRA 17.5,CHN 10,IND 11,RUS 3.6,IRN 3.6,ZAF 2.6,CAN 2.3,USA 1.9,UKR 1.6,GIN 1.5,SWE 1.1,KAZ .9,PER .8,CHL .7,MRT .7,TUR .5,MEX .4,LBR .3,SLE .3,MNG .3,MYS .2,VNM .25,PRK .2,NOR .1,AUT .1,DZA .1,VEN .1,NZL .1,BIH .05,SVK .01,EGY .02,GAB .05,LAO .1,FIN .02,AFG .01",
"copper_ore": "CHL 23,COD 14.8,PER 11.2,CHN 8,USA 4.7,IDN 3.8,RUS 4.2,AUS 3.4,KAZ 3.2,ZMB 3.6,MEX 3.1,CAN 2.1,POL 1.8,IRN 1.5,MNG 2,BRA 1.2,SRB 1.4,ECU .8,UZB .7,TUR .6,ESP .5,ARM .4,BGR .35,SWE .35,PNG .4,BWA .4,PHL .3,LAO .3,SAU .3,MMR .2,ZAF .2,MAR .2,PRT .12,FIN .12,MRT .1,IND .12,VNM .1,ERI .1,COL .05,NAM .05,GEO .05,PAK .1,COG .05,MKD .05,PRK .05,KGZ .05,ALB .04,DOM .03,TZA .03,OMN .05,GRC .02,ROU .005,CYP .005,ZWE .04,NOR .005,AZE .02,BOL .02",
"bauxite": "GIN 34,AUS 21,CHN 20,BRA 7,IND 5.5,IDN 5,JAM 1.3,RUS 1.3,SAU 1.1,KAZ .9,VNM .8,TUR .5,SLE .5,GHA .4,GRC .25,BIH .2,CIV .2,GUY .2,MYS .2,IRN .2,SLB .1,CMR .1,MNE .05,VEN .05,HRV .003,FRA .02,ITA .01,HUN .005,LAO .05,PAK .02",
"nickel_zinc_ore": "IDN 35,CHN 12,AUS 5.5,PER 5,PHL 5,RUS 4.5,IND 3.6,CAN 3.2,USA 2.6,MEX 2.6,BOL 1.7,BRA 1.6,KAZ 1.4,SWE 1,TUR 1,FIN 1,IRN 1,ZAF 1,COD .8,MMR .8,TJK .6,CUB .6,COL .6,PRT .5,PNG .5,MDG .5,POL .45,IRL .4,UZB .4,CIV .4,ERI .4,ZWE .3,BFA .3,GTM .3,ESP .3,DOM .3,MAR .3,PRK .3,PAK .2,MKD .2,MNG .2,NAM .2,VNM .15,BGR .15,GRC .1,SRB .1,SAU .1,ARG .1,LAO .1,ALB .05,KOS .05,MNE .05,BIH .05,HND .05,ROU .03,UKR .02,NOR .01",
"lithium": "AUS 34,CHL 19,CHN 18.5,ZWE 9,ARG 9,BRA 4,MLI 2,CAN 1.8,NAM 1,NGA .6,USA .4,FIN .25,PRT .15,RUS .1",
"cobalt": "COD 73,IDN 11.5,RUS 2.2,CAN 1.5,AUS 1.3,CUB 1.2,PHL 1.2,MDG 1,PNG 1,TUR .8,MAR .7,FIN .5,CHN .5,ZMB .4,USA .1,VNM .05,POL .01,ZAF .1,ZWE .05",
"rare_earths": "CHN 69,USA 12.5,MMR 7,AUS 3.6,THA 3,NGA 2,IND .7,RUS .6,BRA .7,MDG .5,LAO .3,VNM .1,MYS .1,CAN .05",
"precious_metals": "CHN 11.5,RUS 10,AUS 7.5,ZAF 6.5,CAN 5.5,MEX 5.5,USA 4.8,PER 4.2,GHA 3.7,KAZ 3.5,UZB 3.4,MLI 2.4,IDN 2.4,BFA 2.4,SDN 2,BRA 2,COL 1.8,ZWE 1.9,GIN 1.7,CHL 1.7,TZA 1.6,ARG 1.5,CIV 1.5,BOL 1.4,PNG 1.4,COD 1.2,TUR .9,PHL .9,VEN .8,SUR .8,KGZ .7,DOM .7,NIC .7,ECU .7,MNG .6,MRT .6,NER .6,POL .55,PRK .5,GUY .5,SEN .45,EGY .4,ETH .5,NGA .4,SWE .35,IND .35,SAU .35,FIN .3,IRN .3,LBR .3,LAO .3,TJK .3,NAM .3,MDG .3,UGA .3,SRB .25,BGR .25,GTM .2,MAR .2,GRC .15,NZL .2,TCD .2,MOZ .2,MMR .2,SSD .2,ARM .15,JPN .12,CMR .1,TGO .1,KEN .1,RWA .1,ZMB .1,MYS .1,THA .1,VNM .1,ESP .08,AZE .1,GEO .1,HND .1,SLE .1,ERI .1,CAF .1,BWA .1,AFG .05,CUB .05,FJI .05,KHM .05,BDI .05,DZA .03,SLB .05,PAK .05,KOR .02,ROU .02,DNK .01,UKR .01,SVK .01,GBR .01,PRT .02,SOM .02,TWN .001,CHE .001",
"titanium": "CHN 35,MOZ 19,ZAF 14,AUS 7,CAN 6,NOR 4.5,MDG 3,SEN 3,IND 2.5,VNM 2,USA 2,SLE 1.5,UKR .8,BRA .5,KEN .1,RUS .4,LKA .3,IRN .2,KAZ .2,MYS .1,PRK .2,THA .1",
"mineral_salts": "CHN 28,CAN 16,RUS 12.5,BLR 7.5,MAR 7.5,USA 6.5,JOR 4.4,DEU 4,ISR 3,SAU 2.2,LAO 2,BRA 1.5,IND 1.5,EGY 1.2,CHL 1.2,PER 1,AUS .9,TUN .8,TUR .6,SEN .6,ESP .6,MEX .6,ZAF .5,DZA .5,KAZ .5,VNM .5,GBR .4,NLD .4,POL .4,UZB .4,TGO .4,PAK .4,IRN .4,FIN .3,FRA .3,ITA .2,TKM .2,ROU .2,UKR .1,JPN .1,AUT .1,BGR .1,BGD .1,ETH .1,DNK .05,CHE .05,OMN .05,PRT .1,BHS .05,NAM .05,BWA .05,NRU .01,IRQ .05,SYR .05,ARG .1,COL .05,TWN .01",
}
# Udziały w światowej produkcji nielegalnej w procentach (na podstawie UNODC World Drug Report 2025, SOCTA 2025 i GI-TOC 2025; szacunek).
# Afgański zakaz upraw z 2022 r. przesunął produkcję opium do Mjanmy; konopie rosną wszędzie, więc resztę rozdziela ludność.
ILLEGAL = {
"opiates": "AFG 30,MMR 44,MEX 14,LAO 4,PAK 3,COL 2,IND 1,GTM .7,EGY .4,IRN .2,THA .2,VNM .1",
"cocaine": "COL 67,PER 20,BOL 11.5,ECU .6,HND .3,VEN .3,GTM .2,MEX .1",
"cannabis": "MAR 10,USA 12,MEX 7,AFG 6,PRY 5,PAK 4,LBN 3,NGA 5,COL 4,IND 4,ALB 2.5,ESP 3,CAN 3,ZAF 3,BRA 2,THA 2,KAZ 1,KGZ 1,JAM 1.4,GHA 1.4,ETH 1,KEN 1,COD 2.4,SWZ .8,LSO .8,MWI .8,TZA 1.2,NLD 1.4,GBR 1.4,DEU 1,FRA 1,ITA 1,TUR 1.4,EGY 1.2,SYR .6,NPL .8,RUS 1.4,UKR .7,AUS .8",
"synthetic_drugs": "MMR 27,MEX 21,CHN 9,NLD 7,IND 6,BEL 2.4,USA 3,SYR 2,LBN 1,THA 2,LAO 2,AFG 5,IRN 2,CAN 2,POL 1.4,CZE 1.4,DEU 1,RUS 2,UKR 1,NGA 1,ZAF .7,TUR .5,PRK .6,VNM .5,KHM .8,IDN .5,PHL .3,AUS .4,GTM .3,ESP .5,GBR .4",
"illicit_arms": "USA 24,RUS 11,TUR 5,CHN 6,UKR 5,IRN 6,LBY 4,SRB 2,BIH 1.5,ALB 1,KOS .6,MNE .5,YEM 2.4,SDN 2,SOM 1.4,AFG 3,PAK 3,IRQ 2,SYR 2.4,MMR 1.6,PHL 1,BRA 1.5,MEX 1,COL 1,PRK 2,BLR 1,BGR 1,ARE 1,ETH .7,SSD .8,COD 1,NGA .7,LBN .7,MDA .5,GEO .2,ISR .6,CZE .4,SVK .3,HRV .3,MLI .5,NER .3",
}
CUR = """ALL lek albański|Albanian lek;EUR euro|euro;BYN rubel białoruski|Belarusian ruble;BAM marka zamienna|convertible mark;CZK korona czeska|Czech koruna;DKK korona duńska|Danish krone;HUF forint|Hungarian forint
ISK korona islandzka|Icelandic króna;MDL lej mołdawski|Moldovan leu;MKD denar macedoński|Macedonian denar;NOK korona norweska|Norwegian krone;PLN złoty|Polish złoty;RON lej rumuński|Romanian leu;RUB rubel rosyjski|Russian ruble
RSD dinar serbski|Serbian dinar;SEK korona szwedzka|Swedish krona;CHF frank szwajcarski|Swiss franc;UAH hrywna|Ukrainian hryvnia;GBP funt szterling|pound sterling;USD dolar amerykański|US dollar;CNY juan|Chinese yuan
INR rupia indyjska|Indian rupee;JPY jen|Japanese yen;KRW won południowokoreański|South Korean won;CAD dolar kanadyjski|Canadian dollar;BRL real|Brazilian real;TRY lira turecka|Turkish lira;ILS nowy szekel|new shekel
IRR rial irański|Iranian rial;SAR rial saudyjski|Saudi riyal;AED dirham ZEA|UAE dirham;QAR rial katarski|Qatari riyal;KWD dinar kuwejcki|Kuwaiti dinar;BHD dinar bahrajński|Bahraini dinar;OMR rial omański|Omani rial
AFN afgani|Afghan afghani;AOA kwanza|Angolan kwanza;ARS peso argentyńskie|Argentine peso;AMD dram|Armenian dram;XCD dolar wschodniokaraibski|East Caribbean dollar;AUD dolar australijski|Australian dollar;AZN manat azerbejdżański|Azerbaijani manat
BIF frank burundyjski|Burundian franc;XOF frank CFA (BCEAO)|West African CFA franc;XAF frank CFA (BEAC)|Central African CFA franc;BDT taka|Bangladeshi taka;BSD dolar bahamski|Bahamian dollar;BZD dolar belizeński|Belize dollar
BOB boliviano|Bolivian boliviano;BBD dolar barbadoski|Barbadian dollar;BND dolar brunejski|Brunei dollar;BTN ngultrum|Bhutanese ngultrum;BWP pula|Botswana pula;CLP peso chilijskie|Chilean peso;CDF frank kongijski|Congolese franc
COP peso kolumbijskie|Colombian peso;KMF frank komoryjski|Comorian franc;CVE escudo Zielonego Przylądka|Cape Verdean escudo;CRC colón kostarykański|Costa Rican colón;CUP peso kubańskie|Cuban peso;DJF frank dżibutyjski|Djiboutian franc
DOP peso dominikańskie|Dominican peso;DZD dinar algierski|Algerian dinar;EGP funt egipski|Egyptian pound;ERN nakfa|Eritrean nakfa;ETB birr|Ethiopian birr;FJD dolar fidżyjski|Fijian dollar;GEL lari|Georgian lari;GHS cedi|Ghanaian cedi
GNF frank gwinejski|Guinean franc;GMD dalasi|Gambian dalasi;GTQ quetzal|Guatemalan quetzal;GYD dolar gujański|Guyanese dollar;HNL lempira|Honduran lempira;HTG gourde|Haitian gourde;IDR rupia indonezyjska|Indonesian rupiah
IQD dinar iracki|Iraqi dinar;JMD dolar jamajski|Jamaican dollar;JOD dinar jordański|Jordanian dinar;KZT tenge|Kazakhstani tenge;KES szyling kenijski|Kenyan shilling;KGS som|Kyrgyz som;KHR riel|Cambodian riel;LAK kip|Lao kip
LBP funt libański|Lebanese pound;LRD dolar liberyjski|Liberian dollar;LYD dinar libijski|Libyan dinar;LKR rupia lankijska|Sri Lankan rupee;LSL loti|Lesotho loti;MAD dirham marokański|Moroccan dirham;MGA ariary|Malagasy ariary
MVR rupia malediwska|Maldivian rufiyaa;MXN peso meksykańskie|Mexican peso;MMK kiat|Myanmar kyat;MNT tugrik|Mongolian tögrög;MZN metical|Mozambican metical;MRU ouguiya|Mauritanian ouguiya;MUR rupia maurytyjska|Mauritian rupee
MWK kwacha malawijska|Malawian kwacha;MYR ringgit|Malaysian ringgit;NAD dolar namibijski|Namibian dollar;NGN naira|Nigerian naira;NIO córdoba|Nicaraguan córdoba;NPR rupia nepalska|Nepalese rupee;NZD dolar nowozelandzki|New Zealand dollar
PKR rupia pakistańska|Pakistani rupee;PAB balboa|Panamanian balboa;PEN sol|Peruvian sol;PHP peso filipińskie|Philippine peso;PGK kina|Papua New Guinean kina;KPW won północnokoreański|North Korean won;PYG guarani|Paraguayan guaraní
RWF frank rwandyjski|Rwandan franc;SDG funt sudański|Sudanese pound;SGD dolar singapurski|Singapore dollar;SBD dolar Wysp Salomona|Solomon Islands dollar;SLE leone|Sierra Leonean leone;SOS szyling somalijski|Somali shilling
SSP funt południowosudański|South Sudanese pound;STN dobra|São Tomé dobra;SRD dolar surinamski|Surinamese dollar;SZL lilangeni|Swazi lilangeni;SCR rupia seszelska|Seychellois rupee;SYP funt syryjski|Syrian pound;THB bat|Thai baht
TJS somoni|Tajikistani somoni;TMT manat turkmeński|Turkmenistan manat;TOP paʻanga|Tongan paʻanga;TTD dolar Trynidadu i Tobago|Trinidad and Tobago dollar;TND dinar tunezyjski|Tunisian dinar;TWD nowy dolar tajwański|New Taiwan dollar
TZS szyling tanzański|Tanzanian shilling;UGX szyling ugandyjski|Ugandan shilling;UYU peso urugwajskie|Uruguayan peso;UZS sum|Uzbekistani som;VES boliwar|Venezuelan bolívar;VND dong|Vietnamese đồng;VUV vatu|Vanuatu vatu
WST tala|Samoan tālā;YER rial jemeński|Yemeni rial;ZAR rand|South African rand;ZMW kwacha zambijska|Zambian kwacha;ZWG złoto Zimbabwe (ZiG)|Zimbabwe Gold"""
CUR = {x[:3]: tuple(x[4:].split("|")) for l in CUR.splitlines() for x in l.split(";")}
# Kursy, których Bank Światowy nie ma lub które mocno się zmieniły (szacunek na koniec 2026).
FX = dict(TWD=31.5, KPW=8900, IRR=1350000, VES=560, SYP=115, ZWG=26, SSP=4900, LBP=89500, LRD=185, CUP=24, ERN=15, TMT=3.5, YER=1600, SDG=3300, SOS=571, AFN=66, UAH=43.8, RUB=79, ARS=1480, NGN=1400, EGP=50, BYN=3.0, ETB=158, BOB=6.96, GHS=11.5,
          AOA=915, MMK=2100, LYD=6.4, MWK=1734, HTG=131, BTN=92.8, NPR=148.5, LSL=17.8, NAD=17.8, SZL=17.8, PAB=1, BIF=2980, IQD=1310, KZT=505, PKR=281, BDT=122.5)
def spec(s): return {ALIAS[a]: float(v) for a, v in (x.split() for x in s.split(",") if x) if a in ALIAS}
def shares(s): return {a: float(v) for a, v in (x.split() for x in s.split(","))}
def parse():
    d = {}
    for l in P.splitlines():
        iso, cur, bl, sp, sh = l.split("|"); s = list(map(float, sh.split(";")))
        d[iso] = dict(cur=cur, blocs=[BLOC[b] for b in bl], spec=spec(sp), shadow=dict(share_gdp=s[0], transit=s[1], organized_crime=s[2], cyber_offense=s[3]))
    return d
if __name__ == "__main__":
    d = parse(); print(len(d), "brak Full:", [f for f in FULL if f not in d], len(FULL)); print("waluty bez nazwy:", {v["cur"] for v in d.values()} - set(CUR))
    print("nieznane skróty:", sorted({x.split()[0] for l in P.splitlines() for x in l.split("|")[3].split(",") if x} - set(ALIAS)))
    for k, v in (MINERALS | ILLEGAL).items(): s = shares(v); print(k, round(sum(s.values()), 1), [a for a in s if a not in d])
