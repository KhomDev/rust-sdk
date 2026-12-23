import json, subprocess, sys, threading, queue
label, cmd = sys.argv[1], sys.argv[2:]
CASES = ['{"jsonrpc":"2.0","method":"notifications/roots/list_changed"}',
 '{"jsonrpc":"2.0","method":"notifications/custom","params":[]}',
 '{"jsonrpc":"2.0","method":"notifications/cancelled","params":{"requestId":{}}}',
 '{"jsonrpc":"2.0","method":"notifications/cancelled","params":[]}',
 '{"jsonrpc":"2.0","method":"notifications/progress","params":5}']
for line in CASES:
    p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    q = queue.Queue()
    threading.Thread(target=lambda p=p, q=q: [q.put(l) for l in p.stdout] + [q.put(None)], daemon=True).start()
    def send(s): p.stdin.write(s + "\n"); p.stdin.flush()
    def recv():
        l = q.get(timeout=20)
        if l is None: raise SystemExit(f"{label}: server exited")
        return json.loads(l)
    send(json.dumps({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"p","version":"0"}}}))
    r = recv(); assert r["id"] == 1 and "result" in r, r
    send('{"jsonrpc":"2.0","method":"notifications/initialized"}')
    send(line); send('{"jsonrpc":"2.0","id":99,"method":"ping"}')
    out = []
    while True:
        m = recv()
        if m.get("id") == 99: assert "result" in m, m; break
        out.append(m)
    p.kill()
    print("PROBE", label, "|", line, "|", json.dumps(out), flush=True)
