#!/usr/bin/env python3
"""Draws the animated tray icons and writes src-tauri/src/tray_frames.rs.

Run from anywhere: python3 brand/tray-animations/generate.py
Standard library only. mac-*.png are 44 px monochrome templates, win-*.png are
32 px colour. Shapes are described in a 22-unit square.
"""
import math, struct, zlib
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
REPO = str(HERE.parent / 'concepts' / 'keycap-monogram')
N = 8
TAU = math.tau

def read(p):
    d = open(p,'rb').read(); i = 8; idat = b''
    while i < len(d):
        n = struct.unpack('>I', d[i:i+4])[0]; t = d[i+4:i+8]; c = d[i+8:i+8+n]
        if t == b'IHDR':
            w,h,bd,ct = struct.unpack('>IIBB', c[:10]); assert bd == 8 and ct == 6
        if t == b'IDAT': idat += c
        i += 12+n
    raw = zlib.decompress(idat); s = w*4; prev = bytearray(s); px = []; k = 0
    for y in range(h):
        f = raw[k]; r = bytearray(raw[k+1:k+1+s]); k += s+1
        for x in range(s):
            a = r[x-4] if x >= 4 else 0; b = prev[x]; c = prev[x-4] if x >= 4 else 0
            if f == 1: r[x] = (r[x]+a)&255
            elif f == 2: r[x] = (r[x]+b)&255
            elif f == 3: r[x] = (r[x]+(a+b)//2)&255
            elif f == 4:
                q = a+b-c; pa,pb,pc = abs(q-a),abs(q-b),abs(q-c)
                r[x] = (r[x]+(a if pa<=pb and pa<=pc else b if pb<=pc else c))&255
        px.append([tuple(r[x*4:x*4+4]) for x in range(w)]); prev = r
    return px

def png(img):
    h,w = len(img), len(img[0])
    raw = b''.join(b'\0' + bytes(v for p in row for v in p) for row in img)
    def ch(t,c): return struct.pack('>I',len(c)) + t + c + struct.pack('>I', zlib.crc32(t+c))
    return b'\x89PNG\r\n\x1a\n' + ch(b'IHDR', struct.pack('>IIBBBBB',w,h,8,6,0,0,0)) + ch(b'IDAT', zlib.compress(raw,9)) + ch(b'IEND', b'')

def blank(n): return [[(0,0,0,0)]*n for _ in range(n)]

def over(dst, x, y, rgb, a):
    r,g,b,da = dst[y][x]; da /= 255
    oa = a + da*(1-a)
    if oa <= 0: return
    dst[y][x] = tuple(round((c*a + d*da*(1-a))/oa) for c,d in zip(rgb,(r,g,b))) + (round(oa*255),)

def polar(x,y,deg,length):
    a = math.radians(deg)   # 0 = straight down, positive = forwards (right)
    return x + length*math.sin(a), y + length*math.cos(a)

# one stride as (thigh, shin) angles; the other leg is half a cycle behind
LEG = [(42,22),(18,8),(-6,-14),(-30,-52),(-38,-100),(-6,-106),(30,-62),(50,-10)]
ARM = [-45,-30,-5,25,45,30,5,-25]
BOB = [0,.5,-.1,-.7,0,.5,-.1,-.7]

def runner(f, w):
    b = BOB[f]; hip = (10.7, 11.4+b); neck = (13.1, 5.9+b)
    def leg(k):
        th,sh = LEG[k%N]; knee = polar(*hip,th,4.4); foot = polar(*knee,sh,4.4)
        return [(*hip,*knee,w*1.08),(*knee,*foot,w)]
    def arm(k):
        up = ARM[k%N]; sx,sy = neck[0]-.3, neck[1]+1.0
        el = polar(sx,sy,up,3.2); hand = polar(*el,up+80,3.0)
        return [(sx,sy,*el,w*.86),(*el,*hand,w*.82)]
    far = leg(f+4) + arm(f)
    near = leg(f) + arm(f+4)
    body = [(*hip,*neck,w*1.45), (14.5,2.9+b,14.5,2.9+b,2.0)]
    return far, body + near

def area_resize(src, size):
    n = len(src); out = blank(size); k = n/size
    for y in range(size):
        for x in range(size):
            acc = [0,0,0]; A = 0; W = 0
            for j in range(int(y*k), min(n, math.ceil((y+1)*k))):
                wy = min(j+1,(y+1)*k) - max(j,y*k)
                for i in range(int(x*k), min(n, math.ceil((x+1)*k))):
                    wt = wy*(min(i+1,(x+1)*k) - max(i,x*k))
                    r,g,b,a = src[j][i]; W += wt; A += wt*a
                    for c,v in enumerate((r,g,b)): acc[c] += wt*a*v
            if A: out[y][x] = tuple(round(v/A) for v in acc) + (round(A/W),)
    return out

def stamp(img, src, ox, oy):
    for y,row in enumerate(src):
        for x,p in enumerate(row):
            if p[3] and 0 <= y+oy < len(img) and 0 <= x+ox < len(img):
                over(img, x+ox, y+oy, p[:3], p[3]/255)

# shapes, in a 22-unit square
def seg(x1,y1,x2,y2,r): 
    def f(px,py,g):
        dx,dy = x2-x1,y2-y1
        t = 0 if dx==dy==0 else max(0,min(1,((px-x1)*dx+(py-y1)*dy)/(dx*dx+dy*dy)))
        return math.hypot(px-x1-t*dx,py-y1-t*dy) <= r+g
    return f
def dot(x,y,r): return seg(x,y,x,y,r)
def ell(x,y,a,b): return lambda px,py,g: ((px-x)/(a+g))**2+((py-y)/(b+g))**2 <= 1
def box(x0,y0,x1,y1,r):
    return lambda px,py,g: math.hypot(px-min(max(px,x0+r),x1-r), py-min(max(py,y0+r),y1-r)) <= r+g
def poly(*p):
    def f(px,py,g):
        inside = False
        for (x1,y1),(x2,y2) in zip(p,p[1:]+p[:1]):
            if (y1>py)!=(y2>py) and px < (x2-x1)*(py-y1)/(y2-y1)+x1: inside = not inside
        return inside or (g>0 and any(seg(*a,*b,0)(px,py,g) for a,b in zip(p,p[1:]+p[:1])))
    return f

def cover(n, fn, g=0, S=4):
    u = 22/n
    return [[sum(fn((x+(i+.5)/S)*u,(y+(j+.5)/S)*u,g) for i in range(S) for j in range(S))/(S*S) for x in range(n)] for y in range(n)]

def lay(img, fn, rgb, a=1, g=0):
    for y,row in enumerate(cover(len(img),fn,g)):
        for x,c in enumerate(row):
            if c: over(img,x,y,rgb,a*c)

def cut(img, fn):
    for y,row in enumerate(cover(len(img),fn)):
        for x,c in enumerate(row):
            if c:
                r,gr,b,a = img[y][x]; img[y][x] = (r,gr,b,round(a*(1-c)))

DARK = (34,30,32)
AMBER, DEEP, CREAM, MINT, RED, BLUE, PINK, GREY, WHITE = (255,172,20),(190,118,8),(242,226,206),(140,214,170),(240,84,70),(92,160,255),(255,135,165),(170,170,182),(255,255,255)

# an op is (shape, windows colour) ; ('soft', shape, colour) ; ('cut', shape)
def render(ops, win):
    n = 32 if win else 44; img = blank(n)
    if win:
        for o in ops:
            if o[0] not in ('cut','bare'): lay(img, o[-2], DARK, 1, .75)
    for o in ops:
        if o[0] == 'cut':
            if win: lay(img, o[1], DARK)
            else: cut(img, o[1])
        else:
            lay(img, o[-2], o[-1] if win else (0,0,0), 1 if win or o[0]=='s' or len(o)==2 else .5)
    return img
def S_(sh, c): return (sh, c)
def soft(sh, c): return ('soft', sh, c)
def CUT(sh): return ('cut', sh)

def man(f):
    far,near = runner(f, 1.0)
    return [soft(seg(*s),DEEP) for s in far] + [S_(seg(*s),AMBER) for s in near]

def dancer(f):
    s = math.sin(f/8*TAU); c = math.cos(f/8*TAU)
    hip=(11+1.6*s, 13.2); neck=(11+.4*s, 8)
    ops=[S_(seg(*hip,*neck,1.5),PINK), S_(dot(11-.5*s,4.6+.4*abs(c),2.3),PINK)]
    for side,lift in ((-1,s),(1,-s)):
        hx = 11+side*4.3; ops += [S_(seg(*neck,11+side*3.6,9.6-2*lift,.95),PINK), S_(seg(11+side*3.6,9.6-2*lift,hx+side*1.2,7.2-4.6*lift,.85),PINK)]
        kick = max(0,side*c)
        knee=(11+side*(2.6+kick),16.6-kick*1.6); foot=(11+side*(3.4+2.2*kick),20.4-3.2*kick)
        ops += [S_(seg(*hip,*knee,1.1),BLUE), S_(seg(*knee,*foot,1.0),BLUE)]
    return ops

def cat(f):
    a = (f%4) < 2; blink = f == 6
    ops=[S_(seg(18,14,20,10+1.5*math.sin(f/8*TAU),1.0),AMBER),
         S_(ell(11,13,6.2,4.6),AMBER),
         S_(poly((5.2,7),(5.6,1.4),(10,4.6)),AMBER), S_(poly((16.8,7),(16.4,1.4),(12,4.6)),AMBER),
         S_(ell(11,8.4,6,5),AMBER)]
    for x in (8.6,13.4): ops.append(CUT(seg(x-.8,8.2,x+.8,8.2,.45) if blink else dot(x,8.2,1.15)))
    ops += [CUT(dot(11,10.6,.7)), S_(box(1.5,17,20.5,21,1.2),GREY)]
    for x in (5,8,11,14,17): ops.append(CUT(box(x-.8,18.4,x+.8,19.6,.3)))
    for x,up in ((7,a),(15,not a)):
        y = 13.2 if up else 16.2
        ops += [CUT(ell(x,y,3,2.5)), S_(ell(x,y,2.2,1.7),CREAM)]
    return ops

def hamster(f):
    cx,cy = 11,11
    ring = lambda px,py,g: 8.7-g <= math.hypot(px-cx,py-cy) <= 10.4+g
    ops=[soft(seg(*polar(cx,cy,f*11.25+k*90,8.8),*polar(cx,cy,f*11.25+k*90+180,8.8),.35),GREY) for k in range(2)]
    ops.append(S_(ring,GREY))
    b = .5*(f%2)
    ops += [S_(ell(10.4,14.6-b,4.6,3.2),AMBER), S_(dot(14.6,13.2-b,2.5),AMBER), S_(dot(13.8,10.9-b,1.1),DEEP),
            CUT(dot(15.5,12.8-b,.65))]
    for x,p in ((8,0),(13,2)):
        d = [1.4,0,-1.4,0][(f+p)%4]; ops.append(S_(seg(x,16.6-b,x+d,18.2,.75),DEEP))
    return ops

def ghost(f):
    y = math.sin(f/8*TAU)*1.1; w = (f%4)/4*4.4
    body=[(4,9+y),(18,9+y),(18,17+y)]
    wave=[(18-i*1.75, 17+y+2.1*math.sin((i*1.75+w)/4.4*TAU)) for i in range(9)]
    ops=[S_(dot(11,9+y,7),CREAM), S_(poly(*(body+wave[1:]+[(4,17+y)])),CREAM)]
    look = 1.0 if f < 4 else -.2
    ops += [CUT(ell(8.3+look,9+y,1.3,1.8)), CUT(ell(13.7+look,9+y,1.3,1.8)), CUT(ell(11+look,13+y,1.2,1.5 if f%2 else .8))]
    return ops

def robot(f):
    a = (f%4) < 2
    ops=[S_(seg(11,5,11,2.6,.55),GREY), S_(dot(11,2.2,1.5), RED if a else AMBER),
         S_(box(4.5,5,17.5,15,3),BLUE), CUT(box(6.5,7.4,15.5,12.6,2))]
    x = [8.6,9.6,11,12.4,13.4,12.4,11,9.6][f]
    ops += [S_(dot(x,10,1.5),MINT), S_(box(7,16,15,18.2,1),GREY)]
    ops += [S_(seg(4.6,13,2.4,18.5 if a else 15.5,1.2),BLUE), S_(seg(17.4,13,19.6,15.5 if a else 18.5,1.2),BLUE),
            S_(box(3,19.4,19,21.4,.8),GREY)]
    return ops

def octopus(f):
    ops=[]
    for i,x in enumerate((4,7.5,11,14.5,18)):
        ph = f/8*TAU + i*1.6; mid=(x+1.6*math.sin(ph),16); end=(x+(x-11)*.3-1.8*math.sin(ph),19.4+1.2*math.cos(ph))
        ops += [S_(seg(11+(x-11)*.55,11,*mid,1.35),PINK), S_(seg(*mid,*end,1.0),PINK)]
    b = .5*math.sin(f/8*TAU)
    ops += [S_(ell(11,7.6+b,7,6.2),PINK), CUT(dot(8.4,8.6+b,1.3)), CUT(dot(13.6,8.6+b,1.3))]
    return ops

def rocket(f):
    y = [0,-.5,-.8,-.5,0,.4,.6,.4][f]; L = [4.5,6,5,6.5,4.8,6.2,5.2,6.6][f]
    ops=[S_(poly((8.6,14+y),(11,14+y+L),(13.4,14+y)),AMBER), S_(poly((7.5,9+y),(3.5,16+y),(8,14.5+y)),RED),
         S_(poly((14.5,9+y),(18.5,16+y),(14,14.5+y)),RED),
         S_(poly((11,.6+y),(14,4+y),(15,8+y),(14,15+y),(8,15+y),(7,8+y),(8,4+y)),CREAM), CUT(dot(11,7.4+y,2.1)),
         S_(dot(11,7.4+y,1.1),BLUE)]
    for i,x in enumerate((2.5,19.5,3.5,18.5)):
        yy = (f*2.75+i*5.5)%20; ops.append(('bare',seg(x,yy,x,yy+2,.4),GREY))
    return ops

tmpl = read(REPO+'/menubar-template.png'); wart = read(REPO+'/tray-windows-32.png')
BIG = read(REPO+'/symbol-on-dark.png')
def art(win, size):
    if not win: return area_resize(tmpl, round(size*8/7))   # template art is 7/8 of its canvas
    crop = [r[144:1102] for r in BIG[164:1122]]
    return area_resize(crop, size)
cache = {}
def kart(win,size):
    if (win,size) not in cache: cache[win,size] = art(win,size)
    return cache[win,size]

def tap(win,f):
    n = 32 if win else 44; p=[0,2,4,5,5,3,1,0][f]
    img = blank(n); a = kart(win, 27 if win else 33)
    stamp(img, a, (n-len(a))//2, round(p*(.75 if win else 1))+(1 if win else 0))
    if 2 <= f <= 4:
        for y in (7,13):
            for x0,x1 in ((.4,2),(20,21.6)): lay(img, seg(x0,y,x1,y,.55), AMBER if win else (0,0,0))
    return img

def legs(win,f):
    n = 32 if win else 44; img = blank(n); b=[0,-1,0,1][f%4]*.5
    col = AMBER if win else (0,0,0)
    for k,al in ((4,.55),(0,1)):
        th,sh = LEG[(f+k)%8]; hip=(9.5 if k else 12.5, 14+b); knee=polar(*hip,th,3.4); foot=polar(*knee,sh,3.4)
        for s in ((*hip,*knee,1.05),(*knee,*foot,1.0),(*foot,foot[0]+1.3,foot[1],1.0)):
            if win: lay(img, seg(*s), DARK, 1, .7)
            lay(img, seg(*s), col if al==1 or not win else DEEP, 1 if win else al)
    a = kart(win, 23 if win else 30); stamp(img, a, (n-len(a))//2+1, round(b*n/22))
    return img

# The normal state of each style, shown while no macro is running.
def man_rest():
    ops=[S_(seg(11,12.6,11,7.2,1.45),AMBER), S_(dot(11,3.5,2.2),AMBER)]
    for side in (-1,1):
        ops += [S_(seg(11,8,11+side*3,10.8,.9),AMBER), S_(seg(11+side*3,10.8,11+side*3.4,14,.82),AMBER),
                S_(seg(11,12.6,11+side*2,20.6,1.05),AMBER)]
    return ops

def dancer_rest():
    ops=[S_(seg(11,13.2,11,8,1.5),PINK), S_(dot(11,4.6,2.3),PINK)]
    for side in (-1,1):
        ops += [S_(seg(11,8,11+side*3.4,11,.95),PINK), S_(seg(11+side*3.4,11,11+side*1.6,13.4,.85),PINK),
                S_(seg(11,13.2,11+side*2.2,16.8,1.1),BLUE), S_(seg(11+side*2.2,16.8,11+side*2.4,20.4,1.0),BLUE)]
    return ops

def cat_rest():
    ops=[S_(seg(17,15.5,20.2,15.8,1.0),AMBER), S_(ell(11,13,6.2,4.6),AMBER),
         S_(poly((5.2,7),(5.6,1.4),(10,4.6)),AMBER), S_(poly((16.8,7),(16.4,1.4),(12,4.6)),AMBER),
         S_(ell(11,8.4,6,5),AMBER)]
    ops += [CUT(seg(x-1,8.4,x+1,8.4,.45)) for x in (8.6,13.4)]
    ops += [CUT(dot(11,10.6,.7)), S_(box(1.5,17,20.5,21,1.2),GREY)]
    ops += [CUT(box(x-.8,18.4,x+.8,19.6,.3)) for x in (5,8,11,14,17)]
    for x in (7,15):
        ops += [CUT(ell(x,16.2,3,2.5)), S_(ell(x,16.2,2.2,1.7),CREAM)]
    return ops

def hamster_rest():
    cx,cy = 11,11
    ring = lambda px,py,g: 8.7-g <= math.hypot(px-cx,py-cy) <= 10.4+g
    ops=[soft(seg(cx,cy,*polar(cx,cy,k*90,8.8),.35),GREY) for k in range(4)]
    ops += [S_(ring,GREY), S_(ell(10.4,15.8,5,3.1),AMBER), S_(dot(14.6,15.6,2.5),AMBER), S_(dot(13.6,13.3,1.1),DEEP),
            CUT(seg(14.7,15.4,16.3,15.4,.4))]
    return ops

def ghost_rest():
    wave=[(18-i*1.75, 17+2.1*math.sin(i*1.75/4.4*TAU)) for i in range(9)]
    ops=[S_(dot(11,9,7),CREAM), S_(poly(*([(4,9),(18,9),(18,17)]+wave[1:]+[(4,17)])),CREAM)]
    ops += [CUT(seg(x-1.1,9.4,x+1.1,9.4,.55)) for x in (8.3,13.7)]
    return ops + [CUT(seg(10.2,13,11.8,13,.55))]

def robot_rest():
    return [S_(seg(11,5,11,2.6,.55),GREY), S_(dot(11,2.2,1.5),GREY),
            S_(box(4.5,5,17.5,15,3),BLUE), CUT(box(6.5,7.4,15.5,12.6,2)), S_(seg(9,10,13,10,.55),MINT),
            S_(box(7,16,15,18.2,1),GREY),
            S_(seg(4.6,13,3.2,18.5,1.2),BLUE), S_(seg(17.4,13,18.8,18.5,1.2),BLUE),
            S_(box(3,19.4,19,21.4,.8),GREY)]

def octopus_rest():
    ops=[]
    for x in (4,7.5,11,14.5,18):
        ops += [S_(seg(11+(x-11)*.55,11,x,16,1.35),PINK), S_(seg(x,16,x+(x-11)*.25,20,1.0),PINK)]
    ops.append(S_(ell(11,7.6,7,6.2),PINK))
    return ops + [CUT(seg(x-1.1,8.8,x+1.1,8.8,.55)) for x in (8.4,13.6)]

def rocket_rest():
    y = 2.6
    return [S_(poly((7.5,9+y),(3.5,16+y),(8,14.5+y)),RED), S_(poly((14.5,9+y),(18.5,16+y),(14,14.5+y)),RED),
            S_(poly((11,.6+y),(14,4+y),(15,8+y),(14,15+y),(8,15+y),(7,8+y),(8,4+y)),CREAM),
            CUT(dot(11,7.4+y,2.1)), S_(dot(11,7.4+y,1.1),BLUE), S_(box(3,19.6,19,21.4,.8),GREY)]

def legs_rest(win):
    n = 32 if win else 44; img = blank(n)
    for x in (9,13):
        for part in (seg(x,13,x,20,1.05), seg(x,20,x+1.4,20,1.0)):
            if win: lay(img, part, DARK, 1, .7)
            lay(img, part, AMBER if win else (0,0,0))
    a = kart(win, 23 if win else 30); stamp(img, a, (n-len(a))//2+1, 0)
    return img

def rest_image(key, win):
    if key == 'keycap-tap': return tap(win, 0)
    if key == 'keycap-legs': return legs_rest(win)
    ops = {'runner':man_rest, 'dancer':dancer_rest, 'cat':cat_rest, 'hamster':hamster_rest,
           'ghost':ghost_rest, 'robot':robot_rest, 'octopus':octopus_rest, 'rocket':rocket_rest}[key]()
    return render(ops, win)

SETS = [('keycap-tap','Keycap tap','Your icon, pressed like a real key', tap),
 ('keycap-legs','Keycap on the run','Your icon grows legs and legs it', legs),
 ('runner','Running man','Sprints while your macro types', man),
 ('dancer','Dancing man','A victory dance while you do nothing', dancer),
 ('cat','Keyboard cat','Hammers the keys for you', cat),
 ('hamster','Hamster wheel','The engine behind every macro', hamster),
 ('ghost','Ghost writer','Text appears. Nobody typed it.', ghost),
 ('robot','Desk robot','Types without coffee breaks', robot),
 ('octopus','Octo-typist','Eight arms, zero typos (five shown)', octopus),
 ('rocket','Rocket','For very long snippets', rocket)]


FRAMES = {}
for key, _title, _line, fn in SETS:
    folder = HERE / key
    folder.mkdir(exist_ok=True)
    for win, os_ in ((False, 'mac'), (True, 'win')):
        (folder / f'{os_}-rest.png').write_bytes(png(rest_image(key, win)))
        for f in range(N):
            img = fn(win, f) if key.startswith('keycap') else render(fn(f), win)
            (folder / f'{os_}-{f}.png').write_bytes(png(img))

def rust(name, os_):
    lines = [f'pub const {name}: &[(&str, Image<\'static>, [Image<\'static>; FRAME_COUNT])] = &[']
    for key, *_ in SETS:
        lines.append(f'    (\n        "{key}",\n        include_image!("../brand/tray-animations/{key}/{os_}-rest.png"),\n        [')
        lines += [f'            include_image!("../brand/tray-animations/{key}/{os_}-{f}.png"),' for f in range(N)]
        lines.append('        ],\n    ),')
    return '\n'.join(lines + ['];'])

(ROOT / 'src-tauri' / 'src' / 'tray_frames.rs').write_text(
    '// Written by brand/tray-animations/generate.py. Do not edit by hand.\n'
    'use tauri::{image::Image, include_image};\n\n'
    f'pub const FRAME_COUNT: usize = {N};\n\n'
    '#[cfg(target_os = "macos")]\n' + rust('FRAMES', 'mac') + '\n\n'
    '#[cfg(not(target_os = "macos"))]\n' + rust('FRAMES', 'win') + '\n'
)
