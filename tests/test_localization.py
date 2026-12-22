"""Synthetic fixtures only; never print or check in supplied story dialogue."""
from pathlib import Path
import tempfile
import unittest
from vita_asset_pipeline import localization as m

NL = "\n"
class LocalizationTests(unittest.TestCase):
    def script(self, text, language='zh'):
        return m.parse_script(text.encode('gb18030' if language == 'zh' else 'utf-8-sig'), language)
    def program(self):
        ops=[{'kind':'label','name':'scene'},
             {'kind':'text','text':'{color=#ffffff}old{/color}'},
             {'kind':'choice','items':[{'caption':'choice','target':3}]},
             {'kind':'jump','target':4},{'kind':'label','name':'next'}]
        return {'source_id':'fixture-v1','ops':[{'op':op} for op in ops]}
    def test_reads_explicit_encodings_without_changing_input(self):
        raw=('*scene'+NL+'舊文。\\'+NL).encode('gb18030'); before=bytes(raw)
        parsed=m.parse_script(raw,'zh')
        self.assertEqual(parsed.encoding,'gb18030');self.assertEqual(parsed.sections['scene'].text[0].line,2);self.assertEqual(raw,before)
        self.assertEqual(self.script('*scene'+NL+'`A sentence.@'+NL,'en').sections['scene'].text[0].body,'A sentence.')
        self.assertEqual(self.script('*scene'+NL+'かな。\\'+NL,'ja').encoding,'utf-8-sig')
    def test_rejects_duplicate_casefolded_labels_and_invalid_encoding(self):
        with self.assertRaisesRegex(ValueError,'Duplicate'):self.script('*SCENE'+NL+'*scene'+NL)
        with self.assertRaises(UnicodeDecodeError):m.parse_script(b'*scene\n\xff\n','ja')
    def test_parses_backtick_or_quoted_choices_without_as_prose(self):
        en=self.script('*scene'+NL+'select `one, two`, *next,'+NL+' `second`, *other'+NL+'*next'+NL+'`Body.@'+NL+'*other'+NL,'en')
        menu=en.sections['scene'].menus[0]
        self.assertEqual(menu.targets,('next','other'));self.assertEqual(menu.captions,('one, two','second'));self.assertEqual(en.sections['scene'].text,[])
        zh=self.script('*scene'+NL+'select "first", *next,'+NL+' "second", *other'+NL+'*next'+NL+'*other'+NL)
        self.assertEqual(zh.sections['scene'].menus[0].targets,menu.targets)
    def test_kana_and_punctuation_leading_japanese_rows_are_prose(self):
        script=self.script('*scene'+NL+'あいう。\\'+NL+'カナ。\\'+NL+'――\\'+NL,'ja')
        self.assertEqual(len(script.sections['scene'].text),3)
    def test_scene_skip_wrapper_does_not_hide_gameplay_select(self):
        text='*scene'+NL+'selgosub "skip", *skip20,'+NL+' "play", *s20'+NL+'*skip20'+NL+'select "go", *next'+NL+'*next'+NL
        scripts={lang:self.script(text,lang) for lang in ('zh','ja','en')}
        self.assertGreater(m.audit(self.program(),scripts)['choice_target_candidates'],0)
    def test_conditional_or_broken_menu_is_explicit_blocker(self):
        unfinished=self.script('*scene'+NL+'select "x", *next,'+NL)
        self.assertGreater(len(unfinished.unsupported),0)
        conditional=self.script('*scene'+NL+'if %x==1 select "x", *next'+NL+'*next'+NL)
        self.assertGreater(len(conditional.unsupported),0);self.assertEqual(conditional.sections['scene'].menus,[])
    def test_no_cross_label_or_ordinal_text_matching(self):
        zh=self.script('*scene'+NL+'舊文。\\'+NL+'select "choice", *next'+NL+'*next'+NL)
        ja=self.script('*scene'+NL+'文章一。'+NL+'文章二。\\'+NL+'select "x", *next'+NL+'*next'+NL,'ja')
        en=self.script('*scene'+NL+'`Different segmentation.@'+NL+'select `x`, *next'+NL+'*next'+NL,'en')
        report=m.audit(self.program(),{'zh':zh,'ja':ja,'en':en})
        self.assertEqual(report['active_text_labels'],1);self.assertEqual(report['all_language_label_presence'],1)
        self.assertEqual(report['equal_dialogue_row_count_candidates'],0);self.assertFalse(report['runtime_ready'])
        wrong=self.script('*scene'+NL+'*next'+NL+'舊文。\\'+NL)
        self.assertEqual(m.audit(self.program(),{'zh':wrong,'ja':ja,'en':en})['unique_chinese_text_anchors'],0)
    def test_different_choice_targets_are_not_aligned(self):
        scripts={lang:self.script('*scene'+NL+'select "x", *'+('wrong' if lang=='en' else 'next')+NL+'*next'+NL+'*wrong'+NL,lang) for lang in ('zh','ja','en')}
        self.assertEqual(m.audit(self.program(),scripts)['choice_target_candidates'],0)
    def test_same_text_count_with_different_command_is_not_aligned(self):
        scripts={
            'zh':self.script('*scene'+NL+'mov %x,1'+NL+'舊文。\\'+NL),
            'ja':self.script('*scene'+NL+'mov %x,2'+NL+'文章。\\'+NL,'ja'),
            'en':self.script('*scene'+NL+'if %x==1'+NL+'`Sentence.@'+NL,'en')}
        report=m.audit(self.program(),scripts)
        self.assertEqual(report['equal_dialogue_row_count_candidates'],1)
        self.assertEqual(report['identical_three_language_control_skeleton_labels'],0)
        self.assertEqual(report['text_rows_on_identical_control_skeletons'],0)
        self.assertEqual(report['active_native_rows_on_identical_skeleton'],0)

    def test_branch_numbers_are_not_normalized_away(self):
        scripts={lang:self.script('*scene'+NL+'if %x=='+('2' if lang=='en' else '1')+NL+('`text' if lang=='en' else '文。')+NL,lang) for lang in ('zh','ja','en')}
        self.assertEqual(m.audit(self.program(),scripts)['identical_three_language_control_skeleton_labels'],0)

    def test_unique_target_candidates_record_both_sides_without_prose(self):
        text='*skip20'+NL+'select "private", *next'+NL+'*next'+NL
        scripts={lang:self.script(text,lang) for lang in ('zh','ja','en')}
        report=m.audit(self.program(),scripts)
        self.assertEqual(report['native_choice_count'],1)
        self.assertEqual(report['native_choice_candidates'][0],{
            'pc':2,'native_label':'scene','targets':['next'],
            'sources':{lang:{'label':'skip20','line':2} for lang in ('zh','ja','en')}})
        self.assertNotIn('private',str(report))

    def test_incomplete_or_duplicate_menu_is_not_a_native_candidate(self):
        for source in ('*scene'+NL+'select "x", *next,'+NL+'*next'+NL,
                       '*scene'+NL+'select "x", *next'+NL+'*extra'+NL+'select "y", *next'+NL+'*next'+NL,
                       '*scene'+NL+'select "x", *next'+NL):
            scripts={lang:self.script(source,lang) for lang in ('zh','ja','en')}
            with self.subTest(source=source):
                self.assertEqual(m.audit(self.program(),scripts)['unique_native_choice_target_candidates'],0)

    def test_report_requires_all_three_languages(self):
        with self.assertRaisesRegex(ValueError,'zh, ja and en'):
            m.audit(self.program(),{'zh':self.script('*scene'+NL)})

    def test_cli_creates_new_report_and_does_not_overwrite_inputs(self):
        import json
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)
            paths={}
            for lang in ('zh','ja','en'):
                path=root/(lang+'.txt')
                path.write_bytes(('*scene'+NL+('`English@' if lang=='en' else '文。')+NL).encode('gb18030' if lang=='zh' else 'utf-8-sig'))
                paths[lang]=path
            story=root/'story.json';story.write_text(json.dumps(self.program()),encoding='utf8')
            output=root/'report.json'
            args=['--story',str(story),'--zh',str(paths['zh']),'--ja',str(paths['ja']),'--en',str(paths['en']),'--output',str(output)]
            before={lang:path.read_bytes() for lang,path in paths.items()}
            self.assertEqual(m.main(args),0)
            self.assertFalse(json.loads(output.read_text(encoding='utf8'))['runtime_ready'])
            self.assertEqual({lang:path.read_bytes() for lang,path in paths.items()},before)
            with self.assertRaises(SystemExit):m.main(args)

    def test_report_contains_no_prose_or_menu_copy(self):
        text='*scene'+NL+'`PRIVATE_SENTENCE@'+NL+'select `PRIVATE_CAPTION`, *next'+NL+'*next'+NL
        rendered=str(m.audit(self.program(),{lang:self.script(text,lang) for lang in ('zh','ja','en')}))
        self.assertNotIn('PRIVATE_SENTENCE',rendered);self.assertNotIn('PRIVATE_CAPTION',rendered)
    def test_destination_rejects_overlap_and_existing_target(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);src=root/'source'/'input.txt';src.parent.mkdir();src.write_text('x')
            for output in (src,src.parent,root):
                with self.assertRaises(ValueError):m.safe_output(output,[src])
            fresh=root/'result';self.assertEqual(m.safe_output(fresh,[src]),fresh.resolve())
if __name__=='__main__':unittest.main()
