import os; H=os.path.dirname(os.path.abspath(__file__))+'/'; os.makedirs('/tmp/mob',exist_ok=True)
import sys
exec(open(H+'phone_base.py').read())
import random as RN
phtml=html; phtml_pc=rd('src/window.html').replace('/*CSS*/',rd('src/window.css')+rd('src/lookup.css')).replace('/*JS*/',rd('src/window.js')+rd('src/lookup.js')).replace('__FONT__',rd('assets/inter.b64').strip()).replace('__KEY__','k')
KEYS=['ArrowDown','ArrowUp','ArrowLeft','ArrowRight','Escape','Enter','Tab','o','f','/','s','l','k','x','r','a','Backspace']
INV='''()=>{const r=[];if(document.body.classList.contains("lk")!=LK.open)r.push("lk class");if(LK.open&&document.querySelector("#lk").hidden)r.push("hidden open");
if(!S)r.push("lost gear");if(sel&&!by[sel])r.push("ghost sel");if(document.documentElement.scrollWidth>innerWidth+1)r.push("wide "+document.documentElement.scrollWidth);
const c=document.querySelector(".lct");if(LK.open&&c&&c.offsetParent&&!c.textContent&&document.querySelector("#lk").dataset.v!="farm")r.push("no count");
if(/undefined|NaN|\\[object/.test(document.body.innerText))r.push("bad text: "+document.body.innerText.match(/.{0,40}(undefined|NaN|\\[object).{0,30}/)[0]);return r}'''
with sync_playwright() as p:
    b=p.chromium.launch(executable_path=os.environ.get('CHROME','/usr/bin/google-chrome')); bad=set(); n=0
    for seed in range(int(sys.argv[1]) if len(sys.argv)>1 else 4):
        RN.seed(seed); ph=seed%2; html=phtml if ph else phtml_pc; st['farm']=[]; st['update']=None
        g=phone(b,*([(412,892),(360,640)][seed//2%2])) if ph else page(b,*[(1720,980),(1280,720)][seed//2%2])
        g.evaluate('window.open=()=>null')
        trail=[]
        for step in range(260):
            q=RN.random()
            try:
                if q<.72:
                    t=g.evaluate('''r=>{const l=[...document.querySelectorAll("button,summary,[data-l=pick],select,input")].filter(e=>{const b=e.getBoundingClientRect();if(!b.width||e.disabled||b.bottom<0||b.top>innerHeight||b.right<0||b.left>innerWidth)return false;const x=document.elementFromPoint(Math.min(innerWidth-1,Math.max(0,b.left+b.width/2)),Math.min(innerHeight-1,Math.max(0,b.top+b.height/2)));return x&&(e.contains(x)||x.contains(e))}).filter(e=>!["out","up","kx"].includes(e.id));if(!l.length)return null;const e=l[Math.floor(r*l.length)],b=e.getBoundingClientRect();if(e.tagName=="SELECT"){e.selectedIndex=Math.floor(r*7919%1*e.options.length);e.dispatchEvent(new Event("change",{bubbles:true}));return["select",e.id||e.dataset.f]}return[b.left+b.width/2,b.top+b.height/2,(e.id||e.className)+"|"+(e.dataset.l||e.dataset.a||"")]}''',RN.random())
                    if not t: trail.append('none'); g.evaluate('PH?PHONE.back():LK.toggle(false)'); continue
                    trail.append(str(t[-1]))
                    if t[0]!='select': (g.touchscreen.tap if ph else g.mouse.click)(t[0],t[1])
                elif q<.88 and not ph: k=RN.choice(KEYS); trail.append('key '+k); g.keyboard.press(k)
                elif q<.92: trail.append('type'); g.evaluate('''r=>{const l=[...document.querySelectorAll("input")].filter(e=>e.offsetParent);const e=l[Math.floor(r*l.length)];if(e){e.value=["rose","sli","<b>","zz","hand cannon arc",""][Math.floor(r*997%6)];e.dispatchEvent(new Event("input",{bubbles:true}))}}''',RN.random())
                elif q<.95: trail.append('reload'); g.evaluate('load(true)')
                elif ph: trail.append('back'); g.evaluate('PHONE.back()')
                else:
                    i=RN.choice(st['items']); trail.append('farm hit')
                    if st['farm']: st['farm'][0].update(hit=i['id'],told=False)
                    g.evaluate('load(true)')
                if step%4==0: g.wait_for_timeout(RN.choice([10,60,250]))
                r=g.evaluate(INV); n+=1
                if r or g.errs:
                    m=(tuple(r),tuple(g.errs[:2]))
                    if m not in bad: bad.add(m); print('seed',seed,'step',step,r,g.errs[:2],trail[-7:]); g.screenshot(path=f'/tmp/mob/mk{len(bad)}.png')
                    g.errs.clear()
                    if len(bad)>12: raise SystemExit
            except SystemExit: raise
            except Exception as e: print('EXC',seed,step,str(e)[:160],trail[-5:]); break
        g.close()
    print('steps',n,'problems',len(bad))
