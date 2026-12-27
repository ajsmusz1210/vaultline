"""python3 tools_dev/make_update.py <exe> <version> "<what's new>" <out.update>"""
import hashlib, json, sys
exe, version, notes, out = sys.argv[1:]
b = open(exe, 'rb').read()
h = {'vaultline': 1, 'version': version, 'sha256': hashlib.sha256(b).hexdigest(), 'size': len(b), 'notes': notes}
open(out, 'wb').write(json.dumps(h).encode() + b'\n' + b)
print(out, len(b))
