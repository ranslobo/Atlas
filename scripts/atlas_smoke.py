"""Smoke test for the local Atlas MCP process (no writes)."""
import json, subprocess, sys
from pathlib import Path

root = Path(__file__).resolve().parents[1]
agent = subprocess.Popen([root / "target/debug/atlas-agent.exe",root/"crates"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
def send(method, params, id=1):
    req = {"jsonrpc":"2.0","method":method,"params":params}
    if id is not None: req["id"]=id
    agent.stdin.write(json.dumps(req)+"\n")
    agent.stdin.flush()
    if id is not None:
        r=json.loads(agent.stdout.readline())
        assert r["id"]==id
        return r

def call(name, **args):
    return send("tools/call",{"name":name,"arguments":args})

try:
    hello = send("initialize",{"protocolVersion":"2025-11-25","clientInfo":{"name":"smoke","version":"1"},"capabilities":{}})["result"]
    assert hello["protocolVersion"] == "2025-11-25" and hello["serverInfo"]["name"] == "atlas"
    send("notifications/initialized",{},None)
    tools = {t["name"] for t in send("tools/list",{})["result"]["tools"]}
    assert tools - {"codegraph_query"} == {"files_list","containers_list","cleanup_preview"}
    listing=call("files_list",path=".")["result"]["structuredContent"]
    assert any(f["name"]=="rf-app" for f in listing["entries"])
    assert call("files_list",path="../")["result"]["isError"]
    assert call("files_list",path="C:/")["result"]["isError"]
    assert call("delete",path=".")["error"]["code"]==-32602
    assert call("containers_list",engine="other")["result"]["isError"]
    print("MCP: initialize, discovery, scoped listing and refusal checks passed")
    if "--live" in sys.argv:
        rows=call("containers_list",engine="desktop")["result"]["structuredContent"]
        ids=subprocess.check_output(["docker","-H","npipe:////./pipe/dockerDesktopLinuxEngine","ps","-a","--format","{{.Names}}"],text=True).splitlines()
        assert {r["names"][0].lstrip("/") for r in rows["containers"]}==set(ids)
        print("Docker Desktop: all",len(ids),"names matched")
        kiri=call("containers_list",engine="kiri")["result"]
        print("Kiri:", "unavailable" if kiri.get("isError") else kiri["structuredContent"]["total"])
        for category in ("temp","cache","downloads"):
            preview=call("cleanup_preview",category=category)["result"]["structuredContent"]
            assert set(preview)=={"category","files","bytes","skipped"}
            print(preview)
finally:
    agent.stdin.close()
    assert agent.wait(timeout=10)==0
