"use strict";
const PH=self.PHONE||null; // only in the phone app
const KEY="__KEY__",$=s=>document.querySelector(s),$$=s=>document.querySelectorAll(s);
const esc=s=>String(s??"").replace(/[&<>"']/g,c=>"&#"+c.charCodeAt()+";"),pic=u=>u?(u[0]=="/"?"https://www.bungie.net"+u:u):"";
const uri=s=>`url("data:image/svg+xml,${encodeURIComponent(s)}")`;

/* ---------- Vaultline's own artwork. Shape and color both carry the meaning. ---------- */
const svg=(b,d="")=>`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><defs>${d}</defs>${b}</svg>`;
const lin=(id,a,b,c)=>`<linearGradient id="${id}" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${a}"/><stop offset=".5" stop-color="${b}"/><stop offset="1" stop-color="${c}"/></linearGradient>`;
const BLACK="#0c0c10";
const ART=[
 // both: an eight-point gold star with a faceted heart
 svg(`<path fill="${BLACK}" d="M24 0l6.500 8.500L41 7l-1.500 10.500L48 24l-8.500 6.500L41 41l-10.500-1.500L24 48l-6.500-8.500L7 41l1.500-10.500L0 24l8.500-6.500L7 7l10.500 1.500z"/><path fill="url(#a)" d="M24 4l5 7.500 9-1.500-1.500 9L44 24l-7.500 5 1.500 9-9-1.500L24 44l-5-7.500-9 1.500 1.500-9L4 24l7.500-5L10 10l9 1.500z"/><path fill="none" stroke="#fff3c4" stroke-width="1.200" opacity=".85" d="M24 9.500L38.500 24 24 38.500 9.500 24z"/><path fill="#3a2a02" d="M24 12.500L35.500 24 24 35.500 12.500 24z"/><path fill="#fff" d="M24 15l3 6.500L24 24z"/><path fill="#ffe07a" d="M24 15l-3 6.500 3 2.500zM33 24l-6.500 3L24 24zM24 33l-3-6.500 3-2.500zM15 24l6.500-3 2.500 3z"/><path fill="#e8ae1c" d="M33 24l-6.500-3-2.500 3zM24 33l3-6.500-3-2.500zM15 24l6.500 3 2.500-3z"/>`,lin("a","#ffe98f","#f3bf2e","#b57d0c")),
 // PvE: a blue kite shield with a white blade
 svg(`<path fill="${BLACK}" d="M24 0l19 6v18c0 12-8.500 19-19 24C13.500 43 5 36 5 24V6z"/><path fill="url(#a)" d="M24 4l15.500 5v15c0 9.800-6.700 15.300-15.500 19.700z"/><path fill="url(#b)" d="M24 4L8.500 9v15c0 9.800 6.700 15.300 15.500 19.700z"/><path fill="none" stroke="#d5efff" stroke-width="1.200" opacity=".7" d="M24 7.300l12.300 4V24c0 8-5.200 12.400-12.300 16.100C16.900 36.400 11.700 32 11.700 24V11.300z"/><path fill="#fff" d="M24 11l3 4.500V27h-3z"/><path fill="#c9e6fb" d="M24 11l-3 4.500V27h3z"/><path fill="#fff" d="M16.500 26.500h15V30h-15z"/><path fill="#fff" d="M22.300 30h3.400v6.200L24 38l-1.700-1.800z"/>`,lin("a","#3c93e6","#2272c4","#134a89")+lin("b","#7cc6ff","#3f9bea","#2168b3")),
 // PvP: a red diamond with a sight on it
 svg(`<path fill="${BLACK}" d="M24 0l24 24-24 24L0 24z"/><path fill="url(#a)" d="M24 4l20 20-20 20z"/><path fill="url(#b)" d="M24 4L4 24l20 20z"/><path fill="none" stroke="#ffd9d4" stroke-width="1.200" opacity=".7" d="M24 8l16 16-16 16L8 24z"/><circle cx="24" cy="24" r="7.600" fill="none" stroke="#fff" stroke-width="2.800"/><path stroke="#fff" stroke-width="2.800" d="M24 11.500v6.500M24 30v6.500M11.500 24H18M30 24h6.500"/><circle cx="24" cy="24" r="2" fill="#fff"/>`,lin("a","#ee4f47","#cc2b27","#8a1517")+lin("b","#ff8a7c","#ea4840","#b3221f")),
 // best so far: a pale diamond, half full
 svg(`<path fill="${BLACK}" d="M24 1l23 23-23 23L1 24z"/><path fill="#26262d" d="M24 5.500L42.500 24 24 42.500 5.500 24z"/><path fill="url(#a)" d="M9.500 24h29L24 38.500z"/><path fill="none" stroke="#f1efe6" stroke-width="3.200" d="M24 7.800L40.200 24 24 40.200 7.800 24z"/>`,lin("a","#f6f4ec","#e2dfd2","#b5b1a2")),
 // shard: an X broken into four splinters
 svg(`<path fill="${BLACK}" d="M10 0l14 13L38 0l10 10-13 14 13 14-10 10-14-13-14 13L0 38l13-14L0 10z"/><path fill="url(#a)" d="M10 5l12.500 11.700-1.300 4.500-4.600 1.200L5 10z"/><path fill="url(#b)" d="M38 5l5 5-11.600 12.500-3.500-3.300-2.500-2.400z"/><path fill="url(#b)" d="M43 38l-5 5-12.500-11.800 1.200-4.300 4.700-1.400z"/><path fill="url(#c)" d="M10 43l-5-5 11.700-12.500 3 3.700 2.800 2z"/><path fill="#fff" opacity=".6" d="M10 5l12.500 11.700-1.300 1.900L7.600 7.400zM38 5l-12.600 11.800 1.600 1.500L40.300 7.300z"/>`,lin("a","#dcbcff","#b983fa","#8a4ddb")+lin("b","#c594ff","#9c5cf0","#6c31bd")+lin("c","#a567f5","#7f41d6","#55219c")),
 // kept: a steel seal with a tick
 svg(`<circle cx="24" cy="24" r="19" fill="${BLACK}"/><circle cx="24" cy="24" r="16" fill="url(#a)"/><circle cx="24" cy="24" r="13" fill="none" stroke="#fff" stroke-width="1" opacity=".4"/><path fill="none" stroke="#fff" stroke-width="3.600" d="M17 24.500l5 5L31.500 19"/>`,lin("a","#8b909e","#646976","#444853")),
 // can't judge
 svg(`<circle cx="24" cy="24" r="19" fill="${BLACK}"/><circle cx="24" cy="24" r="16" fill="#2c2d35" stroke="#a9abb5" stroke-width="2"/><path fill="none" stroke="#e4e4e8" stroke-width="3.400" d="M18.800 20a5.200 5.200 0 1110.400 0c0 4-5.200 4-5.200 7.800"/><circle cx="24" cy="32.500" r="2.100" fill="#e4e4e8"/>`),
 // best for both: half PvE shield, half PvP diamond
 svg(`<path fill="${BLACK}" d="M25 0v48C13.500 43 5 36 5 24V6z"/><path fill="${BLACK}" d="M23 0h2l23 24-23 24h-2z"/><path fill="url(#a)" d="M22.500 4.500L8.500 9v15c0 9.500 6.200 14.800 14 19z"/><path fill="url(#b)" d="M25.500 5.500L44 24 25.500 42.500z"/><path fill="none" stroke="#d5efff" stroke-width="1.200" opacity=".7" d="M22.500 7.800L11.700 11.300V24c0 7.600 4.700 11.900 10.800 15.400"/><path fill="none" stroke="#ffd9d4" stroke-width="1.200" opacity=".7" d="M25.500 9.500L40 24 25.500 38.500"/><path fill="#fff" d="M22.500 13l-2.500 4v9h-5v3.500h5.800V36l1.700 1.600z"/><path fill="none" stroke="#fff" stroke-width="2.800" d="M25.500 16.500a7.600 7.600 0 010 15M33 24h5"/>`,lin("a","#7cc6ff","#3f9bea","#2168b3")+lin("b","#ff8a7c","#ea4840","#b3221f"))];
const COLOR=["#e0bb3c","#4fa9f5","#f0524c","#e8e5da","#b57cf5","#8b909e","#8b909e","#b48ad0"];
// The order marks are shown in, by number. A gun that's best for both (7) is in the PvE and the PvP list, not one of its own.
const inList=(m,k)=>m==k||m==7&&(k==1||k==2);
const ORDER=[0,1,2,7,3,4,5,6],RANK=k=>ORDER.indexOf(k),label=k=>S.marks[k][1],hint=k=>k==4&&!tab?"Another piece matches or beats it on every stat":HINT[k];
const PIPS=n=>`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 68 68">${Array.from({length:n},(_,k)=>`<path d="M7.500 ${43.5-k*5.8-3.3}l3.300 3.300-3.300 3.300-3.300-3.300z" fill="#f2d25a" stroke="#1a1408" stroke-width="1.100"/>`).join("")}</svg>`;
const AMMO=(n,c)=>`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 26 18"><rect x="1.500" y="1.500" width="23" height="15" rx="4" fill="#121217" fill-opacity=".85" stroke="${c}" stroke-width="2"/>${Array.from({length:n},(_,k)=>`<rect x="${13-(n*5-2)/2+k*5}" y="5" width="3" height="8" rx="1" fill="${c}"/>`).join("")}</svg>`;
// Damage types, in the order the game lists them. The icon is Bungie's; the frame only adds the color.
const DMG=[["Kinetic","#e8e5da"],["Arc","#79c4f2"],["Solar","#f0772b"],["Void","#b98be0"],["Stasis","#4d88ff"],["Strand","#35e366"]];
const FRAME=c=>`<rect x="5" y="5" width="86" height="86" rx="10" fill="#121217" fill-opacity=".92" stroke="${c}" stroke-width="8"/>`;
// Bungie's icons have no color, so each is used as a stencil for its own.
const TINT=(c,src,frame)=>`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96">${frame?FRAME(c):""}${src?`<mask id="m" style="mask-type:alpha"><image href="${src}" width="96" height="96"/></mask><g transform="${frame?"translate(11 11) scale(.77)":""}"><rect width="96" height="96" fill="${c}" mask="url(#m)"/></g>`:""}</svg>`;
let painted="";
function paint(){const k=JSON.stringify(S.els);if(k==painted)return;painted=k;let s=$("#dmg");if(!s)document.head.append(s=Object.assign(document.createElement("style"),{id:"dmg"}));
 s.textContent=DMG.map(([n,c])=>{const p=S.els[n]||"",own=p.startsWith("data:image/png;base64,")?p:"",bg=own?uri(TINT(c,own)):p?`url("${encodeURI(pic(p))}")`:"none";
  return`.t.d${n}{--eb:${uri(TINT(c,own,1))};--el:${own||!p?"none":bg};--lx:42%}.ei.d${n}{--c:${c};background-image:${bg}}`}).join("")}
// Which Champion a gun stops, with Bungie's own symbol.
const CHAMPS=["Barrier","Overload","Unstoppable"],champ=n=>`<em class="cn">${S.champs?.[n]?`<img src="${esc(pic(S.champs[n]))}" alt="">`:""}${esc(n)}</em>`;
const dmg=(n,t=n)=>n?`<i class="ei d${n}"></i><em class="dn" style="--c:${DMG.find(d=>d[0]==n)?.[1]||"#fff"}">${esc(t)}</em>`:"";
const LOCK=`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18"><rect width="18" height="18" rx="2" fill="#121217" fill-opacity=".85"/><path d="M6 8V6a3 3 0 016 0v2" fill="none" stroke="#fff" stroke-width="1.700"/><rect x="4.500" y="8" width="9" height="6.500" fill="#fff"/></svg>`;
document.head.append(Object.assign(document.createElement("style"),{textContent:ART.map((a,k)=>`.m${k}{--m:${uri(a)}}`).join("")+[1,2,3,4,5].map(n=>`.g${n}{--pp:${uri(PIPS(n))}}`).join("")+["#f3f2ef","#7be08f","#c08bff"].map((c,n)=>`.a${n+1}{--am:${uri(AMMO(n+1,c))}}`).join("")+`.lk{--lk:${uri(LOCK)}}.b{background-image:var(--m)}`}));
document.head.append(Object.assign(document.createElement("link"),{rel:"icon",href:"data:image/svg+xml,"+encodeURIComponent(ART[0])}));
const badge=k=>`<span class="b m${k}"></span>`;

/* ---------- words ---------- */
const SAY=["Perfect 5/5. Keep it","Best for PvE","Best for PvP","Best you have","Shard it","Kept","No data","Best for PvE and PvP"];
const HINT=["All 5 parts best in slot for PvE and PvP, with the most popular masterwork","Your best PvE copy of each gun","Your best PvP copy of each gun","No other piece of the set beats it on every stat","Neither trait is part of a top pair, or you keep a better copy","Extra copies in use: exotic, equipped, crafted, tagged or in a loadout","Too few players use it right now to compare with","One copy that's your best for both. It's in both lists"];
const SLOTS=["Kinetic","Energy","Power"],ASLOTS=["Helmet","Gauntlets","Chest","Legs","Class item"],AMMOS=["","Primary","Special","Heavy"],RARE={6:"Exotic",5:"Legendary",4:"Rare",3:"Uncommon",2:"Common"},ROOM=1300;

/* ---------- state ---------- */
let S=null,by={},twin={},sel=null,look=null,only=-1,tab=true,ov=false,q="",sort="type",last="",at=0,rev="",loading=0,loadingNow=0,F={};
const busy=new Set,T=new Map,B=new Map;
const keep=(k,v)=>{try{if(v===undefined)return localStorage.getItem(k);localStorage.setItem(k,v)}catch{return null}};
ov=keep("ov")!=="0";last=keep("last")||"";sort=keep("sort")||"type";
const GONE="Vaultline has closed. Open it again from its icon.";
async function call(p,b){
 let r;try{r=await fetch(p,{method:b?"POST":"GET",headers:{"X-Vaultline":KEY},body:b&&JSON.stringify(b)})}catch{throw Error(GONE)}
 if(!r.ok)throw Error("Vaultline refused that. Close this window and open it again.");
 const v=await r.json();if(v.error)throw Error(v.error);return v}

async function load(fresh,asked){
 const me=++loading;loadingNow=1;if(S||!signing)$("#sync").textContent=S?"Checking for changes":"Loading your gear";if(asked)PH||($("#re").textContent="Refreshing");
 let again=0;
 try{
  const v=await call("/state?"+(fresh?"fresh"+(asked&&S?"="+S.minted:"")+"&":"")+"rev="+rev);
  if(me!=loading||busy.size)return;
  if(v.version)$("#ver").textContent="Vaultline "+v.version;
  if(v.loading){again=1;if(S){$("#sync").textContent="Checking for changes";return}$("#sync").textContent="Getting ready";blank("Getting ready",`${v.loading[0].toUpperCase()+v.loading.slice(1)}. The first time takes a minute.`);return}
  if(v.keys){S=null;rev="";T.clear();$("#sync").textContent="Not set up yet";setup(PH?1:0,0);return}
  if(v.signin){S=null;rev="";T.clear();if(!$("#kf"))again=signIn(v);return}
  signing=0;const old=S;at=Date.now();
  if(v.same){S.minted=v.minted;S.update=v.update}else{S=v;rev=v.rev;document.body.classList.remove("bare");index();draw();LK.news()}
  loadingNow=0;clock();offer();if(asked)told(old,v.age)}
 catch(e){if(me!=loading)return;$("#sync").textContent=S?"Couldn't refresh":"";if(!S)blank("Couldn't load your gear",e.message,"Try again",()=>load());else if(asked)toast(e.message,0,1)}
 finally{if(me==loading){loadingNow=0;PH||($("#re").textContent="Refresh");if(again)setTimeout(()=>load(),1200)}}}
function blank(t,d,b,f){document.body.classList.toggle("bare",!S);if(!S)LK.leave();B.clear();const e=document.createElement("div");e.className="empty";e.innerHTML=`<b>${esc(t)}</b>${esc(d)}`;if(b){const x=Object.assign(document.createElement("button"),{textContent:b,onclick:f});e.append(document.createElement("br"),x)}$("#list").replaceChildren(e);if(!S){$("#side").innerHTML="";$("#keys").innerHTML=""}}
// Anyone can use Vaultline's own website for the sign-in; its code is public on purpose and the website can turn it off.
const PUBLIC="https://vaultline-d2.netlify.app/#everyone";
// First start without Claude. Most people have an invite link; the other way is making your own Bungie keys.
// Whatever is typed goes to this PC's Vaultline, which keeps it encrypted.
function setup(own,back){
 const now=$("#kf");if(now&&now.dataset.own==String(!!own)&&!back)return;
 blank("","");const box=$(".empty");
 box.innerHTML=own&&PH?PH.form():own?`<b>Use your own Bungie keys</b><form id="kf" data-own="true"><ol>
<li>Open <a href="https://www.bungie.net/en/Application" target="_blank" rel="noreferrer">bungie.net/en/Application</a> and choose Create New App.</li>
<li>Set OAuth Client Type to <strong>Confidential</strong> and Redirect URL to <code>https://127.0.0.1:48127/callback</code></li>
<li>Tick reading your Destiny 2 inventory and vault, and moving or equipping gear. Leave Origin Header empty.</li>
<li>Copy the three values here. They're kept encrypted on this PC and only ever sent to Bungie.</li></ol>
<label>API key<input name="api" type="password" autocomplete="off" spellcheck="false" required></label>
<label>OAuth client ID<input name="cid" inputmode="numeric" autocomplete="off" required></label>
<label>OAuth client secret<input name="secret" type="password" autocomplete="off" spellcheck="false" required></label>
<p id="ke" role="alert"></p><button>Save and continue</button><button type="button" class="link" id="kx">Use an invite link instead</button></form>`
 :`<b>${back?"Change your invite link":"Welcome to Vaultline"}</b><form id="kf" data-own="false">
<label>${back?"Paste your invite link":"Invite link, if a friend sent you one"}<input name="link" type="text" autocomplete="off" spellcheck="false" placeholder="${back?"https://":"Leave empty to use Vaultline's free sign-in"}"${back?" required":""}></label>
${PH?"":`<label class="opt"><input type="checkbox" name="icon" checked>Put a Vaultline icon on my desktop</label>`}
<p id="ke" role="alert"></p><button>Continue</button><button type="button" class="link" id="kx">${back?"Go back":"I have my own Bungie keys"}</button></form>`;
 const f=$("#kf"),e=f.elements;$("#kx").onclick=()=>back?(blank("",""),load()):setup(!own,0);
 f.onsubmit=async ev=>{ev.preventDefault();const b=f.querySelector("button");b.disabled=true;$("#ke").textContent="";
  try{
   if(own)await call("/act",{do:"keys",api:e.api.value,id:e.cid.value,secret:e.secret.value});
   else await call("/act",{do:"join",link:e.link.value.trim()||PUBLIC,icon:e.icon?.checked?"yes":""})
   f.reset();blank("","");load()}
  catch(x){$("#ke").textContent=x.message;b.disabled=false}};
 if(PH){if(own)PH.formReady(f)}else f.querySelector("input").focus()}
// Signing in happens in the browser. This looks for it to finish, so there's nothing to press afterwards.
let signing=0;
function signIn(v){
 if(signing&&/^Sign-in failed|timed out/.test(v.said||"")){signing=0;toast(v.said,0,1)}
 $("#sync").textContent=signing?"Waiting for you to approve in your browser":"Not signed in";
 if(!$("#si")){
  blank("Sign in to Bungie","Vaultline needs your approval to read your gear. You'll sign in on Bungie's own website.","Sign in to Bungie",async()=>{try{await call("/act",{do:"signin"});signing=Date.now()+6e5;toast("Approve it in your browser, then come back here.");load()}catch(e){toast(e.message,0,1)}});
  $(".empty button").id="si";
  if(PH)PH.signHelp(v);else if(v.invited){const x=Object.assign(document.createElement("button"),{className:"link",textContent:"Use a different invite link",onclick:()=>{signing=0;setup(0,1)}});$(".empty").append(document.createElement("br"),x)}}
 return signing>Date.now()}
const clock=()=>{if(S&&at&&!loadingNow){const m=Math.floor((Date.now()-at)/6e4);$("#sync").textContent=S.update?"Needs an update":m<1?"Up to date":`Updated ${m} min ago`}};
/* Refresh always says what it found, so it never looks like nothing happened. */
function told(old,age){
 const a=new Map((old?.items||[]).map(i=>[i.id,i]));let add=0,ch=0;for(const i of S.items){const o=a.get(i.id);if(!o)add++;else{if(o!==i&&(o.l!==i.l||o.eq!=i.eq||o.lk!=i.lk))ch++;a.delete(i.id)}}
 const w=[a.size&&a.size+" gone",add&&add+" new",ch&&ch+" moved or changed"].filter(Boolean),late=age>90?` Bungie's own data is ${Math.round(age/60)} min old, so very recent changes may be missing.`:"";
 toast((w.length?"Refreshed: "+w.join(", "):"Refreshed: nothing has changed")+"."+late)}
function offer(){const u=S.update,b=$("#up");b.hidden=!u;$("#sync").classList.toggle("old",!!u);clock();if(u&&!b.disabled){b.textContent="Update to "+u.version;b.title=u.notes||""}}

function index(){
 by={};twin={};
 paint();
 for(const i of S.items){by[i.id]=i;(twin[kind(i)]??=[]).push(i);i.f=[i.n,i.ty,i.el,i.ch,i.am,i.cl,i.sl,i.set,RARE[i.rt],"t"+i.g,i.ar||"",...(i.ps||[]),...i.cols.flatMap(c=>c.o.map(h=>S.perks[h].n))].join(" ").toLowerCase()}
 for(const id of T.keys())if(!by[id])T.delete(id);
 if(sel&&!by[sel])sel=null;if(!S.chars.some(c=>c.n==last))last=S.chars[0]?.n||"";
 $("#name").textContent=S.name}
const where=i=>i.l=="v"?"Vault":typeof i.l=="number"?S.chars[i.l].n:S.chars[+i.l.slice(1)].n+"'s postmaster";
// The same name with another damage type is a different gun.
const kind=i=>(i.w?"w"+i.el:"a")+i.n,copies=i=>twin[kind(i)];

/* ---------- filters ---------- */
const yes=(a,b)=>({of:i=>a(i)?b[0]:b[1],order:b});
// Armor 3.0 archetypes: [name, [its two stats]], from the engine. Older armor has none.
const OLD="Older armor",ARCHS=()=>S?.archs||[],pair=n=>ARCHS().find(a=>a[0]==n)?.[1].join(" + ")||"";
const archText=n=>n==OLD?`${esc(OLD)}<small>No archetype</small>`:`${esc(n)}<small>${esc(pair(n))}</small>`;
const FILTERS={
 slot:{t:"Slot",of:i=>i.sl,order:[...SLOTS,...ASLOTS]},
 type:{t:"Weapon type",w:1,of:i=>i.ty},
 el:{t:"Damage type",w:1,of:i=>i.el,order:DMG.map(d=>d[0])},
 ch:{t:"Champion",w:1,of:i=>i.ch||"None",order:[...CHAMPS,"None"]},
 am:{t:"Ammo",w:1,of:i=>i.am,order:AMMOS},
 ar:{t:"Archetype",w:0,of:i=>i.ar||OLD,get order(){return[...ARCHS().map(a=>a[0]),OLD]}},
 third:{t:"Third stat",w:0,of:i=>i.ps?.[2]||"None",get order(){return[...(S?.stats||[]),"None"]}},
 tu:{t:"Tuning stat",w:0,of:i=>i.g>=5?i.tu||(i.x?"Any stat (exotic)":"Not readable"):"",get order(){return[...(S?.stats||[]),"Any stat (exotic)","Not readable"]}},
 cl:{t:"Class",w:0,of:i=>i.cl||"Any"},
 set:{t:"Armor set",w:0,of:i=>i.set||"No set"},
 tier:{t:"Gear tier",of:i=>i.g?"Tier "+i.g:"No tier",order:["Tier 5","Tier 4","Tier 3","Tier 2","Tier 1","No tier"]},
 rare:{t:"Rarity",of:i=>RARE[i.rt]||"Other",order:Object.values(RARE).reverse()},
 mw:{t:"Masterwork",...yes(i=>i.mw,["Masterworked","Not masterworked"])},
 dup:{t:"Duplicates",...yes(i=>copies(i).length>1,["More than one copy","Only copy"])},
 lk:{t:"Locked",...yes(i=>i.lk,["Locked","Unlocked"])}};
const cats=()=>Object.keys(FILTERS).filter(k=>FILTERS[k].w===undefined||!!FILTERS[k].w==tab);
const applied=()=>Object.values(F).reduce((n,s)=>n+s.size,0);
function hits(){
 if(PH?.view=="char"||PH?.view=="shard")return S.items.filter(i=>i.w==tab);
 const w=q.toLowerCase().split(/\s+/).filter(Boolean),f=Object.entries(F).filter(e=>e[1].size).map(([k,s])=>[FILTERS[k].of,s]);
 return S.items.filter(i=>i.w==tab&&w.every(x=>i.f.includes(x))&&f.every(([of,s])=>s.has(of(i))))}
let fcat="slot";
function panel(){
 const list=S.items.filter(i=>i.w==tab),c=FILTERS[fcat],n=new Map;for(const i of list){const v=c.of(i);if(v)n.set(v,(n.get(v)||0)+1)}
 const rank=v=>c.order?c.order.indexOf(v):0,o=[...n.keys()].sort((a,b)=>rank(a)-rank(b)||(a<b?-1:1)),on=F[fcat];
 $("#fc").innerHTML=cats().map(k=>`<button class="fk${F[k]?.size?" has":""}" role="tab" data-k="${k}" aria-selected="${k==fcat}">${FILTERS[k].t}${F[k]?.size?` (${F[k].size})`:""}</button>`).join("");
 $("#fv").innerHTML=o.map(v=>`<button class="fo" data-o="${esc(v)}" aria-pressed="${!!on?.has(v)}"><div>${fcat=="el"?dmg(v):fcat=="ch"?champ(v):fcat=="ar"?archText(v):esc(v)}</div><span>${n.get(v)}</span></button>`).join("");
 $("#fn").textContent=`Selected: ${on?.size||0}/${o.length}`}
function filters(open){const p=$("#fp"),b=$("#fo");if(open){p.className="";p.hidden=false;if(!cats().includes(fcat))fcat="slot";panel();$(".fk[aria-selected=true]")?.focus();if(PH&&!$("#fd")){const d=Object.assign(document.createElement("button"),{id:"fd",textContent:"Done",onclick:()=>filters(false)});p.append(d)}}else if(!p.hidden){p.className="bye";setTimeout(()=>{if(p.className=="bye")p.hidden=true},140);b.focus({preventScroll:true})}b.setAttribute("aria-expanded",!!open)}

/* ---------- the grid: tiles and blocks are kept and reused, so a change only touches what changed ---------- */
function tile(i,small){
 let e=T.get(i.id);if(!e||small){e=document.createElement("button");e.className="t";e.dataset.id=i.id;e.tabIndex=-1;if(!small)T.set(i.id,e)}
 const c=`t r${i.rt} m${i.m} g${i.g} a${AMMOS.indexOf(i.am)}${i.el?" d"+i.el:""}${i.lk?" lk":""}${i.mw?" mw":""}${i.id==sel?" sel":""}${busy.has(i.id)?" wait":""}`,k=i.u+"|"+i.wm;
 if(e.className!=c)e.className=c;
 if(e._k!=k){e._k=k;e.style.setProperty("--ic",i.u?`url("${encodeURI(pic(i.u))}")`:"none");e.style.setProperty("--wm",i.wm?`url("${encodeURI(pic(i.wm))}")`:"none");}
 const l=i.n+(i.el?", "+i.el:"")+(ov?", "+SAY[i.m].toLowerCase():"");if(e._l!=l){e._l=l;e.title=i.n+(i.el?` (${i.el})`:"");e.setAttribute("aria-label",l)}
 return e}
const fill=(e,l)=>{if(e.childNodes.length!=l.length||l.some((x,k)=>e.childNodes[k]!==x))e.replaceChildren(...l)};
function block(key,make){let b=B.get(key);if(!b)B.set(key,b=make());return b}
function group(key,title,n,items){const b=block(key,()=>{const el=document.createElement("div"),h=document.createElement("h3"),g=document.createElement("div");g.className="grid";el.append(h,g);return{el,h,g}});b.h.hidden=!title;const t=`${title}|${n}`;if(b.t!=t){b.t=t;b.h.innerHTML=`${esc(title)}<span>${n}</span>`}fill(b.g,items.map(i=>tile(i)));return b.el}
const SORT={name:(a,b)=>0,power:(a,b)=>b.p-a.p,tier:(a,b)=>b.g-a.g,new:(a,b)=>a.id.length-b.id.length?b.id.length-a.id.length:a.id<b.id?1:-1};
const NOCH="No Champion";
const byName=(a,b)=>a.n<b.n?-1:a.n>b.n?1:RANK(a.m)-RANK(b.m)||b.g-a.g||b.p-a.p||(a.id<b.id?-1:1);
function draw(){
 if(!S)return;
 const all=hits(),n=Array(8).fill(0);for(const i of all)for(const k of ORDER)if(k!=7&&inList(i.m,k))n[k]++;
 document.body.classList.toggle("on",ov);document.body.classList.toggle("sel",!!sel);$("#ov").setAttribute("aria-pressed",ov);
 if(only>=0&&!n[only])only=-1;
 const mk=ORDER.map(k=>n[k]?`<button class="mf" data-m="${k}" aria-pressed="${k==only}" title="${esc(hint(k))}">${badge(k)}<span>${esc(label(k))}</span><b class="n">${n[k]}</b></button>`:"").join("");if($("#marks")._h!=mk){$("#marks")._h=mk;$("#marks>div").innerHTML=mk}
 const v=PH?.pickList(all)??(ov&&only>=0&&PH?.view!="char"?all.filter(i=>inList(i.m,only)):all),order=tab?SLOTS:ASLOTS,cut=v.length<S.items.filter(i=>i.w==tab).length;
 const f=applied();PH||($("#fo").textContent=f+" applied");$("#clear").hidden=!f;
 $("#shown").textContent=cut?`${v.length} shown`:"All items";$("#cap").innerHTML=`<b>${S.vault}</b>/${ROOM}`;
 const cmp=SORT[sort]===undefined?byName:(a,b)=>SORT[sort](a,b)||byName(a,b),out=[],set=new Set(v);
 // what the characters carry
 const ch=[];S.chars.forEach((c,k)=>{if(PH&&!PH.shows(k,cut))return;
  const mine=S.items.filter(i=>i.w==tab&&(i.l===k||i.l==="p"+k));if(cut&&!mine.some(i=>set.has(i)))return;
  const b=block("c"+k+tab,()=>{const el=document.createElement("div"),h=document.createElement("div");h.className="sec";el.append(h);return{el,h,s:order.map(()=>{const s=document.createElement("div");s.className="slot";el.append(s);return s}),pm:Object.assign(document.createElement("div"),{className:"pm"})}});
  const t=`${esc(c.n)}<span>${c.p}</span>`;if(b.t!=t){b.t=t;b.h.innerHTML=t}
  order.forEach((s,x)=>{const l=mine.filter(i=>i.sl==s&&i.l===k),eq=l.find(i=>i.eq),r=l.filter(i=>!i.eq&&set.has(i)).sort(cmp),no=[];const e=b.s[x];e._no??=Array.from({length:10},()=>Object.assign(document.createElement("div"),{className:"no"}));
   e.hidden=cut&&!l.some(i=>set.has(i));const free=cut?0:Math.max(0,10-l.length-(eq?0:1));for(let y=0;y<free;y++)no.push(e._no[y+1]);
   e.setAttribute("aria-label",`${s}: ${l.length} of 10`);if(PH)e.dataset.h=s+(eq?`: ${eq.n}`:"");const flat=cut&&!(eq&&set.has(eq));e.classList.toggle("flat",flat);fill(e,[...(flat?[]:[eq?tile(eq):e._no[0]]),...r.map(i=>tile(i)),...no])});
  const p=mine.filter(i=>i.l==="p"+k&&set.has(i));fill(b.pm,p.length?[group("p"+k+tab,"Postmaster",p.length,p)]:[]);if(p.length&&!b.pm.parentNode)b.el.append(b.pm);else if(!p.length)b.pm.remove();
  ch.push(b.el)});
 if(ch.length){const b=block("chars",()=>{const el=document.createElement("section");el.className="chars";return{el}});fill(b.el,ch);out.push(b.el)}
 // the vault
 if(PH?.view!="char")for(const s of order){const l=v.filter(i=>i.l=="v"&&i.sl==s);if(!l.length)continue;
  const b=block("v"+s,()=>{const el=document.createElement("section"),h=document.createElement("div"),g=document.createElement("div");h.className="sec";g.className="groups";el.append(h,g);return{el,h,g}}),t=`${s} in vault<span>${l.length}</span>`;if(b.t!=t){b.t=t;b.h.innerHTML=t}
  // Armor groups by archetype, or by class under the second choice.
  let g;if(!SORT[sort]){const ch=tab&&sort=="champ",ar=!tab&&sort!="champ",AO=[...ARCHS().map(a=>a[0]),OLD],rank=k=>ch?[...CHAMPS,NOCH].indexOf(k):ar?AO.indexOf(k):0,m=new Map;for(const i of l){const k=ch?i.ch||NOCH:tab?i.ty:ar?i.ar||OLD:i.cl||"Any class";m.has(k)?m.get(k).push(i):m.set(k,[i])}g=[...m.keys()].sort((a,b)=>rank(a)-rank(b)||(a<b?-1:1)).map(k=>group("g"+s+k,ar&&k!=OLD?`${k} · ${pair(k)}`:k,m.get(k).length,m.get(k).sort(cmp)))}else g=[group("a"+s,"","",l.sort(cmp))];
  fill(b.g,g);out.push(b.el)}
 if(out.length)fill($("#list"),out);else if(PH?.view=="shard")blank("Nothing to shard",tab?"Every weapon you have is worth keeping, or there's no data on it yet.":"No armor piece is beaten by another.");else blank("Nothing matches","Try fewer words, or clear the filters.","Clear everything",()=>{q=$("#q").value="";F={};only=-1;draw()});
 const cur=T.get(sel);tabTo(cur?.isConnected?cur:$("#list .t"));
 if(PH){PH.sync();PH.legend()}side();keysBar();probe()}
/* If Bungie's pictures can't load, show names instead of blank squares. */
let probed=0;function probe(){if(probed)return;const i=S.items.find(i=>i.u);if(!i)return;probed=1;const p=new Image,b=document.body.classList;p.onload=()=>{if(b.contains("noimg")){b.remove("noimg");T.clear();draw()}};p.onerror=()=>{b.add("noimg");setTimeout(()=>{probed=0;if(S)probe()},3e4)};p.src=pic(i.u)+(b.contains("noimg")?"?again":"")}

/* ---------- details ---------- */
// Which origin trait to run, and whether it's the one switched on now.
function origin(i){const c=i.cols.find(c=>c.k==6);if(!c)return"";const w=[0,1].map(m=>i.modes[m]?.or||[]);if(!w[0].length&&!w[1].length)return"";
 const s=w.map(l=>l.map(nm).join(" or ")),on=S.perks[c.a]?.c,has=l=>!l.length||c.o.some(h=>l.includes(S.perks[h].c)),need=w.some(l=>!has(l)),off=!need&&w.every(l=>l.length&&!l.includes(on));
 return`<p class="d mwt">Most used origin trait: ${esc(s[0]&&s[0]==s[1]?s[0]:[s[0]&&s[0]+" for PvE",s[1]&&s[1]+" for PvP"].filter(Boolean).join(", "))}.${need?" This copy can't have it.":off?` ${PH?"Tap":"Click"} it above to switch to it.`:""}</p>`}
const nm=h=>S.perks[h]?.n||"?",PLAIN=/^(Rounds Per Minute|Magazine|Recoil Direction|Charge Time|Draw Time)$/;
function side(){
 const i=by[sel],a=$("#side");
 const legend=`<div class="legend">${ORDER.filter(k=>tab?k!=3:[3,4,5].includes(k)).map(k=>`<div>${badge(k)}<div><b>${esc(label(k))}</b><span class="d">${hint(k)}</span></div></div>`).join("")}</div>`;
 if(!i){a._id=null;if(tab||!S.archs){a._bf=0;a.innerHTML=legend;return}finder(a);return}
 a._bf=0;
 // Perks too close to call share 2nd place.
 const best=(h,m,n)=>{const v=i.modes[m],c=S.perks[h].c;return!v?-1:n<2?(n?v.ma:v.ba).findIndex(x=>x[0]==c):v.pairs.findIndex(x=>x[0][n-2]==c)};
 let tr=1;const four=i.cols.map(c=>({c,n:c.k==1?0:c.k==2?1:c.k==5?++tr:-1}));
 const cols=four.length?`<div class="cols">${four.map(({c,n})=>`<div>${c.o.map(h=>{const g=m=>i.x?-1:n>=0?best(h,m,n):c.k==6?(i.modes[m]?.or||[]).includes(S.perks[h].c)?0:-1:-1,e=g(0),p=g(1),k=S.perks[h];return`<button class="p${k.e?" e":""}${look==h?" look":""}" data-p="${h}" aria-pressed="${c.a==h}" title="${esc(k.n)}" aria-label="${esc(k.n)}${c.a==h?", selected":""}"><img src="${esc(pic(k.i))}" alt="">${e>=0?`<u class="u1" title="${e?"2nd":"1st"} most used in PvE">${e+1}</u>`:""}${p>=0?`<u class="u2" title="${p?"2nd":"1st"} most used in PvP">${p+1}</u>`:""}</button>`}).join("")}</div>`).join("")}</div>`:"";
 const lk=look&&i.cols.find(c=>c.o.includes(+look)),k=lk&&S.perks[look];
 const perk=k?`<div class="perk"><b>${esc(k.n)}${k.e&&!/Enhanced/.test(k.n)?" (enhanced)":""}</b><p>${esc(k.d)}</p>${k.t?`<p class="d">${esc(k.t)}</p>`:""}${lk.a!=look?`<button data-a="perk">Select this perk</button>`:""}</div>`:"";
 const own=n=>four.filter(f=>f.n==n).flatMap(f=>f.c.o.map(h=>S.perks[h].c));
 // Everything here is what players run on this gun, from the live numbers. What this copy has is lit up.
 const PARTS=["Barrel","Magazine","Slot 3","Slot 4","Masterwork"],pc=x=>x==null?"":x<1?" under 1%":` ${x}%`,lit=(t,y)=>`<span class="${y?"yes":""}">${t}</span>`;
 const mode=i.w&&!i.x?i.modes.map((m,x)=>{const w=x?"PvP":"PvE";if(!m.ranked)return`<div class="mode">${badge(6)}<b>${w}: no data</b><div class="d">Too few players use this gun in ${w} right now.</div></div>`;
  const row=(t,l)=>l.length?`<dt>${t}</dt><dd>${l.join("<br>")}</dd>`:"",has=n=>h=>own(n).includes(h);
  return`<div class="mode">${badge(x?2:1)}<b>${w} ${m.n}/5${m.l==2?" god roll":""}</b><div class="five">${PARTS.map((n,k)=>`<div class="${m.got[k]?"got":""}"><i>${m.got[k]?"\u2713":""}</i>${n}</div>`).join("")}</div>
<dl class="d">${row("Top pairs",m.pairs.map(([t,n])=>lit(esc(t.map(nm).join(" + "))+pc(n),has(2)(t[0])&&has(3)(t[1]))))}${row("Barrel",m.ba.map(([h,n])=>lit(esc(nm(h))+pc(n),has(0)(h))))}${row("Magazine",m.ma.map(([h,n])=>lit(esc(nm(h))+pc(n),has(1)(h))))}${row("Masterwork",m.mw.map(([n,q])=>lit(esc(n)+pc(q),i.mws.includes(n))))}</dl></div>`}).join(""):"";
 const pa=PH?.acts(i,busy.has(i.id)?"disabled":"",typeof i.l=="number"?S.chars[i.l].n:"");const y=a._id==i.id?a.querySelector(".in")?.scrollTop:0;a._id=i.id;
 const top=i.w?100:45,st=i.s6?armorStats(i):i.st.length?`<div class="st">${i.st.map(([n,v])=>`<span>${esc(n)}</span>${PLAIN.test(n)?`<b class="num">${v}</b>`:`<i style="--v:${Math.max(0,Math.min(100,v/top*100))}%"></i><b>${v}</b>`}`).join("")}</div>`:"";
 const src=i.w&&!i.x&&i.modes.some(m=>m.ranked)?`<p class="d mwt">What players ran in the last 30 days, as of ${esc(S.pop)}. Masterworks: ${i.modes.some(m=>m.mw.some(q=>q[1]!=null))?"light.gg, PvE and PvP together":"expert picks until light.gg's numbers are in"}.</p>${origin(i)}`:"";
 const tw=copies(i).filter(o=>o.id!=i.id).sort((a,b)=>RANK(a.m)-RANK(b.m)||b.g-a.g),on=typeof i.l=="number"?S.chars[i.l].n:"",wait=busy.has(i.id)?"disabled":"";
 const to=(c,cls,t)=>`<button class="${cls}" data-a="send" data-to="${esc(c)}" ${wait||on==c||!i.mv||i.eq?"disabled":""}>${t}</button>`;
 a.innerHTML=`<div class="head h${i.rt}"><strong>${esc(i.n)}</strong><div><span>${esc(i.ty)}</span><span>${esc([i.g?"Tier "+i.g:"",RARE[i.rt]].filter(Boolean).join(" "))}</span></div><button class="x" data-a="close">Close</button></div>
<div class="in"><div class="pow">${dmg(i.el)}${i.p?`<b>${i.p}</b>`:""}<span>${i.ch?champ(i.ch)+"<br>":""}${esc(where(i))}${i.eq?", equipped":""}${i.set?"<br>"+esc(i.set):""}</span></div>
<div class="verdict" style="--c:${COLOR[i.m]}">${badge(i.m)}<div><b>${SAY[i.m]}</b><span class="d">${esc(i.why.replace(/: #.*$/,"").replace(/^#\d+/,"Another piece"))}</span></div></div>
${cols}${perk}
${pa?pa.more:`<div class="acts">${to(last,"main",on==last?`On your ${esc(last)}${i.m==4?": dismantle it in game":""}`:i.m==4?`Send to ${esc(last)} to shard`:`Send to ${esc(last)}`)}
${S.chars.filter(c=>c.n!=last).map(c=>to(c.n,"",esc(c.n))).join("")}<button data-a="send" data-to="vault" ${wait||i.l=="v"||i.eq||!i.mv?"disabled":""}>Vault</button>
<button class="half" data-a="equip" ${wait||i.eq?"disabled":""}>Equip</button><button class="half" data-a="lock" ${wait}>${i.lk?"Unlock":"Lock"}</button>
<button class="half" data-a="keep" aria-pressed="${i.tag=="keep"}">${i.tag=="keep"?"Stop keeping":"Always keep"}</button><button class="half" data-a="junk" aria-pressed="${i.tag=="junk"}">${i.tag=="junk"?"Not junk":"Mark to shard"}</button></div>`}
${i.m==4&&i.lk?`<p class="warn">It's locked. Unlock it before you dismantle it in game.</p>`:""}
${mode}${src}${st}${i.s6?setText(i):""}
${tw.length?`<h3 class="side3">Your other copies<span>${tw.length}</span></h3><div class="grid" id="tw"></div>`:""}
${i.w?`<p class="side3"><a class="d" href="https://www.light.gg/db/items/${i.h}/" target="_blank" rel="noreferrer">Open on light.gg</a></p>`:""}</div>${pa?pa.bar:""}`;
 if(tw.length)$("#tw").append(...tw.map(o=>tile(o,1)));
 if(y)a.querySelector(".in").scrollTop=y}
/* ---------- armor ---------- */
// What kind of piece it is, and its six stats with the ones it rolls highest marked.
const ROLE=["Main","Second","Third"];
function armorStats(i){
 const s=S.stats||[],top=Math.max(35,...i.s6),role=n=>(i.ps||[]).indexOf(n),tot=i.s6.reduce((a,b)=>a+b,0);
 const head=i.ar?`<div class="arch"><b>${esc(i.ar)}</b><span>${esc(pair(i.ar))}${i.ps?.[2]?`, third stat ${esc(i.ps[2])}`:""}</span></div>`:`<div class="arch"><b>${esc(OLD)}</b><span>From before Armor 3.0, so it has no archetype</span></div>`;
 return`${head}<div class="st six">${s.map((n,k)=>{const r=role(n);return`<span>${esc(n)}</span><i class="${r>=0?"r"+r:""}" style="--v:${Math.max(0,Math.min(100,i.s6[k]/top*100))}%"></i><b>${i.s6[k]}</b><em>${r>=0?ROLE[r]:""}${i.tu==n?`${r>=0?", ":""}tuning +5`:""}</em>`}).join("")}<span>Total</span><i class="none"></i><b>${tot}</b><em>without mods</em></div>`}
function setText(i){const s=S.sets?.[i.sh];if(!s)return"";const have=S.items.filter(o=>!o.w&&o.sh==i.sh&&o.cl==i.cl).length;
 return`<div class="sb"><b>${esc(s.n)}</b><span class="d">You have ${have} piece${have==1?"":"s"} of this set for your ${esc(i.cl)}</span>${s.b.map(([n,p,t])=>`<p><u>${n}-piece</u> <b>${esc(p)}</b><br><span class="d">${esc(t)}</span></p>`).join("")}</div>`}
// The build finder: the five pieces that give the most of the stats picked.
const FD={c:"",f:[],x:"any",s:"",k:2,res:null,busy:0,err:""};
function finder(a){
 if(!S.chars.some(c=>c.n==FD.c))FD.c=last||S.chars[0]?.n||"";const ch=S.chars.find(c=>c.n==FD.c),cl=ch?.c||"";
 const mine=S.items.filter(i=>!i.w&&i.cl==cl),ex=[...new Map(mine.filter(i=>i.x).map(i=>[i.h,i.n])).entries()].sort((a,b)=>a[1]<b[1]?-1:1);
 const sets=[...new Set(mine.filter(i=>i.sh&&S.sets?.[i.sh]).map(i=>i.sh))].map(h=>[h,S.sets[h].n,mine.filter(i=>i.sh==h).length]).sort((a,b)=>a[1]<b[1]?-1:1);
 if(FD.x!="any"&&FD.x!="none"&&!ex.some(e=>String(e[0])==FD.x))FD.x="any";if(FD.s&&!sets.some(s=>String(s[0])==FD.s))FD.s="";
 const y=a._bf?a.querySelector(".in")?.scrollTop:0;a._bf=1;
 const r=FD.res,opt=(v,t,on)=>`<option value="${esc(v)}"${on?" selected":""}>${esc(t)}</option>`;
 const res=FD.err?`<p class="warn">${esc(FD.err)}</p>`:!r?`<p class="d">Pick up to three stats in the order you want them, then find builds. It uses your pieces' stats without mods.</p>`:!r.builds.length?`<p class="d">No armor fits that. Try without the exotic or the set.</p>`:r.builds.map((b,n)=>{
  const tot=b.t.reduce((x,y)=>x+y,0),items=b.ids.map(id=>by[id]).filter(Boolean);
  return`<div class="bd"><div class="bh"><b>Build ${n+1}</b><span>${tot} total</span></div><div class="bt">${S.stats.map((s,k)=>`<div class="${FD.f.includes(k)?"on":""}${b.t[k]>=100?" hi":""}"><span>${esc(s)}</span><b>${b.t[k]}</b></div>`).join("")}</div>
<div class="grid bp" data-b="${n}"></div>${b.sets.map(([h,c])=>{const s=S.sets?.[h];if(!s)return"";const on=s.b.filter(x=>x[0]<=c);return`<p class="d">${esc(s.n)} ${c}/${Math.max(...s.b.map(x=>x[0]),c)}${on.length?": "+on.map(x=>esc(x[1])).join(", "):""}</p>`}).join("")}
<button class="main" data-a="eqb" data-to="${n}" ${FD.busy||items.length<b.ids.length?"disabled":""}>Equip on your ${esc(r.char)}</button></div>`}).join("");
 a.innerHTML=`<div class="head h0"><strong>Build finder</strong><div><span>Best armor you own for the stats you want</span></div><button class="x" data-a="bfx">Close</button></div><div class="in bfin">
<div class="fl">Character</div><div class="chips">${S.chars.map(c=>`<button data-a="bfc" data-to="${esc(c.n)}" aria-pressed="${c.n==FD.c}">${esc(c.n)}</button>`).join("")}</div>
<div class="fl">Stats, most wanted first</div><div class="chips six">${S.stats.map((s,k)=>{const o=FD.f.indexOf(k);return`<button data-a="bff" data-to="${k}" aria-pressed="${o>=0}">${o>=0?`<u>${o+1}</u>`:""}${esc(s)}</button>`}).join("")}</div>
<label class="fl">Exotic<select id="bfx">${opt("any","Whichever is best",FD.x=="any")}${opt("none","No exotic",FD.x=="none")}${ex.map(([h,n])=>opt(h,n,String(h)==FD.x)).join("")}</select></label>
<label class="fl">Set bonus<select id="bfs">${opt("","Any sets",!FD.s)}${sets.map(([h,n,c])=>opt(h,`${n} (${c} piece${c==1?"":"s"})`,String(h)==FD.s)).join("")}</select></label>
${FD.s?`<div class="chips">${[2,4].map(k=>`<button data-a="bfk" data-to="${k}" aria-pressed="${FD.k==k}">${k}-piece bonus</button>`).join("")}</div>`:""}
<button class="main find" data-a="bfgo" ${FD.busy?"disabled":""}>${FD.busy?"Finding":"Find builds"}</button>${res}</div>`;
 a.querySelector("#bfx").onchange=e=>{FD.x=e.target.value;FD.res=null;side()};a.querySelector("#bfs").onchange=e=>{FD.s=e.target.value;FD.res=null;side()};
 if(r)for(const g of a.querySelectorAll(".bp"))g.append(...r.builds[+g.dataset.b].ids.map(id=>by[id]).filter(Boolean).map(o=>tile(o,1)));
 if(y)a.querySelector(".in").scrollTop=y}
async function findBuilds(){
 FD.busy=1;FD.err="";side();
 try{FD.res=await call(`/armor?c=${encodeURIComponent(FD.c)}&f=${FD.f.join(",")}&x=${FD.x}${FD.s?`&s=${FD.s}:${FD.k}`:""}`)}catch(e){FD.err=e.message;FD.res=null}
 FD.busy=0;if(!sel&&!tab)side()}
async function equipBuild(n){
 const b=FD.res?.builds[n];if(!b||FD.busy)return;FD.busy=1;side();
 try{const r=await call("/act",{do:"equip_set",ids:b.ids,to:FD.res.char});for(const[m,l]of r.moved||[])if(by[m])by[m].l=l;rev="";toast([`Build ${n+1} is on your ${FD.res.char}`,...(r.notes||[])].join(". "));settle()}
 catch(e){toast(e.message,0,1)}
 FD.busy=0;if(!sel&&!tab)side()}
function finderAct(a,to){
 if(a=="bfc"){FD.c=to;FD.res=null}else if(a=="bff"){const k=+to,o=FD.f.indexOf(k);if(o>=0)FD.f.splice(o,1);else if(FD.f.length<3)FD.f.push(k);else toast("Three stats at most. Take one off first.");FD.res=null}
 else if(a=="bfk"){FD.k=+to;FD.res=null}else if(a=="bfgo")return findBuilds();else if(a=="eqb")return equipBuild(+to);else if(a=="bfx"){document.body.classList.remove("bf");return}
 side()}
function keysBar(){const i=by[sel],k=(b,t,a)=>`<button data-a="${a}"><kbd>${b}</kbd>${esc(t)}</button>`;
 const h=(i?k("S","Send to "+last,"send")+k("L",i.lk?"Unlock":"Lock","lock")+k("K",i.tag=="keep"?"Stop keeping":"Keep","keep")+k("X",i.tag=="junk"?"Not junk":"Shard","junk"):"")+k("O",ov?"Hide marks":"Show marks","marks")+k("F","Filters","filter")+k("/","Search","search")+k("R","Refresh","refresh")+(i?k("Esc","Dismiss","close"):"");
 if($("#keys")._h!=h){$("#keys")._h=h;$("#keys").innerHTML=h}}

// Tab reaches the grid at one tile, the last one used.
let stop=null;const tabTo=e=>{if(stop&&stop!==e)stop.tabIndex=-1;stop=e;if(e)e.tabIndex=0};
function pick(id,focus){
 if(sel!=id)look=null;const o=T.get(sel),e=T.get(id);o?.classList.remove("sel");
 sel=id&&by[id]?id:null;document.body.classList.toggle("sel",!!sel);
 if(e?.isConnected){e.classList.add("sel");tabTo(e);if(focus){e.focus({preventScroll:true});e.scrollIntoView({block:"nearest"})}}
 else if(!sel)tabTo(o?.isConnected?o:$("#list .t"));
 side();keysBar()}
function toast(t,undo,err){const d=document.createElement("div");if(err)d.className="err";d.append(Object.assign(document.createElement("span"),{textContent:t}));if(undo){const b=Object.assign(document.createElement("button"),{textContent:"Undo"});b.onclick=()=>{d.remove();undo()};d.append(b)}$("#toast").append(d);while($("#toast").children.length>(PH?1:3))$("#toast").firstChild.remove();setTimeout(()=>d.remove(),err?9e3:6e3)}

/* ---------- actions ---------- */
let later=0;const settle=()=>{clearTimeout(later);later=setTimeout(()=>busy.size?settle():load(true),4000)};
function next(id){const l=[...$$("#list .m4")].map(e=>e.dataset.id),k=l.indexOf(id);for(const n of[...l.slice(k+1),...l.slice(0,Math.max(k,0))])if(by[n]?.l=="v"&&!busy.has(n))return n;return null}
async function run(i,b,okay,undo,change){
 if(busy.has(i.id))return false;busy.add(i.id);loading++;loadingNow=0;PH||($("#re").textContent="Refresh");T.get(i.id)?.classList.add("wait");if(sel==i.id)side();
 try{const r=await call("/act",{id:i.id,...b});for(const[m,l]of r.moved||[])if(by[m])by[m].l=l;change?.();rev="";toast([okay,...(r.notes||[])].join(". "),undo);busy.delete(i.id);draw();clock();settle();return true}
 catch(e){busy.delete(i.id);toast(e.message,0,1);T.get(i.id)?.classList.remove("wait");side();clock();settle();return false}}
async function send(i,to,quiet){
 const from=typeof i.l=="number"?S.chars[i.l].n:i.l=="v"?"vault":"",id=i.id;if(to!="vault"&&!quiet){last=to;keep("last",to)}
 // In a purge, go straight to the next gun instead of waiting for Bungie.
 const nx=i.m==4&&ov&&to!="vault"&&!quiet?next(id):null,p=run(i,{do:"send",to},`${i.n} is ${to=="vault"?"in your vault":"on your "+to}`,from&&!quiet?()=>by[id]&&send(by[id],from,1):null);
 if(nx&&sel==id)pick(nx,1);
 if(!await p&&nx&&sel==nx&&by[id])pick(id,1)}
const tag=async(i,t)=>{const id=i.id,was=i.tag||"",v=was==t?"":t;
 const put=(t,say,undo)=>by[id]&&run(by[id],{do:"tag",tag:t},say,undo,()=>by[id].tag=t).then(ok=>ok&&load());
 put(v,v=="keep"?`${i.n} will always be kept`:v=="junk"?`${i.n} is marked to shard`:`${i.n} is back to its own rating`,()=>put(was,"Undone"))};
function go(a,to){
 if(a=="marks")return flip();if(a=="filter")return filters($("#fp").hidden);if(a=="search")return $("#q").focus();if(a=="refresh")return load(true,true);
 if(/^(bf|eqb)/.test(a))return finderAct(a,to);
 const i=by[sel];if(!i)return;
 if(a=="close")pick(null);
 else if(a=="send"){to??=last;const on=typeof i.l=="number"&&S.chars[i.l].n==to;if(on)toast(`${i.n} is already on your ${to}`);else if(i.eq)toast("It's equipped. Equip something else first.",0,1);else if(!i.mv)toast("This item can't be moved.",0,1);else if(to=="vault"&&i.l=="v")toast("It's already in your vault");else send(i,to)}
 else if(a=="equip"){const id=i.id,c=i.cl||(typeof i.l=="number"?S.chars[i.l].n:last),old=S.items.find(o=>o.eq&&o.sl==i.sl&&S.chars[o.l]?.n==c);if(i.eq)return toast("It's already equipped");
  run(i,{do:"equip",to:c},`${i.n} is equipped on your ${c}`,old&&(()=>{const o=by[old.id];o&&run(o,{do:"equip",to:c},`${o.n} is equipped again`,0,()=>{if(by[id])by[id].eq=false;o.eq=true})}),()=>{if(old&&by[old.id])by[old.id].eq=false;by[id].eq=true})}
 else if(a=="lock"){const id=i.id,f=()=>{const x=by[id];if(!x)return;const on=!x.lk;return run(x,{do:on?"lock":"unlock"},`${x.n} is ${on?"locked":"unlocked"}`,f,()=>x.lk=on)};f()}
 else if(a=="keep"||a=="junk")tag(i,a);
 else if(a=="perk"){const id=i.id,c=i.cols.find(c=>c.o.includes(+look));if(!c)return;const old=c.a,h=+look,col=()=>by[id]?.cols.find(x=>x.o.includes(h));run(i,{do:"set_perk",perk:nm(h)},`${nm(h)} is selected`,()=>by[id]&&run(by[id],{do:"set_perk",perk:nm(old)},`${nm(old)} is selected again`,0,()=>{if(col())col().a=old}),()=>{if(col())col().a=h})}}
/* Always answers, and brings up the Update button when something is waiting. */
$("#chk").onclick=async()=>{const b=$("#chk");if(b.textContent!="Check for updates")return;b.textContent="Checking";
 try{const v=await call("/update");$("#ver").textContent="Vaultline "+v.version;if(S){S.update=v.update;offer()}
  toast(v.update?`Vaultline ${v.update.version} is ready. ${v.update.notes||""}${PH?" Tap Update at the top.":""}`.trim():`You're on the newest version, ${v.version}`);if(v.update&&S)$("#up").focus()}
 catch(e){toast(e.message,0,1)}finally{b.textContent="Check for updates"}};
$("#up").onclick=async()=>{const b=$("#up"),v=S.update.version;b.disabled=true;b.textContent="Updating";loading++;busy.add("update");
 try{await call("/act",{do:"update"});if(PH){busy.delete("update");b.disabled=false;offer();toast("Updating. If Android asks, choose Update. Vaultline closes, then you can open it again.");return}for(let n=0;n<60;n++){await new Promise(r=>setTimeout(r,700));try{const r=await fetch("/ping",{headers:{"X-Vaultline":KEY}});if((await r.json()).version==v){location.reload();return}}catch{}}
  throw Error("The update is installed, but Vaultline didn't come back. Close this window and open it again.")}
 catch(e){busy.delete("update");b.disabled=false;offer();toast(e.message,0,1);load()}};

/* ---------- menu, mouse and keys ---------- */
let menu=null;function shut(back){if(menu){const m=menu;menu=null;m.className="bye";setTimeout(()=>m.remove(),130);if(back)T.get(sel)?.focus({preventScroll:true})}}
function popup(x,y){const i=by[sel];shut();const m=menu=document.createElement("div");m.id="menu";m.setAttribute("role","menu");
 m.innerHTML=[...S.chars.map(c=>["send",c.n,"Send to "+c.n,c.n==last?"S":""]),["send","vault","Send to vault",""],["equip","","Equip",""],["lock","",i.lk?"Unlock":"Lock","L"],["keep","",i.tag=="keep"?"Stop keeping":"Always keep","K"],["junk","",i.tag=="junk"?"Not junk":"Mark to shard","X"]].map(x=>`<button role="menuitem" data-a="${x[0]}" ${x[1]?`data-to="${esc(x[1])}"`:""}>${esc(x[2])}${x[3]?`<kbd>${x[3]}</kbd>`:""}</button>`).join("");
 document.body.append(m);const w=m.offsetWidth,h=m.offsetHeight,fx=x+w>innerWidth-8,fy=y+h>innerHeight-8;
 m.style.cssText=`left:${fx?Math.max(8,x-w):x}px;top:${fy?Math.max(8,y-h):y}px;--ox:${fx?"100%":"0"};--oy:${fy?"100%":"0"}`;m.firstChild.focus()}
addEventListener("click",e=>{const g=s=>e.target.closest(s),t=g(".t"),p=g(".p"),a=g("[data-a]"),m=g(".mf"),inFilter=e.composedPath().some(x=>x.id=="fp"||x.id=="fo");
 if(!inFilter&&!$("#fp").hidden&&!a)filters(false);
 if(a){shut();go(a.dataset.a,a.dataset.to);return}if(!g("#menu"))shut();
 if(t){const id=t.dataset.id,inSide=t.closest("#side");pick(id==sel&&!inSide?null:id);if(inSide)T.get(sel)?.scrollIntoView({block:"nearest"})}
 else if(p){look=look==p.dataset.p?null:p.dataset.p;side();$(`.p[data-p="${p.dataset.p}"]`)?.focus()}
 else if(m){only=only==m.dataset.m?-1:+m.dataset.m;draw();$("#main").scrollTop=0;$(`.mf[data-m="${m.dataset.m}"]`)?.focus()}});
addEventListener("contextmenu",e=>{const t=e.target.closest(".t");if(!t)return;e.preventDefault();pick(t.dataset.id);if(PH)return;const r=t.getBoundingClientRect();e.clientX||e.clientY?popup(e.clientX,e.clientY):popup(r.right,r.top)});
$("#tab").onclick=e=>{const b=e.target.closest("button");if(!b||!S)return;if(b.id=="lb"){LK.toggle(true);return}LK.toggle(false);if(tab==!!b.dataset.v)return;tab=!!b.dataset.v;only=-1;F={};pick(null);[...$("#tab").children].forEach(x=>x.setAttribute("aria-pressed",x==b));$("#so").options[0].text=tab?"Weapon type":"Archetype";$("#so").options[1].text=tab?"Champion":"Class";$("#bfo").hidden=tab;draw();$("#main").scrollTop=0};
// Shows one item in the grid, whatever was filtered before.
function jump(id){const i=by[id];if(!i)return;q=$("#q").value="";only=-1;F={};if(tab!=i.w)$(`#tab [data-v="${i.w?1:""}"]`).click();draw();pick(id,1)}
const flip=()=>{ov=!ov;keep("ov",ov?"1":"0");draw()};$("#ov").onclick=flip;$("#re").onclick=()=>load(true,true);
$("#so").value=sort;if(!$("#so").value)$("#so").value=sort="type";$("#so").onchange=e=>{sort=e.target.value;keep("sort",sort);draw();$("#main").scrollTop=0};
if($("#bfo"))$("#bfo").onclick=()=>{if(!S)return;pick(null);document.body.classList.add("bf");$("#side .find")?.focus()};
$("#fo").onclick=()=>S&&filters($("#fp").hidden||$("#fp").className=="bye");$("#clear").onclick=()=>{F={};draw();$("#fo").focus()};
$("#fc").onclick=e=>{const b=e.target.closest(".fk");if(b){fcat=b.dataset.k;panel();$(".fk[aria-selected=true]")?.focus()}};
$("#fv").onclick=e=>{const b=e.target.closest(".fo");if(!b)return;const s=F[fcat]??=new Set,o=b.dataset.o;s.has(o)?s.delete(o):s.add(o);draw();panel();[...$$(".fo")].find(x=>x.dataset.o==o)?.focus()};
let typed=0;$("#q").oninput=e=>{clearTimeout(typed);typed=setTimeout(()=>{q=e.target.value;draw()},80)};
const step=(l,d)=>{const k=l.indexOf(document.activeElement);l[(k+d+l.length)%l.length]?.focus()};
addEventListener("keydown",e=>{
 if(e.ctrlKey||e.metaKey||e.altKey)return;const k=e.key.toLowerCase(),arrow=k.startsWith("arrow"),d=k=="arrowdown"||k=="arrowright"?1:-1;
 if(menu){if(k=="escape")shut(1);else if(arrow){e.preventDefault();step([...menu.children],d)}else if(k=="tab")shut();return}
 if(!$("#fp").hidden){if(k=="escape")filters(false);else if(arrow){const c=e.target.closest(".fk"),o=e.target.closest(".fo");if(c||o){e.preventDefault();if(c&&k=="arrowright")$(".fo")?.focus();else if(o&&k=="arrowleft"&&o==$(".fo"))$(".fk[aria-selected=true]")?.focus();else{step([...$$(c?".fk":".fo")],d);if(c)document.activeElement.click()}}}else if(k=="f")filters(false);return}
 if(e.target.id=="q"){if(k=="escape"){clearTimeout(typed);e.target.value=q="";e.target.blur();draw()}else if(k=="arrowdown"){e.preventDefault();const f=$("#list .t");f&&pick(f.dataset.id,1)}return}
 if(/^(SELECT|INPUT|TEXTAREA)$/.test(e.target.tagName))return;
 if(k=="r"&&!e.repeat){load(true,true);return}if(!S)return;
 if(k=="/"){e.preventDefault();$("#q").focus()}else if(k=="escape")pick(null);else if(k=="o"&&!e.repeat)flip();else if(k=="f"&&!e.repeat){e.preventDefault();filters(true)}
 else if(sel&&!e.repeat&&{s:1,l:1,k:1,x:1}[k])go({s:"send",l:"lock",k:"keep",x:"junk"}[k]);
 else if(arrow&&!e.target.closest(".cols,nav,#left,footer")){const l=[...$$("#list .t")];if(!l.length)return;e.preventDefault();const c=l.findIndex(x=>x.dataset.id==sel);if(c<0){pick(l[0].dataset.id,1);return}
  if(k=="arrowleft"||k=="arrowright"){const n=l[c+d];n&&pick(n.dataset.id,1);return}
  const r=l[c].getBoundingClientRect();let b=null,s=1e9;for(const x of l){const z=x.getBoundingClientRect(),v=(z.top-r.top)*d;if(v>10){const w=v*20+Math.abs(z.left-r.left);if(w<s){s=w;b=x}}}b&&pick(b.dataset.id,1)}});
document.addEventListener("error",e=>{if(e.target.tagName=="IMG")e.target.style.visibility="hidden"},true);
/* The Refresh button is never switched off: a click that also brings the window to the front must still count. */
const idle=ms=>S&&!loadingNow&&!busy.size&&Date.now()-at>ms;
addEventListener("focus",()=>setTimeout(()=>{if(idle(2e4))load(true)},400));
setInterval(()=>{clock();if(!document.hidden&&idle(55e3))load()},2e4);
setInterval(()=>fetch("/ping",{headers:{"X-Vaultline":KEY}}).catch(()=>{}),3e5);
PH?.ready();
// Open with what was there last time while Bungie answers.
(async()=>{try{const v=await call("/state?saved");if(v.items&&!S&&!loading){S=v;index();draw();rev=v.rev}}catch{S=null;rev="";T.clear();B.clear();$("#list").replaceChildren()}load()})();
