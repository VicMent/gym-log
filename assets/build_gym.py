"""Rebuild Gym sprites with Python 3.10+ and Pillow."""
from pathlib import Path
import json
from PIL import Image, ImageDraw, ImageFont

root = Path(__file__).resolve().parent
palette = Image.open(root / 'source/palette.png').convert('RGB')
colors = [palette.getpixel((x, 0)) for x in range(32)]
ink, dark, navy, steel, mid, light, lilac, edge, shade, red, coral, deep, blue, royal, sky, ice, teal, cyan, mint, plum, wine, clay, tan, gold, cream, pine, jade, green, night, dusk, indigo, violet = range(32)

def canvas(w,h):
    global im,d
    im = Image.new('RGBA',(w,h))
    d = ImageDraw.Draw(im)

def box(x,y,w,h,c):
    if w>0 and h>0:
        d.rectangle((x,y,x+w-1,y+h-1),colors[c])

def tile(x,y,w,h,c,hi,lo,outline=ink):
    box(x,y,w,h,outline)
    box(x+1,y+1,w-2,h-2,c)
    box(x+1,y+1,w-2,1,hi)
    box(x+w-2,y+2,1,h-3,lo)
    box(x+1,y+h-2,w-2,1,lo)

def flesh(x,y,w,h):
    tile(x,y,w,h,red,coral,shade,edge)

def path(points,c,w=1):
    d.line(points,colors[c],width=w)

def star(x,y,c=cream,r=2):
    box(x-r,y,r*2+1,1,c)
    box(x,y-r,1,2*r+1,c)
    if r>=3: box(x-1,y-1,3,3,c)

def check(x,y,c=mint):
    for i,j in enumerate([3,4,5,4,3,2,1,0]): box(x+i,y+j,2,2,c)

def plate(x,y,w,h,metal=False):
    a,b,c = (mid,lilac,navy) if metal else (royal,ice,blue)
    tile(x,y-h//2,w,h,a,b,c)
    box(x+1,y-h//2+2,1,h-5,light if metal else sky)
    box(x+1,y+h//2-3,w-2,1,c)

def bar(y):
    tile(2,y-2,76,5,lilac,ice,mid)
    for x in [9,64]: plate(x,y,7,18)
    for x in [5,70]: plate(x,y,5,12,True)
    for x in [16,61]: tile(x,y-3,3,7,gold,cream,tan)

def dumbbell(x,y):
    tile(x-9,y-2,19,5,lilac,ice,mid)
    for u in [x-8,x+4]: plate(u,y,5,12)

def cup(x,y):
    for u in [x-9,x+3]:
        tile(u,y+1,7,7,gold,cream,tan)
        box(u+2,y+3,3,3,navy)
    tile(x-2,y+9,5,6,gold,cream,tan)
    tile(x-6,y+14,13,4,tan,gold,clay)
    tile(x-5,y+5,11,6,gold,cream,tan)
    tile(x-6,y,13,8,gold,cream,tan)
    box(x-4,y+5,9,3,gold)
    box(x-4,y+2,2,4,cream)
    star(x+1,y+4,clay,1)

def bottle(x,y):
    tile(x-3,y,7,5,royal,ice,blue)
    tile(x-4,y+4,9,4,cyan,mint,teal)
    tile(x-5,y+6,11,14,cyan,mint,teal)
    box(x-3,y+8,1,9,mint)
    box(x-4,y+10,9,5,deep)
    star(x,y+12,mint,1)

def arm(x,y,shoulder):
    # Stepped, overlapping links keep each hand attached to the shoulder.
    s = 1 if x>40 else -1
    a = 40+s*13
    b = 40+s*19
    elbow = min(55, max(shoulder,y)+3 if y>shoulder-8 else shoulder-4)
    for c,w in [(edge,7),(red,5)]:
        pts=[(a,shoulder),(b,shoulder),(b,elbow),(x,elbow),(x,y)]
        for (u,v),(p,q) in zip(pts,pts[1:]):
            box(min(u,p)-w//2,min(v,q)-w//2,abs(u-p)+w,abs(v-q)+w,c)
    box(min(a,b)-2,shoulder-2,10,1,coral)
    box(min(b,x)-2,elbow+2,abs(b-x)+5,1,shade)

def body(t,face):
    for x in [26,33,42,49]:
        flesh(x,t+18,5,61-t-18)
    flesh(25,t,28,21)
    box(26,t+18,26,1,shade)
    box(26,t+2,1,7,coral)
    eyes(25,t,face)

def eyes(left,t,face):
    for x in [left+4,left+20]:
        y=t+5
        if face=='happy':
            box(x,y,4,2,ink)
            for u in [x-1,x+3]: box(u,y+1,2,2,ink)
        elif face=='blink': box(x,y+2,4,1,edge)
        elif face=='push':
            for j in range(3): box(x+(j if x==29 else 2-j),y+j,2,2,ink)
        else: box(x,y,4,4,ink)

def limb(points,back=False):
    for w,c in [(7,edge),(5,shade if back else red)]:
        path(points,c,w)
        for x,y in points: box(x-w//2,y-w//2,w,w,c)

def equipment(name,i,k,face):
    if name=='bench':
        # View from the foot of the bench.
        for x in (10,64):
            tile(x,22,6,38,mid,lilac,navy)
            tile(x-3,56,12,5,steel,lilac,navy)
            for y in range(32,54,6): box(x+2,y,2,2,ink)
        tile(36,47,8,13,light,ice,mid)
        tile(28,57,24,4,mid,lilac,navy)
        tile(22,29,36,23,blue,ice,deep)
        tile(21,46,38,7,royal,sky,blue)
        for s in (-1,1):
            limb([(40+s*9,43),(40+s*15,46),(40+s*15,57)])
            flesh(36+s*16,55,9,6)
            limb([(40+s*12,37),(40+s*(24-k//2),35-k),(40+s*19,29-2*k+1)])
        flesh(26,30,28,16)
        eyes(26,29,face)
        y=30-2*k
        bar(y)
        for x in (21,59): flesh(x-3,y-3,7,7)
    elif name=='pullup':
        for x in (8,66):
            tile(x,17,6,43,mid,lilac,navy)
            tile(x-5,56,16,5,steel,lilac,navy)
            box(x+2,24,2,18,sky)
        tile(5,16,70,5,lilac,ice,mid)
        t=33-3*k
        for s in (-1,1):
            x=40+s*19
            limb([(40+s*12,t+11),(x+s*(k//2),33-k),(x,18)])
            flesh(x-3,15,7,7)
        for x in (26,33,42,49): flesh(x,t+18,5,10)
        flesh(25,t,28,21)
        eyes(25,t,face)
    elif name=='pushup':
        tile(5,59,70,4,teal,mint,pine)
        t=25+k
        for x in (14,21):
            limb([(38,t+12),(x+6,49+k//2),(x,55)],x==21)
            flesh(x-4,54,8,6)
        for x in (56,38):
            limb([(x,t+12),(x-k,47+k//2),(x,56)],x==56)
            flesh(x-3,54,10,6)
        flesh(31,t,30,20)
        eyes(33,t+2,'push' if k>=9 else face)
        if i in (5,6,7,8):
            box(64,39+i,2,3,mint)
            box(63,41+i,4,3,cyan)
    elif name=='treadmill':
        tile(6,50,67,9,mid,lilac,navy)
        for x in (10,62): tile(x,56,7,5,steel,lilac,navy)
        box(8,50,62,4,ink)
        for x in range(9+(-4*i)%12,66,12): box(x,51,5,2,cyan)
        tile(61,20,6,32,light,ice,mid)
        tile(54,15,19,12,steel,lilac,navy)
        box(57,18,13,5,deep)
        for j in range(5): box(58+j*2,21-(j+i)%3,1,1+(j+i)%3,mint)
        box(67,24,3,1,red)
        p=i%6
        t=[18,19,16,18,19,16][p]
        # Swing the far and near pairs in opposition.
        for j in range(4):
            q=(p+3*(j%2))%6
            x=25+j*5
            u=x+[8,2,-5,-9,-5,4][q]
            v=[47,47,47,41,38,42][q]
            limb([(x,t+17),(u,v)],j<2)
            flesh(u-2,v-2,7,5)
        swing=[-6,-3,3,6,3,-3][p]
        limb([(43,t+11),(48+swing,t+15),(52+swing,t+8)],True)
        flesh(20,t,28,21)
        eyes(23,t,'blink' if i==10 else 'open')
        limb([(22,t+11),(19-swing,t+18),(23-2*swing,t+14)])
        flesh(20-2*swing,t+11,7,7)
        tile(51,30,18,5,steel,lilac,navy)
        for j in range(3):
            box(3+(p+j*2)%6,23+j*5,5+j,1,ice if j==1 else sky)
    return im


def mascot(name,i):
    canvas(80,64)
    k=[0,0,1,3,6,9,10,10,9,6,3,1][i]
    t=33
    face='blink' if i==1 else 'open'
    if k in [6,9]: face='push'
    if k==10: face='happy'
    if name in new_rows: return equipment(name,i,k,face)
    x=20
    if name=='press':
        t+= [0,1,2,0,-1,-1,0,0,0,0,0,0][i]
        y=31-2*k+(t-33)
    elif name=='squat':
        t+=round(k*.4)
        y=t+4
        bar(y)
        if k>=9: face='push'
    elif name=='deadlift':
        t=30+round((10-k)*.6)
        y=52-round(k*.7)
    elif name=='curl':
        y=51-round(k*2.6)
        x=15
    elif name=='raise':
        y=51-round(k*1.6)
        x=20-k
    elif name=='rest':
        t+=round(k*.2)
        face='blink' if k>=6 else 'open'
        x,y=19,t+15
    else:
        t-=round(k*.3)
        face='happy'
        x,y=22,40-2*k
    for u in [x,79-x]: arm(u,y,t+10)
    body(t,face)
    if name in ['press','deadlift']: bar(y)
    if name in ['raise','curl']:
        for u in [x,79-x]: dumbbell(u,y)
    if name=='rest':
        bottle(60,y-11)
        for j in range(3):
            p=(i+4*j)%12
            if p<10:
                u,v=45+p*2,27-2*p
                box(u,v,6,2,lilac)
                box(u,v+5,6,2,lilac)
                for z in range(4): box(u+4-z,v+1+z,2,2,ice)
    if name=='record':
        cup(58,y-16)
        for j,(u,v) in enumerate([(9,18),(36,14),(70,26),(12,46),(67,49),(28,7)]):
            star(u,v,[cream,cyan,gold][j%3],(i+j)%4)
    for u in [x,79-x]:
        flesh(u-3,y-3,7,7)
    if name in ['press','deadlift','raise','curl','squat'] and 4<=i<=7:
        u,v=48+(i-4),t+10+(i-4)
        box(u,v,2,2,mint)
        box(u-1,v+2,4,3,cyan)
        box(u,v+4,2,2,teal)
    return im

def icon(name,i):
    canvas(24,24)
    k=[0,1,2,3,3,2,1,0][i]
    y=7-k
    if name=='weight': dumbbell(11,13-k)
    elif name=='water':
        bottle(11,3-k)
        star(18,6,cream,k)
    elif name=='trophy':
        cup(11,4-k)
        star(19,5,mint,k)
    elif name=='timer':
        tile(9,1,6,5,lilac,ice,mid)
        tile(17,4,5,5,red,coral,shade)
        tile(3,5,18,16,cyan,mint,teal)
        box(6,8,12,10,navy)
        box(7,7,10,12,navy)
        path([(11,13),[(11,8),(15,9),(16,13),(15,16),(11,17),(8,16),(7,13),(8,9)][i]],cream,2)
        box(10,12,3,3,red)
    elif name=='log':
        tile(4,3,16,19,royal,ice,blue)
        box(7,6,10,13,mint)
        tile(8,1,8,6,lilac,ice,mid)
        box(8,9,7,1,teal)
        box(8,11,5,1,teal)
        check(11,13-k,jade)
    elif name=='calendar':
        tile(2,5,20,16,ice,mint,royal)
        box(3,6,18,4,red)
        for x in [6,15]: tile(x,2,3,6,lilac,ice,mid)
        for j in range(8): box(5+j%4*4,12+4*(j//4),2,2,gold if i==j else deep)
    elif name=='progress':
        box(2,20,20,2,ink)
        for j,c in enumerate([blue,royal,cyan,green]):
            h=5+3*j+([0,2,3,2,0,0,0,0][(i-j)%8])
            tile(2+5*j,20-h,5,h,c,mint,teal)
    elif name=='done':
        tile(3,3,18,18,green,mint,jade)
        check(7,9-k,ink)
        star(20,5,cream,k)
    elif name=='heart':
        r=k//2
        for c,p in [(ink,1),(red,0)]:
            for j,w in enumerate([8,9,10,10,10,10,9,8,7,6,5,4,3,2,1]):
                gap=max(0,3-j)
                for x in [12-w-r,12+gap]:
                    box(x-p,5+j-r-p,w-gap+r+2*p,1+2*p+r*2,c)
        box(5,8-r,3+k//2,2,cream if k==3 else coral)
        path([(4,12),(8,12),(10,9),(13,15),(15,12),(19,12)],cream)
    elif name=='streak':
        for c,p in [(ink,1),(red,0)]:
            for j,(a,b) in enumerate([(12,13),(11,14),(11,15),(10,15),(9,16),(8,16),(8,17),(7,17),(5,18),(5,18),(4,19),(4,19),(4,19),(5,18),(5,18),(6,17),(8,15)]):
                x=(k-1) if j<5 else 0
                box(a+x-p,4+j-p,b-a+1+2*p,1+2*p,c)
        for j,w in enumerate([1,1,2,3,3,4,4,3,2]):
            box(12-w,12+j-k//2,2*w,1+k//2,gold)
        box(10,17,4,3,cream)
        star(5,7-k,cream,1)
    elif name=='bolt':
        for c,r in [(ink,1),(gold,0)]:
            for j in range(18):
                x=11-j//2 if j<10 else 10-(j-10)//3
                end=17-j//2 if j<8 else 18-(j-8)
                box(x-r,3+j-r,end-x+2*r,1+2*r,c)
        box(10,11,6,2,gold)
        star(18,6,mint,k)
    elif name=='bell':
        tile(6,y-2,12,10,lilac,ice,mid)
        box(9,y+1,6,5,ink)
        tile(4,y+4,16,12,royal,ice,blue)
        box(6,y+6,3,3,sky)
        star(12,y+10,mint,2)
    return im

new_rows=['bench','pullup','pushup','treadmill']
lifts=['press','squat','deadlift','curl','raise','rest','record']+new_rows
icons=['weight','bell','timer','water','heart','streak','bolt','log','calendar','progress','done','trophy']
out=root/'gym'
out.mkdir(exist_ok=True)
manifest={}
def export(key,names,draw,count,ms):
    rows=[[draw(name,i) for i in range(count)] for name in names]
    w,h=rows[0][0].size
    atlas=Image.new('RGBA',(count*w,len(names)*h))
    for j,row in enumerate(rows):
        for i,frame in enumerate(row):
            assert frame.getbbox() and {c for _,c in frame.convert('RGB').getcolors()} <= set(colors)|{(0,0,0)}
            atlas.paste(frame,(i*w,j*h))
    atlas.save(out/(key+'.png'))
    manifest[key]=dict(width=w,height=h,frames=count,frame_ms=ms,rows=names)
    return rows

a=export('clawd',lifts,mascot,12,140)
b=export('icons',icons,icon,8,140)
(out/'sprites.json').write_text(json.dumps(manifest,indent=2)+'\n')

def preview(i):
    panel=Image.new('RGB',(352,329),colors[ink])
    pen=ImageDraw.Draw(panel)
    font=ImageFont.load_default(size=9)
    def cell(sprite,x,y,label,w,h):
        pen.rounded_rectangle((x,y,x+w-1,y+h+11),radius=4,fill=colors[navy])
        panel.paste(sprite,(x+(w-sprite.width)//2,y),sprite)
        pen.text((x+w//2,y+h+4),label.upper(),font=font,anchor='mm',fill=colors[ice])
    for j,row in enumerate(a):
        cell(row[i%12],6+86*(j%4),5+81*(j//4),lifts[j],82,64)
    for j,row in enumerate(b):
        sprite=row[i%8]
        cell(sprite,6+57*(j%6),249+39*(j//6),icons[j],53,24)
    pen.text((305,194),'GYM',font=ImageFont.load_default(size=18),anchor='mm',fill=colors[coral])
    pen.text((305,212),'SPRITES',font=font,anchor='mm',fill=colors[cream])
    return panel.resize((1056,987),Image.Resampling.NEAREST)

pages=[preview(i) for i in range(24)]
pages[6].save(out/'preview.png')
pages[0].save(out/'preview.gif',save_all=True,append_images=pages[1:],duration=140,loop=0)



# A compact preview of the four additional movements.
def movements(i):
    panel=Image.new('RGB',(344,80),colors[ink])
    pen=ImageDraw.Draw(panel)
    for j,label in enumerate(['Bench press','Pull-ups','Push-ups','Treadmill']):
        x=j*86+3
        pen.rounded_rectangle((x-1,2,x+80,77),radius=4,fill=colors[navy])
        frame=a[7+j][i]
        panel.paste(frame,(x,2),frame)
        pen.text((x+40,70),label.upper(),font=ImageFont.load_default(size=9),anchor='mm',fill=colors[ice])
    return panel.resize((1376,320),Image.Resampling.NEAREST)

moves=[movements(i) for i in range(12)]
moves[0].save(out/'movements.gif',save_all=True,append_images=moves[1:],duration=140,loop=0)

