#!/bin/sh
# Builds the app, lets it play itself, and makes a contact sheet: ref/demo-sheet.png
cd "$(dirname "$0")/.." || exit 1; cargo build > build.log 2>&1 || { grep -E "^error" -A9 build.log | cut -c1-230 | head -60; exit 1; }
mkdir -p ref/demo; rm -f ref/demo/*.png; timeout 70 ./target/debug/cheese-wheelie.exe --demo "$(pwd -W)/ref/demo" > demo.log 2>&1; grep -vE "INFO|un-applied" demo.log | cut -c1-300 | tail -20
python - <<'P'
from PIL import Image; import glob
f=sorted(glob.glob('ref/demo/*.png')); print(len(f),'pictures')
W=Image.new('RGB',(1600,450*((len(f)+1)//2)))
for i,p in enumerate(f): W.paste(Image.open(p).convert('RGB').resize((800,450)),((i%2)*800,(i//2)*450))
W.save('ref/demo-sheet.png')
P
