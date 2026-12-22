"""Construct and check unit-time transform schedules. No solver required."""
def graph(m, r):
    g = {}
    names = lambda key: [(key,i) for i in range(m)]
    for i in range(m):
        for key in 'ADYB' + ('T' if i < r else ''):
            g[key,i] = []
        g['H',i] = [('A',i), ('Y',i)]
        g['E',i] = [('D',i), ('T' if i < r else 'Y',i)]
        g['U',i] = names('H')
        g['L',i] = names('E')
        g['Z',i] = [(key,i) for key in 'BYUL']
        g['Q',i] = names('Z')
        g['F',i] = [('Q',i), ('D',i)]
    return g

def schedule(m,r,p,advance=False):
    assert m>0 and 0<=r<=m and p>=2*m
    g=graph(m,r)
    rows=lambda keys: [job for job in g if job[0] in keys]
    ready=rows('AD')
    low=rows('B')
    early=[]
    if advance:
        a=max(0,3*m+r-p)
        b=max(0,5*m-2*p)
        early=ready[:a]+low[:b]
        ready,low=ready[a:],low[b:]
        assert len(early)==max(0,3*m+r-p,8*m+r-3*p)
    first=rows('YT')+ready
    waves=[first[i:i+p] for i in range(0,len(first),p)]
    waves += [rows('HE'),rows('UL')]
    for wave in waves:
        size=p-len(wave)
        wave.extend(low[:size])
        low=low[size:]
    if low: waves.append(low)
    waves += [rows('Z'),rows('Q'),rows('F')]
    done=set(early)
    for wave in waves:
        assert len(wave)<=p and len(set(wave))==len(wave)
        assert all(job not in done and set(g[job])<=done for job in wave)
        done.update(wave)
    assert done==set(g)
    # Longest chain from each job bounds its latest start.
    from functools import cache
    @cache
    def depth(j):
        return 1+max((depth(k) for k in g if j in g[k]),default=0)
    cold=[j for j in g if j not in early]
    bound=max(d+(sum(depth(j)>=d for j in cold)+p-1)//p-1 for d in range(1,7))
    assert len(waves)==bound
    return bound,len(early)

if __name__=='__main__':
    for m in range(1,10):
        for r in range(m+1):
            for p in range(2*m,4*m+2):
                schedule(m,r,p)
                schedule(m,r,p,True)
    print('workers,distinct,shared,rows_for_six_shared')
    for p in range(6,13):
        print(p,schedule(3,3,p)[0],schedule(3,0,p)[0],schedule(3,0,p,True)[1],sep=',')
