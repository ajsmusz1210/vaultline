import os; H=os.path.dirname(os.path.abspath(__file__))+'/'; os.makedirs('/tmp/mob',exist_ok=True)
import json,random
R=os.path.dirname(os.path.dirname(H[:-1]))+'/'
v=json.load(open('/tmp/mob/lookup.json')); g=json.load(open('/tmp/mob/guns.json')); st=json.load(open(R+'fixtures/state.json'))
els=['Kinetic','Arc','Solar','Void','Stasis','Strand']
rnd=random.Random(7); hv={'Machine Gun','Sword','Rocket Launcher','Linear Fusion Rifle'}; sp={'Shotgun','Sniper Rifle','Fusion Rifle','Trace Rifle'}
for p in v['perks']: p[1]='/perk/'+str(p[3])
for x in v['guns']:
    x['e']=rnd.choice(els); x['a']='Heavy' if x['t'] in hv else 'Special' if x['t'] in sp else 'Primary'; x['f']=rnd.choice(['Adaptive Frame','Precision Frame','Aggressive Frame','Lightweight Frame','Rapid-Fire Frame']); x['c']=rnd.choice(['Barrier','Overload','Unstoppable']); x['se']=rnd.randint(8,28); x['u']=f"/common/{x['h']}.jpg"; x['w']='/wm/x.png'
own=[i['h'] for i in st['items'] if i['w']]; byh={h:x for x in v['guns'] for h in x['tw']}
w=lambda t,d,n=1,p='':{'t':t,'d':d,'p':p,'now':n}
v['armor']=[{'h':'s1','n':'Techsec','t':'Armor set','cl':'','x':False,'se':27,'u':'/common/1.jpg','w':'/wm/x.png','b':[[2,'Wrecker','Kinetic weapons deal more damage to vehicles and constructs.'],[4,'Concussive Rounds','Breaking a shield with kinetic damage makes a disorienting burst.']],'ns':['Techsec Helm'],'o':1,'ways':[w('Pinnacle Ops','Attune to it, then finish Pinnacle Ops activities.')]},
 {'h':'x5','n':'Getaway Artist','t':'Gauntlets','cl':'Warlock','x':True,'se':5,'u':'/common/2.jpg','w':'/wm/x.png','b':[[0,'Dynamic Duo','Convert your Arc grenade into an improved Arc soul.']],'ns':[],'o':1,'ways':[w('Exotic engrams','They can hold any Exotic you have unlocked.',1,'Focusing it at Rahool is quickest.')]}]
for h,x in g.items():
    x['frame']={'n':byh[int(h)]['f'],'i':'/perk/9','d':'Well-rounded grip, reliable and sturdy.','t':'Impact 84, 140 rounds per minute.'}; x['stats']=[['Impact',84],['Range',43],['Stability',52],['Handling',38],['Reload Speed',47],['Magazine',11]]
    for c in x['cols']:
        for o in c['o']: o['i']='/perk/'+str(o['h']); o['d']=o['d'] or 'Kills with this weapon do something useful for a short time.'
json.dump([v,g],open('/tmp/mob/lkall.json','w'))
print(len(set(own)&set(byh)),'owned guns known')
