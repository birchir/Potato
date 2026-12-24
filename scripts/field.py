"""Draws assets/field.png, the picture behind every page's title: a potato in the clouds, lit in 3D and drawn in digits.
Needs numpy, Pillow and a bold Geist Mono: python scripts/field.py GeistMono-Bold.ttf, then move field.png into assets."""
import sys, numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont
W,H,K=1800,640,2
SW,SH=W//K,H//K
hexa=lambda h:np.array([int(h[i:i+2],16) for i in (1,3,5)],float)/255
PAGE=hexa('#07080c')
Y,X=np.mgrid[0:SH,0:SW].astype(float); X=(X+.5)/100; Y=(Y+.5)/100   # 9 x 3.2 units, y down
nrm=lambda v:v/(np.linalg.norm(v,axis=-1,keepdims=True)+1e-9)
L=nrm(np.array([-.55,-.72,.62]))          # key light, top left, towards the viewer (+z)
def ramp(t,stops):
    t=np.clip(t,0,1); c=np.stack([hexa(c) for _,c in stops]); s=[s for s,_ in stops]
    return np.stack([np.interp(t,s,c[:,k]) for k in range(3)],-1)
smooth=lambda a,b,x:(lambda t:t*t*(3-2*t))(np.clip((x-a)/(b-a),0,1))
def blur(a,s):
    r=int(3*s)+1; k=np.exp(-.5*(np.arange(-r,r+1)/s)**2); k/=k.sum()
    for ax in (0,1):
        q=np.moveaxis(a,ax,0); q=np.pad(q,[(r,r)]+[(0,0)]*(q.ndim-1),'edge')
        a=np.moveaxis(sum(w*q[n:n+len(q)-2*r] for n,w in enumerate(k)),0,ax)
    return a
def sky():
    g=ramp((X-3.0)/6-(Y-1.2)/9,[(0,'#07080c'),(.3,'#0a1230'),(.65,'#10265f'),(1,'#1a41a6')]); return g
def cloud(img,cx,cy,w,h,seed,alpha=.95,lo='#23356f',hi='#d5d6e6',n=70):
    """A heap of balls lit from the top left; small ones sit on the outside like real cumulus"""
    r=np.random.default_rng(seed); z=np.full(X.shape,-9.); 
    for i in range(n):
        t=r.uniform(-1,1); top=(1-abs(t)**1.8)
        rad=h*(.16+.34*r.random()**1.6)*(.45+.55*top)
        x=cx+t*w; y=cy-r.random()**.7*top*h*.82; zz=r.uniform(-.3,.3)*h
        d=rad**2-(X-x)**2-(Y-y)**2
        z=np.maximum(z,np.where(d>0,zz+np.sqrt(np.maximum(d,0)),-9))
    m=(z>-8).astype(float)
    zf=np.where(m>0,z,-.3*h); zb=blur(zf,1.6)*.75+blur(zf,6)*.25
    gy,gx=np.gradient(zb,.01); N=nrm(np.stack([-gx,-gy,np.ones_like(gx)*.9],-1))
    lit=np.clip(N@L,0,1)*.8+.2*smooth(cy,cy-h,Y)
    a=blur(m,1.2)*alpha*(1-smooth(cy-.05*h,cy+.55*h,Y)*.55)
    c=ramp(lit,[(0,lo),(.35,'#4b5a94'),(.7,'#9397b8'),(1,hi)])
    return img+(c-img)*a[...,None]
def march(f,x0,x1,y0,y1,zmax=3,steps=110):
    """Hits of a distance function f(p) in a box, seen straight on: mask, points, normals, how shut in each spot is"""
    m=(X>x0)&(X<x1)&(Y>y0)&(Y<y1); p=np.stack([X[m],Y[m],np.full(m.sum(),zmax)],-1); live=np.ones(len(p),bool); hit=np.zeros(len(p),bool)
    for _ in range(steps):
        i=np.where(live)[0]
        if not len(i):break
        d=f(p[i]); p[i,2]-=d*.75; h=d<.003; hit[i[h]]=True; live[i[h|(p[i,2]<-zmax)]]=False
    q=p[hit]; e=.006; N=nrm(np.stack([f(q+e*np.eye(3)[k])-f(q-e*np.eye(3)[k]) for k in range(3)],-1))
    ao=np.ones(len(q))
    for s in (.06,.16,.32): ao-=np.clip(s-f(q+N*s),0,s)/s*.24
    sh=np.ones(len(q)); t=.05
    for _ in range(22):
        d=f(q+N*.02+L*t); sh=np.minimum(sh,np.clip(9*d/t,0,1)); t+=.07
    M=np.zeros(m.shape,bool); idx=np.where(m); M[idx[0][hit],idx[1][hit]]=True
    return M,q,N,np.clip(ao,.1,1),sh
def rot(a,ax):
    c,s=np.cos(a),np.sin(a); return np.array({'z':[[c,-s,0],[s,c,0],[0,0,1]],'x':[[1,0,0],[0,c,-s],[0,s,c]],'y':[[c,0,s],[0,1,0],[-s,0,c]]}[ax])
smin=lambda a,b,k:(lambda h:b*(1-h)+a*h-k*h*(1-h))(np.clip(.5+.5*(b-a)/k,0,1))
# each dent: where, how long, how wide, its turn, how deep. None alike, and most of the skin has none
DENTS=[(-.70,-.16,.085,.050,.5,.020),(.02,.20,.13,.070,-.5,.026),(.47,-.42,.07,.045,1.1,.018),(-.16,-.36,.05,.036,.2,.012),(.70,.02,.10,.060,.9,.022),(.30,-.12,.035,.030,0,.010),(-.42,.34,.07,.045,-.9,.018)]
def noise(q,seed,freq,octaves=3):
    """Uneven bumps with no repeat: waves in random directions on top of each other"""
    r=np.random.default_rng(seed); out=0
    for o in range(octaves):
        for _ in range(5):
            d=nrm(r.normal(size=3)); out=out+np.sin(q@d*freq*1.9**o*r.uniform(.7,1.3)+r.uniform(0,6.3))/5/1.9**o
    return out
def dent(q,u,v,a,b,t):
    """A short curved crease"""
    x,y=q[...,0]-u,q[...,1]-v; c,s=np.cos(t),np.sin(t); x,y=x*c+y*s,y*c-x*s; y=y+x*x*(1.2 if t>0 else -1.2)
    return x/a,y/b
def potato_sdf(c,s,R):
    def f(p):
        q=(p-c)@R/s
        d=smin(np.linalg.norm((q-[-.36,.09,0])/[.80,.66,.68],axis=-1)*.66-.66,np.linalg.norm((q-[.36,-.05,.02])/[.84,.80,.76],axis=-1)*.76-.76,.42)
        d=smin(d,np.linalg.norm(q-[.62,.30,.12],axis=-1)-.46,.30); d=smin(d,np.linalg.norm(q-[-.50,-.24,.10],axis=-1)-.46,.28)
        d=d+.050*noise(q,SEED,2.6)+.013*noise(q,9,9,2)
        for u,v,a,b,t,g in DENTS:
            x,y=dent(q,u,v,a,b,t); d=d+(q[...,2]>0)*g*(np.exp(-x*x-y*y)-.18*np.exp(-x*x-(y-1.9)**2))
        return d*s*.7
    return f
def skin(q,c,s,R):
    """Patchy skin, a little darker down in the dents"""
    o=(q-c)@R/s; k=1+.10*noise(o,3,4)+.07*noise(o,5,13,2)
    for u,v,a,b,t,g in DENTS:
        x,y=dent(o,u,v,a,b,t); k=k-7*g*np.exp(-x*x-y*y)
    return np.clip(k,.4,1.15)[:,None]
SEED=4
def paint(img,M,col,a=1.):
    lay=img.copy(); lay[M]=col; e=blur(M.astype(float),.7)[...,None]*a
    return np.where(M[...,None],lay,img)
SKIN=[(0,'#1b1a38'),(.22,'#4f3f55'),(.45,'#97765f'),(.7,'#d0b08a'),(1,'#f7ead2')]
def shade(N,ao,sh,stops,gain=1.):
    k=np.clip(N@L,0,1)*sh*ao; rim=np.clip(N@nrm(np.array([.8,.35,.15])),0,1)**2
    return np.clip(ramp((k*.86+.14*ao)*gain,stops)+rim[:,None]*hexa('#3d6be0')*.45*ao[:,None],0,1)
def big_potato():
    im=sky(); im=cloud(im,8.0,1.75,1.5,1.2,3,.8,n=80); im=cloud(im,5.0,1.0,.75,.45,11,.6,n=40); im=cloud(im,5.5,2.35,1.2,.7,5,.85)
    f=potato_sdf(np.array([6.85,1.2,0]),1.0,rot(-.32,'z')@rot(0,'y')); M,q,N,ao,sh=march(f,5.0,8.8,0,2.8)
    im=paint(im,M,shade(N,ao,sh,SKIN)*skin(q,np.array([6.85,1.2,0]),1.0,rot(-.32,'z')@rot(0,'y'))); im=cloud(im,7.4,2.72,1.9,.55,8,.96,n=100); return im
def digits(a,cell=8):
    """Bright digits on a soft copy of the picture, so light and shade stay readable"""
    big=Image.fromarray((np.clip(a,0,1)*255).astype('uint8')).resize((W,H),Image.LANCZOS)
    small=np.asarray(big.resize((W//cell,H//cell),Image.BOX)).astype(float); font=ImageFont.truetype(sys.argv[1],int(cell*1.3)); r=np.random.default_rng(1)
    base=np.asarray(big.filter(ImageFilter.GaussianBlur(cell*.55))).astype(float)*.56+PAGE*255*.44
    out=Image.fromarray(base.astype('uint8')); d=ImageDraw.Draw(out); R='.:1742053689'
    for y in range(small.shape[0]):
        for x in range(small.shape[1]):
            c=small[y,x]; lum=float(c@[.3,.55,.15])/255
            if lum<.045: continue
            n=int(np.clip(lum**.55*len(R)+r.random()*2-1,0,len(R)-1)); d.text((x*cell+cell/2,y*cell+cell/2),R[n],font=font,anchor='mm',fill=tuple(int(min(255,v*1.18+4)) for v in c))
    o=np.asarray(out).astype(float)/255; yy,xx=np.mgrid[0:H,0:W]
    k=smooth(620,980,xx)*(1-smooth(430,630,yy)); return Image.fromarray(((PAGE+(o-PAGE)*k[...,None])*255).astype('uint8'))
if __name__=='__main__':
    digits(big_potato()).quantize(256,dither=Image.Dither.NONE).save('field.png',optimize=True)
