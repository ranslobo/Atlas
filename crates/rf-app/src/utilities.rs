use std::{collections::HashSet, path::PathBuf, sync::{Arc, atomic::{AtomicBool, Ordering}}};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rf_win::containers::{self, Container, Engine};
use crate::{cleanup::{self, Kind}, theme::{self, Palette}, workspace::Workspace, t};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page { Engine(Engine), Files(Kind) }

pub struct Panel {
    owner: WeakEntity<Workspace>,
    focus: FocusHandle,
    host: Option<crate::cleanly::Host>,
    embedded: bool,
    scale: f32,
    root: Option<PathBuf>,
    page: Page,
    containers: Vec<Container>,
    files: cleanup::Report,
    selected: HashSet<usize>,
    status: String,
    cancel: Arc<AtomicBool>,
    confirm: bool,
    moving: bool,
    scroll: UniformListScrollHandle,
}

impl Drop for Panel {
    fn drop(&mut self) { self.cancel.store(true, Ordering::Relaxed); }
}

impl Panel {
    pub fn new(owner: WeakEntity<Workspace>, containers: bool, root: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let page = if containers { Page::Engine(Engine::Kiri) } else { Page::Files(Kind::Temp) };
        let mut panel = Self {
            owner, root, focus, page, embedded: !containers, scale: window.scale_factor(), host: None, containers: vec![], files: Default::default(), selected: Default::default(),
            status: String::new(), cancel: Default::default(), confirm: false, moving: false, scroll: UniformListScrollHandle::new(),
        };
        if containers {
            panel.load(page, cx);
        } else {
            panel.status = "Opening Cleanly…".into();
            match crate::cleanly::Host::start(window) {
                Err(e) => panel.status = format!("Cleanly unavailable: {e}"),
                Ok(host) => {
                    panel.host = Some(host);
                    cx.spawn(async move |this, cx| {
                        loop {
                            cx.background_executor().timer(std::time::Duration::from_millis(150)).await;
                            let Ok(true) = this.update(cx, |v, cx| {
                                let Some(host) = &mut v.host else { return false };
                                if let Err(e) = host.update(v.scale) {
                                    v.status = e;
                                    v.host = None;
                                    cx.notify();
                                    return false;
                                }
                                true
                            }) else { break };
                        }
                    }).detach();
                }
            }
        }
        panel
    }

    fn close(&self, window: &mut Window, cx: &mut Context<Self>, duplicates: bool) {
        if self.moving { return; }
        let _ = self.owner.update(cx, |ws, cx| {
            ws.utilities = None;
            if duplicates && let Some(path) = self.root.clone() {
                ws.open_tab(rf_core::Location::DiskUsage(path), window, cx);
                ws.active_view().update(cx, |v, _| v.open_duplicates = true);
            } else {
                ws.focus_active(window, cx);
            }
            cx.notify();
        });
    }

    fn load(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.moving { return; }
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Default::default();
        let cancel = self.cancel.clone();
        self.scroll = UniformListScrollHandle::new();
        self.page = page;
        self.confirm = false;
        self.selected.clear();
        self.containers.clear();
        self.files = Default::default();
        self.status = t!("Taranıyor…").into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let stop = cancel.clone();
            let result = cx.background_spawn(async move {
                match page {
                    Page::Engine(e) => containers::list(e).map(|rows| (rows, cleanup::Report::default())),
                    Page::Files(k) => Ok((vec![], cleanup::scan(k, &stop))),
                }
            }).await;
            if cancel.load(Ordering::Relaxed) { return; }
            let _ = this.update(cx, |v, cx| {
                v.status = match result {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => match page {
                        Page::Engine(Engine::Kiri) => t!("Kiri çalışmıyor. Kiri’yi başlatın veya Docker Desktop’ı seçin.").into(),
                        _ => t!("Motora bağlanılamadı. Başlatıp yenileyin.").into(),
                    },
                    Err(e) => format!("{} · {}", t!("Motora bağlanılamadı. Başlatıp yenileyin."), e),
                    Ok((rows, report)) => {
                        v.containers = rows;
                        v.files = report;
                        match page {
                            Page::Engine(_) => format!("{} {}  ·  {} {}", v.containers.iter().filter(|r| r.state == "running").count(),
                                t!("çalışıyor"), v.containers.len(), t!("toplam")),
                            Page::Files(_) => format!("{}  ·  {}  ·  {} {}", crate::i18n::items(v.files.items.len()),
                                rf_core::format::size(v.files.items.iter().map(|f| f.bytes).sum()), v.files.skipped, t!("atlandı")),
                        }
                    }
                };
                cx.notify();
            });
        }).detach();
    }

    fn delete_selected(&mut self, cx: &mut Context<Self>) {
        if self.moving || self.selected.is_empty() { return; }
        if !self.confirm { self.confirm = true; cx.notify(); return; }
        let items: Vec<_> = self.selected.iter().map(|i| self.files.items[*i].clone()).collect();
        let n = items.len();
        self.moving = true;
        self.confirm = false;
        self.status = "Deleting…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let done = cx.background_spawn(async move { items.iter().filter_map(cleanup::Snapshot::capture).filter_map(|s| s.delete()).count() }).await;
            let _ = this.update(cx, |v, cx| {
                v.moving = false;
                v.selected.clear();
                v.files.items.clear();
                v.status = format!("{done}/{n} {}  ·  {}", "permanently deleted", t!("Yenile"));
                cx.notify();
            });
        }).detach();
    }

    fn rows(&self, range: std::ops::Range<usize>, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = Palette::for_window(window);
        range.map(|i| {
            let row = h_flex().id(("utility-row", i)).w_full().h(px(50.)).px_3().gap_3().items_center().border_b_1().border_color(p.divider);
            if let Some(c) = self.containers.get(i) {
                let ports = c.ports.iter().flatten().filter_map(|port| port.public_port.map(|n| format!("{n} → {}", port.private_port)))
                    .collect::<std::collections::BTreeSet<_>>().into_iter().take(3).collect::<Vec<_>>().join(", ");
                row.child(div().size(px(8.)).rounded_full().bg(if c.state == "running" { p.accent } else { p.text_tertiary }))
                    .child(v_flex().flex_1().min_w_0()
                        .child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(c.names.first().map(|n| n.trim_start_matches('/')).unwrap_or("—").to_owned()))
                        .child(div().truncate().text_xs().text_color(p.text_secondary).child(c.image.clone())))
                    .child(div().w(relative(0.26)).truncate().text_xs().child(ports))
                    .child(div().w(relative(0.29)).truncate().text_color(p.text_secondary).child(c.status.clone())).into_any_element()
            } else if let Some(item) = self.files.items.get(i) {
                let selected = self.selected.contains(&i);
                row.cursor_pointer().when(selected, |d| d.bg(p.selection)).when(!selected, |d| d.hover(move |s| s.bg(p.hover)))
                    .child(div().size(px(15.)).rounded(px(3.)).border_1().border_color(p.accent)
                        .when(selected, |d| d.bg(p.accent).flex().justify_center().items_center().text_color(p.accent_text).child("✓")))
                    .child(v_flex().flex_1().min_w_0()
                        .child(div().truncate().child(item.path.file_name().unwrap_or_default().to_string_lossy().into_owned()))
                        .child(div().truncate().text_xs().text_color(p.text_secondary).child(item.path.parent().unwrap_or(item.path.as_path()).display().to_string())))
                    .child(rf_core::format::size(item.bytes))
                    .on_mouse_down(MouseButton::Left, cx.listener(move |v, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        if v.moving { return; }
                        v.confirm = false;
                        if !v.selected.remove(&i) { v.selected.insert(i); }
                        cx.notify();
                    })).into_any_element()
            } else { div().into_any_element() }
        }).collect()
    }
}

pub(crate) fn button(id: &'static str, text: &'static str, on: bool, p: Palette) -> Stateful<Div> {
    div().id(id).role(Role::Button).aria_label(text).cursor_pointer().px_3().py_1().rounded(theme::RADIUS_SM)
        .bg(if on { p.accent } else { p.pressed }).text_color(if on { p.accent_text } else { p.text })
        .hover(move |d| d.opacity(0.8)).child(text)
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::for_window(window);
        if self.embedded {
            self.scale = window.scale_factor();
            return v_flex().id("cleanly-host").absolute().inset_0().occlude().track_focus(&self.focus)
                .bg(p.card_bg).text_color(p.text).text_sm()
                .child(h_flex().h(px(48.)).px_4().gap_3().items_center()
                    .child(button("exit-cleanly", "‹  Atlas", false, p).on_click(cx.listener(|v, _, w, cx| v.close(w, cx, false))))
                    .child(div().flex_1().font_weight(FontWeight::SEMIBOLD).child("Cleanly"))
                    .when(self.host.is_none(), |d| d.child(button("file-review", "Basic file review", false, p).on_click(cx.listener(|v, _, w, cx| {
                        v.host = None;
                        v.embedded = false;
                        w.focus(&v.focus, cx);
                        v.load(Page::Files(Kind::Temp), cx);
                    })))))
                .child(div().flex_1().flex().justify_center().items_center().child(self.status.clone()))
                .into_any_element();
        }
        let files = matches!(self.page, Page::Files(_));
        let mut bar = h_flex().gap_2().items_center().flex_wrap();
        for (id, label, page) in [
            ("kiri", "Kiri", Page::Engine(Engine::Kiri)),
            ("desktop", "Docker Desktop", Page::Engine(Engine::Desktop)),
            ("temp", t!("Geçici · 7 gün+"), Page::Files(Kind::Temp)),
            ("cache", t!("Tarayıcı önbelleği · 1 gün+"), Page::Files(Kind::Cache)),
            ("downloads", t!("İndirilenler · 30 gün+"), Page::Files(Kind::Downloads)),
        ] {
            if matches!(page, Page::Files(_)) == files {
                bar = bar.child(button(id, label, page == self.page, p).on_click(cx.listener(move |v, _, _, cx| v.load(page, cx))));
            }
        }
        if files && self.root.is_some() {
            bar = bar.child(button("duplicates", t!("Kopyalar"), false, p).on_click(cx.listener(|v, _, w, cx| v.close(w, cx, true))));
        }
        let n = self.files.items.len() + self.containers.len();
        if files && n > 0 && !self.moving {
            bar = bar.child(button("select-files", if self.selected.len() == n { "Clear selection" } else { "Select all" }, false, p)
                .on_click(cx.listener(|v, _, _, cx| {
                    if v.moving { return; }
                    v.confirm = false;
                    if v.selected.len() == v.files.items.len() { v.selected.clear(); }
                    else { v.selected = (0..v.files.items.len()).collect(); }
                    cx.notify();
                })));
        }
        let mut footer = h_flex().gap_2().items_center().px_4().py_3().bg(p.hover);
        if !self.selected.is_empty() && !self.moving {
            let bytes = self.selected.iter().map(|i| self.files.items[*i].bytes).sum();
            footer = footer.child(div().flex_1().child(format!("{} · {}", crate::i18n::items(self.selected.len()), rf_core::format::size(bytes))))
                .when(self.confirm, |d| d.child(button("cancel", t!("İptal"), false, p).on_click(cx.listener(|v, _, _, cx| { v.confirm = false; cx.notify(); }))))
                .child(button("move", if self.confirm { "Confirm permanent deletion" } else { "Delete permanently" }, true, p)
                    .on_click(cx.listener(|v, _, _, cx| v.delete_selected(cx))));
        } else if files {
            let path = self.root.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| t!("Önce bir klasör açın").into());
            footer = footer.child(div().truncate().text_color(p.text_secondary).child(format!("{}: {path}", t!("Kopyalar"))));
        } else {
            footer = footer.child(div().text_color(p.text_secondary).child(match self.page {
                Page::Engine(Engine::Kiri) => r"Kiri  ·  \\.\pipe\kiri",
                _ => r"Docker Desktop  ·  \\.\pipe\dockerDesktopLinuxEngine",
            }));
        }
        div().id("utilities-layer").absolute().inset_0().occlude().flex().items_center().justify_center()
            .bg(hsla(0.,0.,0.,0.35)).track_focus(&self.focus)
            .capture_key_down(cx.listener(|v, e: &KeyDownEvent, w, cx| {
                cx.stop_propagation();
                if !v.moving && e.keystroke.modifiers.control && e.keystroke.key == "a" {
                    v.confirm = false;
                    v.selected = (0..v.files.items.len()).collect();
                    cx.notify();
                }
                if e.keystroke.key == "escape" { v.close(w, cx, false); }
            }))
            .child(v_flex().w(px(860.)).max_w(relative(0.94)).h(px(590.)).max_h(relative(0.9)).rounded(theme::RADIUS)
                .shadow_lg().bg(p.card_bg).text_color(p.text).text_sm().overflow_hidden()
                .child(v_flex().p_4().gap_3()
                    .child(h_flex().gap_2().items_center()
                        .child(div().flex_1().text_lg().font_weight(FontWeight::SEMIBOLD).child(if files { t!("Depolama temizliği") } else { t!("Konteynerler") }))
                        .child(button("reload", t!("Yenile"), false, p).on_click(cx.listener(|v, _, _, cx| v.load(v.page, cx))))
                        .child(button("close", t!("Kapat"), false, p).on_click(cx.listener(|v, _, w, cx| v.close(w, cx, false)))))
                    .child(bar).child(div().text_color(p.text_secondary).child(self.status.clone())))
                .when(!files && n > 0, |d| d.child(h_flex().mx_2().px_3().gap_3().text_xs().text_color(p.text_secondary)
                    .child(div().w(px(8.))).child(div().flex_1().child(t!("Ad ve imaj")))
                    .child(div().w(relative(0.26)).child(t!("Yayınlanan bağlantı noktaları")))
                    .child(div().w(relative(0.29)).child(t!("Durum")))))
                .child(uniform_list("utilities", n, cx.processor(|v, range, window, cx| v.rows(range, window, cx))).track_scroll(&self.scroll).w_full().min_h_0().flex_1().px_2())
                .child(footer)).into_any_element()
    }
}
