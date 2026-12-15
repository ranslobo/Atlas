"""Check the extracted x64 package with no global node, npm or codegraph on PATH."""
import json, os, subprocess, sys, tempfile
from pathlib import Path

bundle = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as temp:
    project = Path(temp) / "project with spaces"
    project.mkdir()
    env = dict(os.environ, PATH=str(Path(os.environ["WINDIR"]) / "System32"),
               RUSTYFILES_CONFIG_DIR=temp, CODEGRAPH_NO_DOWNLOAD="1")
    (project / "lib.rs").write_text("pub fn order_summary() -> u32 { 42 }")
    cli = [bundle/"codegraph/node.exe", "--liftoff-only", "--disable-warning=ExperimentalWarning",
           bundle/"codegraph/lib/dist/bin/codegraph.js"]
    subprocess.run(cli+["init","--yes","."], cwd=project, env=env, check=True)
    agent = subprocess.Popen([bundle/"atlas-agent.exe",project], env=env, stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, text=True, encoding="utf8")
    def rpc(method,params):
        agent.stdin.write(json.dumps(dict(jsonrpc="2.0", id=1, method=method, params=params))+"\n")
        agent.stdin.flush()
        return json.loads(agent.stdout.readline())
    def query(name):
        return rpc("tools/call",dict(name="codegraph_query",arguments={"symbol":name}))
    try:
        rpc("initialize",dict(protocolVersion="2025-11-25",clientInfo=dict(name="test",version="1"),capabilities={}))
        assert "error" in query("order_summary")
        settings = Path(temp)/"settings.toml"
        settings.write_text("codegraph_enabled = true")
        assert "codegraph_query" in [t["name"] for t in rpc("tools/list",{})["result"]["tools"]]
        def check(symbol):
            reply = query(symbol)
            assert reply["result"].get("structuredContent",{}).get("matches"), reply
            node = reply["result"]["structuredContent"]["matches"][0]["node"]
            assert node["name"] == symbol and node["filePath"] == "lib.rs" and node["startLine"] == 1
        check("order_summary")
        (project/"lib.rs").write_text("pub fn tax_details() -> u32 { 13 }")
        subprocess.run(cli+["sync","."], cwd=project, env=env, check=True)
        check("tax_details")
        settings.write_text("codegraph_enabled = false")
        assert "error" in query("tax_details")
        assert (project/".codegraph/codegraph.db").exists()
        print("Packaged CodeGraph: off, on, query, sync, off and index retention passed")
    finally:
        agent.stdin.close()
        agent.wait(timeout=10)
