//! The window's look: light or dark, accent, tint, material and the other appearance settings,
//! applied from settings and the system.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{App, Context, Global, RenderImage, Window, WindowAppearance};

use super::Workspace;
use crate::explorer::Explorer;
use crate::settings::{Accent, Material, Settings, SettingsStore, ThemeMode};
use crate::theme::{self, ThemePreset};

#[derive(Default)]
struct BlurInFlight(Option<(PathBuf, u8)>);
impl Global for BlurInFlight {}

/// Applies a built-in or custom [`ThemePreset`] directly onto mutable [`Settings`].
pub(crate) fn apply_preset_to_settings(s: &mut Settings, preset: ThemePreset) {
    s.theme_preset = preset;
    let spec = match preset {
        ThemePreset::Default => {
            s.theme = ThemeMode::System;
            s.accent = Accent::Arke;
            s.material = Material::Mica;
            s.window_opacity = 60;
            s.sidebar_opacity = 20;
            s.toolbar_opacity = 15;
            s.pane_opacity = 100;
            s.blur_intensity = 50;
            s.border_highlight = false;
            s.reduce_transparency = false;
            return;
        }
        ThemePreset::Custom => s.custom_theme.clone(),
        other => other.spec(),
    };
    let Some(spec) = spec else {
        return;
    };
    s.theme = if spec.dark {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    if let Some(rgb) = spec.accent_rgb() {
        s.accent = Accent::Color(rgb);
    }
    s.material = Material::from_str_lenient(&spec.material);
    s.window_opacity = spec.window_opacity.min(100);
    s.sidebar_opacity = spec.sidebar_opacity.min(100);
    s.toolbar_opacity = spec.toolbar_opacity.min(100);
    s.pane_opacity = spec.pane_opacity.min(100);
    s.blur_intensity = spec.blur_intensity.min(100);
    s.border_highlight = spec.border_highlight;
    s.reduce_transparency = spec.reduce_transparency;
}

/// Ensures an off-UI-thread blurred [`RenderImage`] exists for `(path, blur_pct)`.
fn ensure_blurred_backdrop(path: PathBuf, blur_pct: u8, cx: &mut App) {
    if blur_pct == 0 || theme::reduce_transparency() {
        return;
    }
    if theme::blurred_backdrop(&path, blur_pct).is_some() {
        return;
    }
    if cx.try_global::<BlurInFlight>().and_then(|g| g.0.as_ref()) == Some(&(path.clone(), blur_pct))
    {
        return;
    }
    cx.set_global(BlurInFlight(Some((path.clone(), blur_pct))));
    let (tx, rx) = flume::bounded::<Option<Arc<RenderImage>>>(1);
    let src = path.clone();
    crate::explorer::spawn_thread("backdrop-blur", move || {
        let rendered = (|| {
            let meta = std::fs::metadata(&src).ok()?;
            if meta.len() > arke_core::filetype::MAX_THUMBNAIL_SOURCE {
                return None;
            }
            let bytes = std::fs::read(&src).ok()?;
            let img = image::load_from_memory(&bytes).ok()?;
            let (w, h) = (img.width(), img.height());
            let resized = if w.max(h) > 960 {
                img.resize(960, 960, image::imageops::FilterType::Triangle)
            } else {
                img
            };
            let sigma = (f32::from(blur_pct) / 100.) * 18. + 1.;
            let blurred = image::imageops::blur(&resized.to_rgba8(), sigma);
            let (bw, bh) = blurred.dimensions();
            let mut bgra = blurred.into_raw();
            for px in bgra.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
            }
            let raw = image::RgbaImage::from_raw(bw, bh, bgra)?;
            Some(Arc::new(RenderImage::new(vec![image::Frame::new(raw)])))
        })();
        let _ = tx.send(rendered);
    });
    cx.spawn(async move |cx| {
        let Ok(image) = rx.recv_async().await else {
            return;
        };
        cx.update(|cx| {
            if cx.try_global::<BlurInFlight>().and_then(|g| g.0.as_ref())
                == Some(&(path.clone(), blur_pct))
            {
                cx.set_global(BlurInFlight(None));
            }
            if let Some(image) = image {
                theme::set_blurred_backdrop(Some((path, blur_pct, image)));
                crate::prefs::note_change(cx);
            }
        });
    })
    .detach();
}

/// Actual accent color for the setting; `None` is the default Arke orange.
pub(crate) fn chosen_accent(accent: crate::settings::Accent) -> Option<u32> {
    match accent {
        crate::settings::Accent::Arke => None,
        // Fall back to the default if the system color cannot be read.
        crate::settings::Accent::Windows => crate::platform::sys::system_accent(),
        crate::settings::Accent::Color(color) => Some(color),
    }
}

/// Applies light/dark mode and accent. Mode priority: ARKE_THEME, then settings, then system.
/// With Mica the window frame follows too, so Mica picks up the same color.
pub(crate) fn apply_theme(window: &mut Window, cx: &mut App) {
    let forced = std::env::var("ARKE_THEME")
        .ok()
        .and_then(|v| match v.as_str() {
            "light" => Some(false),
            "dark" => Some(true),
            _ => None,
        });
    let look = SettingsStore::global(cx).read(cx).settings.clone();
    let accent = chosen_accent(look.accent);
    // Before the accent and tint: they are worked out against the dark palette.
    let preset_spec = match look.theme_preset {
        ThemePreset::Default => None,
        ThemePreset::Custom => look.custom_theme.clone(),
        other => other.spec(),
    };
    theme::set_dark_gray(look.dark_shade == crate::settings::DarkShade::Gray);
    theme::set_palette_override(preset_spec.as_ref());
    theme::set_reduce_transparency(look.reduce_transparency);
    theme::set_window_opacity(look.window_opacity);
    theme::set_sidebar_opacity(look.sidebar_opacity);
    theme::set_toolbar_opacity(look.toolbar_opacity);
    theme::set_pane_opacity(look.pane_opacity);
    theme::set_blur_intensity(look.blur_intensity);
    theme::set_border_highlight(look.border_highlight);
    theme::set_background_blur(look.background_blur);
    theme::set_sidebar_collapsed(look.sidebar_collapsed);
    theme::set_accent(accent);
    theme::set_tint(match look.tint {
        crate::settings::Tint::None
        | crate::settings::Tint::Paper
        | crate::settings::Tint::White => None,
        crate::settings::Tint::Accent => Some(accent.unwrap_or(theme::ARKE_ACCENT)),
        crate::settings::Tint::Color(color) => Some(color),
    });
    // The sidebar and top bar in the file list's color (#576).
    theme::set_frame_paper(look.tint == crate::settings::Tint::Paper);
    // The file list in pure white in the light theme.
    theme::set_white_paper(look.tint == crate::settings::Tint::White);
    crate::prefs::apply(&look, cx);
    theme::set_font(&look.font);
    theme::set_scale(look.ui_scale);
    theme::set_sidebar_base(look.sidebar_width);
    theme::set_density(look.density);
    theme::set_backdrop(look.background_image.clone().map(|path| {
        (
            path,
            f32::from(look.background_opacity.clamp(5, 100)) / 100.,
        )
    }));
    if let Some(path) = look.background_image.clone()
        && look.background_blur > 0
    {
        ensure_blurred_backdrop(path, look.background_blur, cx);
    }
    let effective_material = resolve_backdrop_material(&look);
    theme::set_mica(effective_material != Material::Solid);
    theme::set_acrylic(effective_material == Material::Acrylic);
    theme::set_transparent_glass(effective_material == Material::TransparentGlass);
    window.set_background_appearance(window_appearance(effective_material));
    let chosen = match SettingsStore::global(cx).read(cx).settings.theme {
        crate::settings::ThemeMode::Light => Some(false),
        crate::settings::ThemeMode::Dark => Some(true),
        crate::settings::ThemeMode::System => None,
    };
    // Run as another account than the desktop's, "System" is the desktop's (#1118).
    let dark = forced
        .or(chosen)
        .or_else(|| crate::platform::sys::desktop_user_light_theme().map(|light| !light))
        .unwrap_or_else(|| is_dark(window.appearance()));
    if dark != theme::is_dark() {
        theme::set_dark(dark);
        window.refresh();
    }
    if theme::mica()
        && let Some(hwnd) = Explorer::owner_from(window)
    {
        crate::platform::sys::set_dark_frame(hwnd, dark);
    }
}

/// Applies graceful OS & Reduce Transparency fallbacks to the configured DWM backdrop material.
fn resolve_backdrop_material(look: &crate::settings::Settings) -> Material {
    if look.reduce_transparency {
        return Material::Solid;
    }
    match look.material {
        Material::MicaAlt
            if crate::platform::sys::supports_tabbed_backdrop() && theme::mica_available() =>
        {
            Material::MicaAlt
        }
        Material::Mica | Material::MicaAlt if theme::mica_available() => Material::Mica,
        Material::Acrylic if theme::blur_available() || theme::mica_available() => {
            Material::Acrylic
        }
        Material::TransparentGlass if theme::blur_available() => Material::TransparentGlass,
        _ => Material::Solid,
    }
}

fn window_appearance(material: Material) -> gpui::WindowBackgroundAppearance {
    match material {
        Material::Solid => gpui::WindowBackgroundAppearance::Opaque,
        Material::Mica => gpui::WindowBackgroundAppearance::MicaBackdrop,
        Material::MicaAlt => gpui::WindowBackgroundAppearance::MicaAltBackdrop,
        Material::Acrylic => {
            if crate::platform::sys::supports_tabbed_backdrop() && theme::mica_available() {
                gpui::WindowBackgroundAppearance::AcrylicBackdrop
            } else {
                gpui::WindowBackgroundAppearance::Blurred
            }
        }
        Material::TransparentGlass => gpui::WindowBackgroundAppearance::Transparent,
    }
}

const fn is_dark(appearance: WindowAppearance) -> bool {
    matches!(
        appearance,
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

impl Workspace {
    /// Applies the configured mode and accent, and repaints everything if it differs from what this
    /// window last drew. The look is app-wide, so another window may have applied it first.
    pub(super) fn sync_look(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        apply_theme(window, cx);
        let look = theme::look();
        if look != self.look_seen {
            self.look_seen = look;
            window.refresh();
        }
    }
}
