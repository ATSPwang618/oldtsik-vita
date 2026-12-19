import unittest
from vita_asset_pipeline.story import Compiler, CompileError

class CompilerTests(unittest.TestCase):
 def test_unsupported_helper_arity_rejected(self):
  with self.assertRaisesRegex(CompileError,'argument'):
   Compiler().compile_sources({'test.rpy':'label start:\n    $ tsuki_bg("x", "cut", "unexpected")\n'})
 def test_multiple_python_statements_are_not_discarded(self):
  with self.assertRaisesRegex(CompileError,'multiple'):
   Compiler().compile_sources({'test.rpy':'label start:\n    $ score = 1; score = 2\n'})
 def test_identity_includes_defaults_and_metadata(self):
  source={'test.rpy':'label start:\n    return\n'}
  a=Compiler().compile_sources(source,{'score':0},{'route':'a'})
  b=Compiler().compile_sources(source,{'score':1},{'route':'a'})
  c=Compiler().compile_sources(source,{'score':0},{'route':'b'})
  self.assertNotEqual(a['source_id'],b['source_id']);self.assertNotEqual(a['source_id'],c['source_id'])
 def test_unknown_fails_with_location(self):
  with self.assertRaisesRegex(CompileError,r'test.rpy:2.*unsupported'):
   Compiler().compile_sources({'test.rpy':'label start:\n    $ __import__("os").system("bad")\n'})
 def test_unresolved_label_rejected(self):
  with self.assertRaisesRegex(CompileError,'missing'):
   Compiler().compile_sources({'test.rpy':'label start:\n    jump missing\n'})
 def test_choice_branches_join_not_fall_through(self):
  p=Compiler().compile_sources({'test.rpy':'label start:\n    menu:\n        "A":\n            $ score += 1\n        "B":\n            $ score -= 1\n    n "done"\n    return\n'})
  choice=p['ops'][1]['op']; self.assertEqual(choice['kind'],'choice'); self.assertEqual(len(choice['items']),2)
  self.assertEqual(p['ops'][choice['items'][0]['target']]['op']['kind'],'set')
 def test_if_preserves_condition_and_targets(self):
  p=Compiler().compile_sources({'test.rpy':'label start:\n    if score >= 1:\n        n "yes"\n    else:\n        n "no"\n    return\n'})
  self.assertEqual(p['ops'][1]['op']['kind'],'branch');self.assertEqual(p['ops'][1]['op']['condition']['kind'],'compare')
 def test_unknown_text_tag_rejected(self):
  with self.assertRaisesRegex(CompileError,'text tag'):
   Compiler().compile_sources({'test.rpy':'label start:\n    n "{shader=bad}x"\n'})
if __name__=='__main__':unittest.main()