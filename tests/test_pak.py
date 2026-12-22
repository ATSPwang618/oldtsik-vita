import hashlib
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from vita_asset_pipeline.pak import write_pack


class PackTests(unittest.TestCase):
    def test_exact_wire_format_and_deterministic_bytes(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            data = root / 'data'
            data.mkdir()
            files = []
            for name, content in [('b.png', b'BC'), ('a.ogg', b'A')]:
                (data / name).write_bytes(content)
                files.append(dict(path=name, bytes=len(content), sha256=hashlib.sha256(content).hexdigest()))
            out = root / 'test.pak'
            write_pack(data, files, out)
            expected = (b'TSIPAK01\x02\x00\x00\x00\x2e\x00\x00\x00'
                        b'\x3e\x00\x00\x00\x00\x00\x00\x00\x01\x00\x00\x00\x00\x00\x00\x00\x05\x00a.ogg'
                        b'\x3f\x00\x00\x00\x00\x00\x00\x00\x02\x00\x00\x00\x00\x00\x00\x00\x05\x00b.pngABC')
            self.assertEqual(out.read_bytes(), expected)
            write_pack(data, list(reversed(files)), root / 'other.pak')
            self.assertEqual((root / 'other.pak').read_bytes(), expected)

    def test_rejects_unsafe_duplicate_and_changed_inputs_without_publishing(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            data = root / 'data'
            data.mkdir()
            out = root / 'test.pak'
            (data / 'a').write_bytes(b'a')
            row = dict(path='a', bytes=1, sha256=hashlib.sha256(b'a').hexdigest())
            for bad in ([{**row, 'path': '../a'}], [{**row, 'path': 'saves/slot'}],
                        [row, {**row, 'path': 'A'}], [{**row, 'bytes': 2}],
                        [{**row, 'sha256': '0'*64}]):
                with self.assertRaises((ValueError, OSError)):
                    write_pack(data, bad, out)
                self.assertFalse(out.exists())
            write_pack(data, [row], out)
            previous = out.read_bytes()
            with self.assertRaises(FileExistsError):
                write_pack(data, [row], out)
            self.assertEqual(out.read_bytes(), previous)

    def test_delivery_readback_checks_header_index_payload_and_trailing_data(self):
        from vita_asset_pipeline.pak import verify_pack
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            data = root / 'data'
            data.mkdir()
            (data / 'line').write_bytes(b'abc')
            rows = [dict(path='line', bytes=3, sha256=hashlib.sha256(b'abc').hexdigest())]
            out = root / 'test.pak'
            write_pack(data, rows, out)
            raw = out.read_bytes()
            self.assertEqual(verify_pack(out, rows), hashlib.sha256(raw).hexdigest())
            for invalid in (raw[1:], raw[:16] + b'X' + raw[17:], raw[:-1], raw[:-1] + b'X', raw + b'X'):
                out.write_bytes(invalid)
                with self.assertRaises(ValueError):
                    verify_pack(out, rows)
