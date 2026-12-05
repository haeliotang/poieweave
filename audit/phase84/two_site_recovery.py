#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Two-site TCP recovery drill: compare chain lengths, activate one site, fence the other."""
import json,socket,threading

class Site:
    def __init__(self,name):
        self.name=name; self.sock=socket.socket(); self.sock.bind(('127.0.0.1',0)); self.sock.listen(8)
        self.port=self.sock.getsockname()[1]; self.reachable=True; self.generation=0; self.token=None
        self.active=None; self.epoch=0; self.rounds=[]
        threading.Thread(target=self.serve,daemon=True).start()
    def serve(self):
        while True:
            try: conn,_=self.sock.accept()
            except OSError: return
            with conn:
                if not self.reachable:
                    conn.sendall(b'{"ok":false,"error":"partition"}\n'); continue
                data=b''
                while not data.endswith(b'\n'):
                    chunk=conn.recv(4096)
                    if not chunk: break
                    data+=chunk
                if not data: continue
                req=json.loads(data); resp=self.handle(req)
                conn.sendall((json.dumps(resp)+'\n').encode())
    def handle(self,req):
        op=req['op']
        if op=='prepare':
            if self.token==req['token']: return {'ok':False,'error':'held'}
            self.generation+=1; self.token=req['token']; return {'ok':True,'generation':self.generation}
        if op=='append_round':
            if self.token!=req['token'] or self.generation!=req['generation']: return {'ok':False,'error':'fenced'}
            self.rounds.append(req['round']); return {'ok':True}
        if op=='stats':
            return {'ok':True,'rounds':len(self.rounds),'active':self.active,'epoch':self.epoch}
        if op=='activate':
            if self.token!=req['token'] or self.generation!=req['generation']: return {'ok':False,'error':'fenced'}
            self.active=req['site']; self.epoch+=1; return {'ok':True,'epoch':self.epoch}
        if op=='gate_claim':
            if self.active!=req['site']: return {'ok':False,'error':'not_active'}
            if self.token!=req['token'] or self.generation!=req['generation']: return {'ok':False,'error':'fenced'}
            return {'ok':True}
        return {'ok':False,'error':'op'}
    def close(self): self.sock.close()

def call(site,payload):
    if not site.reachable: return {'ok':False,'error':'partition'}
    try:
        with socket.create_connection(('127.0.0.1',site.port),timeout=2) as c:
            c.sendall((json.dumps(payload)+'\n').encode()); data=b''
            while not data.endswith(b'\n'):
                chunk=c.recv(4096)
                if not chunk: break
                data+=chunk
            return json.loads(data)
    except OSError: return {'ok':False,'error':'unreachable'}
