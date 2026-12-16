import math
SPEC = ["#ff5a5f","#ff9f43","#ffd93d","#4cd964","#4da3ff","#a66cff"]

def gear(cx, cy, R, r, n, tooth=0.5, round_=0):
    """шестерня: n зубьев, внешний радиус R, радиус впадин r; tooth — доля шага, занятая вершиной зуба"""
    pts=[]
    step=2*math.pi/n
    for i in range(n):
        a=i*step - math.pi/2
        # вершина зуба: симметрично вокруг a; впадина между
        top=step*tooth/2*0.78   # полуширина вершины
        base=step*tooth/2*1.12  # полуширина основания
        for ang,rad in ((a-base,r),(a-top,R),(a+top,R),(a+base,r)):
            pts.append((cx+rad*math.cos(ang), cy+rad*math.sin(ang)))
    return "M"+" L".join(f"{x:.2f},{y:.2f}" for x,y in pts)+"Z"

def tri(cx, cy, s):
    h=s*math.sqrt(3)/2
    return [(cx, cy-2*h/3),(cx+s/2, cy+h/3),(cx-s/2, cy+h/3)]

def ptxt(pts): return "M"+" L".join(f"{x:.2f},{y:.2f}" for x,y in pts)+"Z"

# ---------- A: луч ----------
def variant_a(bg, fg, mid):
    P=tri(256,262,190)
    # луч слева входит в левую грань, веер выходит из правой
    beam = f'<path d="M44,292 L{(P[0][0]+P[2][0])/2:.1f},{(P[0][1]+P[2][1])/2+22:.1f}" stroke="#fff" stroke-width="10" stroke-linecap="round" fill="none"/>'
    ex=((P[0][0]+P[1][0])/2-6, (P[0][1]+P[1][1])/2+34)
    fan=""
    for i,c in enumerate(SPEC):
        ang=math.radians(-12+i*8.2)
        L=190
        x2=ex[0]+L*math.cos(ang); y2=ex[1]+L*math.sin(ang)
        fan+=f'<path d="M{ex[0]:.1f},{ex[1]:.1f} L{x2:.1f},{y2:.1f}" stroke="{c}" stroke-width="9" stroke-linecap="round" fill="none"/>'
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
<rect width="512" height="512" fill="{bg}"/>
<path d="{gear(256,256,226,176,8,0.52)}" fill="{mid}"/>
<circle cx="256" cy="256" r="150" fill="{bg}"/>
<path d="{ptxt(P)}" fill="none" stroke="{fg}" stroke-width="12" stroke-linejoin="round"/>
{beam}{fan}</svg>'''

# ---------- B: стерео-шестерня (3D-очки на настоящем векторе) ----------
def variant_b(bg, fg, light_bg):
    g=gear(256,256,226,176,8,0.52)
    blend = "multiply" if light_bg else "screen"
    base = "#f3f3f3" if light_bg else "#0d0d0d"
    def layer(color,dx,dy):
        return f'<g transform="translate({dx},{dy})" style="mix-blend-mode:{blend}"><path d="{g}" fill="{color}"/></g>'
    cols = ("#00c2d6","#ff2d95","#ffe100") if light_bg else ("#ff5a5f","#4cd964","#4da3ff")
    P=tri(256,262,200)
    band=""
    clip=f'<clipPath id="pc"><path d="{ptxt(P)}"/></clipPath>'
    w=P[1][0]-P[2][0]; x0=P[2][0]
    for i,c in enumerate(SPEC):
        band+=f'<rect x="{x0+i*w/6:.1f}" y="{P[0][1]-4:.1f}" width="{w/6+0.5:.1f}" height="{P[1][1]-P[0][1]+8:.1f}" fill="{c}"/>'
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
<defs>{clip}</defs>
<rect width="512" height="512" fill="{bg}"/>
<g style="isolation:isolate">{layer(cols[0],-9,-3)}{layer(cols[1],0,5)}{layer(cols[2],9,-3)}</g>
<circle cx="256" cy="256" r="150" fill="{bg}"/>
<g clip-path="url(#pc)">{band}</g>
<path d="{ptxt(P)}" fill="none" stroke="{fg}" stroke-width="8" stroke-linejoin="round"/>
</svg>'''

# ---------- C: монограмма: призма — это отверстие шестерни ----------
def variant_c(bg, fg, _):
    P=tri(256,270,230)
    clip=f'<clipPath id="pc"><path d="{ptxt(P)}"/></clipPath>'
    w=P[1][0]-P[2][0]; x0=P[2][0]
    band=""
    for i,c in enumerate(SPEC):
        band+=f'<rect x="{x0+i*w/6:.1f}" y="{P[0][1]-4:.1f}" width="{w/6+0.5:.1f}" height="{P[1][1]-P[0][1]+8:.1f}" fill="{c}"/>'
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512">
<defs>{clip}</defs>
<rect width="512" height="512" fill="{bg}"/>
<path d="{gear(256,256,236,186,8,0.52)}" fill="{fg}"/>
<g clip-path="url(#pc)">{band}</g>
</svg>'''

import os
os.makedirs('out',exist_ok=True)
files={
 'prismshell-logo-a-beam-dark.svg':   variant_a("#202020","#f2f2f2","#676767"),
 'prismshell-logo-a-beam-light.svg':  variant_a("#f4f4f4","#202020","#c8c8c8"),
 'prismshell-logo-b-stereo-dark.svg': variant_b("#141414","#f2f2f2",False),
 'prismshell-logo-b-stereo-light.svg':variant_b("#f6f6f6","#202020",True),
 'prismshell-logo-c-mono-dark.svg':   variant_c("#202020","#c8c8c8",None),
 'prismshell-logo-c-mono-light.svg':  variant_c("#f4f4f4","#3a3a3a",None),
}
for n,s in files.items(): open('out/'+n,'w').write(s)
print(list(files))
