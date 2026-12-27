import sys; sys.argv=['x','big']
exec(open('/tmp/w3.py').read())
for i in st['items']:
    if i['w']: i['am']=random.choice(['Primary','Special','Heavy'])
new=html; old=open('/tmp/old.html').read().replace('__KEY__','k')
with sync_playwright() as p:
    b=p.chromium.launch(executable_path='/usr/bin/google-chrome')
    for name,h in [('0.3.0',old),('new',new)]:
        html=h; g=page(b,1720,980); g.wait_for_timeout(1500)
        c=g.context.new_cdp_session(g); c.send('Emulation.setCPUThrottlingRate',{'rate':1})
        f='''async(fn)=>{const r=[];for(let k=0;k<7;k++){const t=performance.now();await fn_(fn,k);void document.body.offsetHeight;await new Promise(r=>requestAnimationFrame(()=>setTimeout(r)));r.push(performance.now()-t)}r.sort((a,b)=>a-b);return Math.round(r[3])}'''
        g.evaluate('''()=>{window.fn_=(n,k)=>{if(n=="redraw")draw();if(n=="marks"){ov=!ov;draw()}if(n=="search"){q=["hand","auto","kill","so","void","a",""][k];draw()}if(n=="select"){const l=S.items.filter(i=>i.w);pick(l[k*20].id)}if(n=="onegun"){const i=S.items.filter(i=>i.w&&i.l=="v")[k];i.l=0;draw()}}}''')
        r={n:g.evaluate(f,n) for n in ['redraw','marks','search','onegun','select']}
        fr=g.evaluate('''async()=>{const m=document.querySelector("#main");let last=performance.now(),w=[];for(let y=0;y<60;y++){m.scrollTop+=90;await new Promise(r=>requestAnimationFrame(r));const n=performance.now();w.push(n-last);last=n}w.sort((a,b)=>a-b);return [Math.round(w[30]),Math.round(w[57])]}''')
        print(name,'items',g.evaluate('S.items.filter(i=>i.w).length'),'elements',g.evaluate('document.querySelectorAll("*").length'),r,'scroll ms/frame median,p95',fr,g.errs); g.close()
    b.close()
