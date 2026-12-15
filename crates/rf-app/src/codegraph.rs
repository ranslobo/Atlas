//! CodeGraph as a private sidecar. Do not resolve tools via PATH or use the user's npm installation.
use std::{path::{Path, PathBuf}, os::windows::process::CommandExt, process::Command};
use serde_json::Value;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use crate::{settings, t, theme::{self, Palette}, workspace::Workspace};

pub fn enabled() -> bool {
    let Some(base) = std::env::var_os("RUSTYFILES_CONFIG_DIR").map(PathBuf::from)
        .or_else(|| dirs::data_local_dir().map(|d| d.join("Atlas"))) else { return false };
    std::fs::read_to_string(base.join("settings.toml")).ok()
        .and_then(|s| toml::from_str::<toml::Value>(&s).ok())
        .and_then(|s| s.get("codegraph_enabled")?.as_bool()).unwrap_or(false)
}

fn run(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let runtime = std::env::current_exe().map_err(|e| e.to_string())?.with_file_name("codegraph");
    let output = Command::new(runtime.join("node.exe"))
        .creation_flags(0x08000000)
        .args(["--liftoff-only", "--disable-warning=ExperimentalWarning"])
        .arg(runtime.join("lib/dist/bin/codegraph.js"))
        .args(args).current_dir(root)
        .env_remove("NODE_OPTIONS").env_remove("NODE_PATH")
        .env("CODEGRAPH_NO_DOWNLOAD", "1").env("NO_COLOR", "1")
        .output().map_err(|e| format!("CodeGraph: {e}"))?;
    if !output.status.success() {
        let msg = if output.stderr.is_empty() { &output.stdout } else { &output.stderr };
        return Err(format!("CodeGraph: {}", String::from_utf8_lossy(msg).trim().chars().take(280).collect::<String>()));
    }
    Ok(output.stdout)
}

pub fn query(root: &Path, symbol: &str) -> Result<Value, String> {
    if !enabled() { return Err("CodeGraph is off in Atlas".into()); }
    if symbol.trim().is_empty() || symbol.len() > 512 { return Err("Expected a symbol name".into()); }
    if !root.join(".codegraph/codegraph.db").is_file() { return Err("Index this folder in Atlas first".into()); }
    let data = run(root, &["query", "--json", "--limit", "20", "--", symbol])?;
    let rows: Value = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    Ok(serde_json::json!({"matches":rows}))
}

fn inspect(root: &Path, update: bool) -> Result<Option<Value>, String> {
    let indexed = root.join(".codegraph/codegraph.db").is_file();
    if update {
        if indexed { run(root, &["sync", "."])?; }
        else { run(root, &["init", "--yes", "."])?; }
    } else if !indexed {
        return Ok(None);
    }
    let bytes = run(root, &["status", "--json", "."])?;
    serde_json::from_slice(&bytes).map(Some).map_err(|e| e.to_string())
}

pub(crate) struct GraphView {
    owner: WeakEntity<Workspace>,
    root: Option<PathBuf>,
    focus: FocusHandle,
    busy: bool,
    result: Result<Option<Value>, String>,
}

impl GraphView {
    pub fn new(owner: WeakEntity<Workspace>, root: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut view = Self { owner, root, focus, busy: false, result: Ok(None) };
        view.refresh(false, cx);
        view
    }

    fn refresh(&mut self, update: bool, cx: &mut Context<Self>) {
        if self.busy || !cx.global::<settings::Settings>().codegraph_enabled { return; }
        let Some(root) = self.root.clone() else { return };
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx.background_spawn(async move { inspect(&root, update) }).await;
            let _ = this.update(cx, |v, cx| {
                v.busy = false;
                v.result = result;
                cx.notify();
            });
        }).detach();
    }

    fn close(&self, window: &mut Window, cx: &mut Context<Self>) {
        let _ = self.owner.update(cx, |ws, cx| {
            ws.graph = None;
            ws.focus_active(window, cx);
            cx.notify();
        });
    }
}

impl Render for GraphView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_window(window);
        let on = cx.global::<settings::Settings>().codegraph_enabled;
        let me = cx.entity().downgrade();
        let toggle = crate::settings_view::switch("graph-switch", &p, on, move |_, cx| {
            let _ = me.update(cx, |v, cx| {
                settings::update(cx, |s| s.codegraph_enabled = !on);
                v.refresh(false, cx);
                cx.notify();
            });
        });
        let info = self.result.as_ref().ok().and_then(Option::as_ref);
        let path = self.root.as_ref().map(|d| d.display().to_string()).unwrap_or_else(|| t!("Önce bir klasör açın").into());
        let message = if !on { t!("Kapalı. Mevcut dizinler korunur.").to_owned() }
            else if self.busy { t!("CodeGraph çalışıyor…").to_owned() }
            else if let Err(e) = &self.result { e.clone() }
            else if info.is_some() { t!("Dizin hazır. Ajanlar bu projede sembol arayabilir.").to_owned() }
            else { t!("Yalnızca bu klasör için yerel bir .codegraph dizini oluşturun.").to_owned() };
        let mut stats = h_flex().gap_4();
        if let Some(data) = info {
            for (label,key) in [(t!("Dosyalar"),"fileCount"),(t!("Düğümler"),"nodeCount"),(t!("Bağlantılar"),"edgeCount")] {
                stats = stats.child(v_flex().flex_1().gap_1().child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(data[key].to_string()))
                    .child(div().text_xs().text_color(p.text_secondary).child(label)));
            }
        }
        div().id("graph-layer").absolute().inset_0().occlude().flex().items_center().justify_center()
            .bg(hsla(0.,0.,0.,0.35)).track_focus(&self.focus)
            .capture_key_down(cx.listener(|v, e: &KeyDownEvent, w, cx| {
                cx.stop_propagation();
                if e.keystroke.key == "escape" { v.close(w, cx); }
            }))
            .child(v_flex().w(px(560.)).max_w(relative(0.94)).p_5().gap_4().rounded(theme::RADIUS)
                .bg(p.card_bg).text_color(p.text).text_sm().shadow_lg()
                .child(h_flex().items_center().gap_3()
                    .child(div().flex_1().text_lg().font_weight(FontWeight::SEMIBOLD).child("CodeGraph"))
                    .child(toggle))
                .child(v_flex().gap_3().p_3().bg(p.content_bg).rounded(theme::RADIUS_SM)
                    .child(div().truncate().child(path))
                    .when(on && info.is_some(), |d| d.child(stats))
                    .child(div().text_color(p.text_secondary).child(message)))
                .child(h_flex().gap_2().justify_end()
                    .child(crate::utilities::button("close-graph",t!("Kapat"),false,p).on_click(cx.listener(|v,_,w,cx| v.close(w,cx))))
                    .when(on && !self.busy && self.root.is_some(), |d| d.child(crate::utilities::button("graph-build",
                        if info.is_some() { t!("Dizini eşitle") } else { t!("Klasörü dizine ekle") },true,p)
                        .on_click(cx.listener(|v,_,_,cx| v.refresh(true,cx)))))))
    }
}
