//! Background hash-based Duplicate File Finder overlay (`find_duplicates`).
//!
//! Scans the active folder or selected local fixed drives off the UI thread (`crate::duplicates`),
//! groups byte-identical files by SHA-256, lets the user review and toggle duplicate copies, and
//! deletes checked files safely to the Recycle Bin (`Shell::trash`).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use arke_core::format::format_size;
use gpui::{
    App, ClickEvent, Context, EventEmitter, FocusHandle, Focusable, MouseDownEvent, ScrollHandle,
    Window, div, prelude::*,
};
use rust_i18n::t;

use crate::a11y::A11yExt as _;
use crate::components::{Button, ButtonVariant, Checkbox, Dialog, DialogWidth};
use crate::duplicates::{DuplicateGroup, ScanUpdate};
use crate::explorer::Explorer;
use crate::shell::{Shell, WindowRef};
use crate::theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DuplicatesEvent {
    Close,
}

impl EventEmitter<DuplicatesEvent> for DuplicatesOverlay {}

/// Interactive Duplicate File Finder panel rendered over [`super::Workspace`].
pub(super) struct DuplicatesOverlay {
    current_dir: PathBuf,
    available_drives: Vec<PathBuf>,
    selected_roots: HashSet<PathBuf>,
    use_current_only: bool,
    scanning: bool,
    scanned_files: usize,
    hashed_candidates: usize,
    groups: Vec<DuplicateGroup>,
    checked: HashSet<PathBuf>,
    cancel: Option<Arc<AtomicBool>>,
    shell: Arc<dyn Shell>,
    owner: Option<WindowRef>,
    trashing: bool,
    status: Option<String>,
    scan_seq: usize,
    scroll: ScrollHandle,
    focus: FocusHandle,
}

impl Focusable for DuplicatesOverlay {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Drop for DuplicatesOverlay {
    fn drop(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

impl DuplicatesOverlay {
    pub(super) fn new(
        current_dir: PathBuf,
        available_drives: Vec<PathBuf>,
        shell: Arc<dyn Shell>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut selected_roots = HashSet::new();
        selected_roots.insert(current_dir.clone());
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let owner = Explorer::owner_from(window);
        Self {
            current_dir,
            available_drives,
            selected_roots,
            use_current_only: true,
            scanning: false,
            scanned_files: 0,
            hashed_candidates: 0,
            groups: Vec::new(),
            checked: HashSet::new(),
            cancel: None,
            shell,
            owner,
            trashing: false,
            status: None,
            scan_seq: 0,
            scroll: ScrollHandle::new(),
            focus,
        }
    }

    fn active_roots(&self) -> Vec<PathBuf> {
        if self.use_current_only {
            vec![self.current_dir.clone()]
        } else {
            self.available_drives
                .iter()
                .filter(|d| self.selected_roots.contains(*d))
                .cloned()
                .collect()
        }
    }

    fn start_scan(&mut self, cx: &mut Context<Self>) {
        if self.scanning {
            return;
        }
        let roots = self.active_roots();
        if roots.is_empty() {
            self.status = Some(t!("duplicates.pick_scope").into_owned());
            cx.notify();
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.cancel = Some(Arc::clone(&cancel));
        self.scanning = true;
        self.scan_seq += 1;
        self.scanned_files = 0;
        self.hashed_candidates = 0;
        self.groups.clear();
        self.checked.clear();
        self.status = None;
        let (tx, rx) = flume::unbounded::<ScanUpdate>();
        crate::explorer::spawn_thread("duplicate-scan", move || {
            crate::duplicates::run_scan(&roots, &cancel, &tx);
        });
        cx.spawn(async move |this, cx| {
            while let Ok(update) = rx.recv_async().await {
                let done = matches!(update, ScanUpdate::Finished { .. });
                let _ = this.update(cx, |this, cx| {
                    this.apply_update(update, cx);
                });
                if done {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    fn apply_update(&mut self, update: ScanUpdate, cx: &mut Context<Self>) {
        match update {
            ScanUpdate::Progress {
                scanned_files,
                hashed_candidates,
            } => {
                self.scanned_files = scanned_files;
                self.hashed_candidates = hashed_candidates;
            }
            ScanUpdate::Finished {
                groups,
                scanned_files,
                cancelled,
            } => {
                self.scanning = false;
                self.cancel = None;
                self.scanned_files = scanned_files;
                self.checked.clear();
                for g in &groups {
                    // Preserve copy [0] by default; check copies 1..N for safe review.
                    for dup in g.paths.iter().skip(1) {
                        self.checked.insert(dup.clone());
                    }
                }
                self.groups = groups;
                if cancelled {
                    self.status = Some(t!("duplicates.cancelled").into_owned());
                } else if self.groups.is_empty() {
                    self.status = Some(t!("duplicates.none_found").into_owned());
                } else {
                    self.status = Some(
                        t!(
                            "duplicates.summary",
                            groups = self.groups.len(),
                            size = format_size(self.total_reclaimable())
                        )
                        .into_owned(),
                    );
                }
            }
        }
        cx.notify();
    }

    fn stop_scan(&mut self, cx: &mut Context<Self>) {
        if let Some(cancel) = &self.cancel {
            cancel.store(true, Ordering::Relaxed);
        }
        cx.notify();
    }

    fn select_all_duplicates(&mut self, cx: &mut Context<Self>) {
        self.checked.clear();
        for g in &self.groups {
            for dup in g.paths.iter().skip(1) {
                self.checked.insert(dup.clone());
            }
        }
        cx.notify();
    }

    fn clear_checked(&mut self, cx: &mut Context<Self>) {
        self.checked.clear();
        cx.notify();
    }

    fn trash_checked(&mut self, cx: &mut Context<Self>) {
        if self.trashing || self.checked.is_empty() {
            return;
        }
        let targets: Vec<PathBuf> = self.checked.iter().cloned().collect();
        let shell = Arc::clone(&self.shell);
        let owner = self.owner;
        self.trashing = true;
        self.status = None;
        let (tx, rx) = flume::bounded::<(Vec<PathBuf>, Result<(), String>)>(1);
        crate::explorer::spawn_thread("duplicate-trash", move || {
            let op = crate::shell::FileOp::Delete {
                paths: targets.clone(),
                recycle: true,
            };
            let result = shell
                .file_op(&op, owner)
                .map(|_| ())
                .map_err(|e| e.to_string());
            let _ = tx.send((targets, result));
        });
        cx.spawn(async move |this, cx| {
            let Ok((targets, result)) = rx.recv_async().await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.trashing = false;
                match result {
                    Ok(()) => {
                        let removed: HashSet<PathBuf> = targets.iter().cloned().collect();
                        for g in &mut this.groups {
                            g.paths.retain(|p| !removed.contains(p));
                        }
                        this.groups.retain(|g| g.paths.len() >= 2);
                        for p in &removed {
                            this.checked.remove(p);
                        }
                        this.status = Some(
                            t!("duplicates.trashed_count", count = targets.len()).into_owned(),
                        );
                    }
                    Err(err) => {
                        this.status = Some(err);
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn total_reclaimable(&self) -> u64 {
        self.groups
            .iter()
            .map(DuplicateGroup::reclaimable_bytes)
            .sum()
    }
}

impl Render for DuplicatesOverlay {
    #[expect(
        clippy::too_many_lines,
        reason = "single overlay dialog view combining scope header, scan progress, and group list"
    )]
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let reclaimable = format_size(self.total_reclaimable());
        let selected_count = self.checked.len();
        let panel_w = theme::dialog_w_wide() + theme::s_32() * 6.;

        let view = cx.entity().downgrade();
        let scope_view = view.clone();
        let scope_pills = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(theme::s_8())
            .child(
                Checkbox::new(
                    "dup-scope-drives",
                    t!("duplicates.drives").into_owned(),
                    !self.use_current_only,
                )
                .key_stop()
                .on_toggle(move |drives, _, cx| {
                    let _ = scope_view.update(cx, |this, cx| {
                        this.use_current_only = !drives;
                        cx.notify();
                    });
                }),
            );

        let drive_chips = (!self.use_current_only).then(|| {
            div().flex().flex_wrap().gap(theme::s_8()).children(
                self.available_drives.iter().enumerate().map(|(ix, drive)| {
                    let active = self.selected_roots.contains(drive);
                    let d_path = drive.clone();
                    let view = view.clone();
                    Checkbox::new(("dup-drive", ix), drive.display().to_string(), active)
                        .key_stop()
                        .on_toggle(move |checked, _, cx| {
                            let d_path = d_path.clone();
                            let _ = view.update(cx, |this, cx| {
                                if checked {
                                    this.selected_roots.insert(d_path);
                                } else {
                                    this.selected_roots.remove(&d_path);
                                }
                                cx.notify();
                            });
                        })
                }),
            )
        });

        let summary_text = if self.scanning {
            t!(
                "duplicates.scanning",
                files = self.scanned_files,
                hashed = self.hashed_candidates
            )
            .into_owned()
        } else {
            t!(
                "duplicates.summary",
                groups = self.groups.len(),
                size = reclaimable
            )
            .into_owned()
        };

        let mut list_content = div().flex().flex_col().gap(theme::s_12());
        for (g_ix, group) in self.groups.iter().enumerate() {
            let group_size = format_size(group.file_size);
            let mut rows = div()
                .flex()
                .flex_col()
                .gap(theme::s_4())
                .p(theme::s_12())
                .rounded(theme::r_8())
                .border_1()
                .border_color(theme::line())
                .bg(theme::card())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(theme::fs_12())
                        .text_color(theme::text_muted())
                        .child(format!(
                            "{} · {} ({})",
                            group_size,
                            t!("duplicates.copies", count = group.paths.len()),
                            &group.hash_hex[..10]
                        )),
                );
            for (p_ix, path) in group.paths.iter().enumerate() {
                let checked = self.checked.contains(path);
                let p_clone = path.clone();
                let label = path.display().to_string();
                let view = view.clone();
                rows = rows.child(
                    Checkbox::new(("dup-row", g_ix * 1000 + p_ix), label, checked)
                        .key_stop()
                        .on_toggle(move |next, _, cx| {
                            let p_clone = p_clone.clone();
                            let _ = view.update(cx, |this, cx| {
                                if next {
                                    this.checked.insert(p_clone);
                                } else {
                                    this.checked.remove(&p_clone);
                                }
                                cx.notify();
                            });
                        }),
                );
            }
            list_content = list_content.child(rows);
        }

        let footer = div()
            .key_context(crate::components::dialog::BUTTONS_CONTEXT)
            .flex()
            .items_center()
            .justify_between()
            .gap(theme::s_8())
            .pt(theme::s_8())
            .border_t_1()
            .border_color(theme::line())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme::s_8())
                    .child(
                        Button::new(
                            "dup-select-all",
                            t!("duplicates.select_copies").into_owned(),
                        )
                        .key_stop()
                        .variant(ButtonVariant::Standard)
                        .disabled(self.groups.is_empty() || self.trashing || self.scanning)
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.select_all_duplicates(cx);
                            },
                        )),
                    )
                    .child(
                        Button::new("dup-clear", t!("duplicates.clear_selection").into_owned())
                            .key_stop()
                            .variant(ButtonVariant::Quiet)
                            .disabled(self.checked.is_empty() || self.trashing || self.scanning)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.clear_checked(cx);
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(theme::s_8())
                    .child(
                        Button::new(
                            "dup-trash",
                            t!("duplicates.trash_selected", count = selected_count).into_owned(),
                        )
                        .key_stop()
                        .variant(ButtonVariant::Danger)
                        .disabled(selected_count == 0 || self.trashing || self.scanning)
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                this.trash_checked(cx);
                            },
                        )),
                    )
                    .child(
                        Button::new("dup-close", t!("duplicates.close").into_owned())
                            .key_stop()
                            .variant(ButtonVariant::Quiet)
                            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                                cx.emit(DuplicatesEvent::Close);
                            })),
                    ),
            );

        Dialog::new("duplicates-dialog", t!("cmd.find_duplicates"))
            .width(DialogWidth::Form)
            .focus_scope(&self.focus)
            .on_dismiss(cx.listener(|_, _: &MouseDownEvent, _, cx| {
                cx.emit(DuplicatesEvent::Close);
            }))
            .on_key_down(cx.listener(|_, e: &gpui::KeyDownEvent, _, cx| {
                if e.keystroke.key == "escape" {
                    cx.emit(DuplicatesEvent::Close);
                    cx.stop_propagation();
                }
            }))
            .w(panel_w)
            .max_h(theme::scaled_px(620.))
            .child(scope_pills)
            .children(drive_chips)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(theme::s_8())
                    .child(
                        div()
                            .text_size(theme::fs_12())
                            .text_color(theme::text_muted())
                            .child(summary_text),
                    )
                    .child(
                        Button::new(
                            "dup-scan",
                            if self.scanning {
                                t!("duplicates.stop").into_owned()
                            } else {
                                t!("duplicates.scan").into_owned()
                            },
                        )
                        .key_stop()
                        .variant(if self.scanning {
                            ButtonVariant::Danger
                        } else {
                            ButtonVariant::Primary
                        })
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _, cx| {
                                if this.scanning {
                                    this.stop_scan(cx);
                                } else {
                                    this.start_scan(cx);
                                }
                            },
                        )),
                    ),
            )
            .children(self.status.as_ref().map(|msg| {
                div()
                    .id(("duplicates-status", self.scan_seq))
                    .a11y(gpui::Role::Status, msg.clone())
                    .text_size(theme::fs_12())
                    .text_color(theme::text_subtle())
                    .child(msg.clone())
            }))
            .child(
                div()
                    .id("duplicates-scroll")
                    .flex_1()
                    .min_h(theme::scaled_px(220.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(list_content),
            )
            .buttons(footer)
    }
}
