import os; H=os.path.dirname(os.path.abspath(__file__))+'/'; os.makedirs('/tmp/mob',exist_ok=True)
import re
src=open(H+'base.py').read(); exec(src)
JS=rd('src/phone.js')+rd('src/window.js')+rd('src/lookup.js'); CSS=rd('src/window.css')+rd('src/lookup.css')+rd('src/phone.css')
html=rd('src/window.html').replace('<body>','<body class="phone">').replace('width=device-width,initial-scale=1','width=device-width,initial-scale=1,viewport-fit=cover').replace('/*CSS*/',CSS).replace('/*JS*/',JS).replace('__FONT__',rd('assets/inter.b64').strip()).replace('__KEY__','k')
def phone(b,w=412,h=892,state=None):
    c=b.new_context(viewport={'width':w,'height':h},device_scale_factor=2,is_mobile=True,has_touch=True); g=c.new_page()
    g.errs=[]; g.on('pageerror',lambda e:g.errs.append(str(e))); g.on('console',lambda m:g.errs.append(m.text) if m.type=='error' else None)
    def rt(r):
        if state and state[0] and '/state' in r.request.url: return r.fulfill(json=state[0])
        return route(r)
    g.route('**/*',rt); g.goto('http://127.0.0.1:48128/?k=k'); g.wait_for_timeout(900); return g
