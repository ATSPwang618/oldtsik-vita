"""Read-only preflight for the two project-supplied, hardware-decoded title movies.

This validates the supported INPUT contract; it is not a Vita decoder test.
Player data generation does not call this module or require FFprobe.
"""
import argparse
from fractions import Fraction
import hashlib
import json
import math
from pathlib import Path
import subprocess
from .vpk import TITLE_VIDEOS


def validate_probe(probe):
    try:
        streams = probe['streams']
        if len(streams) != 1:
            raise ValueError('Title movies must have exactly one silent video stream')
        stream = streams[0]
        expected = dict(codec_type='video', codec_name='h264', profile='Main', level=31,
                        width=960, height=540, pix_fmt='yuv420p', color_space='bt709', color_range='tv')
        if any(stream.get(key) != value for key, value in expected.items()):
            raise ValueError('Title input must be 960x540 H.264 Main level 3.1, yuv420p, limited BT.709')
        fps = float(Fraction(stream['avg_frame_rate']))
        if fps != 24.0 or Fraction(stream['r_frame_rate']) != 24:
            raise ValueError('Title movies must use constant 24 fps')
        size = int(probe['format']['size'])
        duration = float(probe['format']['duration'])
        if not 16 <= size <= 16 * 1024 * 1024 or not math.isfinite(duration) or not 0 < duration <= 60:
            raise ValueError('Title movie exceeds the bounded file/duration contract')
        return dict(**expected, fps=fps, bytes=size, duration=duration)
    except (KeyError, TypeError, AttributeError, ZeroDivisionError) as error:
        raise ValueError('Incomplete title movie metadata') from error


def inspect(directory):
    result = []
    for source, packaged in TITLE_VIDEOS.items():
        path = directory / source
        if not path.is_file() or not 16 <= path.stat().st_size <= 16 * 1024 * 1024:
            raise ValueError(f'Missing or oversized title movie: {path}')
        completed = subprocess.run(['ffprobe', '-v', 'error', '-show_streams', '-show_format',
                                    '-of', 'json', str(path)], check=True, capture_output=True, timeout=30)
        info = validate_probe(json.loads(completed.stdout))
        info.update(source=source, packaged=packaged, sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                    device_tested=False)
        result.append(info)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    args = parser.parse_args()
    print(json.dumps(inspect(args.directory), ensure_ascii=False, indent=2))


if __name__ == '__main__':
    main()
