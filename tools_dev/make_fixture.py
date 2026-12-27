"""Builds a near-real item table for local testing from public packages. Test data only; nothing here ships."""
import json,re,collections
B='/tmp/d2src/np/ds/package/'; F='/home/claude/vaultline/fixtures/'
txt=open(B+'Enums.d.ts').read()
sec=txt[txt.index('enum InventoryItemHashes'):]; sec=sec[:sec.index('\n}')]
en={int(h):n for n,h in re.findall(r'^\s+(\w+) = (\d+),',sec,re.M)}
pc=json.load(open(B+'DeepsightPlugCategorisation.json')); clar=json.load(open('/tmp/d2src/clar.json')); pop=json.load(open('/tmp/d2src/perk.json'))
al=lambda s:re.sub(r'[^a-z0-9]','',s.lower()); sp=lambda n:re.sub(r'(?<=[a-z0-9])(?=[A-Z])',' ',n)
true={}
for m in('pve','pvp'):
    for w in pop[m]:
        for c in w['columns']:
            for p in c['perks']:
                for q in p['perk'].split(' + '): true[al(q)]=q
kinds={'Barrel':'barrels','Magazine':'magazines','MagazineGrenadeLauncher':'magazines_gl','Trait':'frames','Origin':'origins','Stock':'stocks','Grip':'grips','Bowstring':'bowstrings','Arrow':'arrows','Scope':'scopes','Battery':'batteries','Frame':'intrinsics','Blade':'blades','Guard':'guards','Haft':'hafts','LauncherBarrel':'tubes','BarrelGrenadeLauncher':'tubes','Rail':'rails','Bolt':'bolts','Deprecated':'frames'}
items={}; miss=collections.Counter()
def nm(h):
    n=re.sub(r'(_\w+)$','',en.get(h,'')); n=re.sub(r'\d{4,}$','',n); n=re.sub(r'(Refit)?(Enhanced)?[A-Z][a-z]*(Trait)?Plug$',lambda m:'',n) if False else re.sub(r'Plug$','',n)
    for s in ['EnhancedTrait','RefitTrait','Trait','EnhancedBarrel','Barrel','EnhancedMagazine','Magazine','EnhancedLauncherBarrel','LauncherBarrel','EnhancedOriginTrait','OriginTrait','EnhancedBattery','Battery','EnhancedStock','Stock','EnhancedGrip','Grip','EnhancedBowstring','Bowstring','EnhancedArrow','Arrow','Scope','Sight','Blade','Guard','Haft','EnhancedIntrinsic','Intrinsic']:
        if n.endswith(s) and len(n)>len(s) and (al(n[:-len(s)]) in true or al(n) not in true): n=n[:-len(s)]; break
    return true.get(al(n)) or sp(n)
for k,v in pc.items():
    h=int(k); t=(v.get('typeName') or '').removesuffix('Enhanced'); g=v.get('categoryName')
    c=kinds.get(t) if g in('Perk','Intrinsic') else 'v400.plugs.weapons.masterworks.stat.x' if v['fullName']=='Masterwork/Weapon' else 'enhancements.v2_general' if g=='Mod' else 'other'
    if c is None: miss[v['fullName']]+=1; c='other'
    n=clar[k]['name'] if clar.get(k,{}).get('type','').startswith('Weapon Trait') else None
    items[k]={"hash":h,"displayProperties":{"name":n or nm(h) or "x"},"itemType":19,"plug":{"plugCategoryIdentifier":c}}
print('unmapped',miss.most_common(12))
W={}
for m in('pve','pvp'):
    for w in pop[m]:
        for h in w['item_hashes']+[w['item_hash']]: W[h]=(w['name'] if w['name'].endswith('(Adept)') else re.sub(r' \([^)]*\)$','',w['name']),w['type'])
prof=json.load(open('/tmp/d2src/dim/src/testing/data/profile-2026-12-19.json')); prof=prof.get('Response',prof)
allit=prof['profileInventory']['data']['items']+[i for g in('characterInventories','characterEquipment') for c in prof[g]['data'].values() for i in c['items']]
SUF=['SubmachineGun','AutoRifle','PulseRifle','ScoutRifle','HandCannon','Sidearm','CombatBow','LinearFusionRifle','FusionRifle','SniperRifle','Shotgun','TraceRifle','Glaive','MachineGun','RocketLauncher','GrenadeLauncher','Sword']
ARM={'Helmet':3448274439,'Gauntlets':3551918588,'ChestArmor':14239492,'LegArmor':20886954,'WarlockBond':1585787867,'TitanMark':1585787867,'HunterCloak':1585787867}
for h,(n,t) in W.items(): items[str(h)]={"hash":h,"displayProperties":{"name":n,"icon":""},"itemTypeDisplayName":t,"itemType":3,"classType":3,"inventory":{"tierType":5,"bucketTypeHash":2465295065}}
ex={h for m in('pve','pvp') for w in pop[m] if not w['columns'] for h in w['item_hashes']}
cnt=collections.Counter()
for i in allit:
    h=i['itemHash']; k=str(h); e=re.sub(r'\d{4,}$','',re.sub(r'(_\w+)$','',en.get(h,'')))
    if k in items and items[k]['itemType']==3:
        if h in ex: items[k]['inventory']['tierType']=6
        if i['bucketHash'] not in(138197802,215593132): items[k]['inventory']['bucketTypeHash']=i['bucketHash']
        cnt['pop weapon']+=1; continue
    for s,(ty,b) in {**{s:(3,2465295065) for s in SUF},**{s:(2,b) for s,b in ARM.items()}}.items():
        if e.endswith(s): items[k]={"hash":h,"displayProperties":{"name":sp(e[:-len(s)])},"itemTypeDisplayName":s,"itemType":ty,"classType":3 if ty==3 else 0,"inventory":{"tierType":5,"bucketTypeHash":b}}; cnt['weapon' if ty==3 else 'armor']+=1; break
    else:
        if i.get('itemInstanceId'): cnt['skipped']+=1
print(dict(cnt))
json.dump(items,open(F+'items.json','w')); json.dump(prof,open(F+'profile.json','w'))
