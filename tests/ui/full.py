exec(open('/tmp/w3.py').read())
for i in st['items']:
    if i['w']: i['am']=random.choice(['Primary','Primary','Special','Heavy'])
ok=[0,0]
def chk(name,c,info=''):
    ok[0 if c else 1]+=1; print(('ok   ' if c else 'FAIL ')+name,info if not c else '')
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome'); g=page(b); W=g.wait_for_timeout; J=g.evaluate
    T=lambda:g.locator('#toast>div').last.inner_text(); n=lambda:g.locator('#list .t').count()
    total=n(); chk('every weapon has exactly one tile',total==sum(1 for i in st['items'] if i['w']),total)
    chk('counts add up',J('[...document.querySelectorAll(".mf b")].reduce((a,b)=>a+ +b.textContent,0)')==total)
    P=lambda s:J(f'getComputedStyle(document.querySelector("{s}")).backgroundImage').count('bungie.net')
    g.locator('#list .t').nth(20).hover(); chk('a gun you point at keeps its picture',P('#list .t:hover')==2); g.locator('#list .t').nth(20).click(); chk('a selected gun keeps its picture',P('#list .t.sel')==2); g.mouse.move(700,20); chk('and after',P('#list .t.sel')==2); g.keyboard.press('Escape')
    # marks
    g.keyboard.press('o'); W(300); chk('O hides marks',J('getComputedStyle(document.querySelector("#list .t"),"::after").display')=='none' and not g.locator('.mf').first.is_visible() if True else 0); g.click('#ov'); W(300); chk('button shows marks',J('getComputedStyle(document.querySelector("#list .t"),"::after").display')=='block')
    c=int(g.locator('.mf[data-m="2"] b').inner_text()); g.click('.mf[data-m="2"]'); chk('mark filter count',n()==c,(n(),c)); g.click('.mf[data-m="2"]'); chk('mark filter off',n()==total)
    # filters
    g.click('#fo'); W(300); chk('filters open',g.is_visible('#fp')); g.click('.fk[data-k="type"]'); chk('stays open after picking a category',g.is_visible('#fp'))
    g.click('.fo[data-o="Hand Cannon"]'); g.click('.fo[data-o="Shotgun"]'); hs=sum(1 for i in st['items'] if i['w'] and i['ty'] in('Hand Cannon','Shotgun')); chk('two types together',n()==hs,(n(),hs)); chk('stays open after picking options',g.is_visible('#fp'))
    g.click('.fk[data-k="tier"]'); g.click('.fo[data-o="Tier 5"]'); chk('type and tier combine',n()==sum(1 for i in st['items'] if i['w'] and i['ty'] in('Hand Cannon','Shotgun') and i['g']==5)); chk('text not green',J('getComputedStyle(document.querySelector(".fk.has")).color')=='rgb(243, 242, 239)')
    g.keyboard.press('Escape'); W(250); chk('Esc closes filters',not g.is_visible('#fp')); chk('count shown',g.inner_text('#fo')=='3 applied'); g.click('#clear'); chk('clear',n()==total and g.inner_text('#fo')=='0 applied')
    g.keyboard.press('f'); W(300); g.keyboard.press('ArrowDown'); g.keyboard.press('ArrowRight'); chk('filters by keyboard',J('document.activeElement.className')=='fo'); g.keyboard.press('ArrowLeft'); chk('back to categories',J('document.activeElement.className').startswith('fk')); g.keyboard.press('f'); W(250); chk('F closes',not g.is_visible('#fp')); g.keyboard.press('Escape')
    for k in ['slot','type','el','am','tier','rare','mw','dup','lk']:
        g.keyboard.press('f'); W(60); g.click(f'.fk[data-k="{k}"]'); s=J('[...document.querySelectorAll(".fo span")].reduce((a,b)=>a+ +b.textContent,0)'); g.keyboard.press('Escape'); W(170); chk(f'filter {k} covers everything',s==total,(k,s))
    # sort
    for v,f in [('power','p'),('tier','g')]:
        g.select_option('#so',v); a=J(f'[...document.querySelectorAll("#list section:last-child .t")].map(e=>by[e.dataset.id].{f})'); chk('sort '+v,a==sorted(a,reverse=True) and n()==total)
    g.select_option('#so','new'); a=[int(x) for x in J('[...document.querySelectorAll("#list section:last-child .t")].map(e=>e.dataset.id)')]; chk('sort newest',a==sorted(a,reverse=True)); g.select_option('#so','name'); a=J('[...document.querySelectorAll("#list section:last-child .t")].map(e=>by[e.dataset.id].n)'); chk('sort name',a==sorted(a)); g.select_option('#so','type')
    # search
    g.click('body',position={'x':700,'y':60}); g.keyboard.press('/'); g.keyboard.type('kill clip hand'); W(250); chk('search',0<n()<total and all('hand' in x.lower() for x in J('[...document.querySelectorAll("#list .t")].map(e=>by[e.dataset.id].f)'))); g.keyboard.press('ArrowDown'); chk('down goes to results',J('document.activeElement.className').startswith('t ')); g.fill('#q','zzz'); W(200); chk('nothing matches',"Nothing matches" in g.inner_text('#list')); g.click('#list button'); chk('clear everything',n()==total)
    # details and actions
    g.click('.mf[data-m="4"]'); v=J('[...document.querySelectorAll("#list .t")].map(e=>e.dataset.id).filter(i=>by[i].l=="v")'); g.click(f'[data-id="{v[0]}"]'); chk('details open',g.locator('.head strong').inner_text().lower()==J('by[sel].n').lower()); 
    delay_nodes=J('document.querySelectorAll("*").length'); chk('light page',delay_nodes<total+700,delay_nodes)
    for k in range(3): g.keyboard.press('s')
    W(700); chk('three quick sends all go',[a['id'] for a in acts if a['do']=='send']==v[:3] and all(J(f'by["{x}"].l')!='v' for x in v[:3]),acts); chk('moved on to the next gun',J('sel')==v[3])
    g.locator('#toast button').last.click(); W(400); chk('undo brings it back',J(f'by["{v[2]}"].l')=='v' and acts[-1]['to']=='vault')
    was=J('!!by[sel].lk'); g.keyboard.press('l'); W(200); chk('lock',J('!!by[sel].lk')!=was); g.locator('#toast button').last.click(); W(200); chk('undo lock',J('!!by[sel].lk')==was)
    s=J('sel'); g.keyboard.press('k'); W(500); chk('keep',J(f'by["{s}"].tag')=='keep' and J(f'by["{s}"].m')==5); g.locator('#toast button').last.click(); W(600); chk('undo keep',J(f'by["{s}"].m')==4,J(f'by["{s}"].m'))
    fail[0]=1; J(f'pick("{s}")'); g.keyboard.press('s'); W(400); chk('a refusal is shown and stays put','full' in T() and J(f'by["{s}"].l')=='v' and J('sel')==s and not J('!!document.querySelector(".wait")')); fail[0]=0
    g.keyboard.press('Escape'); chk('Esc dismisses',J('sel')is None); g.click('.mf[data-m="4"]')
    e=J('[...document.querySelectorAll("#list .t")].map(e=>e.dataset.id).find(i=>by[i].l=="v"&&!by[i].x&&by[i].sl=="Energy")'); J(f'pick("{e}")'); g.click('[data-a=equip]'); W(400); chk('equip',J(f'by["{e}"].eq') and J(f'S.items.filter(i=>i.eq&&i.sl=="Energy"&&i.l===by["{e}"].l).length')==1); g.locator('#toast button').last.click(); W(400); chk('undo equip',not J(f'by["{e}"].eq'))
    J(f'pick("{e}")'); pk=J('(()=>{const c=S.items.filter(i=>i.w).map(i=>[i.id,i.cols.find(c=>c.o.length>1)]).find(x=>x[1]);return [c[0],c[1].o.find(h=>h!=c[1].a)]})()'); J(f'pick("{pk[0]}")'); g.click(f'.p[data-p="{pk[1]}"]'); chk('perk text',g.is_visible('.perk')); g.click('[data-a=perk]'); W(300); chk('perk selected',J(f'by[sel].cols.some(c=>c.a=={pk[1]})')); g.locator('#toast button').last.click(); W(300); chk('undo perk',not J(f'by["{pk[0]}"].cols.some(c=>c.a=={pk[1]})'))
    J('pick(S.items.find(i=>i.w&&twin["w"+i.n].length>2&&!i.x).id)'); J('document.querySelector(".in").scrollTop=25'); g.evaluate('side()'); chk('details keep their place',J('document.querySelector(".in").scrollTop')==25); J('pick(S.items.filter(i=>i.w&&!i.x)[9].id)'); chk('a new gun starts at the top',J('document.querySelector(".in").scrollTop')==0)
    # menu
    g.locator('#list .t').nth(40).click(button='right'); W(250); chk('menu',g.locator('#menu button').count()==8); g.keyboard.press('ArrowUp'); chk('menu keys',J('document.activeElement.dataset.a')=='junk'); g.keyboard.press('Escape'); W(200); chk('menu closes',g.locator('#menu').count()==0)
    bx=g.locator('#list .t').nth(60); bx.scroll_into_view_if_needed(); bx.click(button='right'); W(250); r=J('(r=>[r.right<=innerWidth,r.bottom<=innerHeight])(document.querySelector("#menu").getBoundingClientRect())'); chk('menu fits',all(r)); g.mouse.click(760,40); W(200); chk('click away closes menu',g.locator('#menu').count()==0)
    # twins, footer
    J('pick(S.items.find(i=>i.w&&twin["w"+i.n].length>2).id)'); a=J('sel'); g.locator('#tw .t').first.click(); chk('other copies',J('sel')!=a and J('by[sel].n')==J(f'by["{a}"].n')); chk('its tile stays in the grid',J('T.get(sel).isConnected'))
    g.click('#keys [data-a=marks]'); chk('footer buttons',not J('ov')); g.keyboard.press('o'); g.keyboard.press('Escape')
    # refresh
    g.click('#re'); W(400); chk('refresh answers','nothing has changed' in T(),T()); chk('nothing resent',"rev=" in served[-1]); gone=[i for i in st['items'] if i['w'] and i['l']=='v'][:3]; st['items']=[i for i in st['items'] if i not in gone]; g.keyboard.press('r'); W(500); chk('refresh finds removed guns','3 gone' in T(),T()); chk('tiles removed',n()==total-3)
    top=J('(document.querySelector("#main").scrollTop=900,document.querySelector("#main").scrollTop)'); st['items'][5]['lk']=not st['items'][5]['lk']; J('load(true)'); W(400); chk('no jump on update',J('document.querySelector("#main").scrollTop')==top)
    # armor
    g.click('#tab button:nth-child(2)'); W(200); arm=sum(1 for i in st['items'] if not i['w']); chk('armor',n()==arm); J('pick(S.items.find(i=>!i.w).id)'); chk('armor details',g.is_visible('.verdict')); g.screenshot(path='/tmp/n5.png'); g.click('#tab button:nth-child(1)'); chk('back to weapons',n()==total-3)
    # update
    st['update']={'version':'0.4.0','notes':'x'}; g.keyboard.press('r'); W(400); chk('update offered',g.inner_text('#up')=='Update to 0.4.0'); g.click('#up'); W(2200); chk('updates and reloads',not g.is_visible('#up') and n()==total-3)
    for sel_,nm_ in [('#left','left'),('#side','side'),('#main','main')]: chk('no sideways scroll '+nm_,J(f'document.querySelector("{sel_}").scrollWidth<=document.querySelector("{sel_}").clientWidth'))
    chk('no page errors',not g.errs,g.errs)
    for w,h in [(1920,1040),(1366,768),(1100,800),(700,900),(390,800)]:
        m=page(b,w,h); m.locator('#list .t').nth(3).click(); m.wait_for_timeout(200); m.screenshot(path=f'/tmp/s{w}.png'); chk(f'fits {w}',m.evaluate('document.documentElement.scrollWidth')<=w and not m.errs,m.errs); m.close()
    print(ok); b.close()
