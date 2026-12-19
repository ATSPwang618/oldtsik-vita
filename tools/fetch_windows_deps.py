"""Fetch pinned official SDL MinGW development archives for local Windows builds."""
from pathlib import Path
import urllib.request,tarfile,hashlib,json,shutil
ROOT=Path(__file__).resolve().parents[1] / 'native';CACHE=ROOT/'vendor-cache/windows';CACHE.mkdir(parents=True,exist_ok=True)
assets=[('SDL','release-2.30.0','SDL2-devel-2.30.0-mingw.tar.gz'),('SDL_image','release-2.8.2','SDL2_image-devel-2.8.2-mingw.tar.gz'),('SDL_ttf','release-2.22.0','SDL2_ttf-devel-2.22.0-mingw.tar.gz'),('SDL_mixer','release-2.8.0','SDL2_mixer-devel-2.8.0-mingw.tar.gz')]
record=[]
for repo,tag,name in assets:
 url=f'https://github.com/libsdl-org/{repo}/releases/download/{tag}/{name}';archive=CACHE/name
 if not archive.exists():
  print('Downloading',name,flush=True)
  with urllib.request.urlopen(urllib.request.Request(url,headers={'User-Agent':'BlueGlass-native-build'}),timeout=90) as src,archive.with_suffix('.partial').open('wb') as dst:shutil.copyfileobj(src,dst)
  archive.with_suffix('.partial').replace(archive)
 destination=CACHE/repo
 if not destination.exists():
  destination.mkdir()
  with tarfile.open(archive,'r:gz') as tf:tf.extractall(destination,filter='data')
 record.append({'url':url,'archive':str(archive),'sha256':hashlib.sha256(archive.read_bytes()).hexdigest()})
(ROOT/'validation/windows-dependencies.json').write_text(json.dumps(record,indent=2),encoding='utf-8')
print('Pinned official archives downloaded and recorded; no installer executed.')