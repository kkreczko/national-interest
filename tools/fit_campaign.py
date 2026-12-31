import csv, io, math, pathlib, re, zipfile, collections
import numpy as np
RAW=str(pathlib.Path(__file__).resolve().parent.parent/'data/raw/sway')+'/'
cpi=collections.defaultdict(list)
for r in csv.reader(open(RAW+'cpi.csv')):
    try: cpi[int(r[0][:4])].append(float(r[1]))
    except ValueError: pass
cpi={y:sum(v)/len(v) for y,v in cpi.items()}
def last(n):
    n=n.upper().replace('.',' ').replace('"',' ').replace("'",'')
    if ',' in n: s=n.split(',')[0]
    else:
        w=[x for x in re.split(r'[\s]+',re.sub(r',? (JR|SR|II|III|IV)\b','',n)) if x]
        s=w[-1] if w else ''
    s=re.sub(r'\b(JR|SR|II|III|IV)\b','',s)
    w=re.sub(r'[^A-Z ]','',s).split()
    return w[-1] if w else ''
money=collections.defaultdict(float)
for y in range(1980,2023,2):
    z=zipfile.ZipFile(RAW+'fec/weball%02d.zip'%(y%100))
    for l in io.TextIOWrapper(z.open(z.namelist()[0]),errors='replace'):
        f=l.rstrip('\n').split('|')
        if f[0][:1]!='H': continue
        party={'1':'D','2':'R'}.get(f[3]) or {'DEM':'D','DFL':'D','REP':'R'}.get(f[4])
        if not party: continue
        try: d=int(f[19] or 0)
        except ValueError: continue
        v=float(f[7] or 0)-float(f[8] or 0)
        k=(y,f[18],d,party,last(f[1]))
        money[k]=max(money[k],v)
        money[(y,f[18],None,party,last(f[1]))]=max(money[(y,f[18],None,party,last(f[1]))],v)
        inc=f[2]
        money[('ici',)+k]=inc
votes=collections.defaultdict(lambda:collections.defaultdict(float))
for r in csv.DictReader(open(RAW+'house.csv')):
    y=int(r['year'])
    if y<1980 or r['stage']!='GEN' or r['special']=='TRUE' or r['runoff']=='TRUE' or r['writein']=='TRUE': continue
    p={'DEMOCRAT':'D','DEMOCRATIC-FARMER-LABOR':'D','REPUBLICAN':'R'}.get(r['party'])
    if not p: continue
    try: v=float(r['candidatevotes'])
    except ValueError: continue
    if v>1: votes[(y,r['state_po'],int(r['district']))][(p,last(r['candidate']))]+=v
race={}
for k,c in votes.items():
    D=[(v,n) for (p,n),v in c.items() if p=='D']; R=[(v,n) for (p,n),v in c.items() if p=='R']
    if len(D)==1 and len(R)==1: race[k]=(D[0],R[0])
def m(y,s,d,p,n):
    for dd in ([d,1] if d==0 else [d]):
        if (y,s,dd,p,n) in money: return money[(y,s,dd,p,n)]
    return None
rows=[]
totals=[]
for (y,s,d),(D,R) in race.items():
    if (y+2)%10==2: continue
    b=race.get((y+2,s,d))
    if not b or b[0][1]!=D[1] or b[1][1]!=R[1]: continue
    ms=[m(y,s,d,'D',D[1]),m(y,s,d,'R',R[1]),m(y+2,s,d,'D',D[1]),m(y+2,s,d,'R',R[1])]
    if any(x is None for x in ms): continue
    f0,f1=(5000*cpi[t]/cpi[1990] for t in (y,y+2))
    totals.append((2*f0/(ms[0]+ms[1]+2*f0)));totals.append((2*f1/(ms[2]+ms[3]+2*f1)))
    rows.append((y,(s,d),math.log(b[0][0]/b[1][0])-math.log(D[0]/R[0]),
        [math.log(ms[2]+f1)-math.log(ms[0]+f0), math.log(ms[3]+f1)-math.log(ms[1]+f0)],
        math.log(D[0]/R[0]), D[0]/(D[0]+R[0])))
print('races',len(race),'pairs',len(rows))
ys=sorted({r[0] for r in rows})
def ols(X,Y,g):
    B=np.linalg.pinv(X.T@X); b=B@X.T@Y; e=Y-X@b
    M=np.zeros((X.shape[1],)*2)
    for k in set(g):
        i=[j for j,x in enumerate(g) if x==k]; u=X[i].T@e[i]; M+=np.outer(u,u)
    n=len(set(g)); return b,np.sqrt(np.diag(B@M@B)*n/(n-1))
Y=np.array([r[2] for r in rows]); g=[r[1] for r in rows]
fe=np.array([[float(r[0]==y) for y in ys] for r in rows])
d=np.array([r[3][0]-r[3][1] for r in rows])
b,se=ols(np.column_stack([d,fe]),Y,g); print('b %.4f se %.4f  95%% %.4f %.4f'%(b[0],se[0],b[0]-1.96*se[0],b[0]+1.96*se[0]))
two=np.array([r[3] for r in rows]); b,se=ols(np.column_stack([two,fe]),Y,g); print('D %.4f (%.4f)  R %.4f (%.4f)'%(b[0],se[0],b[1],se[1]))
win=np.array([r[4]>0 for r in rows]); ch=np.where(win,-two[:,1],two[:,0]); inc=np.where(win,two[:,0],-two[:,1])
b,se=ols(np.column_stack([ch,inc,fe]),Y,g); print('loser of the first meeting %.4f (%.4f)  winner %.4f (%.4f)'%(b[0],se[0],b[1],se[1]))
for f in ([y for y in ys if y<2000],[y for y in ys if y>=2000]):
    i=[k for k,r in enumerate(rows) if r[0] in f]; X=np.column_stack([d[i],fe[i][:,[ys.index(y) for y in f]]]); b,se=ols(X,Y[i],[g[k] for k in i]); print(f[0],f[-1],len(i),'b %.4f se %.4f'%(b[0],se[0]))
print('sd of residual',np.std(Y-np.column_stack([d,fe])@ols(np.column_stack([d,fe]),Y,g)[0]))

q=np.array(totals); print('floor of both sides as a share of the money of a race: median %.4f mean %.4f'%(np.median(q),q.mean()))
one=np.abs(two).ravel(); print('largest change of the money of one side that the pairs hold: 95%% %.3f 97.5%% %.3f 99%% %.3f most %.3f (natural logarithm)'%(*np.quantile(one,[.95,.975,.99]),one.max()))
wide=np.abs(d)>np.quantile(np.abs(d),.9); X=np.column_stack([d,d*wide,fe]); b,se=ols(X,Y,g); print('the widest tenth of changes: b differs by %.4f (%.4f)'%(b[1],se[1]))
