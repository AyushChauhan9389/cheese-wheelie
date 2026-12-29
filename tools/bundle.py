"""Makes the zip that is sent to players: python tools/bundle.py. Builds the game so that it needs nothing installed and holds no personal paths.
CHEESE_SERVER must be set to the server's address, such as https://api.example.com; it is built into the game."""
import collections, json, os, pathlib, re, shutil, subprocess, sys, zipfile
root = pathlib.Path(__file__).resolve().parent.parent; os.chdir(root); home = str(pathlib.Path.home()); target = 'x86_64-pc-windows-msvc'
if not os.environ.get('CHEESE_SERVER'): sys.exit('not packed: set CHEESE_SERVER to the address of the server')
flags = f'-C target-feature=+crt-static --remap-path-prefix={home}=build'
subprocess.run(['cargo', 'build', '--release', '--target', target, '--target-dir', 'target-ship'], env={**os.environ, 'RUSTFLAGS': flags}, check=True)
exe = root / 'target-ship' / target / 'release' / 'cheese-wheelie.exe'; raw = exe.read_bytes().lower()
for bad in [home.lower().encode(), b'vcruntime140', b'msvcp140']:
    if bad in raw: sys.exit(f'not packed: {bad.decode()} is in the program: {re.findall(rb"[ -~]{0,60}" + re.escape(bad) + rb"[ -~]{0,60}", raw)[:3]}')

meta = json.loads(subprocess.run(['cargo', 'metadata', '--format-version', '1', '--filter-platform', target], capture_output=True, check=True, encoding='utf-8').stdout)
version = next(p['version'] for p in meta['packages'] if p['name'] == 'cheese-wheelie'); users = collections.defaultdict(list); listing = []
for p in sorted((p for p in meta['packages'] if p['source']), key=lambda p: p['name']):
    name = f"{p['name']} {p['version']}"; listing.append(f"{name} - {p['license']} - {p['repository'] or ''}")
    for f in sorted(pathlib.Path(p['manifest_path']).parent.iterdir()):
        if f.is_file() and f.name.upper().startswith(('LICEN', 'COPYING', 'NOTICE', 'UNLICENSE')): users[f.read_text('utf-8', 'replace').replace('\r\n', '\n').strip()].append(name)
rule = '\n\n' + '=' * 78 + '\n'
notices = 'Cheese Wheelie is built with these open-source libraries.\n\n' + '\n'.join(listing) + ''.join(f"{rule}{', '.join(sorted(set(u)))}\n\n{t}" for t, u in users.items())

folder = root / 'dist' / 'ship' / 'Cheese Wheelie'
if folder.exists(): shutil.rmtree(folder)
folder.mkdir(parents=True); shutil.copy2(exe, folder / 'Cheese Wheelie.exe')
for name, text in [('README.txt', (root / 'tools' / 'player-readme.txt').read_text('utf-8')), ('LICENSES.txt', notices + ''.join(f'{rule}{f.stem}\n\n{f.read_text("utf-8")}' for f in sorted(pathlib.Path('assets/fonts').glob('*OFL.txt'))))]: (folder / name).write_text(text, 'utf-8', newline='\r\n')
out = root / 'dist' / f'Cheese-Wheelie-{version}-Windows.zip'; out.unlink(missing_ok=True)
with zipfile.ZipFile(out, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for f in sorted(folder.rglob('*')):
        if f.is_file(): z.write(f, f.relative_to(folder.parent))
print(f'{out} {out.stat().st_size / 1e6:.0f} MB, {len(listing)} libraries credited')
