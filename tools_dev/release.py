"""python3 tools_dev/release.py <exe or apk> <version> "<what's new>" <signing key.pem> [out folder]
Signs a release and puts everything players get into site/public, plus the .update file for a PC that has no website.
For Windows it also points the website's big downloads at the GitHub release v<version>, so they don't use Netlify's
bandwidth. Attach Vaultline.exe and the .update file to that release before deploying the site."""
import hashlib, json, os, re, shutil, sys
from cryptography.hazmat.primitives.serialization import load_pem_private_key, Encoding, PublicFormat
REPO = 'ajsmusz1210/vaultline'
exe, version, notes, pem = sys.argv[1:5]
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
out = sys.argv[5] if len(sys.argv) > 5 else root + '/site/public'
assert re.fullmatch(r'\d+\.\d+\.\d+', version)
b = open(exe, 'rb').read()
phone = exe.endswith('.apk')
assert b[:2] == (b'PK' if phone else b'MZ') and b'VLFAKE' not in b, 'not a build to give to players'
key = load_pem_private_key(open(pem, 'rb').read(), None)
assert key.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw) == open(root + '/assets/update-signer.pub', 'rb').read(), 'wrong signing key'
h = {'vaultline': 1, 'version': version, 'sha256': hashlib.sha256(b).hexdigest(), 'size': len(b), 'notes': notes}
h['sig'] = key.sign(f"vaultline{'-android' if phone else ''} {version} {h['size']} {h['sha256']}".encode()).hex()
for f in os.listdir(out):
    if f.endswith('.update') and f.startswith('Vaultline-android-') == phone: os.remove(os.path.join(out, f))
open(f'{out}/Vaultline-{"android-" if phone else ""}{version}.update', 'wb').write(json.dumps(h).encode() + b'\n' + b)
json.dump(h, open(f'{out}/latest{"-android" if phone else ""}.json', 'w'))
shutil.copyfile(exe, f'{out}/Vaultline.{"apk" if phone else "exe"}')
if not phone:
    r = f'{out}/_redirects'
    keep = [l for l in open(r).read().splitlines() if l.strip() and 'github.com/' not in l]
    gh = f'https://github.com/{REPO}/releases/download/v{version}'
    keep += [f'/Vaultline.exe  {gh}/Vaultline.exe  302!', f'/Vaultline-{version}.update  {gh}/Vaultline-{version}.update  302!']
    open(r, 'w', newline=chr(10)).write(chr(10).join(keep) + chr(10))
print(version, len(b), h['sha256'][:16], '->', out)
