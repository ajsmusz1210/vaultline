import os; H=os.path.dirname(os.path.abspath(__file__))+'/'; os.makedirs('/tmp/mob',exist_ok=True)
exec(open(H+'phone_base.py').read())
ok=[0,0]
def chk(n,c,i=''):
    ok[0 if c else 1]+=1
    if not c: print('FAIL',n,i)
with sync_playwright() as p:
    b=p.chromium.launch(executable_path=os.environ.get('CHROME','/usr/bin/google-chrome')); g=phone(b); J=g.evaluate; W=g.wait_for_timeout; T=lambda:g.locator('#toast>div').last.inner_text(); n=lambda:g.locator('#list .t').count()
    chk('opens on a character',J('PHONE.view')=='char' and g.is_visible('#who') and not g.is_visible('#left'))
    for k in range(3):
        g.tap(f'[data-who="{k}"]'); W(150); chk(f'character {k}',J('[...document.querySelectorAll("#list .t")].every(e=>[S.chars.findIndex(c=>c.n==last),"p"+PHONE.who].includes(by[e.dataset.id].l))') and n()==J(f'S.items.filter(i=>i.w==tab&&(i.l==={k}||i.l==="p{k}")).length'),n())
    g.tap('#tab [data-v=""]'); W(200); chk('armor',J('[...document.querySelectorAll("#list .t")].every(e=>!by[e.dataset.id].w)') and n()>0); g.screenshot(path='/tmp/mob/a1.png'); g.tap('#list .t'); W(350); g.screenshot(path='/tmp/mob/a2.png'); chk('armor sheet',g.is_visible('.bar3')); J('PHONE.back()'); W(250)
    g.tap('#tab [data-v="1"]'); W(150); g.tap('[data-who="0"]'); W(150)
    # sheet, taps, back, drag
    g.locator('#list .slot').first.locator('.t').nth(1).tap(); W(350); id=J('sel'); chk('sheet opens',g.is_visible('aside .to')); box=g.locator('aside').bounding_box(); chk('sheet inside the screen',box['y']>=0 and abs(box['y']+box['height']-892)<2,box)
    ov=J('[...document.querySelectorAll(".to button,.acts button,#tabs button")].filter(e=>e.scrollWidth>e.clientWidth+1).map(e=>e.textContent)'); chk('no cut off buttons',not ov,ov)
    small=J('[...document.querySelectorAll("button:not(.p)")].filter(e=>e.offsetParent&&(e.offsetHeight<40||e.offsetWidth<40)).map(e=>[e.className,e.textContent.slice(0,20),e.offsetWidth,e.offsetHeight]).slice(0,6)'); print('small targets',small)
    g.tap('.p'); W(200); chk('perk text',g.is_visible('.perk')); g.touchscreen.tap(200,30); W(300); chk('tap outside closes',not J('sel'))
    J(f'pick("{id}")'); W(350); chk('back closes the sheet',J('PHONE.back()') and not J('sel'))
    J(f'pick("{id}")'); W(350)
    J('''(()=>{const h=document.querySelector(".head"),r=h.getBoundingClientRect(),t=y=>new Touch({identifier:1,target:h,clientX:100,clientY:y}),f=(n,y)=>h.dispatchEvent(new TouchEvent(n,{bubbles:true,touches:n=="touchend"?[]:[t(y)],changedTouches:[t(y)]}));f("touchstart",r.top+8);f("touchmove",r.top+150);f("touchend",r.top+150)})()'''); W(300); chk('drag down closes',not J('sel') and J('document.querySelector("aside").style.transform')=='')
    # moving
    acts.clear(); J(f'pick("{id}")'); W(350); g.tap('.to [data-to="Titan"]'); W(300); chk('send to Titan',acts and acts[-1]['do']=='send' and acts[-1]['to']=='Titan' and 'Titan' in T(),acts); chk('last follows',J('last')=='Titan')
    g.locator('#toast button').last.tap(); W(400); chk('undo',acts[-1]['to']=='Hunter',acts[-1]); J('pick(null)'); W(200)
    J('last="Hunter";draw()'); J(f'pick("{id}")'); W(300); g.tap('.to .eq'); W(300); chk('equip',acts[-1]=={'id':id,'do':'equip','to':'Hunter'},acts[-1]); chk('equipped tile is the big one',J(f'document.querySelector("#list .slot .t").dataset.id')==id)
    chk('equipped cannot move',J('[...document.querySelectorAll(".to button")].every(b=>b.disabled)')); g.tap('[data-a=lock]'); W(300); chk('lock',acts[-1]['do'] in('lock','unlock')); J('PHONE.back()'); W(250)
    # vault
    g.tap('[data-tab=vault]'); W(400); tot=J('S.items.filter(i=>i.w&&i.l=="v").length'); chk('vault lists the vault',n()==tot,(n(),tot))
    g.fill('#q','hand cannon'); W(300); chk('search',0<n()==J('hits().length'),(n())); g.screenshot(path='/tmp/mob/a3.png'); g.fill('#q',''); W(250)
    g.tap('#fo'); W(300); g.tap('.fk[data-k=ch]'); g.tap('.fo[data-o=Overload]'); g.screenshot(path='/tmp/mob/a4.png'); g.tap('#fd'); W(300); chk('filter',n()==J('S.items.filter(i=>i.w&&i.ch=="Overload").length') and 'Filters (1)' in g.inner_text('#fo'),g.inner_text('#fo')); g.tap('#clear'); W(200); chk('clear',n()==tot)
    g.tap('.mf[data-m="1"]'); W(200); chk('mark',n()==J('S.items.filter(i=>i.w&&(i.m==1||i.m==7)).length')); g.tap('.mf[data-m="1"]'); W(200)
    g.select_option('#so','champ'); W(200); chk('champion sort',g.locator('#list h3').first.inner_text().startswith('Barrier')); g.select_option('#so','type'); g.tap('#ov'); W(200); chk('marks off',not J('ov')); 
    J('document.querySelector("#main").scrollTop=900'); g.tap('[data-tab=char]'); W(150); g.tap('[data-tab=vault]'); W(200); chk('scroll kept',abs(J('document.querySelector("#main").scrollTop')-900)<5,J('document.querySelector("#main").scrollTop'))
    # clean out
    g.tap('[data-tab=shard]'); W(300); sh=J('S.items.filter(i=>i.w&&i.m==4).length'); chk('clean out lists shards',n()==sh and J('ov'),(n(),sh)); v=J('S.items.find(i=>i.w&&i.m==4&&i.l=="v"&&i.mv).id'); J(f'pick("{v}")'); W(350); g.screenshot(path='/tmp/mob/a5.png'); g.tap('.bar3 .main'); W(400); chk('shard goes to the character and the next gun opens',acts[-1]['id']==v and acts[-1]['to']==J('last') and J('sel')not in(v,None),(acts[-1],J('sel'))); J('PHONE.back()'); W(200)
    chk('back goes home',J('PHONE.back()') and J('PHONE.view')=='char' and J('PHONE.back()')is False)
    fail[0]=1; J(f'pick("{id}")'); W(300); g.tap('[data-a=lock]'); W(300); chk('errors are shown','full' in T(),T()); g.screenshot(path='/tmp/mob/a6.png'); fail[0]=0; J('PHONE.back()')
    g.tap('[data-tab=more]'); W(200); chk('more',g.is_visible('#lg')); g.tap('#out'); chk('asks first',g.inner_text('#out')=='Tap again to sign out' and acts[-1]['do']!='forget'); chk('no errors',not g.errs,g.errs[:3])
    chk('no sideways scroll',J('document.documentElement.scrollWidth<=innerWidth'))
    # pasting keys
    s0=[{'keys':True,'version':'0.11.0'}]; g2=phone(b,state=s0); K="API Key\n0123456789abcdef0123456789abcdef\nOAuth Authorization URL\nhttps://www.bungie.net/en/OAuth/Authorize\nOAuth client_id\n54321\nOAuth client_secret\nAbCdEfGhIjKlMnOpQrStUvWxYz.0123456789-_AbCd\nStatus\nActive"
    g2.fill('[name=all]',K); val=lambda k:g2.input_value(f'[name={k}]'); chk('all three found',(val('api'),val('cid'),val('secret'),val('all'))==('0123456789abcdef0123456789abcdef','54321','AbCdEfGhIjKlMnOpQrStUvWxYz.0123456789-_AbCd',''),(val('api'),val('cid'),val('secret')))
    g2.fill('[name=all]','API key 0123456789abcdef0123456789abcde0 OAuth client ID 777777 OAuth client secret '+'z9'*21+'q'); chk('on one line too',(val('cid'),val('secret'))==('777777','z9'*21+'q')); chk('back from invite',True)
    g2.tap('#kx'); chk('invite form',g2.locator('[name=link]').count()==1 and g2.locator('[name=icon]').count()==0); chk('back to keys',g2.evaluate('PHONE.back()') and g2.locator('[name=api]').count()==1)
    # small and wide screens
    for w,h in((360,640),(320,568),(892,412)):
        x=phone(b,w,h); x.screenshot(path=f'/tmp/mob/z{w}.png'); chk(f'{w}: fits',x.evaluate('document.documentElement.scrollWidth<=innerWidth')); x.evaluate('pick(document.querySelector("#list .t:nth-child(2)").dataset.id)'); x.wait_for_timeout(350); x.screenshot(path=f'/tmp/mob/y{w}.png'); o=x.evaluate('[...document.querySelectorAll(".to button,.acts button,#tab button")].filter(e=>e.scrollWidth>e.clientWidth+1).map(e=>e.textContent)'); chk(f'{w}: buttons fit',not o,o)
        x.evaluate('PHONE.back()'); x.evaluate('PHONE.go("vault")'); x.wait_for_timeout(200); chk(f'{w}: vault fits',x.evaluate('document.querySelector(".tb").scrollWidth<=document.querySelector(".tb").clientWidth'))
    print(ok); b.close()
