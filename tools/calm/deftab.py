import re
def rd(f):
    o={}
    for l in open(f):
        t=l.split()
        if len(t)<5 or t[0]!='F': continue
        r={}; k='x'
        for w in t[3:]:
            if re.fullmatch(r'-?(\d+\.?\d*|inf|NaN)',w): r.setdefault(k,[]).append(float(w))
            else: k=w
        o.setdefault(t[1],{})[t[2]]=r
    return o
