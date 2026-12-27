import os; H=os.path.dirname(os.path.abspath(__file__))+'/'; os.makedirs('/tmp/mob',exist_ok=True)
src=open(H+'engine_test.py').read().split("p=start('ab'*32); r=")[0]; exec(src)
import filecmp
U=D+'/data' if False else D; os.makedirs(U+'/updates')
def go(files):
    global k
    for f in os.listdir(U+'/updates'): os.remove(U+'/updates/'+f)
    for f in files: shutil.copy(f,U+'/updates/')
op=urllib.request.build_opener(urllib.request.ProxyHandler({}))
def get(path,b=None): return op.open(urllib.request.Request('http://127.0.0.1:48128'+path,data=json.dumps(b).encode() if b else None,headers={'X-Vaultline':k}),timeout=90).read().decode()
p=start('ab'*32); r=p.stdout.readline().strip(); k=r.split('k=')[1]
go(['/tmp/mob/rel/Vaultline-android-0.13.9.update']); v=json.loads(get('/update')); chk('finds the update',v['update']['version']=='0.13.9',v); print('     asked',sorted(set(seen)))
v=json.loads(get('/act',{'do':'update'})); l=p.stdout.readline().strip(); f=l[8:]; chk('hands the APK to Android',l.startswith('INSTALL /') and v['version']=='0.13.9' and filecmp.cmp(f,'/tmp/mob/Vaultline.apk',False),(l,v))
go(['/tmp/mob/relw/Vaultline-0.13.9.update']); chk('refuses the Windows one',"damaged" in get('/act',{'do':'update'}))
b=open('/tmp/mob/rel/Vaultline-android-0.13.9.update','rb').read(); open('/tmp/mob/bad.update','wb').write(b[:-1]+b'x'); go(['/tmp/mob/bad.update']); chk('refuses a changed one',"damaged" in get('/act',{'do':'update'}))
go([]); open(U+'/updates/old.update','wb').write(b'junk'); p.stdin.close(); p.wait(20); p=start('ab'*32); p.stdout.readline(); chk('tidies up',not os.path.exists(U+'/Vaultline-new.apk') and not os.listdir(U+'/updates')); p.stdin.close(); p.wait(20)
