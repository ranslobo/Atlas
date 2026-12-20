"""Smoke test for the local Atlas MCP process (no writes)."""
import argparse, json, subprocess, time
from pathlib import Path

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--bin-dir", type=Path, default=root/"target/debug")
for flag in ("live", "report", "argus"):
    parser.add_argument("--"+flag, action="store_true")
options = parser.parse_args()
bundle = options.bin_dir.resolve()
for component in ("Atlas.exe", "directlook.exe", "atlas-shortcut.exe", "Tools/AtlasTools.exe", "atlas-agent.exe", "Filee/Filee.exe", "Filee/filee-cli.exe"):
    if not (bundle/component).is_file():
        raise SystemExit(f"Incomplete Atlas build: missing {bundle/component}")
agent = subprocess.Popen([bundle/"atlas-agent.exe",root/"crates"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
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
    advertised = send("tools/list",{})["result"]["tools"]
    tools = {t["name"] for t in advertised}
    assert len(tools) == len(advertised)
    schemas = {t["name"]: t["inputSchema"]["properties"] for t in advertised}
    expected = ["temp", "cache", "downloads"]
    assert schemas["cleanup_preview"]["category"]["enum"] == expected
    for name in ("cleanup_report", "cleanup_apply"):
        assert schemas[name]["categories"]["items"]["enum"] == expected
    argus = {n for n in tools if n.startswith("argus_")}
    assert len(argus) == 10 and {"argus_get_overview","argus_list_processes","argus_get_process"} <= argus
    assert tools - argus - {"codegraph_query"} == {"files_list","containers_list","cleanup_preview","cleanup_report","cleanup_apply","filee_formats","filee_convert","content_search","system_inspect","automation_draft"}
    assert call("system_inspect",view="purge")["result"]["isError"]
    assert call("content_search",query=" ")["result"]["isError"]
    assert call("automation_draft",source="..",destination="rf-win",pattern="*.txt",action="move")["result"]["isError"]
    draft=call("automation_draft",source="rf-app",destination="rf-win",pattern="*.txt",action="copy")["result"]["structuredContent"]
    assert draft["Pattern"]=="*.txt" and not draft["Move"]
    assert call("argus_kill_process",pid=0)["error"]["code"]==-32602
    assert call("cleanup_apply",report_id="invalid",categories=["temp"])["result"]["isError"]
    if options.argus:
        for name, params in [("argus_get_overview",{}),("argus_list_processes",{"sortBy":"memory","limit":3}),("argus_get_process",{"pid":agent.pid})]:
            # A newly launched agent PID may not be in the current one-second Argus sample yet.
            for attempt in range(5):
                result=call(name,**params)["result"]
                if name != "argus_get_process" or not result.get("isError") or "latest sample" not in str(result): break
                time.sleep(0.6)
            assert not result.get("isError"),result
            assert result["content"]
            if name=="argus_get_process": assert "atlas-agent" in str(result).lower()
            print(name,"OK")
    for bad in ([], ["invalid"], ["temp","temp"], "all"):
        assert call("cleanup_report",categories=bad)["result"]["isError"]
    assert call("cleanup_report",delete=True)["result"]["isError"]
    listing=call("files_list",path=".")["result"]["structuredContent"]
    assert any(f["name"]=="rf-app" for f in listing["entries"])
    for bad in ("../", "C:/", "*", "relative:stream", ""):
        for tool in ("files_list", "filee_formats"):
            assert call(tool, path=bad)["result"]["isError"]
    assert call("delete",path=".")["error"]["code"]==-32602
    assert call("containers_list",engine="other")["result"]["isError"]
    print("MCP: initialize, discovery, scoped listing and refusal checks passed")
    if options.report:
        result = call("cleanup_report")["result"]
        report = result["structuredContent"]
        assert json.loads(result["content"][0]["text"]) == report
        assert [r["category"] for r in report["categories"]] == expected
        assert [r["minimum_age_days"] for r in report["categories"]] == [7,1,30]
        for field in ("files","bytes","skipped"):
            assert report["total"][field] == sum(c[field] for c in report["categories"])
        for c in report["categories"]:
            assert c["at_least_100_mib"]["bytes"] <= c["bytes"]
            assert c["at_least_100_mib"]["files"] <= c["files"]
        assert report["duplicates"]["extra_copy_bytes"] <= report["total"]["bytes"]
        assert "path" not in result["content"][0]["text"]
        assert call("cleanup_apply",report_id=report["report_id"],categories=["invalid"])["result"]["isError"]
        assert call("cleanup_apply",report_id=report["report_id"],categories=[])["result"]["isError"]
        print(json.dumps(report))
        selected = call("cleanup_report",categories=["cache","temp"])["result"]["structuredContent"]
        assert [r["category"] for r in selected["categories"]] == ["temp", "cache"]
        assert selected["total"]["bytes"] == sum(c["bytes"] for c in selected["categories"])
        print("Selected preview:", selected["total"])
    if options.live:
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
