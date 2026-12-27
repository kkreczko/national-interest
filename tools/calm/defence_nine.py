import sys
from deftab import rd
a,b=rd(sys.argv[1]),rd(sys.argv[2])
for y in ('2027','2000','2008','2014','2022'):
    top=list(b[y])[:50]; gap=[b[y][k]['defence'][1]-b[y][k]['defence'][0] for k in top]
    ch=[k for k in b[y] if any(abs(a[y][k][n][-1]-b[y][k][n][-1])>.005 for n in ('defence','health','education','police','administration','infrastructure'))]
    print(y,'fifty largest: worst gap %.3f'%max(map(abs,gap)),[k for k,g in zip(top,gap) if abs(g)>.005],'| states changed:',ch)
    for k in 'SOM YEM SYR PRK CUB ERI AFG SSD VEN'.split():
        if k in b[y]: p,q=a[y][k],b[y][k]; print('  ',k,'defence %.2f->%.2f (data %.2f)'%(p['defence'][1],q['defence'][1],q['defence'][0]),' '.join('%s %.2f->%.2f'%(n,p[n][-1],q[n][-1]) for n in ('health','education','administration','police','infrastructure','spending')),'| data health %.2f education %.2f'%(q['health'][0],q['education'][0]))
