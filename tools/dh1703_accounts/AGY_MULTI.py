"""DH 17.03: isolated Windows-user Antigravity quota relay. No OAuth tokens read."""
from __future__ import annotations
import argparse
import csv
import getpass
import hashlib
import hmac
import http.client
import http.server
import json
import math
import os
import re
import secrets
import subprocess
import sys
import tempfile
import time
from datetime import datetime
from pathlib import Path

PORT = 17653
MAX_SLOTS = 5
EVERY = 180
TTL = 300
MAX_BODY = 16384
ID = re.compile(r"[A-Za-z0-9_-]{1,32}\Z")
KEY = re.compile(r"[0-9a-f]{32}\Z")
SID = re.compile(r"S-1-\d+(?:-\d+){1,16}\Z", re.I)
NONCE = re.compile(r"[0-9a-f]{32}\Z")
WINDOWS = {"gemini-5h": ("gemini.five_hour", "5h"), "gemini-weekly": ("gemini.week", "weekly"),
           "3p-5h": ("third_party.five_hour", "5h"), "3p-weekly": ("third_party.week", "weekly"),
           "claude-5h": ("claude.five_hour", "5h"), "claude-weekly": ("claude.week", "weekly")}
FIELDS = {v[0] for v in WINDOWS.values()}
ERRORS = {"signed_out", "missing", "old", "auth_mode", "transport", "schema", "no_limits"}

class Problem(Exception): pass

def base() -> Path:
    return Path(os.environ["LOCALAPPDATA"]) / "DH1703" / "AGYMulti"

def load(p: Path, default=None):
    try:
        with p.open('rb') as f:
            b = f.read(65537)
        if len(b) > 65536: raise Problem("File too large")
        return json.loads(b)
    except FileNotFoundError:
        return default
    except (OSError, ValueError, UnicodeError):
        raise Problem("Invalid local relay state; inspect or restore it manually") from None

def atomic(p: Path, data):
    p.parent.mkdir(parents=True, exist_ok=True)
    b = json.dumps(data, ensure_ascii=True, separators=(',', ':'), allow_nan=False).encode('ascii')
    fd, name = tempfile.mkstemp(prefix='.dh-', suffix='.tmp', dir=p.parent)
    try:
        with os.fdopen(fd, 'wb') as f:
            f.write(b); f.flush(); os.fsync(f.fileno())
        for n in range(5):
            try: os.replace(name, p); break
            except PermissionError:
                if n == 4: raise
                time.sleep(.05)
    finally:
        if os.path.exists(name): os.unlink(name)

def number(v):
    return type(v) in (int, float) and math.isfinite(v)

def registry(root):
    data = load(root/'registry.json', {})
    if not isinstance(data, dict) or len(data) > MAX_SLOTS: raise Problem('Invalid registry')
    names = set()
    for k, v in data.items():
        if k not in map(str, range(1, MAX_SLOTS+1)) or not isinstance(v, dict) or not isinstance(v.get('id'), str) or not ID.fullmatch(v['id']) or not isinstance(v.get('key'), str) or not KEY.fullmatch(v['key']) or v['id'].lower() in names:
            raise Problem('Invalid registry')
        names.add(v['id'].lower())
    return data

def fingerprint(key): return hashlib.sha256(key.encode('ascii')).hexdigest()

def signature(key, domain, raw):
    return hmac.new(bytes.fromhex(key), domain + b'\x00' + raw, hashlib.sha256).hexdigest()

def receipt(root, slot, record):
    v = load(root/f'receipt-{slot}.json', None)
    if not isinstance(v, dict) or v.get('key_id') != fingerprint(record['key']): return None
    return v

def normalize_quotas(value, now):
    if not isinstance(value, dict) or len(value) > 6 or not set(value) <= FIELDS: raise Problem('Invalid quota fields')
    result = {}
    for field, q in value.items():
        if not isinstance(q, dict) or set(q) != {'used','reset'} or not number(q['used']) or not 0 <= q['used'] <= 100:
            raise Problem('Invalid quota value')
        reset = q['reset']
        if reset is not None and (not number(reset) or reset <= 0 or reset > now + 366*86400): raise Problem('Invalid reset')
        if reset is None or reset > now:
            result[field] = {'used': float(q['used']), 'reset': reset}
    return result

def parse_usage(text, now):
    try:
        doc = json.loads(text)
        if doc['status'] != 'SUCCESS' or doc['command']['name'] != 'usage': raise ValueError()
        groups = doc['command']['data']['groups']
        if not isinstance(groups, list) or len(groups) > 64: raise ValueError()
        result, seen = {}, set()
        for group in groups:
            buckets = group.get('buckets', [])
            if not isinstance(buckets, list) or len(buckets)>128: raise ValueError()
            for b in buckets:
                if not isinstance(b, dict): raise ValueError()
                bucket = b.get('id')
                if not isinstance(bucket,str) or bucket not in WINDOWS: continue
                field, window = WINDOWS[bucket]
                if field in seen: raise ValueError()
                seen.add(field)
                fraction = b.get('remaining_fraction')
                if b.get('window') != window or b.get('disabled', False) is not False or not number(fraction) or not 0 <= fraction <= 1: continue
                r = b.get('reset_time'); reset = None
                if r not in (None, ''):
                    if not isinstance(r,str) or not r.endswith(('Z','+00:00')): continue
                    try: reset = datetime.fromisoformat(r.replace('Z','+00:00')).timestamp()
                    except (ValueError, OverflowError, OSError): continue
                    if reset == 0 and fraction == 1: reset = None
                    elif reset <= now: continue
                result[field] = {'used': (1-fraction)*100, 'reset': reset}
        return normalize_quotas(result, now)
    except (KeyError, TypeError, AttributeError, ValueError, Problem):
        raise Problem('Unsupported AGY usage response') from None

def accept(root, raw, sig, now):
    if len(raw)>MAX_BODY: raise Problem('Oversize')
    try: data=json.loads(raw)
    except (ValueError, UnicodeError): raise Problem('Invalid body') from None
    if not isinstance(data,dict) or set(data) != {'slot','sid','nonce','seen','status','quotas'}: raise Problem('Invalid body')
    slot, sid, nonce, seen, status = (data[k] for k in ('slot','sid','nonce','seen','status'))
    if type(slot) is not int or not 1<=slot<=MAX_SLOTS or not isinstance(sid,str) or not SID.fullmatch(sid) or not isinstance(nonce,str) or not NONCE.fullmatch(nonce) or not number(seen) or abs(now-seen)>90 or not isinstance(status,str) or status not in ERRORS|{'current'}: raise Problem('Invalid body')
    rows=registry(root); record=rows.get(str(slot))
    if not record or not isinstance(sig,str) or not hmac.compare_digest(signature(record['key'],b'quota',raw),sig): raise Problem('Pairing rejected')
    sid=sid.upper()
    for s,r in rows.items():
        old=receipt(root,s,r)
        if not old: continue
        if s==str(slot):
            if old.get('sid')!=sid: raise Problem('Slot is bound to a different Windows user; re-pair explicitly')
            if seen <= old.get('seen',0): raise Problem('Repeated or older sample')
        elif old.get('sid')==sid: raise Problem('Windows user already occupies another slot')
    quotas=normalize_quotas(data['quotas'],now)
    if status!='current' and quotas: raise Problem('Error cannot carry quotas')
    if status=='current' and not quotas: status='no_limits'
    atomic(root/f'receipt-{slot}.json', {'key_id':fingerprint(record['key']),'sid':sid,'seen':seen,'received':now,'status':status,'quotas':quotas})
    return signature(record['key'],b'ack',nonce.encode('ascii'))

def public(root, now=None):
    now=time.time() if now is None else now
    out=[]
    for slot, record in sorted(registry(root).items()):
        old=receipt(root,slot,record)
        row={'slot':int(slot),'id':record['id'],'status':'waiting','seen':None,'quotas':{}}
        if old and number(old.get('seen')) and number(old.get('received')):
            row['seen']=old['seen']
            if not 0 <= now-old['received'] <= TTL or not -90 <= now-old['seen'] <= TTL:
                row['status']='stale'
            else:
                row['status']=old.get('status','schema')
                if row['status']=='current':
                    row['quotas']=normalize_quotas(old.get('quotas'),now)
                    if not row['quotas']: row['status']='stale'
        out.append(row)
    doc={'version':1,'generated':now,'rows':out}
    atomic(root/'public.json',doc)
    return doc

class Relay(http.server.HTTPServer):
    allow_reuse_address=False
    def __init__(self, root, address=('127.0.0.1',PORT)):
        self.root=root
        super().__init__(address,Handler)
        self.timeout=2
    def get_request(self):
        sock,addr=super().get_request(); sock.settimeout(4); return sock,addr
class Handler(http.server.BaseHTTPRequestHandler):
    def log_message(self,*args): pass
    def do_GET(self):
        if self.path!='/health': self.send_error(404); return
        self.send_response(200); self.end_headers(); self.wfile.write(b'DH1703_AGY_RELAY_V2')
    def do_POST(self):
        if self.path!='/v1/quota': self.send_error(404); return
        try:
            length=int(self.headers.get('Content-Length','0'))
            if not 0<length<=MAX_BODY: raise Problem('Invalid length')
            raw=self.rfile.read(length)
            if len(raw)!=length: raise Problem('Incomplete request')
            ack=accept(self.server.root,raw,self.headers.get('X-DH-Signature'),time.time())
            public(self.server.root)
            self.send_response(200); self.end_headers(); self.wfile.write(ack.encode('ascii'))
        except (Problem,ValueError,OSError):
            self.send_error(403,'Rejected; check pairing and Windows user')

def request(method,path,body=None,sig=None):
    c=http.client.HTTPConnection('127.0.0.1',PORT,timeout=8)
    try:
        headers={'Content-Type':'application/json'}
        if sig: headers['X-DH-Signature']=sig
        c.request(method,path,body=body,headers=headers); r=c.getresponse(); b=r.read(1025)
        return r.status,b
    finally: c.close()

def relay_alive():
    try: return request('GET','/health')==(200,b'DH1703_AGY_RELAY_V2')
    except (OSError,http.client.HTTPException): return False

def start_relay():
    if relay_alive(): print('Relay already listening.'); return
    subprocess.Popen([sys.executable,'-X','utf8',str(Path(__file__).resolve()),'--relay'], creationflags=getattr(subprocess,'CREATE_NEW_CONSOLE',0),cwd=str(Path(__file__).resolve().parent))
    for _ in range(20):
        if relay_alive(): print('DH_AGY_RELAY_READY'); return
        time.sleep(.25)
    raise Problem('Relay did not start; see its window. Port 17653 may be in use.')

def windows_sid():
    import ctypes
    if os.name!='nt': raise Problem('Windows required')
    if ctypes.windll.shell32.IsUserAnAdmin(): raise Problem('Run as a standard-user process, not Administrator')
    exe=Path(os.environ['SystemRoot'])/'System32'/'whoami.exe'
    out=subprocess.check_output([str(exe),'/user','/fo','csv','/nh'],timeout=10).decode('utf-8',errors='replace')
    rows=list(csv.reader(out.splitlines()))
    sid=rows[0][-1].strip().upper() if rows and rows[0] else ''
    if not SID.fullmatch(sid): raise Problem('Cannot verify Windows user SID')
    return sid

def send_sample(config,sid,status,quotas):
    data={'slot':config['slot'],'sid':sid,'nonce':secrets.token_hex(16),'seen':time.time(),'status':status,'quotas':quotas}
    raw=json.dumps(data,separators=(',',':'),allow_nan=False).encode('ascii')
    code,ack=request('POST','/v1/quota',raw,signature(config['key'],b'quota',raw))
    expected=signature(config['key'],b'ack',data['nonce'].encode('ascii')).encode('ascii')
    if code!=200 or not hmac.compare_digest(ack,expected): raise Problem('Pairing rejected, wrong Windows user, or relay unavailable')

def cli_poll():
    import DH_AI_Accounts as m
    try: path=m.cli_path('agy')
    except m.ToolError: return 'missing',{}
    try: env=m.scope_env('agy')
    except m.ToolError: return 'auth_mode',{}
    home=Path.home()
    try: m.version(path,env,home,(1,5,28))
    except m.ToolError: return 'old',{}
    code,_=m.capture(path,['login','--status'],env,home)
    if code==1: return 'signed_out',{}
    if code!=0: return 'transport',{}
    code,text=m.capture(path,['usage','--json'],env,home)
    if code!=0: return 'transport',{}
    try: q=parse_usage(text,time.time())
    except Problem: return 'schema',{}
    return ('current' if q else 'no_limits'),q

def login_once():
    import DH_AI_Accounts as m
    path=m.cli_path('agy'); env=m.scope_env('agy'); home=Path.home()
    m.version(path,env,home,(1,5,28))
    code,_=m.capture(path,['login','--status'],env,home)
    if code==1:
        if not m.confirm('Mở đăng nhập Google chính thức trong Windows user này?',True): raise Problem('Login cancelled')
        m.login(path,['login'],env,home)
    elif code!=0: raise Problem('Cannot verify CLI login')
    code,_=m.capture(path,['login','--status'],env,home)
    if code!=0: raise Problem('Login not verified')

def worker(repair=False):
    import DH_AI_Accounts as m
    sid=windows_sid(); root=base(); p=root/'worker.json'
    config=load(p,None)
    newly_paired = repair or config is None
    if newly_paired:
        print('Nhập slot và mã ghép cặp từ cửa sổ quản lý chính. Không nhập mật khẩu Google.')
        slot=input('Slot (1-5): ').strip(); key=getpass.getpass('Pairing code: ').strip().lower()
        if slot not in map(str,range(1,MAX_SLOTS+1)) or not KEY.fullmatch(key): raise Problem('Invalid pairing code')
        config={'slot':int(slot),'key':key}
        login_once()
        print('AGY CLI không cung cấp email xác minh. Hãy kiểm tra đúng Google account trong phiên này.')
        if not m.confirm('Bạn xác nhận tài khoản Google đúng với tên slot và không đổi login khi worker chạy?',False): raise Problem('Identity not confirmed')
        status,q=cli_poll()
        if status!='current': raise Problem('No live quota; status '+status)
        send_sample(config,sid,status,q); atomic(p,config); print('DH_AGY_PAIR_PASS')
    if not isinstance(config,dict) or type(config.get('slot')) is not int or not 1<=config['slot']<=MAX_SLOTS or not isinstance(config.get('key'),str) or not KEY.fullmatch(config['key']): raise Problem('Invalid worker configuration')
    if not newly_paired:
        login_once()
        if not m.confirm('Xác nhận phiên Google vẫn đúng với slot đã ghép?',False): raise Problem('Identity not confirmed')
    print('Worker slot',config['slot'],'- mỗi 3 phút; Ctrl+C để dừng. Không đăng xuất Windows khi cần theo dõi.')
    if newly_paired: time.sleep(EVERY)
    while True:
        try:
            try: status,q=cli_poll()
            except (m.ToolError,OSError,UnicodeError): status,q='transport',{}
            send_sample(config,sid,status,q)
            print(datetime.now().strftime('%H:%M:%S'),status,flush=True)
        except (OSError,Problem,http.client.HTTPException): print('Chưa gửi được quota; kiểm tra relay/mã ghép cặp.',flush=True)
        time.sleep(EVERY)

def register(root):
    rows=registry(root); free=[s for s in range(1,MAX_SLOTS+1) if str(s) not in rows]
    if not free: raise Problem('Đã đủ 5 slot; xóa slot cũ nếu muốn đổi')
    name=input('Tên tài khoản (1-32 chữ không dấu, số, - hoặc _): ').strip()
    if not ID.fullmatch(name) or name.lower() in {x['id'].lower() for x in rows.values()}: raise Problem('Tên không hợp lệ hoặc bị trùng')
    slot=free[0]; key=secrets.token_hex(16)
    rows[str(slot)]={'id':name,'key':key}; atomic(root/'registry.json',rows); public(root)
    print('Slot:',slot,'| Tên:',name,'| Pairing code:',key)
    print('Mở OPEN_DH_AGY_WORKER.cmd dưới Windows user riêng, nhập slot và mã này. Không chia sẻ mã.')

def show(root):
    rows=public(root)['rows']
    print('\nSlot | Tên | Trạng thái | Gemini 5h / 7d (đã dùng) | Claude/GPT 5h / 7d')
    for r in rows:
        def val(key):
            q=r['quotas'].get(key); return f"{q['used']:.1f}%" if q else '--'
        print(f"{r['slot']} | {r['id']} | {r['status']} | {val('gemini.five_hour')} / {val('gemini.week')} | {val('third_party.five_hour')} / {val('third_party.week')}")
    if not rows: print('Chưa có slot nào.')

def change_slot(root,rotate=False):
    import DH_AI_Accounts as m
    rows=registry(root); show(root); slot=input('Slot: ').strip()
    if slot not in rows: raise Problem('Slot không tồn tại')
    if not m.confirm('Hủy ghép cặp cũ của slot này? Không đăng xuất Google.',False): return
    if rotate:
        rows[slot]['key']=secrets.token_hex(16); print('Pairing code mới:',rows[slot]['key'])
    else: del rows[slot]
    atomic(root/'registry.json',rows); public(root)

def menu(app):
    root=base(); windows_sid()
    while True:
        print('\nGOOGLE AI / ANTIGRAVITY - 5 WINDOWS USER SLOTS')
        print('1. Khởi động relay quota (trên Windows user chính)\n2. Tạo slot + mã ghép cặp\n3. Xem quota 5 tài khoản\n4. Cấp lại mã cho slot\n5. Xóa slot\n6. Bật hiển thị 5 tài khoản trong DH (cần bản app update)\n7. Chế độ một phiên AGY cũ\n0. Quay lại')
        choice=input('Chọn: ').strip()
        try:
            if choice=='0': return
            if choice=='1': start_relay()
            elif choice=='2': register(root)
            elif choice=='3': show(root)
            elif choice=='4': change_slot(root,True)
            elif choice=='5': change_slot(root)
            elif choice=='6':
                import DH_AI_Accounts as m
                opts,_=app.read()
                # Do not write an option to an older app without checking support.
                if not isinstance(app.call('GET','/api/ai/setup').get('antigravity',{}).get('slots'),list):
                    print('Nếu chưa cập nhật app, chạy UPDATE_AGY_APP.ps1 trước. Sau cập nhật bật công tắc trong Settings.')
                else:
                    app.save({m.PREFIX+'antigravity_multi_usage':True},opts); print('DH_AGY_MULTI_ENABLE_PASS')
            elif choice=='7':
                import DH_AI_Accounts as m
                m.enable_agy(app)
        except (Problem,OSError) as e: print('CHUA HOAN TAT:',str(e))

def main():
    p=argparse.ArgumentParser(); mode=p.add_mutually_exclusive_group(required=True); mode.add_argument('--relay',action='store_true'); mode.add_argument('--worker',action='store_true'); mode.add_argument('--repair',action='store_true'); a=p.parse_args()
    try:
        windows_sid()
        if a.relay:
            root=base(); root.mkdir(parents=True,exist_ok=True)
            with Relay(root) as server:
                print('DH_AGY_RELAY_READY - 127.0.0.1:17653; close this window to stop',flush=True)
                while True:
                    public(root); server.handle_request()
        else: worker(a.repair)
    except KeyboardInterrupt: print('\nStopped'); return 0
    except (Problem,OSError,ValueError) as e: print('DH_AGY_FAILED:',str(e)); return 1
    except Exception as e: print('DH_AGY_FAILED:',type(e).__name__); return 1
    return 0
if __name__=='__main__': raise SystemExit(main())
