import json,sys,math,statistics as st
def load(f): f,_,n=f.partition('@'); return json.load(open(f))['runs'][int(n or 0)]['series']
def row(S,c):
    s=S[c]; n=min(12,(len(s['growth'])-1)//12)
    yr=lambda k:[100*sum(s[k][y*12+1:y*12+13])/12 for y in range(n)]
    g,i=yr('growth'),yr('inflation'); u=[100*v for v in s['unemployment']]
    du=[u[y*12+12]-u[y*12] for y in range(n)]
    ua=yr('unemployment'); mg=st.mean(g); v=sum((x-mg)**2 for x in g)
    ok=sum((x-mg)*(y-st.mean(du)) for x,y in zip(g,du))/v if v>0 else float('nan')
    gm=[100*x for x in s['growth']]; w=24
    d=[gm[k]-st.mean(gm[max(0,k-w):k+w+1]) for k in range(len(gm))][12:]
    def cor(l):
        a,b=d[:len(d)-l],d[l:]; ma,mb=st.mean(a),st.mean(b)
        q=math.sqrt(sum((x-ma)**2 for x in a)*sum((x-mb)**2 for x in b)); return sum((x-ma)*(y-mb) for x,y in zip(a,b))/q if q else 0.0
    ac=max(cor(l) for l in range(36,61,3))
    return [st.pstdev(g),st.pstdev(i),st.mean(abs(ua[k+1]-ua[k]) for k in range(n-1)),ok,ac,mg,st.mean(i)]
H=['sd growth','sd inflation','|d unemp|','Okun','autocorr 3-5y','mean growth','mean inflation']
runs=[(f,load(f)) for f in sys.argv[1:]]
cs=sorted(c for c in runs[0][1] if len(c)==3 and c.isupper() and 'inflation' in runs[0][1][c])
R={f:{c:row(S,c) for c in cs} for f,S in runs}
for j,h in enumerate(H):
    print('%-15s'%h,' | '.join('%s median %.2f mean %.2f'%(f.split('/')[-2]+f.partition('@')[2],st.median(R[f][c][j] for c in cs),st.mean(R[f][c][j] for c in cs)) for f,_ in runs))
print(); print('state '+'  '.join(H))
for c in cs: print(c,'  '.join('/'.join('%.2f'%R[f][c][j] for f,_ in runs) for j in range(len(H))))
