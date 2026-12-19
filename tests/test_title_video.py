import copy
import unittest
from vita_asset_pipeline.title_video import validate_probe


class TitleVideoTests(unittest.TestCase):
    def probe(self):
        return {'streams': [dict(codec_type='video', codec_name='h264', profile='Main',
                                  level=31, width=960, height=540, pix_fmt='yuv420p',
                                  avg_frame_rate='24/1', r_frame_rate='24/1',
                                  color_space='bt709', color_range='tv')],
                'format': dict(size='974551', duration='15.041667')}

    def test_known_silent_native_clip(self):
        result = validate_probe(self.probe())
        self.assertEqual(result['width'], 960)
        self.assertEqual(result['fps'], 24.0)
        self.assertEqual(result['bytes'], 974551)

    def test_rejects_formats_not_covered_by_native_renderer(self):
        for key, value in [('codec_name', 'hevc'), ('profile', 'High'), ('level', 51),
                           ('width', 1920), ('height', 544), ('pix_fmt', 'yuv420p10le'),
                           ('avg_frame_rate', '60/1'), ('r_frame_rate', '30/1'),
                           ('avg_frame_rate', '0/0'), ('color_space', 'bt601'),
                           ('color_range', 'pc')]:
            with self.subTest(key=key, value=value):
                p = self.probe()
                p['streams'][0][key] = value
                with self.assertRaises(ValueError):
                    validate_probe(p)

    def test_rejects_audio_extra_streams_missing_metadata_and_unbounded_files(self):
        for addition in [dict(codec_type='audio'), dict(codec_type='subtitle'), self.probe()['streams'][0]]:
            p = self.probe()
            p['streams'].append(copy.deepcopy(addition))
            with self.assertRaises(ValueError):
                validate_probe(p)
        for key, value in [('size', str(16*1024*1024+1)), ('size', '0'),
                           ('duration', 'NaN'), ('duration', 'Infinity'),
                           ('duration', '-1'), ('duration', '61')]:
            p = self.probe()
            p['format'][key] = value
            with self.assertRaises(ValueError):
                validate_probe(p)
        for data in [{}, {'streams': []}, {'streams': [{}]}, {'streams': [None]}]:
            with self.assertRaises(ValueError):
                validate_probe(data)
