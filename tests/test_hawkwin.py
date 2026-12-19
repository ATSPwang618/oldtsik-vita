import json
from pathlib import Path
import tempfile
import unittest

from vita_asset_pipeline import hawkwin as module


class HawkwinTests(unittest.TestCase):
    def test_complete_prose_block_and_matching_select_only(self):
        # Escape Unicode in the fixture to avoid depending on terminal code pages.
        first, second = '\u65e7\u6587\u4e00', '\u65e7\u6587\u4e8c'
        revised, revised_two = '\u65b0\u6587\u4e00', '\u65b0\u6587\u4e8c'
        old, new = '\uff11\u3001\u65e7\u9009\u9879', '\uff11\u3001\u65b0\u9009\u9879'
        block, changed = f'{first}\n{second}\\', f'{revised}\n{revised_two}\\'
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            a, b, ir = (root / name for name in ('a', 'b', 'story.json'))
            a.write_bytes(f'*f21\n{block}\nbr\nselect "{old}", *f22\n'.encode('gb18030'))
            b.write_bytes(f'*f21\n{changed}\nbr\nselect "{new}", *f22\n'.encode('gb18030'))
            ops = [{'kind':'label','name':'f21'}, {'kind':'text','text':first},
                   {'kind':'clear_page'}, {'kind':'text','text':second},
                   {'kind':'choice','items':[{'caption':old,'target':5,'condition':None}]},
                   {'kind':'jump','target':6},{'kind':'label','name':'f22'}]
            ir.write_text(json.dumps({'source_id':'fixture','labels':{'f21':0,'f22':6},
                          'ops':[{'op': op, 'file':'fixture', 'line':i} for i,op in enumerate(ops)]}), encoding='utf-8')
            result, _ = module.make_overlay(a, b, ir)
            self.assertEqual([e['after'] for e in result['replacements']], [revised,revised_two])
            self.assertEqual([(e['pc'],e['item'],e['after']) for e in result['choices']], [(4,0,new)])
            # Branch changes cannot be imported even if the caption matches.
            b.write_bytes(f'*f21\n{changed}\nbr\nselect "{new}", *f23\n'.encode('gb18030'))
            result, _ = module.make_overlay(a, b, ir)
            self.assertEqual(result['choices'], [])
