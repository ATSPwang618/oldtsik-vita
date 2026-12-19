"""Read-only integrity/decode audit for local route-validation data, never player saves."""
import argparse,collections,hashlib,json
from pathlib import Path
from PIL import Image


def main():
 parser=argparse.ArgumentParser(description=__doc__)
 parser.add_argument('data',type=Path)
 parser.add_argument('output',type=Path)
 args=parser.parse_args()
 root=args.data.resolve()
 story=json.loads((root/'story.json').read_text(encoding='utf-8'))
 manifest=json.loads((root/'assets.json').read_text(encoding='utf-8'))
 failures=[];checked=0;images=0;references=collections.defaultdict(list)
 for entry in manifest['files']:
  file=root/entry['path']
  if not file.is_file():failures.append({'kind':'missing_manifest_file','path':entry['path']});continue
  if file.stat().st_size!=entry['bytes']:failures.append({'kind':'size','path':entry['path']});continue
  with file.open('rb') as f:sha=hashlib.file_digest(f,'sha256').hexdigest()
  if sha.lower()!=entry['sha256'].lower():failures.append({'kind':'hash','path':entry['path']})
  checked+=1
  if file.suffix.lower() in ['.png','.webp','.jpg']:
   try:
    with Image.open(file) as image:image.load();images+=1
   except Exception as err:failures.append({'kind':'image_decode','path':entry['path'],'error':str(err)})
 for pc,row in enumerate(story['ops']):
  op=row['op']
  if op['kind']!='command':continue
  name=op['name'];av=[a.get('value') for a in op['args']]
  relative=None
  if name in ['tsuki_bg','tsuki_cg','tsuki_word_bg']:relative=f"images/{dict(tsuki_bg='bg',tsuki_cg='cg',tsuki_word_bg='word')[name]}/{av[0]}.png"
  elif name=='tsuki_ld':relative=f'images/tachi/{av[1]}.png'
  elif name in ['tsuki_play_bgm','tsuki_play_ambient','tsuki_play_se']:
   relative=next((f'audio/{av[0]}.{ext}' for ext in ['wav','flac','ogg','mp3'] if (root/f'audio/{av[0]}.{ext}').is_file()),f'audio/{av[0]}.MISSING')
  if relative:
   references[relative].append(pc)
   if not (root/relative).is_file():failures.append({'kind':'script_resource_missing','path':relative,'pc':pc,'file':row['file'],'line':row['line']})
 replacement=json.loads((root/'hawkwin-text.json').read_text(encoding='utf-8'))
 overlay={e['pc']:e['after'] for e in replacement['replacements']}
 for pc,row in enumerate(story['ops']):
  if row['op']['kind']=='text' and '\ufffd' in overlay.get(pc,row['op']['text']):failures.append({'kind':'replacement_character','pc':pc})
 result=dict(data_root=str(root),source_id=story['source_id'],scope='Full manifest size/SHA256, all manifest image decodes, static literal script image/audio references, post-overlay replacement character check. No claim of audio listening or full rendering.',manifest_files=checked,decoded_images=images,unique_script_references=len(references),failures=failures)
 args.output.parent.mkdir(parents=True,exist_ok=True)
 args.output.write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n',encoding='utf-8')
 print(json.dumps(result,ensure_ascii=False))
 if failures:raise SystemExit(1)

if __name__=='__main__':main()
