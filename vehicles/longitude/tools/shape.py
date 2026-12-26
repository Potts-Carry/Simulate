"""Exterior of the Citation Longitude (Model 700). Metres: x right, y forward, z up.

Origin: quarter chord of the MAC on the cabin centreline. `s` is metres aft of the nose.
Sources: certificate data sheet UK.TC.A.00068 issue 1 (span, length, height, area, MAC,
datum), Textron product page (wheelbase, tread, cabin width), photograph N862QS
(Commons, CC BY 4.0) for profiles. ESTIMATE marks values that no source states.
"""
import math
from bisect import bisect_right
MAC,LEMAC_FS=3.0224,10.2113
NOSE_FS=0.36            # ESTIMATE: from gear position and a usual nose-gear load
AC_S=LEMAC_FS+MAC/4-NOSE_FS
SPAN,LENGTH,HEIGHT=21.00,22.30,5.91
WHEELBASE,TREAD=9.63,2.95
NLG_S=1.92; MLG_S=NLG_S+WHEELBASE
FIN_TOP=3.58; GROUND=FIN_TOP-HEIGHT
R=83.25*0.0254/2
B2,YK,CR,CK,CT=10.0,3.4,4.95,2.78,0.80   # planform solved for the certified area and MAC
TI=math.tan(math.radians(26.8)); TO=math.tan(math.radians(28.6))
def lerp(t,x):
    ks=[k[0] for k in t]
    if x<=ks[0]: return t[0][1:]
    if x>=ks[-1]: return t[-1][1:]
    i=bisect_right(ks,x)-1; a,b=t[i],t[i+1]; u=(x-a[0])/(b[0]-a[0])
    p,q=t[max(i-1,0)],t[min(i+2,len(t)-1)]
    out=[]
    for j in range(1,len(a)):
        d=(b[j]-a[j])/(b[0]-a[0])
        def slope(l,m,r):
            if l is m or r is m: return d
            g=(m[j]-l[j])/(m[0]-l[0]); h=(r[j]-m[j])/(r[0]-m[0])
            return 0 if g*h<=0 else 2*g*h/(g+h)
        m0,m1=slope(p,a,b),slope(a,b,q); w=b[0]-a[0]
        out.append((2*u**3-3*u*u+1)*a[j]+(u**3-2*u*u+u)*w*m0+(3*u*u-2*u**3)*b[j]+(u**3-u*u)*w*m1)
    return tuple(out)
Z0=-0.65  # nose tip below the cabin centreline
# s, top, bottom (photograph), half width (ESTIMATE ahead of 4.4 and aft of 13)
BODY=[(0,0,0,0.0),(.03,.09,-.09,.10),(.13,.19,-.18,.21),(.34,.32,-.27,.33),(.68,.45,-.31,.45),(1.02,.58,-.33,.55),(1.71,.81,-.37,.72),
(2.09,.94,-.40,.80),(2.74,1.38,-.42,.91),(3.09,1.54,-.42,.965),(3.43,1.63,-.42,1.01),(3.9,1.69,-.41,1.05),(4.45,1.707,-.41,R),
(12.6,1.707,-.41,R),(13.9,1.70,-.39,1.0),(15.27,1.66,-.33,.90),(16.64,1.55,-.19,.75),(18.01,1.35,.14,.52),(18.69,1.20,.33,.38),(19.30,1.02,.57,.22),(19.38,.98,.62,.17)]
def ring(s,n=48):
    zt,zb,w=lerp(BODY,s); zt+=Z0; zb+=Z0
    k=(zt+zb)/2 if 4.4<s<12.7 else zb+(zt-zb)*(.5 if s>12 else .5-.06*max(0,min(1,(4.4-s)/2)))
    return [(w*math.sin(a),AC_S-s,k+((zt-k) if math.cos(a)>0 else (k-zb))*math.cos(a)) for a in (2*math.pi*i/n for i in range(n+1))]
class Part:
    def __init__(p,name,role,mat,joints=()): p.name,p.role,p.mat,p.joints,p.v,p.t=name,role,mat,list(joints),[],[]
    def poly(p,pts):
        b=len(p.v); p.v+=pts
        for i in range(1,len(pts)-1): p.t.append((b,b+i,b+i+1))
    def grid(p,rows,flip=False):
        b=len(p.v); m=len(rows[0]); p.v+=[q for r in rows for q in r]
        for i in range(len(rows)-1):
            for j in range(m-1):
                a,c=b+i*m+j,b+(i+1)*m+j
                for t in((a,a+1,c+1),(a,c+1,c)): p.t.append(t[::-1] if flip else t)
def split(poly,f):
    """Parts of a convex polygon where f>=0 and where f<0."""
    a,b=[],[]
    for i,p in enumerate(poly):
        q=poly[(i+1)%len(poly)]; u,v=f(p),f(q)
        (a if u>=0 else b).append(p)
        if (u>=0)!=(v>=0):
            t=u/(u-v); c=tuple(p[k]+t*(q[k]-p[k]) for k in range(3)); a.append(c); b.append(c)
    return a,b
def cut(poly,hole):
    """Pieces outside and the piece inside a convex outline in (s,z)."""
    out=[]
    for i,(s0,z0) in enumerate(hole):
        s1,z1=hole[(i+1)%len(hole)]
        ins,o=split(poly,lambda p:(s1-s0)*(p[2]-z0)-(z1-z0)*(AC_S-p[1]-s0))
        if len(o)>2: out.append(o)
        poly=ins
        if len(poly)<3: return out,None
    return out,poly
def ccw(h):
    A=sum(h[i][0]*h[(i+1)%len(h)][1]-h[(i+1)%len(h)][0]*h[i][1] for i in range(len(h)))
    return h if A>0 else h[::-1]
def oval(s,z,w,h,n=20,e=2.6):
    f=lambda c:math.copysign(abs(c)**(2/e),c)
    return [(s+w/2*f(math.cos(2*math.pi*i/n)),z+h/2*f(math.sin(2*math.pi*i/n))) for i in range(n)]
def frame(s0,s1,z0,z1,t=.012):
    return [[(s0,z0),(s0+t,z0),(s0+t,z1),(s0,z1)],[(s1-t,z0),(s1,z0),(s1,z1),(s1-t,z1)],[(s0,z0),(s1,z0),(s1,z0+t),(s0,z0+t)],[(s0,z1-t),(s1,z1-t),(s1,z1),(s0,z1)]]
WZ=1.09+Z0
def holes(side):
    z=lambda h:ccw([(s,q+Z0) for s,q in h])
    H=[("Glass",z([(2.12,.955),(2.80,1.06),(2.93,1.36),(2.80,1.60),(2.1,1.2)])),("Glass",z([(2.86,1.06),(3.46,1.14),(3.52,1.24),(3.44,1.37),(2.99,1.37)])),
       ("Frame",z([(2.03,.90),(2.86,1.0),(3.50,1.09),(3.58,1.24),(3.49,1.43),(2.95,1.43),(2.80,1.70),(2.0,1.2)]))]
    H+=[("Glass",ccw(oval(6.32+.64*i,WZ,.32,.38))) for i in range(7)]
    if side>0: H+=[("Glass",ccw(oval(11.4,WZ,.32,.38)))]+[("Seam",ccw(f)) for f in frame(9.90,10.42,WZ-.34,WZ+.36)]
    else: H+=[("Seam",ccw(f)) for f in frame(4.57,5.33,-.10+Z0,1.55+Z0)]
    return H
def fuselage():
    P={k:Part(*a) for k,a in {"Skin":("Fuselage/Skin","cabin_exterior","White"),"Radome":("Fuselage/Radome","nose_cowling","White"),"Nose":("Fuselage/Nose","nose_cowling","White"),
      "Glass":("Fuselage/Glazing","cabin_glass","Glass"),"Frame":("Fuselage/WindowFrames","cabin_exterior","Dark"),"Seam":("Fuselage/Seams","cabin_exterior","Dark"),"Apu":("Fuselage/ApuExhaust","cabin_exterior","Metal")}.items()}
    st=sorted({b[0] for b in BODY}|{.06,.09,.2,.27,.45,.55,.85}|{1.2+.12*i for i in range(27)}|{4.45+.25*i for i in range(33)}|{12.6+.3*i for i in range(22)}|{.47})
    n=72; rows=[ring(s,n) for s in st]; hs={1:holes(1),-1:holes(-1)}
    for i in range(len(st)-1):
        s=(st[i]+st[i+1])/2; base="Radome" if s<.47 else "Nose" if s<2 else "Skin"
        for j in range(n):
            q=[rows[i][j],rows[i][j+1],rows[i+1][j+1],rows[i+1][j]]; side=1 if j<n/2 else -1
            todo=[q]
            for name,h in hs[side]:
                if h and (max(p[0] for p in h)<st[i] or min(p[0] for p in h)>st[i+1]): continue
                nxt=[]
                for c in todo:
                    if name=="Glass" and s<3 and min(abs(p[0]) for p in c)<.028: nxt.append(c); continue
                    o,k=cut(c,h); nxt+=o
                    if k: P[name].poly(k)
                todo=nxt
            for c in todo: P[base].poly(c)
    P["Apu"].poly([p for p in rows[-1][:-1]][::-1])
    return list(P.values())
def fairing():
    # s, half width, top, bottom below the centreline
    T=[(5.6,.25,-1.0,-1.05),(6.2,.66,-.88,-1.13),(6.9,.98,-.66,-1.27),(7.6,1.15,-.48,-1.46),(8.2,1.24,-.38,-1.62),(9.6,1.26,-.38,-1.72),(11.8,1.24,-.42,-1.78),(12.9,1.12,-.5,-1.62),(14.0,.93,-.62,-1.36),(15.2,.62,-.78,-1.15),(16.2,.25,-.86,-.93)]
    p=Part("Fuselage/WingFairing","cabin_exterior","White"); rows=[]
    for i in range(54):
        s=5.6+i*.2; w,t,b=lerp(T,s); m=(t+b)/2+.12; row=[]
        for j in range(33):
            a=math.pi*2*j/32; e=2/2.5; f=lambda c:math.copysign(abs(c)**e,c)
            z=f(math.cos(a)); row.append((w*f(math.sin(a)),AC_S-s,m+(t-m if z>0 else m-b)*z))
        rows.append(row)
    p.grid(rows); return [p]
def foil(u,tc,cam=.012):
    y=5*tc*(.2969*math.sqrt(u)-.126*u-.3516*u*u+.2843*u**3-.1036*u**4); return y,cam*4*u*(1-u)
def section(le,c,tc,up,tw=0,lo=0.,hi=1.,n=18,cam=.012):
    """Closed ring round part of an aerofoil; up is the thickness direction, chord runs aft."""
    us=[lo+(hi-lo)*(1-math.cos(math.pi*i/n))/2 for i in range(n+1)]
    pt=lambda u,k:(lambda y,m:tuple(le[a]+[0,-1,0][a]*c*u+up[a]*c*(m+k*y-tw*u) for a in range(3)))(*foil(u,tc,cam))
    r=[pt(u,1) for u in us[::-1]]+[pt(u,-1) for u in us[1 if lo==0 else 0:]]; return r+[r[0]]
LE0=None
def wing_le(y):
    global LE0
    li=TI+.25*(CR-CK)/YK; lo=TO+.25*(CK-CT)/(B2-YK)
    raw=lambda q:li*q if q<YK else li*YK+lo*(q-YK)
    if LE0 is None:
        num=den=0
        for i in range(4000):
            q=(i+.5)*B2/4000; c=chord(q); num+=raw(q)*c*c; den+=c*c
        LE0=LEMAC_FS-NOSE_FS-num/den
    return LE0+raw(y)
def chord(y): return CR+(CK-CR)*y/YK if y<YK else CK+(CT-CK)*(y-YK)/(B2-YK)
def wing_z(y): return -1.20+math.tan(math.radians(3.0))*y  # dihedral ESTIMATE
def wing_section(y,side,lo=0.,hi=1.):
    return section((side*y,AC_S-wing_le(y),wing_z(y)),chord(y),.135-.035*min(1,y/6),(0,0,1),.0,lo,hi)
FLAP=(1.30,6.55); AIL=(6.75,9.05)
def solid(p,rows,flip):
    p.grid(rows,flip)
    for r,f in((rows[0],flip),(rows[-1],not flip)): p.poly((r[:-1])[::1 if f else -1])
def wing(side):
    S="Right" if side>0 else "Left"; out=[]; f=side<0
    skin=Part(f"Wing/{S}Panel","wing_structure","White")
    for a,b,h in((.6,FLAP[0],1),(FLAP[0],FLAP[1],.74),(FLAP[1],AIL[0],1),(AIL[0],AIL[1],.76),(AIL[1],9.45,1)):
        n=max(2,int((b-a)/.35)); solid(skin,[wing_section(a+(b-a)*i/n,side,0,h) for i in range(n+1)],f)
    out.append(skin)
    for nm,role,(a,b),h in(("Flap","flap",FLAP,.745),("Aileron","aileron",AIL,.765)):
        for k,(c,d) in enumerate([(a,YK-.01),(YK+.01,b)] if nm=="Flap" else [(a,b)]):
            p=Part(f"Wing/{S}{nm}{k+1}",f"{role}_{S.lower()}","White"); hp=lambda y:(side*y,AC_S-wing_le(y)-h*chord(y),wing_z(y))
            p.hinge=(hp(c),hp(d)); solid(p,[wing_section(c+(d-c)*i/6+(.01 if i==0 else -.01 if i==6 else 0),side,h,1) for i in range(7)],f); out.append(p)
    # winglet: a circular blend turning the panel up to 68 degrees, tip at half span
    w=Part(f"Wing/{S}Winglet","wing_structure","White"); y,z,s,c=9.45,wing_z(9.45),wing_le(9.45),chord(9.45); rows=[]; N=22; cant=0
    # path length 1.62 m scaled so the tip reaches SPAN/2
    def path(L):
        yy,zz,pts=9.45,wing_z(9.45),[]
        for i in range(N+1):
            u=i/N; an=math.radians(3+65*min(1,u/.7)**1.2); pts.append((yy,zz,an,u)); yy+=math.cos(an)*L/N; zz+=math.sin(an)*L/N
        return pts
    lo,hi=.5,4
    for _ in range(50):
        L=(lo+hi)/2
        if path(L)[-1][0]<SPAN/2: lo=L
        else: hi=L
    for yy,zz,an,u in path(L):
        rows.append(section((side*yy,AC_S-(s+L*u*(.62+.35*u)),zz),c*(1-.58*u),.095,(-side*math.sin(an),0,math.cos(an))))
    solid(w,rows,f); out.append(w)
    for y in(2.35,4.3,6.1):   # flap track fairings, positions read from photographs
        p=Part(f"Wing/{S}Track{int(y*10)}","wing_structure","White"); rr=[]
        for i in range(13):
            u=i/12; r=.095*math.sqrt(max(0,1-(2*u-1)**2))+1e-4; ctr=(side*y,AC_S-(wing_le(y)+chord(y)*(.60+.52*u)),wing_z(y)-.045*chord(y)-.05)
            rr.append([(ctr[0]+r*.6*math.sin(2*math.pi*j/12),ctr[1],ctr[2]+r*1.4*math.cos(2*math.pi*j/12)) for j in range(13)])
        p.grid(rr); out.append(p)
    return out
def tail():
    out=[]; hz=lambda s:None
    # fin: leading and trailing edges from the photograph (s,z above nose)
    le=lambda z:lerp([(1.0,15.1),(1.95,16.02),(2.58,16.72),(3.19,17.41),(3.8,18.11),(4.05,18.42),(4.17,18.70),(4.225,18.95)],z)[0]
    te=lambda z:18.95+(z-1.16)*(20.82-18.95)/(3.59-1.16)
    hl=lambda z:17.84+(z-1.36)*(19.73-17.84)/(3.55-1.36)
    
    def fs(z,lo,hi):
        c=te(z)-le(z); t=.11; return section((0,AC_S-le(z),z+Z0),c,t,(1,0,0),0,lo,hi,cam=0)
    fin=Part("Tail/Fin","cabin_exterior","White"); cut_at=lambda z:(hl(z)-le(z))/(te(z)-le(z))
    solid(fin,[fs(z,0,1) for z in(.9,1.1,1.25)],True); solid(fin,[fs(1.25+.23*i,0,cut_at(1.25+.23*i)) for i in range(11)],True)
    solid(fin,[fs(z,0,1) for z in(3.55,3.65,3.8,3.95,4.05,4.12,4.17,4.225)],True); out.append(fin)
    r=Part("Tail/Rudder","rudder","White"); zz=[1.27+.226*i for i in range(11)]
    solid(r,[fs(z,(hl(z)-le(z))/(te(z)-le(z))+.006,1) for z in zz],True); r.hinge=((0,AC_S-hl(1.36),1.36+Z0),(0,AC_S-hl(3.36),3.36+Z0)); out.append(r)
    d=Part("Tail/DorsalInlet","cabin_exterior","White"); rr=[]
    for i in range(15):
        u=i/14; s=14.6+2.6*u; r0=.14+.05*u; rr.append([(r0*math.sin(2*math.pi*j/20),AC_S-s,1.76+Z0+r0*math.cos(2*math.pi*j/20)) for j in range(21)])
    d.grid(rr); out.append(d)
    b=Part("Tail/Bullet","cabin_exterior","White"); rr=[]
    for i in range(25):
        u=i/24; s=18.55+3.27*u; r0=.17*min(1,(u/.25)**.5 if u else 0)*(1 if u<.75 else math.sqrt(max(0,1-((u-.75)/.25)**2)*.8+.05))+.003
        rr.append([(r0*math.sin(2*math.pi*j/20),AC_S-s,3.87+Z0+r0*1.15*math.cos(2*math.pi*j/20)) for j in range(21)])
    b.grid(rr); out.append(b)
    for side in(1,-1):
        S="Right" if side>0 else "Left"; HB=3.78; sl=lambda y:18.75+(21.20-18.75)*y/HB; hc=lambda y:2.30+(LENGTH-21.20-2.30)*y/HB
        sec=lambda y,lo,hi:section((side*y,AC_S-sl(y),3.92+Z0+.02*y),hc(y),.10,(0,0,1),0,lo,hi,cam=0)
        p=Part(f"Tail/{S}Stabiliser","cabin_exterior","White")
        for a,c,h in((.0,.25,1),(.25,3.55,.70),(3.55,HB,1)): solid(p,[sec(a+(c-a)*i/8,0,h) for i in range(9)],side<0)
        out.append(p); e=Part(f"Tail/{S}Elevator","elevator","White")
        solid(e,[sec(.26+(3.54-.26)*i/8,.706,1) for i in range(9)],side<0); hp=lambda y:(side*y,AC_S-sl(y)-.706*hc(y),3.92+Z0+.02*y); e.hinge=(hp(.26),hp(3.54)); out.append(e)
    return out
NAC=(2.02,.20)  # lateral offset ESTIMATE, height from photographs
def nacelle(side):
    S="Right" if side>0 else "Left"; out=[]
    def body(nm,mat,T,flip=False,role="cabin_exterior",n=40):
        p=Part(f"Engine/{S}{nm}",role,mat); p.grid([[(side*NAC[0]+r*math.sin(2*math.pi*j/n),AC_S-s,NAC[1]+r*math.cos(2*math.pi*j/n)) for j in range(n+1)] for s,r in T],flip); out.append(p)
    T=[(13.45,.50),(13.46,.54),(13.55,.58),(13.8,.63),(14.3,.675),(14.9,.68),(15.6,.64),(16.3,.55),(16.95,.44)]
    dense=lambda a,b,n:[(a+(b-a)*i/n,lerp(T,a+(b-a)*i/n)[0]) for i in range(n+1)]
    body("Cowl","White",dense(13.72,16.95,26)); body("InletLip","Metal",[(13.72,.475),(13.6,.465),(13.5,.475),(13.45,.50)]+dense(13.46,13.72,6))
    body("InletDuct","Dark",[(13.72,.475),(14.0,.45),(14.25,.437)],True); body("Nozzle","Metal",[(16.95,.44),(16.6,.44),(16.2,.42)],False); body("Core","Metal",[(16.2,.42),(16.2,.26),(16.7,.17),(17.05,.02)])
    body("Spinner","Dark",[(14.0,.004),(14.05,.05),(14.15,.10),(14.25,.13)])
    f=Part(f"Engine/{S}Fan","cabin_exterior","Metal")
    for k in range(22):
        a=2*math.pi*k/22; P=lambda r,da,s:(side*NAC[0]+r*math.sin(a+da),AC_S-s,NAC[1]+r*math.cos(a+da)); f.poly([P(.12,-.10,14.24),P(.435,-.02,14.22),P(.435,.17,14.34),P(.12,.12,14.32)])
    out.append(f)
    p=Part(f"Engine/{S}Pylon","cabin_exterior","White"); solid(p,[section((side*x,AC_S-14.2,.28),2.75,.10,(0,0,1),cam=0) for x in(.6,1.0,1.45)],side<0); out.append(p)
    return out
def wheel(p,x,y,z,r,w):
    prof=[(-w/2,r*.55),(-w/2,r*.86),(-w*.36,r*.97),(0,r),(w*.36,r*.97),(w/2,r*.86),(w/2,r*.55)]
    p.grid([[(x+a,y+b*math.sin(2*math.pi*j/28),z+b*math.cos(2*math.pi*j/28)) for j in range(29)] for a,b in prof],True)
def tube(p,a,b,r,n=12):
    d=[b[i]-a[i] for i in range(3)]; L=math.sqrt(sum(c*c for c in d)); d=[c/L for c in d]; h=(1,0,0) if abs(d[0])<.8 else (0,1,0)
    cr=lambda u,v:(u[1]*v[2]-u[2]*v[1],u[2]*v[0]-u[0]*v[2],u[0]*v[1]-u[1]*v[0]); u=cr(d,h); l=math.sqrt(sum(c*c for c in u)); u=[c/l for c in u]; v=cr(d,u)
    p.grid([[tuple(q[i]+r*(u[i]*math.cos(2*math.pi*j/n)+v[i]*math.sin(2*math.pi*j/n)) for i in range(3)) for j in range(n+1)] for q in(a,b)])
RM,RN=.355,.205  # tyre radii measured on the photograph
def gear():
    out=[]; yn,ym=AC_S-NLG_S,AC_S-MLG_S; zn,zm=GROUND+RN,GROUND+RM
    # retraction: joint angle per unit of the measured extension
    jn=("gear_position",(0,yn+.05,-1.02),(1,0,0),-1.95)
    t=Part("Gear/NoseTyres","cabin_exterior","Rubber",[jn]); h=Part("Gear/NoseHubs","cabin_exterior","Metal",[jn]); g=Part("Gear/NoseStrut","cabin_exterior","Metal",[jn])
    for x in(.115,-.115): wheel(t,x,yn,zn,RN,.13); tube(h,(x-.05,yn,zn),(x+.05,yn,zn),RN*.56,20)
    tube(g,(0,yn+.05,-1.0),(0,yn+.01,zn+.22),.05); tube(g,(0,yn+.01,zn+.24),(0,yn,zn),.035); tube(g,(-.12,yn,zn),(.12,yn,zn),.025); out+=[t,h,g]
    # the drag brace folds up about its aft end, which leaves the leg while the gear travels
    foot,top=(0,yn+.03,zn+.45),(0,yn-1.05,-1.03); fold=math.atan2(top[2]-foot[2],foot[1]-top[1])+.12
    b=Part("Gear/NoseBrace","cabin_exterior","Metal",[("gear_position",top,(1,0,0),-fold)]); tube(b,foot,top,.022); out.append(b)
    for side in(1,-1):
        S="Right" if side>0 else "Left"; X=side*TREAD/2; j=("gear_position",(X+side*.10,ym,-1.18),(0,1,0),-side*1.45)
        t=Part(f"Gear/{S}Tyres","cabin_exterior","Rubber",[j]); h=Part(f"Gear/{S}Hubs","cabin_exterior","Metal",[j]); g=Part(f"Gear/{S}Strut","cabin_exterior","Metal",[j])
        for d in(.19,-.19): wheel(t,X+d,ym,zm,RM,.20); tube(h,(X+d-.08,ym,zm),(X+d+.08,ym,zm),RM*.56,20)
        k=(X,ym+.42,zm+.12); tube(g,(X+side*.1,ym+.25,-1.15),k,.065); tube(g,k,(X,ym,zm),.055); tube(g,(X-.2,ym,zm),(X+.2,ym,zm),.035); tube(g,(X,ym+.02,zm+.05),(X+side*.08,ym+.12,-1.2),.04); out+=[t,h,g]
    return out
def details():
    """Antennas, probes, lights and the retracted-gear door outlines."""
    out=[]
    def blade(nm,s,z,h,c,mat="White",up=1):
        p=Part(f"Fittings/{nm}","cabin_exterior",mat); solid(p,[section((0,AC_S-s-h*.45*k,z+up*h*k),c*(1-.45*k),.12,(1,0,0),cam=0,n=8) for k in(0,.5,1)],up>0); out.append(p)
    blade("UpperAntenna",7.55,1.05,.27,.34); blade("LowerAntennaForward",6.0,-1.05,.24,.30,up=-1); blade("LowerAntennaAft",13.6,-1.40,.22,.28,up=-1)
    for side,nm,mat in((-1,"NavLeft","NavRed"),(1,"NavRight","NavGreen")):
        p=Part(f"Fittings/{nm}","wing_hardware",mat); y=9.62; tube(p,(side*y,AC_S-wing_le(9.45)-.10,wing_z(9.45)+.02),(side*y,AC_S-wing_le(9.45)-.22,wing_z(9.45)+.025),.025); out.append(p)
    p=Part("Fittings/Beacon","beacon_light","NavRed"); tube(p,(0,AC_S-9.2,1.04),(0,AC_S-9.2,1.12),.045); out.append(p)
    for side in(1,-1):
        p=Part(f"Fittings/Probe{'Right' if side>0 else 'Left'}","cabin_exterior","Metal"); x=side*.66; tube(p,(x-.03*side,AC_S-1.75,-.28),(x+.09*side,AC_S-1.72,-.28),.012); tube(p,(x+.09*side,AC_S-1.72,-.28),(x+.09*side,AC_S-1.54,-.28),.010); out.append(p)
    return out
def orient(p):
    """Turns a part's triangles to face the air: out of a solid, into a duct or the cabin."""
    c=[sum(q[k] for q in p.v)/len(p.v) for k in range(3)]; volume=0
    for t in p.t:
        a,b,d=([p.v[i][k]-c[k] for k in range(3)] for i in t)
        volume+=a[0]*(b[1]*d[2]-b[2]*d[1])+a[1]*(b[2]*d[0]-b[0]*d[2])+a[2]*(b[0]*d[1]-b[1]*d[0])
    hollow=p.name.endswith(("InletDuct","Nozzle","Lining"))
    flat=p.name.endswith(("Fan","ApuExhaust","/print","WindowReveals"))
    if not flat and (volume>0)==hollow: p.t=[t[::-1] for t in p.t]
    return p
def build():
    P=fuselage()+fairing()+tail()+gear()
    for s in(1,-1): P+=wing(s)+nacelle(s)
    import cockpit,controls
    return [orient(p) for p in P+cockpit.build()+controls.parts()+details() if p.t]
