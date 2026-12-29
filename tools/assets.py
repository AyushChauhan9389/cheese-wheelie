"""Prepares the game's files for the bucket: python tools/assets.py [upload s3://BUCKET [--endpoint-url URL]]
Each file is stored under the fingerprint of its content, so old versions stay and nothing is ever overwritten. assets.json, built into the game, says which ones it wants."""
import hashlib, json, pathlib, shutil, subprocess, sys
root = pathlib.Path(__file__).resolve().parent.parent; out = root / 'dist' / 'bucket' / 'assets'; out.mkdir(parents=True, exist_ok=True); files = []
for f in sorted((root / 'assets').rglob('*')):
    if not f.is_file() or f.parent.name == 'fonts': continue  # fonts are part of the program: the loading screen needs them
    raw = f.read_bytes()
    if f.suffix == '.json': raw = raw.replace(b'\r\n', b'\n')
    sha = hashlib.sha256(raw).hexdigest(); (out / sha).write_bytes(raw); files.append({'path': f.relative_to(root / 'assets').as_posix(), 'sha256': sha, 'size': len(raw)})
(root / 'assets.json').write_text(json.dumps(files, indent=1) + '\n', 'utf-8', newline='\n')
print(f"{len(files)} files, {sum(f['size'] for f in files) / 1e6:.1f} MB")
if sys.argv[1:2] == ['upload']:
    subprocess.run([shutil.which('aws') or sys.exit('install the AWS command line first'), 's3', 'cp', str(out.parent), sys.argv[2], '--recursive', '--cache-control', 'public, max-age=31536000, immutable', *sys.argv[3:]], check=True)
