use crate::config::{AppConfig, Theme};

struct Palette {
    window_bg: &'static str,
    toolbar_bg: &'static str,
    surface: &'static str,
    surface_hover: &'static str,
    border: &'static str,
    fg: &'static str,
    fg_muted: &'static str,
    accent: &'static str,
    accent_fg: &'static str,
    selection_bg: &'static str,
    selection_fg: &'static str,
}

fn palette_for(theme: Theme) -> Palette {
    match theme {
        Theme::Claro => Palette {
            window_bg: "#f8f9fa",
            toolbar_bg: "#eceff4",
            surface: "#ffffff",
            surface_hover: "#e2e8f0",
            border: "#d8dee9",
            fg: "#1e2028",
            fg_muted: "#5c6370",
            accent: "#3b82f6",
            accent_fg: "#ffffff",
            selection_bg: "#bfdbfe",
            selection_fg: "#1e2028",
        },
        Theme::Oscuro => Palette {
            window_bg: "#18181b",
            toolbar_bg: "#202024",
            surface: "#2a2a30",
            surface_hover: "#35353d",
            border: "#32323a",
            fg: "#e4e4e7",
            fg_muted: "#a1a1aa",
            accent: "#6366f1",
            accent_fg: "#ffffff",
            selection_bg: "#4338ca",
            selection_fg: "#ffffff",
        },
        Theme::Dracula => Palette {
            window_bg: "#282a36",
            toolbar_bg: "#21222c",
            surface: "#343746",
            surface_hover: "#44475a",
            border: "#44475a",
            fg: "#f8f8f2",
            fg_muted: "#9aa5ce",
            accent: "#bd93f9",
            accent_fg: "#21222c",
            selection_bg: "#44475a",
            selection_fg: "#f8f8f2",
        },
        Theme::Catppuccin => Palette {
            window_bg: "#1e1e2e",
            toolbar_bg: "#181825",
            surface: "#313244",
            surface_hover: "#45475a",
            border: "#313244",
            fg: "#cdd6f4",
            fg_muted: "#a6adc8",
            accent: "#cba6f7",
            accent_fg: "#11111b",
            selection_bg: "#45475a",
            selection_fg: "#cdd6f4",
        },
    }
}

pub fn build_css(config: &AppConfig) -> String {
    let p = palette_for(config.theme);
    let effective_size = (config.font_size as f64) * (config.zoom_percent as f64) / 100.0;
    let safe_font = config.font_family.replace('"', "'");

    format!(
        r#"
window.notas-window {{
    background-color: {window_bg};
    color: {fg};
}}

headerbar.notas-header {{
    background-color: {toolbar_bg};
    color: {fg};
    border-bottom: 1px solid {border};
    box-shadow: none;
}}

.toolbar-outer {{
    background-color: {toolbar_bg};
    color: {fg};
    border-bottom: 1px solid {border};
}}

.top-toolbar {{
    background-color: transparent;
    color: {fg};
    padding: 4px 10px;
}}

.toolbar-scroll-arrow {{
    background-image: none;
    background-color: {toolbar_bg};
    color: {fg_muted};
    border: none;
    border-radius: 0px;
    padding: 4px 6px;
    min-width: 22px;
    box-shadow: none;
}}

.toolbar-scroll-arrow:hover {{
    background-color: {surface_hover};
    color: {fg};
}}

.top-toolbar separator {{
    background-color: {border};
    min-width: 1px;
    margin: 6px 6px;
    opacity: 0.5;
}}

.top-toolbar button,
.top-toolbar togglebutton,
.top-toolbar menubutton > button {{
    background-image: none;
    background-color: transparent;
    color: {fg};
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 3px 8px;
    min-height: 24px;
    box-shadow: none;
    transition: background-color 120ms ease, color 120ms ease;
}}

.top-toolbar button:hover,
.top-toolbar togglebutton:hover,
.top-toolbar menubutton > button:hover {{
    background-color: {surface_hover};
}}

.top-toolbar .split-button > button.split-main {{
    border-radius: 6px 0px 0px 6px;
}}

.top-toolbar .split-button > menubutton.split-arrow > button {{
    border-radius: 0px 6px 6px 0px;
    padding: 3px 4px;
    min-width: 18px;
    color: {fg_muted};
}}

.top-toolbar .split-button > menubutton.split-arrow > button:hover {{
    color: {fg};
}}

.top-toolbar togglebutton:checked {{
    background-color: {accent};
    color: {accent_fg};
    border-color: {accent};
}}

.top-toolbar .format-bold label {{
    font-weight: 800;
}}

.top-toolbar .format-italic label {{
    font-style: italic;
    font-family: serif;
}}

.top-toolbar .zoom-label {{
    min-width: 48px;
    font-size: 12px;
    font-weight: 600;
}}

.top-toolbar dropdown > button {{
    background-image: none;
    background-color: transparent;
    color: {fg};
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 3px 8px;
    min-height: 24px;
    box-shadow: none;
}}

.top-toolbar dropdown > button:hover {{
    background-color: {surface_hover};
}}

.font-dropdown popover > contents {{
    min-width: 280px;
}}

.top-toolbar spinbutton {{
    background-color: transparent;
    color: {fg};
    border: 1px solid transparent;
    border-radius: 6px;
    min-height: 24px;
}}

.top-toolbar spinbutton:hover,
.top-toolbar spinbutton:focus-within {{
    background-color: {surface};
    border-color: {border};
}}

.top-toolbar spinbutton text {{
    color: {fg};
    background-color: transparent;
}}

.top-toolbar spinbutton button {{
    border: none;
    border-radius: 0px;
    padding: 2px 6px;
    background-color: transparent;
}}

.top-toolbar spinbutton button:hover {{
    background-color: {surface_hover};
}}

popover.menu contents,
popover > contents {{
    background-color: {toolbar_bg};
    color: {fg};
    border: 1px solid {border};
    border-radius: 8px;
}}

popover listview row {{
    color: {fg};
    padding: 4px 8px;
    border-radius: 4px;
}}

popover listview row:hover,
popover listview row:selected {{
    background-color: {surface_hover};
    color: {fg};
}}

popover button.popover-list-btn {{
    background-image: none;
    background-color: transparent;
    color: {fg};
    border: none;
    border-radius: 5px;
    padding: 6px 10px;
    box-shadow: none;
}}

popover button.popover-list-btn:hover {{
    background-color: {surface_hover};
    color: {fg};
}}

popover .popover-empty {{
    color: {fg_muted};
    padding: 6px 10px;
    font-size: 12px;
}}

scrolledwindow.notas-scroll {{
    background-color: {window_bg};
}}

textview.notas-editor {{
    background-color: {window_bg};
    color: {fg};
    caret-color: {accent};
    font-family: "{safe_font}", sans-serif;
    font-size: {effective_size:.2}pt;
}}

textview.notas-editor text {{
    background-color: {window_bg};
    color: {fg};
    caret-color: {accent};
}}

textview.notas-editor text selection {{
    background-color: {selection_bg};
    color: {selection_fg};
}}

.toolbar-hint {{
    color: {fg_muted};
    font-size: 11px;
}}
"#,
        window_bg = p.window_bg,
        toolbar_bg = p.toolbar_bg,
        surface = p.surface,
        surface_hover = p.surface_hover,
        border = p.border,
        fg = p.fg,
        fg_muted = p.fg_muted,
        accent = p.accent,
        accent_fg = p.accent_fg,
        selection_bg = p.selection_bg,
        selection_fg = p.selection_fg,
        safe_font = safe_font,
        effective_size = effective_size,
    )
}
