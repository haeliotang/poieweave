#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Two-site lease-bound gate over localhost TCP with partitions."""
import json,socket,threading

class Site:
    def __init__(self):
        self.sock=socket.socket(); self.sock.bind(('127.0.0.1',0)); self.sock.listen(8)
        self.port=self.sock.getsockname()[1]; self.state={}; self.gate={}; self.reachable=True; self.generation=0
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
        op=req['op']; token=req.get('token'); gen=req.get('generation')
        if op=='prepare':
            if token in self.state: return {'ok':False,'error':'held'}
            self.generation+=1; self.state={token:self.generation}; return {'ok':True,'generation':self.generation}
        if op=='takeover':
            self.generation+=1; self.state={token:self.generation}; return {'ok':True,'generation':self.generation}
        if op=='gate_claim':
            if self.state.get(token)!=gen: return {'ok':False,'error':'fenced'}
            auth=req['auth']
            if auth in self.gate: return {'ok':False,'error':'claimed'}
            self.gate[auth]={'owner':f'{token}#{gen}','outcome':'claimed'}; return {'ok':True}
        if op=='gate_complete':
            if self.state.get(token)!=gen: return {'ok':False,'error':'fenced'}
            auth=req['auth']; rec=self.gate.get(auth)
            if rec is None or rec['owner']!=f'{token}#{gen}' or rec['outcome']!='claimed': return {'ok':False,'error':'owner'}
            rec['outcome']=req['outcome']; return {'ok':True}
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

def prepare(site,token):
    return call(site,{'op':'prepare','token':token})

def gate_claim(site,token,gen,auth):
    return call(site,{'op':'gate_claim','token':token,'generation':gen,'auth':auth})

def gate_complete(site,token,gen,auth,outcome='completed'):
    return call(site,{'op':'gate_complete','token':token,'generation':gen,'auth':auth,'outcome':outcome})
