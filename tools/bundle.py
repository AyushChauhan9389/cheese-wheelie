"""Makes the installer for players, and the note that tells older versions about it: python tools/bundle.py. Needs Inno Setup. Builds the game so that it needs nothing installed and holds no personal paths.
CHEESE_SERVER must be set to the server's address, such as https://api.example.com; it is built into the game."""
import collections, hashlib, json, os, pathlib, re, shutil, subprocess, sys
root = pathlib.Path(__file__).resolve().parent.parent; os.chdir(root); home = str(pathlib.Path.home()); target = 'x86_64-pc-windows-msvc'
if not os.environ.get('CHEESE_SERVER'): sys.exit('not packed: set CHEESE_SERVER to the address of the server')
iscc = shutil.which('iscc') or next((str(p) for p in [pathlib.Path(os.environ.get(k, '')) / f'Inno Setup {n}' / 'ISCC.exe' for k in ('ProgramFiles', 'ProgramFiles(x86)') for n in (7, 6)] + [pathlib.Path.home() / 'scoop/apps/inno-setup/current/ISCC.exe'] if p.is_file()), None) or sys.exit('not packed: Inno Setup is missing')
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
folder.mkdir(parents=True); shutil.copy2(exe, folder / 'Cheese Wheelie.exe'); shutil.copytree('assets', folder / 'assets', ignore=shutil.ignore_patterns('fonts'))
for name, text in [('README.txt', (root / 'tools' / 'player-readme.txt').read_text('utf-8')), ('LICENSES.txt', notices + ''.join(f'{rule}{f.stem}\n\n{f.read_text("utf-8")}' for f in sorted(pathlib.Path('assets/fonts').glob('*OFL.txt'))))]: (folder / name).write_text(text, 'utf-8', newline='\r\n')
out = root / 'dist' / 'release'
if out.exists(): shutil.rmtree(out)
out.mkdir(); subprocess.run([iscc, '/Qp', f'/DVersion={version}', f'/DFolder={folder}', f'/DOut={out}', str(root / 'tools' / 'installer' / 'cheese.iss')], check=True)
setup = out / f'Cheese-Wheelie-{version}-Setup.exe'; raw = setup.read_bytes() # update.json is what installed games look at
(out / 'update.json').write_text(json.dumps({'version': version, 'sha256': hashlib.sha256(raw).hexdigest(), 'size': len(raw)}) + '\n', 'utf-8', newline='\n')
print(f'{setup} {len(raw) / 1e6:.0f} MB, {len(listing)} libraries credited')
