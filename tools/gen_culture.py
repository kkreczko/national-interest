"""Punkt wyjścia poglądów społeczeństw -> data/society/culture.json. Szacunki autorskie na podstawie ogólnej wiedzy o krajach.
Osie: econ (− lewica, + rynek), social (− postęp, + tradycja), auth (− wolność, + porządek), foreign (− otwartość, + suwerenizm)."""
import json, pathlib
C = """
ALB 5 40 20 -40;AND 10 5 0 -5;AUT -10 5 0 10;BLR -20 35 50 15;BEL -10 -30 -15 -20;BIH -10 45 15 5;BGR -5 35 15 5;HRV -5 30 5 0;CYP 0 35 5 0;CZE 10 -10 0 15;DNK -5 -50 -30 -5;EST 15 -10 -15 -5
FIN -10 -40 -20 -5;FRA -20 -25 5 15;DEU -10 -30 -15 -10;GRC -15 25 5 10;HUN -10 25 20 25;ISL -10 -55 -35 5;IRL -5 -25 -20 -25;ITA -5 15 10 15;KOS 5 40 15 -45;LVA 5 15 0 -5;LTU 5 25 0 -15;LUX 0 -30 -15 -40
MLT 5 10 0 5;MDA -10 40 15 0;MNE -10 30 10 -10;NLD 5 -45 -20 0;MKD -10 40 15 -5;NOR -10 -45 -25 5;POL -5 20 0 0;PRT -20 -10 -10 -20;ROU 5 45 15 0;RUS -15 30 55 55;SRB -15 35 30 35;SVK -15 25 15 20
SVN -15 -10 -10 -5;ESP -15 -35 -10 -20;SWE -10 -50 -25 -5;CHE 25 -15 -10 20;UKR 0 25 5 -25;GBR 0 -35 -5 10;USA 25 0 -5 15;CHN -15 10 55 40;IND -10 45 30 25;JPN -5 0 10 15;KOR 5 5 5 0;CAN -5 -40 -20 -15
BRA -10 20 15 5;TUR -5 40 30 35;ISR 10 10 15 25;IRN -15 35 25 20;SAU -5 65 55 20;ARE 25 50 50 -10;QAT 5 60 50 5;KWT -10 55 35 15;BHR 5 45 40 5;OMN 0 55 45 5
""".replace("\n", ";").split(";")
out = {}
for l in filter(None, map(str.strip, C)):
    k, *v = l.split(); out[k] = [int(x) / 100 for x in v]; assert len(v) == 4, l
p = pathlib.Path(__file__).resolve().parent.parent / "data/society/culture.json"
p.write_text(json.dumps(out)); print(len(out))
