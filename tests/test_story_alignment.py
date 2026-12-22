import unittest
from vita_asset_pipeline.story_alignment import align_choices, native_pages, source_pages, chinese_page_candidates
from vita_asset_pipeline.localization import parse_script


class AlignmentTests(unittest.TestCase):
    def script(self, text, lang='zh'):
        return parse_script(text.encode('gb18030' if lang == 'zh' else 'utf8'), lang)

    def program(self):
        return {'source_id':'fixture','ops':[{'op':op} for op in [
            {'kind':'label','name':'s1'},
            {'kind':'text','text':'第一行。\n第二行。'},
            {'kind':'clear_page'},
            {'kind':'text','text':'第三行。'},
            {'kind':'clear_page'},
            {'kind':'label','name':'f20'},
            {'kind':'choice','items':[{'target':7,'caption':'选项'}]},
            {'kind':'jump','target':8}, {'kind':'label','name':'f21'},
        ]]}

    def test_native_newline_and_chinese_pages_produce_exact_group_without_changing_pc(self):
        p=self.program()
        z=self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n')
        pages=native_pages(p)['s1']
        self.assertEqual(pages[0]['pcs'],[1])
        self.assertEqual(pages[0]['parts'],[2])
        candidates=chinese_page_candidates(pages,source_pages(z.sections['s1']))
        self.assertEqual([row['source_pages'] for row in candidates],[[0],[1]])
        self.assertTrue(all(row['method']=='exact-page-text' for row in candidates))
        self.assertTrue(all(row['reviewed'] is False for row in candidates))

    def test_repeated_or_reordered_pages_do_not_get_guessed_by_row_count(self):
        pages=native_pages(self.program())['s1']
        z=self.script('*s1\n别的文字。\\\n其他文字。\\\n')
        self.assertEqual(chinese_page_candidates(pages,source_pages(z.sections['s1'])),[])

    def test_chinese_page_can_span_two_native_pages_with_unique_full_text_anchor(self):
        p=self.program();p['ops'][1]['op']['text']='第一行。'
        z=self.script('*s1\n第一行。\n第三行。\\\n')
        candidates=chinese_page_candidates(native_pages(p)['s1'],source_pages(z.sections['s1']))
        self.assertEqual(candidates[0]['native_pages'],[0,1])
        self.assertEqual(candidates[0]['source_pages'],[0])

    def test_branch_owner_disambiguates_identical_ordered_targets_and_rejects_changed_target(self):
        text='*skip20\nselect "选项", *f21\n*other\nselect "别的", *f21\n*f21\n'
        scripts={l:self.script(text,l) for l in ('zh','ja','en')}
        rows=align_choices(self.program(),scripts)
        self.assertEqual(rows[0]['pc'],6)
        self.assertEqual(rows[0]['sources']['ja']['label'],'skip20')
        self.assertEqual(rows[0]['reviewed'],False)
        scripts['en']=self.script('*skip20\nselect "changed", *f22\n*f22\n','en')
        self.assertEqual(align_choices(self.program(),scripts),[])

    def test_review_pins_hashes_and_requires_complete_coverage_before_export(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import verify_review, export_catalogue
        p=self.program()
        scripts={l:self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n',l) for l in ('zh','ja','en')}
        review={'source_id':p['source_id'],'source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'dialogue':[{'pc':1,'reviewed':True,'before_sha256':hashlib.sha256(p['ops'][1]['op']['text'].encode()).hexdigest(),
                             'sources':{l:[2,3] for l in scripts}}],'choices':[]}
        # Japanese fixture prose is parsed; English deliberately missing backticks.
        with self.assertRaisesRegex(ValueError,'source row'):
            verify_review(p,scripts,review)
        scripts['en']=self.script('*s1\n`First.\n`Second.\\\n`Third.\\\n','en')
        review['source_hashes']={l:s.sha256 for l,s in scripts.items()}
        self.assertEqual(len(verify_review(p,scripts,review)),1)
        with self.assertRaisesRegex(ValueError,'incomplete'):
            export_catalogue(p,scripts,review,'en')
        review['source_hashes']['en']='changed'
        with self.assertRaisesRegex(ValueError,'inputs'):
            verify_review(p,scripts,review)

    def test_complete_review_exports_both_languages_but_never_changes_chinese_controls(self):
        import copy
        import hashlib
        import json
        from vita_asset_pipeline.story_alignment import export_catalogue
        p=self.program()
        text='*s1\n第一行。\n第二行。\\\n第三行。\\\n*skip20\nselect "选项", *f21\n*f21\n'
        # Distinct display texts with the exact same scene/branch structure.
        scripts={lang:self.script(text,lang) for lang in ('zh','ja')}
        scripts['en']=self.script('*s1\n`First.@\n`Second.\\\n`Third.\\\n*skip20\nselect `Classroom`, *f21\n*f21\n','en')
        review={'source_id':p['source_id'],'source_hashes':{l:s.sha256 for l,s in scripts.items()},'dialogue':[],'choices':[]}
        for pc,lines in [(1,[2,3]),(3,[4])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{lang:lines for lang in scripts}})
        branch=align_choices(p,scripts)[0];branch['reviewed']=True
        branch['before_sha256']=hashlib.sha256(json.dumps(p['ops'][6]['op'],sort_keys=True,ensure_ascii=False).encode()).hexdigest()
        review['choices'].append(branch)
        before=copy.deepcopy(p)
        english=export_catalogue(p,scripts,review,'en')
        japanese=export_catalogue(p,scripts,review,'ja')
        self.assertEqual(english['dialogue'][0]['text'],'First.\nSecond.')
        self.assertEqual(english['choices'][0]['target'],7)
        self.assertEqual(japanese['dialogue'][1]['text'],'第三行。')
        self.assertEqual(p,before)
        unreviewed=copy.deepcopy(review);unreviewed['dialogue'][0]['reviewed']=False
        with self.assertRaisesRegex(ValueError,'explicitly reviewed'):
            export_catalogue(p,scripts,unreviewed,'en')
        broken=copy.deepcopy(review);broken['choices'][0]['targets']=['other']
        with self.assertRaisesRegex(ValueError,'branch targets'):
            export_catalogue(p,scripts,broken,'en')

    def test_review_refuses_a_wrong_chinese_page_even_when_the_line_count_matches(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import verify_review
        p=self.program()
        scripts={lang:self.script('*s1\n无关的话。\n完全不同。\\\n',lang) for lang in ('zh','ja')}
        scripts['en']=self.script('*s1\n`First.\n`Second.\\\n','en')
        review={'source_id':p['source_id'],'source_hashes':{l:s.sha256 for l,s in scripts.items()},
            'dialogue':[{'pc':1,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][1]['op']['text'].encode()).hexdigest(),
                'sources':{l:[2,3] for l in scripts}}]}
        with self.assertRaisesRegex(ValueError,'Chinese text anchor'):
            verify_review(p,scripts,review)

    def test_cli_refuses_partial_review_without_writing_export_or_changing_inputs(self):
        import hashlib
        import json
        from pathlib import Path
        from tempfile import TemporaryDirectory
        from vita_asset_pipeline.story_alignment import main
        with TemporaryDirectory() as temporary:
            root=Path(temporary);p=self.program();story=root/'story.json'
            story.write_text(json.dumps(p,ensure_ascii=False),encoding='utf8')
            script='*s1\n第一行。\n第二行。\\\n第三行。\\\n'
            paths={};scripts={}
            for lang in ('zh','ja','en'):
                text=script if lang!='en' else '*s1\n`First.\n`Second.\\\n`Third.\\\n'
                path=root/(lang+'.txt');raw=text.encode('gb18030' if lang=='zh' else 'utf8')
                path.write_bytes(raw);paths[lang]=path;scripts[lang]=parse_script(raw,lang)
            reviewed={'source_id':p['source_id'],'source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'dialogue':[{'pc':1,'reviewed':True,
                    'before_sha256':hashlib.sha256(p['ops'][1]['op']['text'].encode()).hexdigest(),
                    'sources':{l:[2,3] for l in scripts}}],'choices':[]}
            review=root/'review.json';review.write_text(json.dumps(reviewed),encoding='utf8')
            before={file:file.read_bytes() for file in [story,review,*paths.values()]}
            args=['--story',str(story),'--review',str(review)]
            for lang,path in paths.items():args+=['--'+lang,str(path)]
            output=root/'language.json'
            with self.assertRaises(SystemExit):main([*args,'--export','en','--output',str(output)])
            self.assertFalse(output.exists())
            self.assertEqual(before,{file:file.read_bytes() for file in before})

    def test_split_foreign_line_covers_each_character_once_in_original_order(self):
        import copy, hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue, verify_review
        p=self.program()
        p['ops'][1]['op']['text']='第一行。\n{color=#ffffff}第二行。{/color}'
        scripts={l:self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n',l) for l in ('zh','ja')}
        scripts['en']=self.script('*s1\n`First.\n`Second.@ Third.\\\n','en')
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,lines,refs in [(1,[2,3],[2,{'line':3,'start':0,'end':8}]),
                              (3,[4],[{'line':3,'start':8,'end':15}])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{'zh':lines,'ja':lines,'en':refs}})
        self.assertEqual([x['text'] for x in reviewed_dialogue(p,scripts,review,'en')],
                         ['First.\n{color=#ffffff}Second.{/color}', 'Third.'])
        for start in (7,9,15,-1,True):
            broken=copy.deepcopy(review)
            broken['dialogue'][1]['sources']['en'][0]['start']=start
            with self.subTest(start=start),self.assertRaises(ValueError):verify_review(p,scripts,broken)
        review['dialogue'].pop()
        with self.assertRaises(ValueError):verify_review(p,scripts,review)

    def test_japanese_prose_attached_to_sprite_load_keeps_both_events(self):
        line='ld l,":a;image\\tachi\\test.jpg",%type_lshutter_fst'
        parsed=self.script('*s1\n'+line+'　教室で待っていた。\\\n'+line+' ;　注釈\n','ja')
        section=parsed.sections['s1']
        self.assertEqual([(x.line,x.body,x.terminator) for x in section.text],
                         [(2,'教室で待っていた。','\\')])
        self.assertEqual(section.events[:2],[('command','ld l,<str>,%type_lshutter_fst'),('text',)])
        self.assertNotIn('教室', str(section.events))

    def test_classroom_greetings_in_chinese_are_prose_not_commands(self):
        z=self.script('*s511\n　Bonjour ！\n　Merci ～！\n　Arc 小姐。你好。\n　hi，开始吧。\\\n　mov %1,3 ; 你好\n　Arc "不是正文"\n')
        self.assertEqual([x.body for x in z.sections['s511'].text],
                         ['Bonjour ！','Merci ～！','Arc 小姐。你好。','hi，开始吧。'])

    def test_follow_up_prompt_uses_verified_wrapper_not_replay_question(self):
        import hashlib, copy
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        p['ops'][0]['op']['name']='f20'
        p['ops'][1]['op']['text']='听课吗？'
        del p['ops'][3:6]
        p['ops'][3]['op']['items'][0]['target']=4
        p['ops'][4]['op']['target']=5
        text='*f20\n要跳过吗？\\\nselgosub "是", *skip20, "否", *s20\n*skip20\n听课吗？\\\nselect "选项", *f21\n*f21\n*s20\n'
        text=text.replace(', "否"',',\n "否"')
        scripts={l:self.script(text,l) for l in ('zh','ja')}
        scripts['en']=self.script(text.replace('要跳过吗？','`Skip?').replace('听课吗？','`Lesson?'),'en')
        row={'pc':1,'reviewed':True,'sources':{l:[6] for l in scripts},
             'before_sha256':hashlib.sha256('听课吗？'.encode()).hexdigest()}
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['f20'],'dialogue':[row]}
        self.assertEqual(reviewed_dialogue(p,scripts,review,'en'),[{'pc':1,'text':'Lesson?'}])
        for bad in (text.replace(' *skip20,',' *s20,'),text.replace('*f21\n*f21','*s20\n*f21'),
                    text.replace('听课吗？','不同问题？')):
            broken=copy.deepcopy(scripts)
            broken['zh']=self.script(bad)
            review['source_hashes']['zh']=broken['zh'].sha256
            with self.assertRaises(ValueError):reviewed_dialogue(p,broken,review,'en')

    def test_conflicting_edition_advice_requires_exact_original_and_full_coverage(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        scripts={l:self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n',l) for l in ('zh','ja')}
        scripts['en']=self.script('*s1\n`First.\n`Second.\\\n`Different route.\n`Extra.\\\n','en')
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,lines in [(1,[2,3]),(3,[4])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{'zh':lines,'ja':lines,'en':lines if pc==1 else [4,5]}})
        correction={'reason':'edition-specific ending rules','translation':'Third.',
                    'sha256':hashlib.sha256(b'Different route.Extra.').hexdigest()}
        review['dialogue'][1]['en_revision']=correction
        self.assertEqual(reviewed_dialogue(p,scripts,review,'en')[-1]['text'],'Third.')
        for key,bad in [('reason',''),('sha256','bad'),('translation','{w}Changed')]:
            original=correction[key];correction[key]=bad
            with self.subTest(key=key),self.assertRaises(ValueError):reviewed_dialogue(p,scripts,review,'en')
            correction[key]=original
        review['complete_scenes']=[]
        with self.assertRaises(ValueError):reviewed_dialogue(p,scripts,review,'en')

    def test_displaced_chinese_quote_is_pinned_to_the_exact_native_continuation(self):
        import copy
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        p['ops'][1]['op']['text']='开始。\n「你好。'
        p['ops'][3]['op']['text']='再见。」'
        scripts={'zh':self.script('*s1\n再见。」\n开始。\n「你好。\\\n'),
                 'ja':self.script('*s1\n開始。\n「今日は。\\\nさようなら。」\\\n','ja'),
                 'en':self.script('*s1\n`Start.\n`"Hello.\\\n`Bye."\\\n','en')}
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,zh,other in [(1,[3,4],[2,3]),(3,[2],[4])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{'zh':zh,'ja':other,'en':other}})
        def render(mapping):return [v['text'] for v in reviewed_dialogue(p,scripts,mapping,'en')]
        with self.assertRaises(ValueError):render(review)
        move={'line':2,'after':4,'sha256':hashlib.sha256('再见。」'.encode()).hexdigest()}
        review['dialogue'][1]['zh_displaced_quote']=move
        self.assertEqual(render(review),['Start.\n"Hello.','Bye."'])
        for change in ({'line':3},{'after':3},{'sha256':'bad'},{'line':True}):
            bad=copy.deepcopy(review);bad['dialogue'][1]['zh_displaced_quote'].update(change)
            with self.subTest(change=change),self.assertRaises(ValueError):render(bad)
        for lang in ('zh','ja','en'):
            bad=copy.deepcopy(review);bad['dialogue'][1]['sources'][lang]=[3]
            with self.subTest(lang=lang),self.assertRaises(ValueError):render(bad)
        review['complete_scenes']=[]
        with self.assertRaises(ValueError):render(review)


    def test_quote_tail_edits_retain_source_and_require_matching_native_dialogue(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        p['ops'][1]['op']['text']='「开头。'
        p['ops'][3]['op']['text']='「一句。」「啊！」'
        scripts={l:self.script('*s1\n「开头。\\\n「一句。」「啊！」\\\n',l) for l in ('zh','ja')}
        scripts['en']=self.script('*s1\n`"Start."\\\n`"Line."\\\n','en')
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,line,tail in [(1,2,''),(3,3,'" "Oh!"')]:
            body=scripts['en'].sections['s1'].text[line-2].body
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{l:[line] for l in scripts},'en_revision':{'reason':'quote mismatch',
                'sha256':hashlib.sha256(body.encode()).hexdigest(),'quote_tail':tail}})
        def render():return [v['text'] for v in reviewed_dialogue(p,scripts,review,'en')]
        self.assertEqual(render(),['"Start.','"Line." "Oh!"'])
        for change in ({'quote_tail':''},{'quote_tail':'" "{w}"'},{'translation':'conflict'},{'sha256':'bad'}):
            saved=review['dialogue'][1]['en_revision']
            review['dialogue'][1]['en_revision']={**saved,**change}
            with self.subTest(change=change),self.assertRaises(ValueError):render()
            review['dialogue'][1]['en_revision']=saved


    def test_japanese_speech_can_follow_the_sprite_effect_without_whitespace(self):
        cmd='ld c,":a;image\\tachi\\test.jpg",%type_lshutter_fst'
        z=self.script('*s1\n'+cmd+'「失礼します」\\\n'+cmd+';「注釈」\n'+cmd+'\n','ja')
        self.assertEqual([(x.line,x.body,x.terminator) for x in z.sections['s1'].text],
                         [(2,'「失礼します」','\\')])
        self.assertEqual(z.sections['s1'].events[0],('command','ld c,<str>,%type_lshutter_fst'))

    def test_japanese_missing_cue_requires_a_reviewed_translation(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        scripts={'zh':self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n'),
                 'ja':self.script('*s1\n一行目。\n二行目。\\\n','ja'),
                 'en':self.script('*s1\n`First.\n`Second.\\\n`Third.\\\n','en')}
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,lines in [(1,[2,3]),(3,[4])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{'zh':lines,'ja':lines if pc==1 else [],'en':lines}})
        row=review['dialogue'][1]
        with self.assertRaises(ValueError):reviewed_dialogue(p,scripts,review,'ja')
        row['ja_omission']={'reason':'missing standalone cue','translation':'三行目。'}
        self.assertEqual(reviewed_dialogue(p,scripts,review,'ja')[-1]['text'],'三行目。')
        row['sources']['ja']=[3]
        with self.assertRaises(ValueError):reviewed_dialogue(p,scripts,review,'ja')

    def test_source_only_epilogue_requires_exact_return_and_whole_trilingual_pages(self):
        import copy, hashlib, json
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        p['ops'].insert(5,{'op':{'kind':'return'}})
        scripts={l:self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n附录。\\\n',l) for l in ('zh','ja')}
        scripts['en']=self.script('*s1\n`First.\n`Second.\\\n`Third.\\\n`Extra.\\\n','en')
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,lines in [(1,[2,3]),(3,[4])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{l:lines for l in scripts}})
        def render():return reviewed_dialogue(p,scripts,review,'en')
        with self.assertRaisesRegex(ValueError,'Unconsumed'):render()
        tail={'after_pc':3,'return_pc':5,'reviewed':True,'reason':'Earlier native return',
              'native_sha256':hashlib.sha256(json.dumps(p['ops'][3:6],sort_keys=True,ensure_ascii=False).encode()).hexdigest(),
              'pages':[{l:[5] for l in scripts}]}
        review['source_only_tails']={'s1':tail}
        self.assertEqual([x['text'] for x in render()],['First.\nSecond.','Third.'])
        for field,bad in [('return_pc',4),('after_pc',1),('native_sha256','bad'),('reason',''),
                          ('reviewed',False),('pages',[]),('pages',[{'zh':[5],'ja':[5]}]),
                          ('pages',[{'zh':[5],'ja':[5],'en':[4,5]}])]:
            original=copy.deepcopy(tail[field]);tail[field]=bad
            with self.subTest(field=field), self.assertRaises(ValueError):render()
            tail[field]=original
        review['dialogue'][1]['sources']['en']=[4,5]
        with self.assertRaises(ValueError):render()

    def test_repeat_sound_needs_matching_chinese_cues_and_reviewed_source_spans(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        p['ops'][1]['op']['text']='鸣。\n鸣。\n鸣。\n\n第二行。'
        scripts={l:self.script('*s1\n鸣。\n鸣。\n鸣。\n第二行。\\\n第三行。\\\n',l) for l in ('zh','ja')}
        scripts['en']=self.script('*s1\n`Chirp.\n`Chirp.\n`Second.\\\n`Third.\\\n','en')
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,lines,english in [(1,[2,3,4,5],[2,3,4]),(3,[6],[5])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{'zh':lines,'ja':lines,'en':english}})
        row=review['dialogue'][0]
        with self.assertRaises(ValueError):reviewed_dialogue(p,scripts,review,'en')
        row['en_repeat_at']=2
        self.assertEqual(reviewed_dialogue(p,scripts,review,'en')[0]['text'],
                         'Chirp.\nChirp.\nChirp.\n\nSecond.')
        for bad in (True,0,1,3,4,-1):
            row['en_repeat_at']=bad
            with self.subTest(bad=bad),self.assertRaises(ValueError):reviewed_dialogue(p,scripts,review,'en')
        row['en_repeat_at']=2
        scripts['en']=self.script('*s1\n`Other.\n`Chirp.\n`Second.\\\n`Third.\\\n','en')
        review['source_hashes']['en']=scripts['en'].sha256
        with self.assertRaises(ValueError):reviewed_dialogue(p,scripts,review,'en')

    def test_ons_wait_suffix_must_match_review_and_the_native_duration(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        p['ops'][3]['op']['text']='{vspace=252}第三行。{w=2.0}'
        scripts={l:self.script('*s1\n第一行。\n第二行。\\\n第三行。!w2000\\\n',l) for l in ('zh','ja')}
        scripts['en']=self.script('*s1\n`First.\n`Second.\\\n`Third.\\\n','en')
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,lines in [(1,[2,3]),(3,[4])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{l:lines for l in scripts}})
        row=review['dialogue'][1]
        def render(lang='ja'):return reviewed_dialogue(p,scripts,review,lang)[1]['text']
        with self.assertRaises(ValueError):render()
        row['source_waits_ms']={'zh':[2000],'ja':[2000]}
        self.assertEqual(render(),'{vspace=252}第三行。{w=2.0}')
        self.assertEqual(render('en'),'{vspace=252}Third.{w=2.0}')
        for bad in ([],{'zh':[2000]}, {'zh':[2000],'ja':[1000]}, {'zh':[2000],'ja':[True]}):
            row['source_waits_ms']=bad
            with self.subTest(bad=bad),self.assertRaises(ValueError):render()
        row['source_waits_ms']={'zh':[2000],'ja':[2000]}
        p['ops'][3]['op']['text']='第三行。{w=1.0}'
        row['before_sha256']=hashlib.sha256(p['ops'][3]['op']['text'].encode()).hexdigest()
        with self.assertRaises(ValueError):render()

    def test_grouped_prose_cannot_move_dialogue_color_or_drop_any_fragment(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        p['ops'][1]['op']['text']='第一行。\n\n{color=#ffffff}第二行。{/color}'
        scripts={l:self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n',l) for l in ('zh','ja')}
        scripts['en']=self.script('*s1\n`First.\n`Still first.\n`Second.\\\n`Third.\\\n','en')
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,lines,english in [(1,[2,3],[2,3,4]),(3,[4],[5])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{'zh':lines,'ja':lines,'en':english}})
        row=review['dialogue'][0]
        row['en_span_counts']=[2,1]
        self.assertEqual(reviewed_dialogue(p,scripts,review,'en')[0]['text'],
                         'First. Still first.\n\n{color=#ffffff}Second.{/color}')
        for bad in ([2,0],[1,1],[True,2],[3],[-1,4],{},None):
            row['en_span_counts']=bad
            with self.subTest(bad=bad),self.assertRaises(ValueError):reviewed_dialogue(p,scripts,review,'en')

    def test_wait_duration_alone_does_not_allow_a_shifted_pause(self):
        from vita_asset_pipeline.story_alignment import _consume_waits
        original='　甲{w=1.0}\n\n{color=#ffffff}乙{w=0.5}{/color}'
        row={'source_waits_ms':{'ja':[1000,500]}}
        parts={'ja':['あ!w1000','い!w500']}
        _consume_waits(original,row,parts)
        self.assertEqual(parts['ja'],['あ','い'])
        with self.assertRaises(ValueError):
            _consume_waits('甲{w=1.0}乙丙{w=0.5}',row,{'ja':['あ','い!w1000','う!w500']})
        with self.assertRaises(ValueError):
            _consume_waits('甲{w=1.0}乙',{'source_waits_ms':{'ja':[1000]}},
                           {'ja':['あ','い!w1000']})

    def test_japanese_only_pause_at_clear_page_never_changes_native_timing(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        scripts={'zh':self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n'),
                 'ja':self.script('*s1\n一行目。\n二行目。\\\n三行目。!w2000\\\n','ja'),
                 'en':self.script('*s1\n`First.\n`Second.\\\n`Third.\\\n','en')}
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,lines in [(1,[2,3]),(3,[4])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{l:lines for l in scripts}})
        row=review['dialogue'][1]
        def render():return reviewed_dialogue(p,scripts,review,'ja')[-1]['text']
        with self.assertRaises(ValueError):render()
        row['ja_page_pause']={'ms':2000,'line':4,'reason':'Only Japanese pauses before clearing.'}
        self.assertEqual(render(),'三行目。')
        for field,wrong in [('ms',1000),('ms',2000.0),('line',3),('reason','')]:
            valid=row['ja_page_pause'][field];row['ja_page_pause'][field]=wrong
            with self.subTest(field=field),self.assertRaises(ValueError):render()
            row['ja_page_pause'][field]=valid
        p['ops'][4]['op']={'kind':'wait','seconds':{'kind':'literal','value':2.0}}
        with self.assertRaises(ValueError):render()
        p['ops'][4]['op']={'kind':'clear_page'}
        scripts['ja']=self.script('*s1\n一行目。\n二行目。\\\n三行目。!w2000\n','ja')
        review['source_hashes']['ja']=scripts['ja'].sha256
        with self.assertRaises(ValueError):render()


    def test_native_echo_can_only_reuse_a_matching_adjacent_block(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        p['ops'][1]['op']['text']='甲。'
        p['ops'][3]['op']['text']='甲'
        scripts={'zh':self.script('*s1\n甲。\\\n甲\\\n'),
                 'ja':self.script('*s1\nあ。\\\n','ja'),
                 'en':self.script('*s1\n`One.\\\n','en')}
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc in [1,3]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{l:[2] if pc==1 else [3] if l=='zh' else [] for l in scripts}})
        row=review['dialogue'][1]
        def render():return [item['text'] for item in reviewed_dialogue(p,scripts,review,'en')]
        with self.assertRaises(ValueError):render()
        row['native_echo']=[1]
        self.assertEqual(render(),['One.','One.'])
        for invalid in [[True],[2],[3],[1,1],[]]:
            row['native_echo']=invalid
            with self.subTest(invalid=invalid),self.assertRaises(ValueError):render()
        row['native_echo']=[1]
        row['sources']['ja']=[2]
        with self.assertRaises(ValueError):render()
        row['sources']['ja']=[]
        p['ops'][3]['op']['text']='乙'
        row['before_sha256']=hashlib.sha256('乙'.encode()).hexdigest()
        with self.assertRaisesRegex(ValueError,'echo'):render()

    def test_missing_intro_requires_an_extra_native_span_before_the_japanese_line(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        scripts={'zh':self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n'),
                 'ja':self.script('*s1\n二行目。\\\n三行目。\\\n','ja'),
                 'en':self.script('*s1\n`First.\n`Second.\\\n`Third.\\\n','en')}
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,lines,ja in [(1,[2,3],[2]),(3,[4],[3])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{'zh':lines,'ja':ja,'en':lines}})
        first,last=review['dialogue']
        first['ja_intro']={'reason':'Missing first cue.','translation':'一行目。'}
        def render():return reviewed_dialogue(p,scripts,review,'ja')[0]['text']
        self.assertEqual(render(),'一行目。\n二行目。')
        last['ja_intro']=first['ja_intro']
        with self.assertRaises(ValueError):render()
        del last['ja_intro']
        first['ja_intro']['translation']='{w}一行目。'
        with self.assertRaises(ValueError):render()


    def test_source_wait_can_bind_only_to_immediately_following_literal_wait(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        p['ops'][4]['op']={'kind':'wait','seconds':{'kind':'literal','value':1.0}}
        scripts={'zh':self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n'),
                 'ja':self.script('*s1\n一行目。\n二行目。\\\n三行目。!w1000\\\n','ja'),
                 'en':self.script('*s1\n`First.\n`Second.\\\n`Third.\\\n','en')}
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,lines in [(1,[2,3]),(3,[4])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{l:lines for l in scripts}})
        row=review['dialogue'][1]
        row.update(source_waits_ms={'ja':[1000]},native_wait_pc=4)
        def render():return reviewed_dialogue(p,scripts,review,'ja')[-1]['text']
        self.assertEqual(render(),'三行目。')
        row['native_wait_pc']=5
        with self.assertRaises(ValueError):render()
        row['native_wait_pc']=4
        for bad in [{'kind':'clear_page'}, {'kind':'wait','seconds':None},
                    {'kind':'wait','seconds':{'kind':'literal','value':2}},
                    {'kind':'wait','seconds':{'kind':'literal','value':True}}]:
            p['ops'][4]['op']=bad
            with self.subTest(bad=bad), self.assertRaises(ValueError):render()

    def test_diary_dates_and_latin_names_do_not_swallow_commands(self):
        for lang in ('zh','ja'):
            text='*s419\n　○月×日。\n　Shiki ，昨晚见过他。\n　akiha 想要回去。\\\n　mov %1,3 ; 中文\n　Shiki "名字"\n　Ok，冷静下来。\n'
            prose=self.script(text,lang).sections['s419'].text
            self.assertEqual([x.line for x in prose],[2,3,4,7] if lang=='zh' else [2])
            self.assertEqual(prose[0].body,'○月×日。')
            if lang=='zh':self.assertEqual(prose[2].terminator,'\\')

    def test_indented_shiki_question_is_dialogue_not_a_script_command(self):
        script=self.script('*s282\n　Shiki ？\n　Shiki %1,2\nShiki ？\n　Shiki ？;注释\n')
        self.assertEqual([(t.line,t.body) for t in script.sections['s282'].text],[(2,'Shiki ？')])

    def test_indented_year_is_prose_not_a_numbered_command(self):
        source='*s283\n　1976年。\n　1976年。;注释\n1976年。\n　1976,0\n'
        self.assertEqual([v.body for v in self.script(source).sections['s283'].text],['1976年。'])

    def test_display_cannot_strip_unverified_source_page_markers(self):
        from vita_asset_pipeline.story_alignment import _display
        for value in ('A\\B','A\\','\\B'):
            with self.assertRaises(ValueError):_display(value,'en',{})
        for value in ('A\\B','A\\\\','\\'):
            with self.assertRaises(ValueError):_display(value,'en',{'en_page_boundary':True})

    def test_inline_english_break_requires_split_references_and_native_page_end(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        scripts={l:self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n',l) for l in ('zh','ja')}
        scripts['en']=self.script('*s1\n`First.\n`Two\\Three\\\n','en')
        review={'source_id':p['source_id'],'source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,refs in [(1,[2,3]),(3,[4])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{'zh':refs,'ja':refs,'en':[2,{'line':3,'start':0,'end':4}] if pc==1
                           else [{'line':3,'start':4,'end':9}]}})
        row,other=review['dialogue']
        def render():return reviewed_dialogue(p,scripts,review,'en')
        with self.assertRaises(ValueError):render()
        row['en_page_boundary']=True
        self.assertEqual([d['text'] for d in render()],['First.\nTwo','Three'])
        other['en_page_boundary']=True
        with self.assertRaisesRegex(ValueError,'page boundary'):render()
        del other['en_page_boundary']
        p['ops'][2]['op']={'kind':'return'}
        with self.assertRaisesRegex(ValueError,'page boundary'):render()


    def test_native_wait_only_text_owns_the_pause_not_the_preceding_translation(self):
        from vita_asset_pipeline.story_alignment import _consume_waits
        row={'pc':1,'native_wait_pc':2,'source_waits_ms':{'ja':[2000]}}
        def run(text):
            parts={'ja':['終了。!w2000']}
            _consume_waits('结束。',row,parts,[{}, {}, {'op':{'kind':'text','text':text}}])
            return parts
        self.assertEqual(run('{w=2.0}'),{'ja':['終了。']})
        for wrong in ['{w=1.5}','{w=2.0}别的文字','{w=2}{w=2}','{w}',None]:
            with self.subTest(wrong=wrong),self.assertRaises(ValueError):run(wrong)

    def test_foreign_break_inside_single_native_cue_needs_both_adjacent_fragments(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        scripts={l:self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n',l) for l in ('zh','ja')}
        scripts['en']=self.script('*s1\n`First.\n`Second.\\\n`Thank you.\\ Again.@\n','en')
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,refs in [(1,[2,3]),(3,[4])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{'zh':refs,'ja':refs,'en':refs}})
        row=review['dialogue'][1]
        row['sources']['en']=[{'line':4,'start':0,'end':11},{'line':4,'start':11,'end':18}]
        def render():return reviewed_dialogue(p,scripts,review,'en')[-1]['text']
        with self.assertRaises(ValueError):render()
        row['en_join_break']=True
        self.assertEqual(render(),'Thank you. Again.')
        for wrong in [False,1,'yes']:
            row['en_join_break']=wrong
            with self.subTest(wrong=wrong),self.assertRaises(ValueError):render()
        row['en_join_break']=True
        p['ops'][4]['op']={'kind':'return'}
        with self.assertRaises(ValueError):render()
        # A mid-page merge must also pin the very next text cue.
        p['ops'][4]['op']={'kind':'text','text':'下一句。'}
        with self.assertRaises(ValueError):render()
        from vita_asset_pipeline.story_alignment import _join_english_break
        index={4:('s1', scripts['en'].sections['s1'].text[-1])}
        def joined():
            parts={'en':['Thank you.\\',' Again.']}
            _join_english_break(row,parts,index,p['ops'],True)
            return parts['en']
        row['en_join_break']={'next_pc':4,'next_sha256':hashlib.sha256('下一句。'.encode()).hexdigest()}
        self.assertEqual(joined(),['Thank you. Again.'])
        row['en_join_break']['next_pc']=3
        with self.assertRaises(ValueError):joined()
        row['en_join_break']['next_pc']=4
        p['ops'][4]['op']['text']='另一句。'
        with self.assertRaises(ValueError):joined()
        row['en_join_break']=True
        p['ops'][4]['op']={'kind':'clear_page'}
        row['sources']['en']=[4]
        with self.assertRaises(ValueError):render()


    def test_native_notes_are_explicit_and_never_take_a_story_line(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        p['ops'][1]['op']['text']='{color=#ffffff}（说明）{/color}\n\n正文。'
        p['ops'][3]['op']['text']='（附注）'
        scripts={'zh':self.script('*s1\n正文。\\\n'), 'ja':self.script('*s1\n本文。\\\n','ja'),
                 'en':self.script('*s1\n`Prose.\\\n','en')}
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,lines in [(1,[2]),(3,[])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{l:lines for l in scripts},
                'native_note':{'at':0,'zh_source':False,'ja':'（注）','en':'(Note)'}})
        def render(lang):return [item['text'] for item in reviewed_dialogue(p,scripts,review,lang)]
        self.assertEqual(render('en'),['{color=#ffffff}(Note){/color}\n\nProse.','(Note)'])
        self.assertEqual(render('ja')[1],'（注）')
        row=review['dialogue'][0];note=row['native_note']
        for bad in ({'at':1},{'at':False},{'ja':'{w}'},{'zh_source':True},{'en':''}):
            row['native_note']={**note,**bad}
            with self.subTest(bad=bad),self.assertRaises(ValueError):render('en')
        row['native_note']=note
        review['complete_scenes']=[]
        with self.assertRaises(ValueError):render('en')


    def test_source_tab_is_spacing_not_a_runtime_control_character(self):
        from vita_asset_pipeline.story_alignment import _display
        self.assertEqual(_display('そう。\t確かに','ja',{}),'そう。　確かに')
        self.assertEqual(_display('Yes.\tIndeed.','en',{}),'Yes. Indeed.')

    def test_keep_blank_lines_and_wait_boundaries_inside_a_native_instruction(self):
        from vita_asset_pipeline.story_alignment import _restore_layout
        original='　第一行。{w=1.0}\n\n{color=#ffffff}第二行。{w=2.0}{/color}'
        self.assertEqual(_restore_layout(original,['First.', 'Second.'],10),
                         '　First.{w=1.0}\n\n{color=#ffffff}Second.{w=2.0}{/color}')
        self.assertEqual(_restore_layout('　甲\n\n乙',['A','B'],11),'　A\n\nB')
        self.assertEqual(_restore_layout('　甲{w=0.5}乙',['A','B'],12),'　A{w=0.5}B')
        for parts in (['AB'],['A','B','C']):
            with self.subTest(parts=parts),self.assertRaisesRegex(ValueError,'PC 13'):
                _restore_layout('甲{w=0.5}乙',parts,13)
        with self.assertRaisesRegex(ValueError,'PC 14'):
            _restore_layout(original,['AB'],14)

    def test_control_only_wait_has_no_source_prose_and_cannot_mask_prose(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        p['ops'][1]['op']['text']='{w=2.0}'
        scripts={l:self.script('*s1\n第三行。\\\n',l) for l in ('zh','ja')}
        scripts['en']=self.script('*s1\n`Third.\\\n','en')
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,refs in [(1,[]),(3,[2])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{l:refs for l in scripts}})
        self.assertEqual([x['text'] for x in reviewed_dialogue(p,scripts,review,'en')],
                         ['{w=2.0}','Third.'])
        review['dialogue'][1]['sources']['en']=[]
        with self.assertRaises(ValueError):reviewed_dialogue(p,scripts,review,'en')

    def test_corrected_chinese_caption_must_match_source_in_addition_to_target(self):
        from vita_asset_pipeline.story_alignment import align_choices
        text='*skip20\nselect "完全相反", *f21\n*f21\n'
        self.assertEqual(align_choices(self.program(),{l:self.script(text,l) for l in ('zh','ja','en')}),[])

    def test_leading_box_dash_dialogue_is_not_mistaken_for_an_ons_command(self):
        t=self.script('*s1\n ────待って。\\\n','ja').sections['s1'].text
        self.assertEqual([(x.line,x.body,x.terminator) for x in t],[(2,'────待って。','\\')])

    def test_reviewed_edition_difference_is_bound_to_both_chinese_texts(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import verify_review
        p=self.program()
        scripts={l:self.script('*s1\n修订文字。\\\n',l) for l in ('zh','ja')}
        scripts['en']=self.script('*s1\n`Revised.\\\n','en')
        row={'pc':3,'reviewed':True,'sources':{l:[2] for l in scripts},
             'before_sha256':hashlib.sha256('第三行。'.encode()).hexdigest(),
             'zh_variant':{'reason':'reviewed wording change','sha256':hashlib.sha256('修订文字。'.encode()).hexdigest()}}
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},'dialogue':[row]}
        self.assertEqual(verify_review(p,scripts,review),[row])
        row['zh_variant']['sha256']='bad'
        with self.assertRaisesRegex(ValueError,'Chinese text anchor'):verify_review(p,scripts,review)

    def test_edition_omission_needs_explicit_translation_and_cannot_hide_source_text(self):
        import hashlib
        from vita_asset_pipeline.story_alignment import reviewed_dialogue
        p=self.program()
        scripts={l:self.script('*s1\n第一行。\n第二行。\\\n第三行。\\\n',l) for l in ('zh','ja')}
        scripts['en']=self.script('*s1\n`First.\n`Second.\\\n','en')
        review={'source_id':'fixture','source_hashes':{l:s.sha256 for l,s in scripts.items()},
                'complete_scenes':['s1'],'dialogue':[]}
        for pc,lines in [(1,[2,3]),(3,[4])]:
            review['dialogue'].append({'pc':pc,'reviewed':True,
                'before_sha256':hashlib.sha256(p['ops'][pc]['op']['text'].encode()).hexdigest(),
                'sources':{'zh':lines,'ja':lines,'en':lines if pc==1 else []}})
        with self.assertRaises(ValueError):reviewed_dialogue(p,scripts,review,'en')
        row=review['dialogue'][1]
        row['en_omission']={'reason':'no separate line in this edition','translation':'Third.'}
        self.assertEqual(reviewed_dialogue(p,scripts,review,'en')[1]['text'],'Third.')
        row['en_omission']['translation']='{w}Third.'
        with self.assertRaises(ValueError):reviewed_dialogue(p,scripts,review,'en')
        row['en_omission']['translation']='Third.'
        review['dialogue'][0]['sources']['en']=[2]
        with self.assertRaisesRegex(ValueError,'Unconsumed'):reviewed_dialogue(p,scripts,review,'en')

    def test_mixed_latin_chinese_continuation_is_not_an_ons_command(self):
        script=self.script('*s1\nOh，Hello。但这不是命令」\\\nmov %1,3 ; 中文注释\ncaption "中文"\n')
        rows=script.sections['s1'].text
        self.assertEqual([(x.line,x.body) for x in rows],[(2,'Oh，Hello。但这不是命令」')])

if __name__ == '__main__': unittest.main()
