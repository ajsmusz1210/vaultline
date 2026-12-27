"use strict";
// Vaultline on a phone: the same app with its own layout. window.js asks this object wherever the two differ.
self.PHONE=(()=>{
const ICON={search:'<circle cx="10.500" cy="10.500" r="6.500"/><path d="M15.500 15.500L21 21"/>',char:'<circle cx="12" cy="8" r="4"/><path d="M4 21c0-4.500 3.500-7 8-7s8 2.500 8 7"/>',vault:'<rect x="3" y="4" width="18" height="16"/><circle cx="12" cy="12" r="3.600"/><path d="M12 8.400V6.500M12 17.500v-1.900M15.600 12h1.900M6.500 12h1.900"/>',shard:'<path d="M12 2.500l3 6.500-3 3-3-3zM4 13l5-1 2.500 3-3 5.500zM20 13l-5-1-2.500 3 3 5.500z"/>',more:'<path d="M4 7h16M4 12h16M4 17h16"/>',re:'<path d="M20 11a8 8 0 10-2.300 6.300M20 5v6h-6"/>',filter:'<path d="M4 6h16M7 12h10M10 18h4"/>'};
const icon=k=>`<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.800" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true">${ICON[k]}</svg>`;
const TABS=[["char","Character"],["vault","Vault"],["search","Search"],["shard","Clean out"],["more","More"]];
const P={view:"char",who:0,at:{},
 // Which characters a screen lists. A search in the vault finds what they carry too.
 shows:(k,cut)=>P.view=="char"?S.chars[k].n==last:cut,
 pickList:all=>P.view=="shard"?all.filter(i=>i.m==4):null,
 sync(){
  if(!S)return;const k=S.chars.findIndex(c=>c.n==last);P.who=k<0?0:k;
  const h=S.chars.map((c,k)=>`<button data-who="${k}" aria-pressed="${k==P.who}"><b>${esc(c.n)}</b><span>${c.p}</span></button>`).join("");if($("#who")._h!=h){$("#who")._h=h;$("#who").innerHTML=h}
  const n=S.items.filter(i=>i.w==tab&&i.m==4).length,b=$("#tabs [data-tab=shard] .c");b.textContent=n||"";b.hidden=!n;
  const f=applied();$("#fo").innerHTML=`${icon("filter")}<span>Filters${f?` (${f})`:""}</span>`;$("#fo").classList.toggle("has",!!f);
  $("#sum").textContent=P.view=="shard"?(n?`${n} to shard. Tap one, then send it to a character and dismantle it in the game.`:""):`${$("#shown").textContent=="All items"?`${S.items.filter(i=>i.w==tab&&i.l=="v").length} ${tab?"weapons":"armor pieces"} in your vault`:$("#shown").textContent}. ${S.vault}/${ROOM} spaces used`},
 go(v){
  if(v==P.view){$("#main").scrollTo({top:0,behavior:"smooth"});return}
  P.at[P.view]=$("#main").scrollTop;P.view=v;document.body.dataset.view=v;for(const b of $$("#tabs button"))b.setAttribute("aria-pressed",b.dataset.tab==v);
  if(!$("#fp").hidden)filters(false);if(sel)pick(null);LK.toggle(v=="search");if(v=="shard"&&!ov)flip();else draw();$("#main").scrollTop=P.at[v]||0},
 acts(i,wait,on){
  const off=c=>wait||on==c||!i.mv||i.eq?"disabled":"",b=(a,t,d,x="")=>`<button data-a="${a}" ${d} ${x}>${t}</button>`;
  const eq=i.cl||(typeof i.l=="number"?S.chars[i.l].n:last);
  return{bar:`<div class="bar3">${i.m==4&&on!=last?b("send",`Send to ${esc(last)} to shard`,off(last),`class="main" data-to="${esc(last)}"`):""}
<div class="to">${b("equip",i.eq?"Equipped":"Equip",wait||i.eq?"disabled":"",`class="eq" aria-label="${i.eq?"Equipped":`Equip on ${esc(eq)}`}"`)}${S.chars.map(c=>b("send",esc(c.n),off(c.n),`data-to="${esc(c.n)}" aria-label="Send to ${esc(c.n)}"${on==c.n?' aria-pressed="true"':""}`)).join("")}${b("send","Vault",wait||i.l=="v"||i.eq||!i.mv?"disabled":"",`data-to="vault"${i.l=="v"?' aria-pressed="true"':""}`)}</div></div>`,
   more:`<div class="acts">${b("lock",i.lk?"Unlock":"Lock",wait)}${b("keep",i.tag=="keep"?"Stop keeping":"Always keep","",`aria-pressed="${i.tag=="keep"}"`)}${b("junk",i.tag=="junk"?"Not junk":"Mark to shard","",`aria-pressed="${i.tag=="junk"}"`)}</div>
${i.eq?`<p class="d mwt">Equip something else before you move this.</p>`:""}`}},
 // Android's back button. False means there's nothing left to go back from.
 back(){if(menu){shut();return true}if(LK.back())return true;if(!$("#fp").hidden){filters(false);return true}if(sel){pick(null);return true}if($("#kf")&&$("#kf").dataset.own=="false"){$("#kx").click();return true}if(S&&P.view!="char"){P.go("char");return true}return false},
 front(){if(!S)load();else if(!loadingNow&&!busy.size&&Date.now()-at>2e4)load(true)},
 // Bungie's page shows the three values together, so they can be pasted together too.
 split(t){const api=/(?:^|[^0-9a-z])([0-9a-f]{32})(?![0-9a-z])/i.exec(t)?.[1]||"";const rest=t.replace(api," ").replace(/https?:\S+/g," ");
  return{api,secret:/(?:^|[^\w.-])([\w.-]{40,60})(?![\w.-])/.exec(rest)?.[1]||"",cid:/(?:^|[^\w.-])(\d{4,8})(?![\w.-])/.exec(rest)?.[1]||""}},
 form:()=>`<b>Set up Vaultline</b><form id="kf" data-own="true"><p class="lead">Paste the three Bungie values from your guide. You can copy all three at once and paste them here together.</p>
<label>Paste everything here<textarea name="all" rows="3" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="API key, client ID and client secret"></textarea></label>
<label>API key<input name="api" type="password" autocomplete="off" autocapitalize="off" spellcheck="false" required></label>
<label>OAuth client ID<input name="cid" inputmode="numeric" autocomplete="off" required></label>
<label>OAuth client secret<input name="secret" type="password" autocomplete="off" autocapitalize="off" spellcheck="false" required></label>
<p id="ke" role="alert"></p><button>Save and continue</button><button type="button" class="link" id="kx">I have an invite link instead</button>
<details><summary>I don't have these values</summary><ol><li>Open <a href="https://www.bungie.net/en/Application" target="_blank" rel="noreferrer">bungie.net/en/Application</a> and choose Create New App.</li><li>Set OAuth Client Type to <strong>Confidential</strong> and Redirect URL to <code>https://127.0.0.1:48127/callback</code></li><li>Tick reading your Destiny 2 inventory and vault, and moving or equipping gear. Leave Origin Header empty.</li></ol></details>
<p class="lead">They're kept encrypted on this phone and only sent to Bungie.</p></form>`,
 formReady(f){const e=f.elements;e.all.oninput=()=>{const v=P.split(e.all.value);let n=0;for(const k of["api","cid","secret"])if(v[k]){e[k].value=v[k];n++}$("#ke").textContent="";if(n==3){e.all.value="";e.all.placeholder="All three found";e.all.blur()}}},
 // What to expect in the browser, and a way through if it won't come back by itself.
 signHelp(v){const d=document.createElement("div");d.className="help";
  d.innerHTML=(v.invited?"":`<p>After you approve, your browser says the connection isn't private. That page is Vaultline on this phone. Check that the address starts with <strong>127.0.0.1:48127</strong>, tap <strong>Advanced</strong>, then <strong>Proceed</strong>.</p>`)+`<details><summary>The browser is stuck</summary><p>Copy the whole address from the browser's address bar and paste it here.</p><form id="pf"><label>Address<input name="address" autocomplete="off" autocapitalize="off" spellcheck="false" placeholder="https://127.0.0.1:48127/callback" required></label><p id="pe" role="alert"></p><button>Finish signing in</button></form></details>`;
  $(".empty").append(d);$("#pf").onsubmit=async ev=>{ev.preventDefault();const f=ev.target,b=f.querySelector("button");b.disabled=true;$("#pe").textContent="";try{await call("/act",{do:"paste",address:f.elements.address.value});signing=0;blank("","");load()}catch(x){$("#pe").textContent=x.message;b.disabled=false}};
  const x=Object.assign(document.createElement("button"),{className:"link",textContent:v.invited?"Use a different invite link":"Change the Bungie values",onclick:P.forget});d.append(x)},
 async forget(){try{await call("/act",{do:"forget"});signing=0;sel=null;S=null;rev="";T.clear();P.view="char";document.body.dataset.view="char";for(const b of $$("#tabs button"))b.setAttribute("aria-pressed",b.dataset.tab=="char");blank("","");load()}catch(e){toast(e.message,0,1)}},
 ready(){
  const b=document.body;b.dataset.view="char";const add=(tag,id,html,before)=>{const e=document.createElement(tag);e.id=id;e.innerHTML=html;b.insertBefore(e,before);return e};
  add("div","who","",$("#main")).setAttribute("aria-label","Character");
  $("#re").innerHTML=icon("re");$("#re").setAttribute("aria-label","Refresh");
  const row=document.createElement("div");row.className="tb";$("#q").after(row);row.append($("#fo"),$("#so"),$("#ov"));$("#ov span").textContent="Marks";$("#so").setAttribute("aria-label","Sort by");
  const sum=Object.assign(document.createElement("div"),{className:"sumr"});sum.innerHTML='<span id="sum"></span>';sum.append($("#clear"));$("#marks").after(sum);
  const m=add("section","more","",$("#side"));m.innerHTML=`<h2>What the marks mean</h2><div id="lg"></div><h2>Updates</h2><p class="d">Vaultline looks for new versions by itself. When there's one, an Update button shows at the top. You stay signed in.</p><div id="uc"></div><h2>This phone</h2><p class="d">Your sign-in is encrypted and stays on this phone. Vaultline can't dismantle anything.</p><button id="out">Sign out and remove the keys</button><p class="d" id="pv"></p>`;m.className="more";$("#uc").append($("#chk"));b.insertBefore($("#up"),$("#main"));
  let sure=0;$("#out").onclick=()=>{const o=$("#out");if(sure){clearTimeout(sure);sure=0;o.textContent="Sign out and remove the keys";o.className="";P.forget();return}o.textContent="Tap again to sign out";o.className="sure";sure=setTimeout(()=>{sure=0;o.textContent="Sign out and remove the keys";o.className=""},4e3)};
  const t=add("nav","tabs",TABS.map(([k,n])=>`<button data-tab="${k}" aria-pressed="${k=="char"}">${icon(k)}<span>${n}</span>${k=="shard"||k=="search"?'<i class="c" hidden></i>':""}</button>`).join(""),$("#toast"));t.setAttribute("aria-label","Screens");
  t.onclick=e=>{const x=e.target.closest("button");if(x&&S)P.go(x.dataset.tab)};
  $("#who").onclick=e=>{const x=e.target.closest("button");if(!x)return;last=S.chars[+x.dataset.who].n;keep("last",last);draw();$("#main").scrollTop=0};
  const dim=add("div","dim","",$("#side"));dim.onclick=()=>{if(sel)pick(null)};
  // Pull the sheet down by its top to put it away.
  const a=$("#side");let y0=null,dy=0;
  a.addEventListener("touchstart",e=>{y0=e.target.closest(".head")&&!e.target.closest("button")?e.touches[0].clientY:null;dy=0},{passive:true});
  a.addEventListener("touchmove",e=>{if(y0==null)return;dy=Math.max(0,e.touches[0].clientY-y0);a.style.transition="none";a.style.transform=`translateY(${dy}px)`},{passive:true});
  const end=()=>{if(y0==null)return;y0=null;a.style.transition=a.style.transform="";if(dy>90)pick(null)};a.addEventListener("touchend",end);a.addEventListener("touchcancel",()=>{dy=0;end()})},
 legend(){const l=$("#lg"),h=ORDER.filter(k=>k!=3||!tab).map(k=>`<div>${badge(k)}<div><b>${esc(label(k))}</b><span class="d">${esc(hint(k))}</span></div></div>`).join("");if(l._h!=h){l._h=h;l.innerHTML=h}$("#pv").textContent=$("#ver").textContent}};
return P})();
