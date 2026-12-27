import collections, sys
r=collections.defaultdict(dict); v=None
for l in open(sys.argv[1]):
    if l.startswith('V'): v=tuple(l.split()[1:3])
    elif l.startswith('G'):
        t=l.split(); r[v,t[2]][int(t[1])]={t[i]:float(t[i+1]) for i in range(3,len(t)-1,2)}
for (w,k),m in r.items():
    if 36 in m: print(w,k,'gap %.2f'%(100*((m[36]['real']/m[0]['real'])**(1/3)-m[36]['tfp']**(1/3))),'debt %.1f->%.1f infl %.1f jobless %.1f'%(m[0]['debt'],m[36]['debt'],m[36]['inflation'],m[36]['jobless']))
