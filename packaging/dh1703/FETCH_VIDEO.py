"""Use the pinned upstream FFmpeg archive, not a random binary or unpinned download."""
import sys
from pathlib import Path
src,dest,cache=map(Path,sys.argv[1:4])
sys.path.insert(0,str(src/'packaging'))
import fetch_tools as f
chosen=tuple(t for t in f.TOOLS if t.platform=='windows' and t.file=='ffmpeg.exe')
assert len(chosen)==1
assert chosen[0].sha256=='7b801cdd3a1a0bb54ae6f572187e68b4ed54f52086cfee133fab2180bfb429fa'
for line in f.fetch(dest,'windows',f._cached(cache,f._from_net),chosen,f.LICENSES):
    print(line,flush=True)
print('PINNED_FFMPEG_PASS',flush=True)
