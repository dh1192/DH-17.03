"""Prove the packaged program drew a video frame behind a green foreground widget."""
import subprocess, sys
from pathlib import Path
ff, png = map(Path, sys.argv[1:3])
w, h = 1920, 462
with png.open('rb') as f:
    header = f.read(24)
if len(header) != 24 or header[:8] != b'\x89PNG\r\n\x1a\n' or int.from_bytes(header[16:20], 'big') != w or int.from_bytes(header[20:24], 'big') != h:
    raise SystemExit(f'FAIL: unexpected PNG size: {png}')
raw = subprocess.run([str(ff), '-v', 'error', '-nostdin', '-i', str(png), '-frames:v', '1', '-c:v', 'rawvideo', '-threads', '1', '-pix_fmt', 'rgb24', '-f', 'rawvideo', 'pipe:1'], check=True, capture_output=True, timeout=30).stdout
assert len(raw) == w*h*3, f'invalid raw frame: {len(raw)}'
def pixel(x,y):
    start=(y*w+x)*3
    return tuple(raw[start:start+3])
for x,y in [(500,100),(960,230),(1800,400)]:
    r,g,b=pixel(x,y)
    assert r>150 and g<80 and b<80, f'missing red video background at {x},{y}: {r,g,b}'
r,g,b=pixel(40,40)
assert g>150 and r<80 and b<80, f'missing green foreground: {r,g,b}'
print(f'VIDEO_PIXEL_GATE_PASS {png}',flush=True)
