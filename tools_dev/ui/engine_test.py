import os; H=os.path.dirname(os.path.abspath(__file__))+'/'; os.makedirs('/tmp/mob',exist_ok=True)
import subprocess,socket,threading,base64,time,json,urllib.request,os,shutil,re,sys
E='/tmp/mob/target/aarch64-unknown-linux-musl/release/vaultline'; D='/tmp/mob/data'; shutil.rmtree(D,ignore_errors=True)
seen=[]
up=os.environ.get('HTTPS_PROXY') or os.environ.get('https_proxy'); m=re.match(r'https?://(?:([^@]*)@)?([^:/]+):(\d+)',up)
def serve(s):
    h=b''
    while b'\r\n\r\n' not in h:
        d=s.recv(4096)
        if not d: return
        h+=d
    t=h.decode('latin1'); seen.append((t.split()[0],t.split()[1],'proxy-authorization: basic '+base64.b64encode(b'v:pw').decode().lower() in t.lower()))
    o=socket.create_connection((m[2],int(m[3]))); a=f'Proxy-Authorization: Basic {base64.b64encode(m[1].encode()).decode()}\r\n' if m[1] else ''
    o.sendall(f'CONNECT {t.split()[1]} HTTP/1.1\r\nHost: {t.split()[1]}\r\n{a}\r\n'.encode()); r=b''
    while b'\r\n\r\n' not in r:
        d=o.recv(4096)
        if not d: break
        r+=d
    s.sendall(r)
    def p(a,b):
        try:
            while (d:=a.recv(65536)): b.sendall(d)
        except OSError: pass
        for x in(a,b):
            try:x.shutdown(2)
            except OSError: pass
    threading.Thread(target=p,args=(s,o),daemon=True).start(); p(o,s)
l=socket.create_server(('127.0.0.1',0)); PP=l.getsockname()[1]
threading.Thread(target=lambda:[threading.Thread(target=serve,args=(l.accept()[0],),daemon=True).start() for _ in iter(int,1)],daemon=True).start()
def start(key,log='/tmp/mob/strace.txt'):
    p=subprocess.Popen(['qemu-aarch64','-strace','-D',log,E,'--phone'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,env={'VAULTLINE_DATA':D,'VAULTLINE_PROXY':f'http://v:pw@127.0.0.1:{PP}','TMPDIR':'/tmp'}); p.stdin.write(key+'\n'); p.stdin.flush(); return p
def chk(n,c,i=''): print(('ok   ' if c else 'FAIL ')+n,'' if c else i)
p=start('ab'*32); r=p.stdout.readline().strip(); chk('ready',r.startswith('READY http://127.0.0.1:48128/?k='),r); u=r[6:]; k=u.split('k=')[1]
op=urllib.request.build_opener(urllib.request.ProxyHandler({}))
def get(path,b=None): return op.open(urllib.request.Request('http://127.0.0.1:48128'+path,data=json.dumps(b).encode() if b else None,headers={'X-Vaultline':k}),timeout=60).read().decode()
pg=op.open(u).read().decode(); chk('phone page','<body class="phone">' in pg and 'self.PHONE' in pg and '.phone #tabs' in pg and '/*JS*/' not in pg)
v=json.loads(get('/state?')); chk('asks for keys',v.get('keys'),v)
chk('bad keys refused','error' in get('/act',{'do':'keys','api':'x','id':'1','secret':'y'}))
chk('keys accepted','ok' in get('/act',{'do':'keys','api':'0'*32,'id':'123','secret':'S'*43}))
raw=open(D+'/keys.bin','rb').read(); chk('keys locked on disk',b'SSSS' not in raw and b'0000' not in raw)
v=json.loads(get('/state?')); chk('asks to sign in',v.get('signin'),v)
v=json.loads(get('/act',{'do':'signin'})); r=p.stdout.readline().strip(); chk('browser asked to open',r==('OPEN '+v.get('url','')) and 'client_id=123' in r,r)
import ssl; c=ssl.create_default_context(); c.check_hostname=False; c.verify_mode=ssl.CERT_NONE
try: x=urllib.request.build_opener(urllib.request.ProxyHandler({}),urllib.request.HTTPSHandler(context=c)).open('https://127.0.0.1:48127/callback?code=a&state=b',timeout=40).read()
except urllib.error.HTTPError as e: x=e.read()
chk('secure sign-in page answers',b'out of date' in x and b'vaultline://back' in x,x[:200])
st=r.split('state=')[1]; v=json.loads(get('/act',{'do':'paste','address':f'https://127.0.0.1:48127/callback?code=abc&state={st}'})); chk('pasted address reaches Bungie',"failed" in v.get('error','').lower(),v); print('     ',v)
r=p.stdout.readline().strip(); chk('sign-in end told',r=='SIGNIN done',r)
time.sleep(8); print('sites asked:',sorted(set(seen)))
print(json.loads(get('/state?')))
chk('sign out',json.loads(get('/act',{'do':'forget'})).get('ok') and json.loads(get('/state?')).get('keys') and not os.path.exists(D+'/keys.bin'))
get('/act',{'do':'keys','api':'1'*32,'id':'124','secret':'S'*43}); chk('new keys after that',json.loads(get('/state?')).get('signin'))
t=time.time(); p.stdin.close(); p.wait(20); chk('ends with the app',time.time()-t<12,time.time()-t)
p=start('ab'*32,'/tmp/mob/strace2.txt'); p.stdout.readline(); chk('remembers keys',json.loads(get('/state?')).get('signin')); p.stdin.close(); p.wait(20)
p=start('cd'*32,'/tmp/mob/strace3.txt'); p.stdout.readline(); chk('wrong file key means set up again',json.loads(get('/state?')).get('keys')); p.stdin.close(); p.wait(20)
p=start('zz','/tmp/mob/strace4.txt'); chk('no key, clear message',p.stdout.readline().startswith('FAILED'))
s=set(re.findall(r'^\d+ ([a-z_0-9]+)\(',open('/tmp/mob/strace.txt',errors='ignore').read(),re.M)); print(len(s),sorted(s))
