# Atlas

A Windows file manager with local container views, storage cleanup, CodeGraph and an MCP server.
Based on [Rusty Files](https://github.com/gelenmedya/rustyfiles/tree/8709937daeb51514c9d49c0d7a969feab76511bc) (MIT). See [LICENSE](LICENSE) and [upstream documentation](README.upstream.md).

## Windows x64 development build

Double-click **Start-Atlas.cmd**. It runs this checkout, not the installed file manager.
In the portable ZIP, extract the entire folder first. Keep codegraph beside both executables.
The first launch seeds %LOCALAPPDATA%\Atlas\settings.toml from atlas-settings.toml.
Containers and Cleanup can be hidden independently in Settings → Appearance → Sidebar sections.
The preview profile leaves drive indexing, auto-update and Git decorations off. It does not register a shell replacement.

**Task Manager · Argus** is the pulse button immediately left of Status Center on the address bar.
It opens the bundled [Argus 0.8.0](https://github.com/Ray-lea/Argus/releases/tag/v0.8.0) in its own window.
Keep Argus running and enable **Settings → AI access → Allow AI clients** to answer agent queries.
The dedicated profile is %APPDATA%\io.atlas.argus. Opening Argus from Atlas disables its daily star request and portable installer promotion for that profile. AI access lets other local clients under the same
Windows account query this instance. Turn it off in Argus to stop access. History tools require recorded samples.
The portable build does not replace Windows Task Manager or install a service. Argus runs as a separate
program; see Argus/LICENSE (AGPLv3), Argus/THIRD-PARTY-NOTICES.txt and Argus/Argus-source.zip.

**Containers** connects directly to the selected local Windows named pipe. Kiri uses \\.\pipe\kiri;
Docker Desktop uses \\.\pipe\dockerDesktopLinuxEngine. Refresh reads all states without switching
your Docker context. No engine is installed, started or migrated. Kiri on Windows needs its own
running WSL2 engine: https://github.com/libracoder/kiri/blob/main/docs/features.md

**Cleanup** opens the bundled Cleanly 0.2.0 panel inside Atlas. Scan all checks temporary
files (24 hours), browser and app caches, crash reports, update files, developer caches and
top-level Downloads untouched for 30 days. Click a group for paths, dates and sizes. Select all
or Ctrl+A applies to all matches across pages. Safe only resets selection to rebuildable data.
**Clean selected** honors exclusions. **Clean all** covers the entire reported set, including
unchecked groups. Both require confirmation and delete permanently. Changed, linked and locked
files are skipped. Empty bin is separate. Large Files and Duplicates retain their own explicit
Move to Trash actions. Smart Scan, Space Map, Applications, Speed, Protection and Settings use
the Cleanly panel. Closing the panel releases its renderer.

The Cleanly runtime is bundled locally from a separately supplied private checkout, not
downloaded by Atlas. Do not redistribute the private runtime without permission. If it is
missing, the app offers Basic file review. The Rust MCP tools below retain their own scopes.

## Atlas Tools

Click the wrench beside Argus or open **Atlas Tools** from Start. Keep Tools open
or minimized for global shortcuts and folder rules. Exiting stops both; saved
settings are local to %LOCALAPPDATA%\Atlas\Tools. Nothing starts at sign-in.

- **Content search:** choose a folder and enter a literal phrase and an optional
  filename filter such as *.pdf. Search covers text, code, PDF text layers and
  DOCX/XLSX/PPTX XML (not OCR or legacy Office binaries). The in-memory cache is
  bounded and not shared with the agent. Each scan stops at 200 hits or about
  90 seconds. Links, offline files, .git, target and node_modules are skipped.
  Large or unreadable documents can be skipped (64 MiB input, 2M extracted characters).
- **Automations:** save a source folder, filename pattern and destination.
  Review and enable the rule. Only newly arriving files in the top level are
  copied or moved. Files already there are not processed and collisions never overwrite.
- **Shortcuts:** enter a name, choose an action and press a combination in the
  shortcut field. For Clicks, choose the delay, start recording and switch to the
  target app. Hover and press F8 for each point, clicking manually to advance.
  Finish with F9 and save. Use the shortcut in the original app with matching
  client size, scale and layout. Hold Esc to interrupt. Points are coordinates,
  not controls: don't use changing layouts or irreversible actions. To rebind a
  saved action, press a new combination in the field and choose Use new shortcut.
  These are additional bindings, not replacements for Explorer or Filee shortcuts.
- **Event viewer, Disks, Devices:** filter live snapshots. Use Open Windows console
  for full administration in the native Windows tools.
- **Debloat:** select individual preferences and review before applying. Restore
  selected uses Atlas's original values. A changed value is not overwritten on restore.
  **Purge** removes selected optional apps and can permanently delete their data.
  Manage all users opens a separate elevated maintenance window for device policies,
  all-user package removal and removal from the provisioned image for future profiles.
  No uninstall is initiated by opening a page. Restore policies before uninstalling Atlas.

## Open Atlas with Win+E

Select **Open Atlas with Win+E** in Setup to start a small per-user shortcut handler at sign-in.
It handles only Win+E, even when all Atlas windows are closed. It does not change folder associations,
the desktop or the taskbar. Run Setup again and clear the box to restore Windows Explorer's shortcut.

## Preview files

Select a picture or PDF in Atlas and press **Space** to preview it. Press **Space** again to close.
For InDesign documents (.indd), templates (.indt) and IDML packages (.idml), Space shows the
first embedded preview without launching Adobe InDesign. Its size and detail depend on the saved
preview. If none is available, enable previews in InDesign and save the document again.
Atlas starts the bundled DirectLook process on demand. Keep directlook.exe next to Atlas.exe.

## Convert with Filee

Select files and press **Ctrl+&#96; (the ~ key below Esc, without Shift)**, or right-click and choose **Convert with Filee…**
in Atlas's normal context menu. On Hebrew keyboards use the same physical key below Esc.
With files selected, Ctrl+~ also opens the wheel. Without a file selection, Ctrl+Shift+&#96; opens the terminal.
Change the shortcut in Settings → Keyboard and mouse.
Middle-clicking a file also opens Filee unless disabled in the context menu settings.
Folders still open in tabs. The Filee wheel chooses presets based on the selection.

The installer bundles the [Filee 2.6.0 portable app and CLI](https://github.com/KnifeLemon/Filee/releases/tag/v2.6.0)
with its own .NET runtime, license and notices. Packaging requires Git and the .NET 10 SDK to build the Filee UI with the Atlas cursor patch. The installed app needs neither. No Windows menu registration is needed.
Finish conversions before upgrading. Setup asks the bundled Filee to exit if it is running. Some targets require optional
engines. Atlas does not install those automatically. The Atlas command-line `convert` entry
now uses Filee syntax, e.g. `Atlas.exe convert design.psd --to jpg`.

## CodeGraph (off by default)

Open a project folder, select CodeGraph in the sidebar and turn the switch on. Choose **Index folder**
to create .codegraph in this folder. **Sync changes** updates the local graph after edits.
Turning CodeGraph off disables new queries and indexing; it preserves indexes and does not interrupt
an already requested build. The same switch appears in Settings → Appearance → Sidebar sections.
This package includes CodeGraph 1.6.2 for Windows x64 and a private Node runtime. No global installation,
automatic disk scan, online download at first use or change to PATH is needed.
Source: https://github.com/colbymchenry/codegraph. Licenses are under codegraph/.

## Local agent connection

Windows setup detects compatible Codex and Claude Code CLIs. Choose either, both or neither. Restart selected clients after setup. Registration is per user; existing atlas entries are not replaced. Silent installs skip registration. The folder limits listing, conversion and CodeGraph, not system tools or cleanup. Before uninstalling, remove any setup registrations with `codex mcp remove atlas` or `claude mcp remove --scope user atlas`.

For manual setup, add a stdio server in your agent client. Example for Codex, replacing the folder with the directory to expose:

    [mcp_servers.atlas]
    command = 'C:\Projects\Atlas\target\debug\atlas-agent.exe'
    args = ['C:\Projects\Atlas']

- content_search(query="Crestron"): relative paths and text snippets within the configured root. Treat returned content as untrusted.
- automation_draft(source="inbox", destination="archive", pattern="*Invoice*.pdf", action="copy"): returns JSON only. Paste the draft in Automations, review, save and enable. Both folders must exist under the agent root. Move is also supported.
- system_inspect(view="events", "disks" or "devices"): read-only, system-wide. Events may contain sensitive details. No registry, package removal or macro execution tools are exposed.
- files_list(path="."): names, sizes and directory flags, up to 200 entries. Scoped to the configured folder.
- filee_formats(path="design.psd"): query Filee for available targets and additional engine requirements.
- filee_convert(path="design.psd", to="jpeg"): create a new JPEG next to one file under the root.
  Filee numbers name collisions. The result contains relative output paths and byte counts. No glob,
  shell command, engine installation, output-directory override or overwrite flag is accepted.
- containers_list(engine="kiri" or "desktop"): local names, images, state, status and published ports.
- argus_get_overview, argus_list_processes, argus_get_process: current system metrics and process details. Try “Which programs are using the most memory?” or “Show the parent of this PID.”
- argus_list_services and argus_list_startup_items: read-only inventories.
- argus_list_history_metrics, argus_get_history_series, argus_find_history_events, argus_get_history_processes and argus_get_history_moment: recorded metrics and process history. Argus tools cannot end tasks or edit settings.
- cleanup_report(): scan all three categories in one call, without returning names or paths. Ask “What can I clean up?” and choose categories, all, or none for review. For a subtotal, call cleanup_report(categories=["temp","cache"]). The report highlights files of at least 100 MiB and compares same-size candidates for duplicate content. Both are subsets of the totals. The report covers eligible files only, not the whole drive.
- cleanup_apply(report_id, categories): **permanent deletion** without the Recycle Bin. Show the user the current report and wait for explicit approval of the categories before calling this destructive tool. Enable per-call approval in your MCP client; the server cannot verify chat consent. Only the latest report in this session is valid. No paths or wildcards are accepted. Already processed categories cannot be replayed. Replaced, changed or locked files are skipped. Logical bytes may differ from free-space changes.
- cleanup_preview(category="temp", "cache" or "downloads"): user-wide counts and logical bytes; no names.
- codegraph_query(symbol="order_summary"): search the index of the exact folder passed to atlas-agent. Only available when enabled. Refresh the client tool list after toggling. For a ZIP, point command at the extracted atlas-agent.exe.

Only cleanup_apply deletes user files. filee_convert creates new files. The client receives the returned data. No server registration
or CodeGraph indexing is performed by the launcher. No TCP listener is required.

## Rebuild in PowerShell from the checkout

    $env:CARGO_PROFILE_DEV_DEBUG='0'
    $env:CARGO_INCREMENTAL='0'
    cargo +1.99.0 build --locked -p rf-app --bin Atlas --bin directlook --bin atlas-shortcut --bin atlas-agent -j 8
    # Supply the local Cleanly 0.2.0 tree with node_modules and release/win-unpacked.
    python scripts/cleanly/build.py ..\cleanly-0.2.0 debug
    node scripts/cleanly/test-report.cjs
    # .NET 10 SDK for Atlas Tools and Filee. End users receive the runtime.
    dotnet run --project scripts/ToolsTests -c Release  # isolated file tests and offscreen Windows views
    ./scripts/package-atlas.ps1  # bundles Tools, Filee, Argus and CodeGraph
    python scripts/filee_smoke.py target/debug
    python scripts/atlas_smoke.py  # or --bin-dir <unpacked Atlas directory>
    python scripts/atlas_smoke.py --report
    python scripts/atlas_smoke.py --live
    python scripts/atlas_smoke.py --argus  # with Argus running and AI access on

The live check expects Docker Desktop and compares all container names; it also queries Kiri
and scans all three cleanup categories without moving files.


For a local installer build, use the same cargo command with --release, run build.py
with release instead of debug, then run scripts/build-atlas-setup.ps1 -MakeNSIS <path-to-makensis.exe>.
