# Atlas

A Windows file manager with local container views, storage cleanup, CodeGraph and an MCP server.
Based on [Rusty Files](https://github.com/gelenmedya/rustyfiles/tree/8709937daeb51514c9d49c0d7a969feab76511bc) (MIT). See [LICENSE](LICENSE) and [upstream documentation](README.upstream.md).

## Windows x64 development build

Double-click **Start-Atlas.cmd**. It runs this checkout, not the installed file manager.
In the portable ZIP, extract the entire folder first. Keep codegraph beside both executables.
The first launch seeds %LOCALAPPDATA%\Atlas\settings.toml from atlas-settings.toml.
Containers and Cleanup can be hidden independently in Settings → Appearance → Sidebar sections.
The preview profile leaves drive indexing, auto-update and Git decorations off. It does not register a shell replacement.

**Containers** connects directly to the selected local Windows named pipe. Kiri uses \\.\pipe\kiri;
Docker Desktop uses \\.\pipe\dockerDesktopLinuxEngine. Refresh reads all states without switching
your Docker context. No engine is installed, started or migrated. Kiri on Windows needs its own
running WSL2 engine: https://github.com/libracoder/kiri/blob/main/docs/features.md

**Cleanup** scans one category on demand, largest first. Only files old enough by both creation
and modification date are eligible: LocalAppData\Temp (7 days), Chrome/Edge/Brave default and
numbered profile Cache, Code Cache and GPUCache (1 day), top-level Downloads (30 days).
Select individual rows, review the total, then confirm the move to the Windows Recycle Bin.
Changed, linked or unsupported files are skipped. A move to the bin does not immediately free disk space.
Duplicates opens Rusty Files' existing duplicate finder for the current directory.
This is an independent Rust implementation, not a bundled copy of Cleanly or its Electron UI.

## CodeGraph (off by default)

Open a project folder, select CodeGraph in the sidebar and turn the switch on. Choose **Index folder**
to create .codegraph in this folder. **Sync changes** updates the local graph after edits.
Turning CodeGraph off disables new queries and indexing; it preserves indexes and does not interrupt
an already requested build. The same switch appears in Settings → Appearance → Sidebar sections.
This package includes CodeGraph 1.6.2 for Windows x64 and a private Node runtime. No global installation,
automatic disk scan, online download at first use or change to PATH is needed.
Source: https://github.com/colbymchenry/codegraph. Licenses are under codegraph/.

## Local agent connection

Add a stdio server in your agent client. Example for Codex, replacing the folder with the directory to expose:

    [mcp_servers.atlas]
    command = 'C:\Projects\Atlas\target\debug\atlas-agent.exe'
    args = ['C:\Projects\Atlas']

- files_list(path="."): names, sizes and directory flags, up to 200 entries. Scoped to the configured folder.
- containers_list(engine="kiri" or "desktop"): local names, images, state, status and published ports.
- cleanup_preview(category="temp", "cache" or "downloads"): user-wide counts and logical bytes; no names.
- codegraph_query(symbol="order_summary"): search the index of the exact folder passed to atlas-agent. Only available when enabled. Refresh the client tool list after toggling. For a ZIP, point command at the extracted atlas-agent.exe.

These tools do not change files or engines. The client receives the returned data. No server registration
or CodeGraph indexing is performed by the launcher. No TCP listener is required.

## Rebuild in PowerShell from the checkout

    $env:CARGO_PROFILE_DEV_DEBUG='0'
    $env:CARGO_INCREMENTAL='0'
    cargo +1.99.0 build --locked -p rf-app --bin Atlas --bin atlas-agent -j 8
    ./scripts/package-atlas.ps1
    python scripts/atlas_smoke.py
    python scripts/atlas_smoke.py --live

The live check expects Docker Desktop and compares all container names; it also queries Kiri
and scans all three cleanup categories without moving files.
