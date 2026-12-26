"""Bấm và gõ bằng xdotool: ui.py ZOOM TÊN DISPLAY [BIẾN=GIÁ_TRỊ]. Q=text chỉ thử ô nhập.

SCALED=1 khi chạy bản vá gpui, vì khung được in theo tọa độ của node.
"""
import subprocess as sp,time,sys,os
z=sys.argv[1]; tag=sys.argv[2]; disp=sys.argv[3]; extra=dict(a.split('=') for a in sys.argv[4:])
env=dict(os.environ,DISPLAY=disp,ZOOM=z,**extra)
log=f'/tmp/ui-{tag}.txt'
p=sp.Popen([os.environ.get('BIN','target/release/gpui-kit-zoom-spike')],env=env,stdout=open(log,'w'),stderr=sp.STDOUT)
time.sleep(2.6)
b={}
for l in open(log):
    q=l.split()
    if q and q[0]=='probe': b[q[2]]=list(map(float,q[3:]))
if os.environ.get('SCALED'):
    b={k:(v if k=='outside' else [c*float(z) for c in v]) for k,v in b.items()}
def x(*a): sp.run(['xdotool',*map(str,a)],env=env); time.sleep(.12)
def at(n,fx=.5,fy=.5): r=b[n]; return round(r[0]+r[2]*fx),round(r[1]+r[3]*fy)
pos=0
def new():
    global pos
    t=open(log).read(); r=t[pos:]; pos=len(t); return ' | '.join(r.strip().splitlines())
def step(name,f):
    new(); f(); time.sleep(.35); print(f'{tag:8} {name:22} {new()}')
def click(n,fx=.5,fy=.5,btn=1): x('mousemove',*at(n,fx,fy)); x('click',btn)
def drag(n,a,c,fy=.5):
    x0,y0=at(n,a,fy); x1,_=at(n,c,fy)
    x('mousemove',x0,y0); x('mousedown',1)
    for i in range(1,9): x('mousemove',round(x0+(x1-x0)*i/8),y0)
    x('mouseup',1)
def shot(n): sp.run(['import','-window','root',f'/tmp/ui-{tag}-{n}.png'],env=env)
print('---',tag)
q=os.environ.get('Q','all')
if q=='text':
    for n in ['outside','input']:
        for fx in (.03,.10):
            step(f'{n} drag {fx}->.9',lambda:(drag(n,fx,.9),x('type','X')))
            x('key','ctrl+a'); x('type','xin chao gpui')
        step(f'{n} dblclick',lambda:(x('mousemove',*at(n,.12)),x('click','--repeat',2,'--delay',60,1),x('type','w')))
        x('key','ctrl+a'); x('type','xin chao gpui')
        time.sleep(.6)
        step(f'{n} click .12 + |',lambda:(click(n,.12),x('type','|')))
    step('title click, backspace',lambda:(click('title',.8),x('key','BackSpace')))
    p.kill(); sys.exit()

step('button',lambda:click('button'))
step('checkbox',lambda:click('checkbox',.1))
step('checkbox label',lambda:click('checkbox',.8))
step('switch left edge',lambda:click('switch',.15))
step('switch right edge',lambda:click('switch',.85))
step('radio',lambda:click('radio',.1))
step('slider drag .4->.8',lambda:drag('slider',.4,.8))
step('select open',lambda:click('select')); shot('menu')
step('select down+enter',lambda:(x('key','Down'),x('key','Return')))
step('select open again',lambda:click('select'))
r=b['select']; f=float(z)
step('select click item 3',lambda:(x('mousemove',round(r[0]+40*f),round(r[1]+r[3]+ (6+8+2.5*29)*f)),x('click',1)))
step('input click+type',lambda:(click('input',.12),x('type','ABC')))
step('input backspace x2',lambda:(x('key','BackSpace'),x('key','BackSpace')))
step('input space/arrow/Z',lambda:(x('key','space'),x('key','Left'),x('type','Z')))
step('input drag select+X',lambda:(drag('input',.03,.9),x('type','X'))); shot('input')
step('dblclick input+type',lambda:(x('mousemove',*at('input',.06)),x('click','--repeat',2,'--delay',60,1),x('type','w')))
step('wheel on input',lambda:(x('mousemove',*at('input')),x('click',4)))
step('wheel on title',lambda:(x('mousemove',*at('title',.8)),x('click',4)))
step('drag title',lambda:drag('title',.5,.9))
p.kill()
