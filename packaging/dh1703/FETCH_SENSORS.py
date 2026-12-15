"""Reuse the pinned official fetchers from the verified Libre Panel source."""
import sys
from pathlib import Path

src, out = map(Path, sys.argv[1:3])
sys.path.insert(0, str(src / 'packaging' / 'windows'))
sys.path.insert(0, str(src / 'packaging'))
import fetch_lhm
import fetch_tools
for line in fetch_lhm.fetch(folder=out / 'lhm-libs', arch='x64'):
    print(line, flush=True)
# Only download the pinned official PawnIO installer, never unrelated tools or drivers.
# Downloading is not installation; user must explicitly choose that option later.
pawnio = tuple(t for t in fetch_tools.TOOLS if t.file == 'PawnIO_setup.exe')
if len(pawnio) != 1:
    raise RuntimeError('Expected exactly one pinned PawnIO installer')
for line in fetch_tools.fetch(folder=out / 'pawnio', platform='windows', tools=pawnio):
    print(line, flush=True)
print('PINNED_SENSOR_DEPENDENCIES_PASS', flush=True)
