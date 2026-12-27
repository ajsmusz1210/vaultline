
/* ---------- Search: every gun and armor set in the game, owned or not ---------- */
self.LK=(()=>{
const CHUNK=60,MODE=["PvE","PvP"],KIND={b:"Barrel",m:"Magazine",t:"Trait",o:"Origin trait",g:"Grip or stock"},ST={1:["now","Drops now"],0:["off","Sunset"],"-1":["ask","Not confirmed"]};
let D=null,open=false,view="guns",mode=keep("lkm")=="1"?1:0,hide=keep("lkh")!=="0",text="",want=[],F={},list=[],shown=0,cur=null,G=null,roll=[],look=null,ask=0,box,seen,told=new Set;
const PICK={t:["Type","All types"],e:["Damage type","All damage types"],a:["Ammo","All ammo"],f:["Frame","All frames"],c:["Champion","Any Champion"],y:["Where it drops","Anywhere"],x:["Rarity","Legendary and Exotic"]};
const APICK={cl:["Class","All classes"],x:["Kind","Sets and Exotics"]};
const el=s=>box.querySelector(s),low=s=>s.toLowerCase(),fmt=n=>n<.1&&n>0?"<0.1%":n+"%";
const img=(u,c="")=>u?`<img class="${c}" src="${esc(pic(u))}" alt="" loading="lazy" decoding="async">`:`<span class="${c}"></span>`;
const art=(g,c="")=>`<span class="la r${g.x?6:5} ${c}">${img(g.u)}${g.w?img(g.w):""}</span>`;
const same=(a,b)=>a.n==b.n&&a.p.length==b.p.length&&a.p.every((x,k)=>x==b.p[k]);
const farms=()=>S?.farm||[],onList=(n,p)=>farms().find(f=>same(f,{n,p}));

/* Every perk asked for has to sit in a column of its own. */
function fits(g,w){if(!w.length)return true;const used=[];const go=k=>k==w.length||g.p.some((c,n)=>!used[n]&&g.sets[n].has(w[k])&&(used[n]=1,go(k+1)||(used[n]=0)));return go(0)}
async function get(){
 const v=await call("/lookup");seen=S?.pop;D=v;if(kept.length){want=kept.map(h=>D.perks.findIndex(p=>p[3]==h)).filter(k=>k>=0);kept=[]}D.at={};D.byPerk=new Map;
 for(const g of D.guns){g.sets=g.p.map(c=>new Set(c));g.q=low([g.n,g.t,g.e,g.f,g.c,g.a].join(" "));for(const h of g.tw)D.at[h]=g;for(const p of new Set(g.p.flat()))D.byPerk.set(p,(D.byPerk.get(p)||0)+1)}
 for(const a of D.armor)a.q=low([a.n,...a.ns,a.cl,a.t,...a.b.flatMap(b=>[b[1],b[2]])].join(" "));
 D.pick=D.perks.map((p,k)=>({k,n:p[0],q:low(p[0]),c:D.byPerk.get(k)||0})).filter(p=>p.c).sort((a,b)=>a.q<b.q?-1:1)}

/* ---------- list ---------- */
const val={y:g=>g.y.map(k=>D.from[k]),x:g=>[view=="armor"?(g.x?"Exotics":"Sets"):g.x?"Exotic":"Legendary"],c:g=>[g.c||"None"]},of=(g,k)=>val[k]?val[k](g):[g[k]].filter(Boolean);
function find(){
 const w=low(text).split(/\s+/).filter(Boolean),f=Object.entries(F),all=view=="armor"?D.armor:D.guns;
 const base=all.filter(g=>(!hide||g.o!=0)&&w.every(x=>g.q.includes(x))&&(view=="armor"||fits(g,want)));
 list=base.filter(g=>f.every(([k,v])=>of(g,k).includes(v)||k=="cl"&&!g.cl));
 const s=low(text.trim()),nm=g=>s&&low(g.n).startsWith(s)?0:1;if(view=="guns")list.sort((a,b)=>nm(a)-nm(b)||(a.r[mode]?.[0]||1e9)-(b.r[mode]?.[0]||1e9)||(a.n<b.n?-1:a.n>b.n?1:b.se-a.se));
 return base}
const status=o=>`<i class="ls ${ST[o][0]}">${ST[o][1]}</i>`;
const src=t=>/^(Not confirmed|Sunset.*)$/.test(t)?"":`<span class="d">${esc(t)}</span>`;
function row(g){
 const r=g.r?.[mode],on=cur==g.h,b=`<button class="lr${on?" on":""}" data-l="open" data-v="${g.h}" aria-pressed="${on}">`;
 if(view=="armor")return`${b}<span class="lrk"></span>${art(g)}<span class="lm"><b>${esc(g.n)}</b><span class="d">${esc(g.x?[g.cl,g.t].filter(Boolean).join(" "):"Set for all classes")}</span></span><span class="lt d">${esc(g.b.map(x=>x[1]).join(", "))}</span><span class="lw">${status(g.o)}${src(g.ways[0].t)}</span></button>`;
 return`${b}<span class="lrk">${r?"#"+r[0]:"\u2013"}</span>${art(g)}<span class="lm"><b>${esc(g.n)}</b><span class="d">${g.e?`<i class="ei d${g.e}"></i>`:""}${esc([g.t,g.f].filter(Boolean).join(", "))}</span></span>
<span class="lt">${r&&r[3]?`${esc(r[3].map(p=>D.perks[p][0]).join(" + "))} <span class="d">${fmt(r[2])}</span>`:`<span class="d">${r?"Too few rolls counted":`No ${MODE[mode]} data`}</span>`}</span><span class="lw">${status(g.o)}${src(D.from[g.y[0]])}</span></button>`}
function more(){const o=el(".lo"),n=list.slice(shown,shown+CHUNK);if(!n.length)return;shown+=n.length;o.insertAdjacentHTML("beforeend",n.map(row).join(""))}
function draw(){
 if(!open||!D)return;
 box.dataset.v=view;
 for(const b of box.querySelectorAll("[data-l=view]"))b.setAttribute("aria-pressed",b.dataset.v==view);
 for(const b of box.querySelectorAll("[data-l=mode]"))b.setAttribute("aria-pressed",b.dataset.v==mode);
 const n=farms().length;el(".lfn").textContent=n||"";el(".lfn").hidden=!n;
 el(".lch").innerHTML=want.map(k=>`<button class="lc" data-l="drop" data-v="${k}" aria-label="Remove ${esc(D.perks[k][0])}">${img(D.perks[k][1])}${esc(D.perks[k][0])}<i>\u00d7</i></button>`).join("");
 if(view=="farm"){farm();return}
 const base=find(),pk=view=="armor"?APICK:PICK,sel=Object.entries(pk).map(([k,[t,any]])=>{
  const m=new Map;for(const g of base)if(Object.entries(F).every(([q,v])=>q==k||of(g,q).includes(v)))for(const v of of(g,k))m.set(v,(m.get(v)||0)+1);
  if(F[k]&&!m.has(F[k]))m.set(F[k],0);const o=[...m].sort((a,b)=>a[0]<b[0]?-1:1);
  return`<label>${t}<select class="bar" data-f="${k}"><option value="">${any}</option>${o.map(([v,c])=>`<option value="${esc(v)}"${F[k]==v?" selected":""}>${esc(v)} (${c})</option>`).join("")}</select></label>`}).join("");
 if(el(".lf")._h!=sel){const f=document.activeElement?.dataset?.f;el(".lf")._h=sel;el(".lf").innerHTML=sel;f&&el(`[data-f="${f}"]`)?.focus()}
 const nf=Object.keys(F).length;el(".lft").textContent=nf?`Filters (${nf})`:"Filters";el(".lft").classList.toggle("has",!!nf);
 el(".lhd").setAttribute("aria-pressed",hide);
 const any=nf||want.length||text;el(".lcl").hidden=!any;
 el(".lct").textContent=`${list.length} ${view=="armor"?"armor sets and Exotics":list.length==1?"gun":"guns"}`;
 el(".lsb").textContent=view=="armor"?"":`Most used in ${MODE[mode]} first`;
 el(".lo").innerHTML="";shown=0;
 if(!list.length)el(".lo").innerHTML=`<div class="empty"><b>Nothing matches</b>${want.length>1?"No gun can roll all of those perks together.":hide?"It may be sunset.":"Try fewer filters."}<br>${hide?`<button data-l="hide">Show sunset gear too</button>`:`<button data-l="clear">Clear everything</button>`}</div>`;
 else more();
 help()}
// The perk looked up last, explained above the guns that can have it.
let asked=0;
async function help(){
 const o=el(".lp"),k=want[want.length-1],me=++asked;if(view!="guns"||k==null){o.hidden=true;return}
 const p=D.perks[k];if(!p.x){try{p.x=await call("/perk?"+p[3])}catch{p.x={d:""}}if(me!=asked)return}
 o.hidden=false;const h=`${img(p[1])}<div><b>${esc(p[0])}</b> <span class="d">${KIND[p[2]]}</span><p>${esc(p.x.d)}</p>${p.x.t?`<details><summary>Exact numbers</summary><p class="d">${esc(p.x.t)}</p></details>`:""}</div>`;if(o._h!=h){o._h=h;o.innerHTML=h}}

/* ---------- the farm list ---------- */
function farm(){
 const l=farms();el(".lp").hidden=true;el(".lct").textContent=l.length?`${l.length} on your farm list`:"";el(".lsb").textContent="";el(".lcl").hidden=true;shown=list.length=0;
 el(".lo").innerHTML=l.length?l.map((f,k)=>{const g=D.guns.find(g=>g.n==f.n&&!g.l)||D.guns.find(g=>g.n==f.n),i=f.hit&&by[f.hit];
  return`<div class="lr fr"><button class="lgo" data-l="open" data-v="${g?.h||""}" data-p="${k}">${g?art(g):""}<span class="lm"><b>${esc(f.n)}</b><span class="d">${f.p.length?esc(f.p.join(" + ")):"Any roll"}</span></span></button>
<span class="lw">${i?`<button data-l="mine" data-v="${esc(f.hit)}"><i class="ls now">Dropped</i> See it</button>`:`<span class="d">${esc(g?D.from[g.y[0]]:"")}</span>`}</span><button data-l="unfarm" data-v="${k}">Remove</button></div>`}).join("")
 :`<div class="empty"><b>Your farm list is empty</b>Open a gun, choose the perks you want and press Add to farm list. Vaultline tells you when one drops.</div>`}
async function change(f,add,quiet){
 const f0={n:f.n,p:f.p};
 try{const r=await call("/act",{do:add?"farm":"unfarm",name:f.n,perks:f.p});
  S.farm=farms().filter(x=>!same(x,f0));if(add)S.farm.push({...f0,hit:null});draw();if(G)detail();rev="";
  const t=f.n+(f.p.length?` with ${f.p.join(" + ")}`:"");
  quiet||toast(add?`${t} is on your farm list.${r.had?` You already have ${r.had}, so only a new one counts.`:" You'll be told when one drops."}`:`${t} is off your farm list`,()=>change(f0,!add,1));load()}
 catch(e){toast(e.message,0,1)}}
// After every look at your gear: say what dropped, once.
function news(){
 if(!S)return;const l=farms().filter(f=>f.hit),b=$("#lb i"),t=document.querySelector('#tabs [data-tab=search] .c');for(const e of[b,t])if(e){e.textContent=l.length||"";e.hidden=!l.length}
 for(const f of l)if(!f.told&&!told.has(f.hit)&&by[f.hit]){told.add(f.hit);toast(`It dropped: ${f.n}${f.p.length?` with ${f.p.join(" + ")}`:""}. It's in your ${where(by[f.hit]).toLowerCase()=="vault"?"vault":where(by[f.hit])+(typeof by[f.hit].l=="number"?" inventory":"")}.`);call("/act",{do:"farm_told",name:f.n,perks:f.p,id:f.hit}).catch(()=>{})}
 // New usage numbers or a new season: the list is fetched again the next time it's looked at.
 if(D&&seen!=S.pop){drops();if(open){open=false;toggle(true)}return}
 if(open&&D){if(view=="farm")farm();else if(G&&G.sig!=sig())detail()}}
// What the open gun's page shows of the player's own gear.
const sig=()=>G.a?"":JSON.stringify([S.items.filter(i=>G.g.tw.includes(i.h)).map(i=>[i.id,i.m,i.lk,i.mw]),farms().map(f=>[f.n,f.p])]);
// The list is numbered, so the perks picked are remembered by their own number until the next list is here.
let kept=[];function drops(){if(D)kept=want.map(k=>D.perks[k][3]);D=null}
function leave(){if(open)toggle(false);drops();if(PH?.view=="search"){PH.view="char";document.body.dataset.view="char";for(const b of document.querySelectorAll("#tabs button"))b.setAttribute("aria-pressed",b.dataset.tab=="char")}}

/* ---------- one gun ---------- */
async function show(h,p){
 cur=/^\d+$/.test(h)?+h:h;look=null;roll=[];G=null;const me=++ask,a=D.armor.find(a=>a.h==cur),g=D.at[cur];if(!a&&!g)return;
 for(const e of box.querySelectorAll(".lr.on")){e.classList.remove("on");e.setAttribute("aria-pressed","false")}
 const e=el(`.lr[data-v="${CSS.escape(String(h))}"]`);e?.classList.add("on");e?.setAttribute("aria-pressed","true");
 box.classList.add("one");if(a){G={a};detail();el(".li").scrollTop=0;return}
 el(".ld").innerHTML=top(g)+`<div class="li"><p class="d">Loading</p></div>`;
 try{const v=await call("/gun?"+h);if(me!=ask||!D)return;G={g,v};
  roll=v.cols.map(()=>null);(p||want.map(k=>D.perks[k][0])).forEach(n=>{const k=v.cols.findIndex((c,x)=>!roll[x]&&c.o.some(o=>o.n==n));if(k>=0)roll[k]=n});detail();el(".li").scrollTop=0}
 catch(e){if(me==ask)el(".li").innerHTML=`<p class="warn">${esc(e.message)}</p>`}}
const top=g=>`<div class="head h${g.x?6:5}"><strong>${esc(g.n)}</strong><div><span>${esc(g.cl!==undefined&&g.x?[g.cl,g.t].filter(Boolean).join(" "):g.t)}</span><span>${g.x?"Exotic":"Legendary"}${g.se?`, season ${g.se}`:""}</span></div><button class="lx" data-l="back">Close</button></div>`;
const ways=l=>`<h4>How to get it</h4>${l.map(w=>`<div class="wy ${ST[w.now][0]}"><b class="${/^Sunset/.test(w.t)?"ls off":""}">${esc(w.t)}</b>${/^(Not confirmed|Sunset.*)$/.test(w.t)?"":status(w.now)}${w.d?`<p>${esc(w.d)}</p>`:""}${w.p?`<p class="d">Players report: ${esc(w.p)}</p>`:""}</div>`).join("")}`;
const gg=h=>`<p class="d lgg"><a href="https://www.light.gg/db/items/${h}" target="_blank" rel="noreferrer">Open on light.gg</a></p>`;
function detail(){
 if(!D||!G)return;
 const y=el(".li")?.scrollTop||0;G.sig=sig();
 if(G.a){const a=G.a;el(".ld").innerHTML=top(a)+`<div class="li"><div class="lid">${art(a,"xl")}<span class="d">${a.x?"":"Titan, Hunter and Warlock"}</span></div>${a.b.map(b=>`<div class="perk"><b>${b[0]?`${b[0]} pieces: `:""}${esc(b[1])}</b><p>${esc(b[2])}</p></div>`).join("")}${ways(a.ways)}${a.x?gg(a.h.slice(1)):""}</div>`;el(".li").scrollTop=y;return}
 const{g,v}=G,m=v.modes[mode],p=roll.filter(Boolean),f=onList(g.n,p),has=n=>roll.includes(n),mine=S.items.filter(i=>g.tw.includes(i.h)).sort((a,b)=>RANK(a.m)-RANK(b.m)||b.g-a.g);
 const other=D.guns.filter(x=>x.n==g.n&&x!=g).sort((a,b)=>b.se-a.se);
 const use=m.rank?`<div class="lu"><div><b>#${m.rank}</b><span class="d">of ${m.of} guns</span></div><div><b>${m.copies.toLocaleString()}</b><span class="d">copies counted</span></div></div>${m.ok?"":`<p class="d">Few players use this, so the numbers are rough.</p>`}
${m.pairs.length?`<h4>Most used trait pairs</h4>${m.pairs.map(([t,s])=>{const on=t.every(has);return`<button class="pr${on?" on":""}" data-l="pair" data-v="${esc(JSON.stringify(t))}" aria-pressed="${on}"><i style="--v:${s}%"></i><span>${esc(t.join(" + "))}</span><b>${fmt(s)}</b></button>`}).join("")}`:""}
${m.mw.length?`<p class="d mwt">Most used masterwork: ${m.mw.map(([n,s])=>esc(n)+(s?` ${fmt(s)}`:"")).join(", ")}</p>`:""}`:`<p class="d">Too few players use this gun in ${MODE[mode]} right now for numbers.</p>`;
 const cols=v.cols.map((c,k)=>`<h4>${c.t}</h4>${c.o.map(o=>{const s=o.v[mode],on=look==k+"."+o.h,r=roll[k]==o.n;return`<div class="pk${on?" open":""}"><button class="pn" data-l="look" data-v="${k}.${o.h}" aria-expanded="${on}">${img(o.i)}<span>${esc(o.n)}</span>${s==null?"":`<i style="--v:${Math.min(100,s)}%"></i><b>${fmt(s)}</b>`}</button><button class="pa" data-l="want" data-v="${k}" data-n="${esc(o.n)}" aria-pressed="${r}" aria-label="${r?"Remove from":"Add to"} the roll you want: ${esc(o.n)}">${r?"\u2713":"+"}</button>${on?`<div class="px"><p>${esc(o.d)}</p>${o.t?`<p class="d">${esc(o.t)}</p>`:""}</div>`:""}</div>`}).join("")}`).join("");
 el(".ld").innerHTML=top(g)+`<div class="li"><div class="lid">${art(g,"xl")}<div>${g.e?`${dmg(g.e)}<br>`:""}<span class="d">${esc([g.a&&g.a+" ammo",g.s&&g.s+" slot"].filter(Boolean).join(", "))}</span>${g.c?`<br>${champ(g.c)}`:""}</div><div class="seg">${MODE.map((n,k)=>`<button data-l="mode" data-v="${k}" aria-pressed="${k==mode}">${n}</button>`).join("")}</div></div>
${v.frame?`<div class="perk fp"><b>${esc(v.frame.n)}</b><p>${esc(v.frame.d)}</p>${v.frame.t?`<details><summary>Exact numbers</summary><p class="d">${esc(v.frame.t)}</p></details>`:""}</div>`:""}
${ways(v.ways)}
<div class="lfm"><div><span class="d">${p.length?"The roll you want":"Any roll"}</span><b>${p.length?esc(p.join(" + ")):"Choose perks below to be picky"}</b></div><button class="${f?"":"main"}" data-l="farm" aria-pressed="${!!f}">${f?"On your farm list. Remove":"Add to farm list"}</button></div>
<h4>${mine.length?`You own ${mine.length}`:"You don't own one"}</h4>${mine.length?`<div class="grid lkm">${mine.map(i=>`<span class="lt1" data-l="mine" data-v="${i.id}"></span>`).join("")}</div>`:""}
${use}${v.date?`<p class="d mwt">What players ran in the last 30 days, as of ${esc(String(v.date).slice(0,10))}.</p>`:""}
${cols}
${v.stats.length?`<h4>Base stats</h4><div class="st">${v.stats.map(([n,s])=>`<span>${esc(n)}</span>${PLAIN.test(n)?`<b class="num">${s}</b>`:`<i style="--v:${Math.max(0,Math.min(100,s))}%"></i><b>${s}</b>`}`).join("")}</div>`:""}
${other.length?`<h4>Other versions</h4><div class="ov">${other.map(o=>`<button data-l="open" data-v="${o.h}">${o.se?`Season ${o.se}`:"Older"}${o.e!=g.e?`, ${esc(o.e)}`:""}${status(o.o)}</button>`).join("")}</div>`:""}${gg(g.h)}</div>`;
 for(const e of el(".ld").querySelectorAll(".lt1")){const t=tile(by[e.dataset.v],1);t.classList.add("lmk");t.tabIndex=0;t.title=t.ariaLabel=`${SAY[by[e.dataset.v].m]}. Open it`;e.replaceChildren(t)}
 el(".li").scrollTop=y}
function shutOne(){ask++;cur=G=null;box.classList.remove("one");for(const e of box.querySelectorAll(".lr.on")){e.classList.remove("on");e.setAttribute("aria-pressed","false")}el(".ld").innerHTML=none}
const none=`<div class="lno d">Choose a gun to see its perks, what players run and how to get it.</div>`;

/* ---------- picking perks ---------- */
let pi=0,pl=[];
function drop(on){
 const o=el(".lpk"),i=el("#lpi");if(!on||!D){o.hidden=true;i.setAttribute("aria-expanded","false");return}
 const w=low(i.value.trim()),base=D.guns.filter(g=>(!hide||g.o!=0)&&fits(g,want)),n=new Map;for(const g of base)for(const k of new Set(g.p.flat()))n.set(k,(n.get(k)||0)+1);
 pl=D.pick.filter(p=>p.q.includes(w)&&!want.includes(p.k)&&n.has(p.k));if(want.length){const c=pl.filter(p=>base.some(g=>fits(g,[...want,p.k])));pl=c}
 pl.sort((a,b)=>b.q.startsWith(w)-a.q.startsWith(w)||(w?0:n.get(b.k)-n.get(a.k)));pl=pl.slice(0,40);pi=0;
 o.innerHTML=pl.map((p,k)=>`<div role="option" id="lpo${k}" data-l="pick" data-v="${p.k}" aria-selected="${!k}">${img(D.perks[p.k][1])}<span>${esc(p.n)}</span><span class="d">${KIND[D.perks[p.k][2]]}, ${n.get(p.k)}</span></div>`).join("")||`<p class="d">${want.length?"No perk by that name goes with the ones you chose.":"No perk by that name."}</p>`;
 o.hidden=false;i.setAttribute("aria-expanded","true");i.setAttribute("aria-activedescendant",pl.length?"lpo0":"")}
function add(k){if(k==null)return;want.push(k);const i=el("#lpi");i.value="";draw();if(!PH)i.focus();else i.blur();drop(false)}

/* ---------- opening, closing and input ---------- */
async function toggle(on){
 if(on==open)return;open=on;document.body.classList.toggle("lk",on);box.hidden=!on;
 const b=$("#lb");if(b){b.setAttribute("aria-pressed",on);for(const x of $("#tab").children)if(x!=b)x.setAttribute("aria-pressed",!on&&tab==!!x.dataset.v)}
 if(!on)return;if(sel)pick(null);if(!$("#fp").hidden)filters(false);
 if(!D){el(".lct").textContent="Loading every gun in the game";try{await get()}catch(e){D=null;el(".lct").textContent="";el(".lo").innerHTML=`<div class="empty"><b>Couldn't load the guns</b>${esc(e.message)}<br><button data-l="again">Try again</button></div>`;return}}
 draw();if(!PH)el("#lq").focus()}
function back(){if(!open)return false;if(!el(".lpk").hidden){drop(false);return true}if(cur!=null){shutOne();return true}if(box.classList.contains("fopen")){box.classList.remove("fopen");return true}return false}
const act={
 view:v=>{view=v;F={};text=el("#lq").value="";if(cur!=null)shutOne();draw();el(".lr0").scrollTop=0},mode:v=>{mode=+v;keep("lkm",v);const y=el(".lr0").scrollTop;draw();el(".lr0").scrollTop=y;if(G)detail()},
 hide:()=>{hide=!hide;keep("lkh",hide?"1":"0");draw()},clear:()=>{want=[];F={};text=el("#lq").value="";draw()},drop:v=>{want=want.filter(k=>k!=v);draw()},pick:v=>add(+v),
 open:(v,e)=>{if(!v)return;const f=e.dataset.p!=null&&farms()[+e.dataset.p];if(cur==v&&!f)shutOne();else show(v,f?.p)},back:()=>shutOne(),filters:()=>box.classList.toggle("fopen"),
 look:v=>{look=look==v?null:v;detail();el(`[data-l=look][data-v="${v}"]`)?.focus()},want:(v,e)=>{const n=e.dataset.n;roll[+v]=roll[+v]==n?null:n;detail();[...box.querySelectorAll(".pa")].find(x=>x.dataset.v==v&&x.dataset.n==n)?.focus()},
 pair:v=>{const t=JSON.parse(v),on=t.every(n=>roll.includes(n));t.forEach(n=>{const k=G.v.cols.findIndex((c,x)=>c.o.some(o=>o.n==n)&&(on?roll[x]==n:!t.includes(roll[x])||roll[x]==n));if(k>=0)roll[k]=on?null:n});detail()},
 farm:()=>{const p=roll.filter(Boolean),n=G.g.n;change({n,p},!onList(n,p))},unfarm:v=>change(farms()[+v],false),
 mine:v=>{const i=by[v];if(!i)return;if(PH)PH.go("vault");else toggle(false);jump(v)},again:()=>{open=false;box.hidden=true;toggle(true)}};
function ready(){
 box=Object.assign(document.createElement("div"),{id:"lk",hidden:true});box.setAttribute("role","region");box.setAttribute("aria-label","Search all guns and armor");
 box.innerHTML=`<div class="ll"><h2 class="big">Search</h2>
<div class="seg vw">${[["guns","Guns"],["armor","Armor"],["farm","Farm list"]].map(([k,n])=>`<button data-l="view" data-v="${k}">${n}${k=="farm"?`<i class="lfn" hidden></i>`:""}</button>`).join("")}</div>
<div class="lh"><input id="lq" type="search" placeholder="Name, type or frame" aria-label="Search guns and armor">
<div class="lpb"><input id="lpi" type="text" autocomplete="off" spellcheck="false" placeholder="Add a perk it must roll" role="combobox" aria-expanded="false" aria-controls="lpk" aria-label="Add a perk"><div class="lpk" id="lpk" role="listbox" hidden></div></div><div class="lch"></div>
<div class="lmd"><div class="seg">${MODE.map((n,k)=>`<button data-l="mode" data-v="${k}">${n}</button>`).join("")}</div><button class="lft bar" data-l="filters">Filters</button></div>
<button class="sw lhd" data-l="hide"><span>Hide sunset gear</span><i></i></button><div class="lf"></div></div></div>
<div class="lr0" tabindex="-1"><div class="lrw"><b class="lct" role="status"></b><span class="lsb d"></span><button class="link lcl" data-l="clear" hidden>Clear</button></div><div class="lp" hidden></div><div class="lo"></div></div>
<div class="ld" role="region" aria-label="Details">${none}</div>`;
 document.body.insertBefore(box,$("#keys"));
 if(!PH){const b=Object.assign(document.createElement("button"),{id:"lb",innerHTML:'Search<i class="lfn" hidden></i>'});b.setAttribute("aria-pressed","false");$("#tab").append(b)}
 // Everything in here handles its own clicks, so the vault behind it never sees them.
 box.addEventListener("click",e=>{e.stopPropagation();const x=e.target.closest("[data-l]");if(!e.target.closest(".lpb"))drop(false);if(x&&(D||x.dataset.l=="again"))act[x.dataset.l]?.(x.dataset.v,x)});
 box.addEventListener("contextmenu",e=>{if(e.target.closest(".t")){e.stopPropagation();e.preventDefault()}});
 box.addEventListener("change",e=>{const k=e.target.dataset.f;if(k){if(e.target.value)F[k]=e.target.value;else delete F[k];draw();el(".lr0").scrollTop=0}});
 let w=0;el("#lq").oninput=e=>{clearTimeout(w);w=setTimeout(()=>{text=e.target.value;draw();el(".lr0").scrollTop=0},90)};
 const i=el("#lpi");i.oninput=()=>drop(true);i.onfocus=()=>D&&drop(true);i.onclick=()=>D&&drop(true);
 const sc=PH?box:el(".lr0");for(const s of new Set([sc,el(".lr0")]))s.addEventListener("scroll",()=>{if(open&&view!="farm"&&s.scrollTop+s.clientHeight>s.scrollHeight-900)more()},{passive:true});
 addEventListener("keydown",e=>{
  if(!open||e.ctrlKey||e.metaKey||e.altKey)return;const k=e.key,t=e.target;
  if(k!="Tab"&&k!="Enter"&&k!=" ")e.stopImmediatePropagation();
  const o=el(".lpk");
  if(t==i&&!o.hidden){if(k=="ArrowDown"||k=="ArrowUp"){e.preventDefault();if(!pl.length)return;const c=o.children;c[pi]?.setAttribute("aria-selected","false");pi=(pi+(k=="ArrowDown"?1:-1)+pl.length)%pl.length;c[pi].setAttribute("aria-selected","true");c[pi].scrollIntoView({block:"nearest"});i.setAttribute("aria-activedescendant","lpo"+pi);return}
   if(k=="Enter"){e.preventDefault();add(pl[pi]?.k);return}if(k=="Tab"){drop(false);return}}
  if(t==i&&k=="Backspace"&&!i.value&&want.length){want.pop();draw();drop(true);return}
  if(k=="Escape"){if(!back()){if(t.id=="lq"&&t.value){t.value=text="";draw()}else if(!PH)toggle(false)}return}
  if(k=="/"&&!/^(INPUT|SELECT)$/.test(t.tagName)){e.preventDefault();el("#lq").focus();return}
  if((k=="ArrowDown"||k=="ArrowUp")&&t.tagName!="SELECT"&&!t.closest(".ld")){const l=[...box.querySelectorAll(".lo .lr:not(.fr),.lo .lgo")];if(!l.length)return;e.preventDefault();const n=l.indexOf(t);l[Math.max(0,Math.min(l.length-1,n+(k=="ArrowDown"?1:-1)))].focus()}},true)}
return{ready,toggle,back,news,leave,get open(){return open}}})();
LK.ready();
