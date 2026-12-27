import os; H=os.path.dirname(os.path.abspath(__file__))+'/'; os.makedirs('/tmp/mob',exist_ok=True)
import json,hashlib,time,sys
from playwright.sync_api import sync_playwright
R=os.path.dirname(os.path.dirname(H[:-1]))+'/'
rd=lambda f:open(R+f).read()
html=rd('src/window.html').replace('/*CSS*/',rd('src/window.css')+rd('src/lookup.css')).replace('/*JS*/',rd('src/window.js')+rd('src/lookup.js')).replace('__FONT__',rd('assets/inter.b64').strip()).replace('__KEY__','k')
st=json.load(open(R+'fixtures/state.json'))
# the public test vault is old, so dress it with tiers, masterworks and the counts of the player's own vault
import random; random.seed(4)
for i in st['items']:
    i['u']='/common/'+str(i['h'])+'.jpg'; i['wm']='/wm/x.png'
    if i['w'] and not i['x']: i['g']=random.choice([0,3,4,5,5,5])
    i['mw']=random.random()<.3
for k,v in st['perks'].items(): v['i']='/perk/'+k; v['e']=int(k)%3==0
st['els']=json.load(open(H+'els.json')); st['vault']=1193
BIG=len(sys.argv)>1 and sys.argv[1]=='big'
if BIG:
    more=[]
    for n in range(2):
        for i in st['items']:
            if i['l']=='v': more.append({**i,'id':i['id'][:-1]+'ab'[n]+i['id'][-1]})
    st['items']+=more[:760]
GLY=['M10 58l54-26 22 6-9 9-22 3-8 15H33l3-13-18 11z','M8 52h34l6-12h38v8H60l-4 10H40l-6 16H22l5-16H8z','M14 66L66 22l14 4-6 12-22 14-4 20H36l2-12z','M8 46l20-10h50l10 6v7H62l-6 7H40v15H28l2-14z']
acts=[];fail=[0];served=[];minted=[1000];upd=[None];delay=[0]
for n,i in enumerate(st['items']):  # AMMOFIX
    if i['w']: i['am']=['Primary','Special','Heavy'][n%3]
st['champs']={'Barrier':'/ch/1.png','Overload':'/ch/2.png','Unstoppable':'/ch/3.png'} # CHAMPFIX
for n,i in enumerate(st['items']): i['ch']=['Barrier','Overload','Unstoppable','Barrier'][n%4] if i['w'] and n%97 else ''
LKA=json.load(open('/tmp/mob/lkall.json')); st['farm']=[]
def rev(): return hashlib.md5(json.dumps(st).encode()).hexdigest()[:12]
def route(r):
    u=r.request.url
    if 'bungie.net' in u:
        h=int(hashlib.md5(u.encode()).hexdigest()[:6],16); c=h%360
        if '/wm/' in u: b='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><path d="M3 3h20v18l-10 6-10-6z" fill="#fff" fill-opacity=".9"/><path d="M8 8h10v10l-5 3-5-3z" fill="#222"/></svg>'
        elif '/perk/' in u: b=f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><path d="{["M20 70L48 20l28 50-28-14z","M24 24h48v10H58v40H38V34H24z","M48 18l10 20 20 10-20 10-10 20-10-20-20-10 20-10z"][h%3]}" fill="#fff"/></svg>'
        elif '/ch/' in u: b='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><path d="M48 10l34 60H14z" fill="#fff"/></svg>'
        elif '/el/' in u: b=f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><circle cx="48" cy="48" r="34" fill="hsl({c} 70% 60%)"/></svg>'
        else: b=f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96"><path d="{GLY[h%4]}" fill="hsl({c} 42% 64%)" stroke="#000" stroke-opacity=".5" stroke-width="2"/><path d="{GLY[h%4]}" fill="#000" fill-opacity=".25" transform="translate(0 4)" clip-path="inset(50% 0 0 0)"/></svg>'
        return r.fulfill(content_type='image/svg+xml',body=b)
    if '/ping' in u: return r.fulfill(json={'version':upd[0] or '0.3.0'})
    if u.endswith('/update'): return r.fulfill(json={'version':upd[0] or '0.10.0','update':st.get('update')})
    if u.endswith('/lookup'): return r.fulfill(json=LKA[0])
    if '/gun?' in u: return r.fulfill(json=LKA[1][str({h:x['h'] for x in LKA[0]['guns'] for h in x['tw']}[int(u.split('?')[1])])])
    if '/perk?' in u: return r.fulfill(json={'d':'Sliding partially reloads this weapon and temporarily boosts range and stability.','t':'Refills 20% of the magazine.\n+20 Range, +30 Stability for 3 seconds.'})
    if '/state' in u:
        served.append(u.split('/state')[1]); time.sleep(delay[0]); v=rev()
        b={'same':True} if 'rev='+v in u else dict(st)
        return r.fulfill(json={**b,'rev':v,'minted':minted[0],'age':5,'version':upd[0] or '0.10.0','update':st.get('update')})
    if '/act' in u:
        b=r.request.post_data_json; acts.append(b)
        if b['do']=='input': st['input']=b['input']; return r.fulfill(json={'ok':True})
        if b['do']=='update': upd[0]='0.4.0'; st['update']=None; return r.fulfill(json={'version':'0.4.0'})
        if b['do']=='farm': st['farm'].append({'n':b['name'],'p':b['perks'],'hit':None,'told':False}); return r.fulfill(json={'ok':True,'had':0})
        if b['do']=='unfarm': st['farm']=[f for f in st['farm'] if not(f['n']==b['name'] and f['p']==b['perks'])]; return r.fulfill(json={'ok':True})
        if b['do']=='farm_told':
            for f in st['farm']: f['told']=True
            return r.fulfill(json={'ok':True})
        if fail[0]: return r.fulfill(json={'error':"Your Warlock's kinetic slot is full. Shard or move something first."})
        i=next(x for x in st['items'] if x['id']==b['id']); n=[c['n'] for c in st['chars']]; mv=[]
        if b['do']=='send': i['l']='v' if b['to']=='vault' else n.index(b['to']); mv=[[i['id'],i['l']]]
        if b['do'] in('lock','unlock'): i['lk']=b['do']=='lock'
        if b['do']=='equip':
            for o in st['items']:
                if o['eq'] and o['sl']==i['sl'] and o['l']==n.index(b['to']): o['eq']=False
            i['eq']=True; i['l']=n.index(b['to']); mv=[[i['id'],i['l']]]
        if b['do']=='tag': i['tag']=b['tag'] or None; i['m0']=i.get('m0',i['m']); i['m']=4 if b['tag']=='junk' else 5 if b['tag']=='keep' else i['m0']
        return r.fulfill(json={'ok':True,'moved':mv,'notes':[]})
    r.fulfill(content_type='text/html',body=html)
def page(b,w=1720,h=980):
    g=b.new_page(viewport={'width':w,'height':h}); g.errs=[]
    g.on('pageerror',lambda e:g.errs.append(str(e))); g.on('console',lambda m:m.type in('error','warning') and g.errs.append(m.text)); g.route('**/*',route)
    g.goto('http://127.0.0.1:48128/?k=k'); g.wait_for_selector('#list .t'); g.wait_for_timeout(500); return g
