#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Two-site lease over real localhost TCP with controlled partitions."""
import json,socket,threading

class Site:
    def __init__(self):
        self.sock=socket.socket(); self.sock.bind(('127.0.0.1',0)); self.sock.listen(8)
        self.port=self.sock.getsockname()[1]; self.state={}; self.reachable=True; self.generation=0
        self.thread=threading.Thread(target=self.serve,daemon=True); self.thread.start()
    def serve(self):
        while True:
            try: conn,_=self.sock.accept()
            except OSError: return
            with conn:
                if not self.reachable:
                    conn.sendall(b'{"ok":false,"error":"partition"}\n'); continue
                data=b''
                while not data.endswith(b'\n'): data+=conn.recv(4096)
                req=json.loads(data); op=req['op']
                if op=='prepare':
                    token=req['token']
                    if token in self.state: resp={'ok':False,'error':'held'}
                    else:
                        self.generation+=1; self.state={token:self.generation}; resp={'ok':True,'generation':self.generation}
                elif op=='commit':
                    token=req['token']; resp={'ok':self.state.get(token)==req['generation']}
                elif op=='takeover':
                    self.generation+=1; self.state={req['token']:self.generation}; resp={'ok':True,'generation':self.generation}
                else: resp={'ok':False,'error':'op'}
                conn.sendall((json.dumps(resp)+'\n').encode())
    def close(self): self.sock.close()

def call(site,payload):
    if not site.reachable: return {'ok':False,'error':'partition'}
    try:
        with socket.create_connection(('127.0.0.1',site.port),timeout=2) as c:
            c.sendall((json.dumps(payload)+'\n').encode()); data=b''
            while not data.endswith(b'\n'): data+=c.recv(4096)
            return json.loads(data)
    except OSError: return {'ok':False,'error':'unreachable'}

def prepare_both(a,b,token):
    ra=call(a,{'op':'prepare','token':token})
    if not ra.get('ok'): return None
    rb=call(b,{'op':'prepare','token':token})
    if not rb.get('ok'):
        return None
    return (ra['generation'],rb['generation'])

def commit_both(a,b,token,gen):
    return call(a,{'op':'commit','token':token,'generation':gen}).get('ok') and call(b,{'op':'commit','token':token,'generation':gen}).get('ok')
