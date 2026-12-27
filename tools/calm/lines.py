import sys
def rd(f):
    o={}
    for l in open(f):
        t=l.split()
        if t and t[0]=='L': o[t[1],t[2]]=(float(t[4]),float(t[7]),float(t[9]))
    return o
a,b=rd(sys.argv[1]),rd(sys.argv[2])
for k in sorted(set(a)|set(b),key=lambda k:(k[0],-abs(b.get(k,(0,0,0))[0]))):
    x,y=a.get(k,(0,0,0)),b.get(k,(0,0,0)); print('%-9s %-22s world %.4f -> %.4f  largest month %.2f -> %.2f  own %.2f -> %.2f'%(*k,x[0],y[0],x[1],y[1],x[2],y[2]))
