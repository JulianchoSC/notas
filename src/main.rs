mod config;
mod markdown;
mod theme;

use config::{AppConfig, Theme};
use gtk4::gdk::{Display, Key, ModifierType};
use gtk4::gio;
use gtk4::glib::translate::IntoGlib;
use gtk4::glib::{self, Propagation};
use gtk4::pango;
use gtk4::prelude::*;
use gtk4::{
    Adjustment, AlertDialog, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider,
    DropDown, EventControllerKey, EventControllerScroll, EventControllerScrollFlags, FileDialog,
    FileFilter, Label, ListItem, MenuButton, Orientation, PolicyType, Popover, PropagationPhase,
    PropertyExpression, Revealer, RevealerTransitionType, ScrolledWindow, SearchEntry, Separator,
    SignalListItemFactory, SpinButton, StringList, StringObject, TextBuffer, TextIter,
    TextSearchFlags, TextTag, TextView, ToggleButton, WrapMode, STYLE_PROVIDER_PRIORITY_USER,
};
use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

const APP_ID: &str = "com.notas.app";

struct AppState {
    config: AppConfig,
    current_file: Option<PathBuf>,
    modified: bool,
    active_bold: bool,
    active_italic: bool,
    loading_file: bool,
    force_close: bool,
}

struct SearchState {
    matches: Vec<(i32, i32)>,
    current_index: Option<usize>,
}

fn main() -> glib::ExitCode {
    let app = Application::builder().application_id(APP_ID).build();
    app.connect_activate(build_ui);
    app.run()
}

fn build_ui(app: &Application) {
    let initial_config = AppConfig::load();

    let state = Rc::new(RefCell::new(AppState {
        config: initial_config.clone(),
        current_file: None,
        modified: false,
        active_bold: false,
        active_italic: false,
        loading_file: false,
        force_close: false,
    }));

    let syncing_ui = Rc::new(Cell::new(false));

    // CSS provider for theme + typography
    let css_provider = CssProvider::new();
    css_provider.load_from_data(&theme::build_css(&initial_config));
    if let Some(display) = Display::default() {
        gtk4::style_context_add_provider_for_display(
            &display,
            &css_provider,
            STYLE_PROVIDER_PRIORITY_USER,
        );
    }

    let apply_style = {
        let css_provider = css_provider.clone();
        let state = state.clone();
        Rc::new(move || {
            let st = state.borrow();
            css_provider.load_from_data(&theme::build_css(&st.config));
            st.config.save();
        })
    };

    // Main window
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Notas — Sin título")
        .default_width(980)
        .default_height(680)
        .build();
    window.set_size_request(260, 220);
    window.add_css_class("notas-window");

    let update_title = {
        let window = window.clone();
        let state = state.clone();
        Rc::new(move || {
            let st = state.borrow();
            let name = st
                .current_file
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .unwrap_or("Sin título");
            let marker = if st.modified { " *" } else { "" };
            window.set_title(Some(&format!("Notas — {name}{marker}")));
        })
    };

    // Root container
    let root_box = GtkBox::new(Orientation::Vertical, 0);

    // Top toolbar wrapped in a Revealer for smooth slide animation (Ctrl + Tab)
    let revealer = Revealer::builder()
        .transition_type(RevealerTransitionType::SlideDown)
        .transition_duration(260)
        .reveal_child(true)
        .build();

    let toolbar = GtkBox::new(Orientation::Horizontal, 6);
    toolbar.add_css_class("top-toolbar");

    // --- File split buttons ---
    // Abrir + recientes
    let open_split = GtkBox::new(Orientation::Horizontal, 0);
    open_split.add_css_class("split-button");

    let open_btn = Button::with_label("Abrir");
    open_btn.add_css_class("split-main");
    open_btn.set_tooltip_text(Some("Abrir nota (Ctrl+O)"));

    let recent_list_box = GtkBox::new(Orientation::Vertical, 2);
    recent_list_box.set_margin_top(4);
    recent_list_box.set_margin_bottom(4);
    recent_list_box.set_margin_start(4);
    recent_list_box.set_margin_end(4);

    let recent_popover = Popover::new();
    recent_popover.set_child(Some(&recent_list_box));

    let open_arrow_btn = MenuButton::builder()
        .icon_name("pan-down-symbolic")
        .popover(&recent_popover)
        .tooltip_text("Archivos recientes")
        .build();
    open_arrow_btn.add_css_class("split-arrow");

    open_split.append(&open_btn);
    open_split.append(&open_arrow_btn);

    // Guardar + Guardar como
    let save_split = GtkBox::new(Orientation::Horizontal, 0);
    save_split.add_css_class("split-button");

    let save_btn = Button::with_label("Guardar");
    save_btn.add_css_class("split-main");
    save_btn.set_tooltip_text(Some("Guardar (Ctrl+S)"));

    let save_menu_box = GtkBox::new(Orientation::Vertical, 2);
    save_menu_box.set_margin_top(4);
    save_menu_box.set_margin_bottom(4);
    save_menu_box.set_margin_start(4);
    save_menu_box.set_margin_end(4);

    let save_as_label = Label::new(Some("Guardar como…"));
    save_as_label.set_xalign(0.0);
    let save_as_menu_btn = Button::new();
    save_as_menu_btn.set_child(Some(&save_as_label));
    save_as_menu_btn.add_css_class("popover-list-btn");
    save_as_menu_btn.set_tooltip_text(Some("Guardar como .md o .txt (Ctrl+Shift+S)"));
    save_menu_box.append(&save_as_menu_btn);

    let save_popover = Popover::new();
    save_popover.set_child(Some(&save_menu_box));

    let save_arrow_btn = MenuButton::builder()
        .icon_name("pan-down-symbolic")
        .popover(&save_popover)
        .tooltip_text("Más opciones de guardado")
        .build();
    save_arrow_btn.add_css_class("split-arrow");

    save_split.append(&save_btn);
    save_split.append(&save_arrow_btn);

    toolbar.append(&open_split);
    toolbar.append(&save_split);
    toolbar.append(&Separator::new(Orientation::Vertical));

    // --- Formatting buttons ---
    let bold_btn = ToggleButton::with_label("B");
    bold_btn.add_css_class("format-bold");
    bold_btn.set_tooltip_text(Some("Negrita (Ctrl+B)"));

    let italic_btn = ToggleButton::with_label("I");
    italic_btn.add_css_class("format-italic");
    italic_btn.set_tooltip_text(Some("Cursiva (Ctrl+I)"));

    toolbar.append(&bold_btn);
    toolbar.append(&italic_btn);
    toolbar.append(&Separator::new(Orientation::Vertical));

    // --- Font family dropdown ---
    let mut font_names: Vec<String> = window
        .pango_context()
        .list_families()
        .into_iter()
        .map(|f| f.name().to_string())
        .collect();
    font_names.sort_unstable_by_key(|a| a.to_lowercase());
    font_names.dedup();
    if font_names.is_empty() {
        font_names.push("Sans".to_string());
    }
    if !font_names.iter().any(|f| f == &initial_config.font_family) {
        font_names.insert(0, initial_config.font_family.clone());
    }

    let font_str_refs: Vec<&str> = font_names.iter().map(|s| s.as_str()).collect();
    let font_model = StringList::new(&font_str_refs);
    let font_expr = PropertyExpression::new(
        StringObject::static_type(),
        gtk4::Expression::NONE,
        "string",
    );
    let font_dropdown = DropDown::new(Some(font_model), Some(font_expr));
    font_dropdown.add_css_class("font-dropdown");
    font_dropdown.set_enable_search(true);
    font_dropdown.set_tooltip_text(Some("Tipo de fuente"));

    // Preview each font in its own typeface inside the dropdown list
    let font_list_factory = SignalListItemFactory::new();
    font_list_factory.connect_setup(|_, list_item| {
        let label = Label::new(None);
        label.set_xalign(0.0);
        label.set_ellipsize(pango::EllipsizeMode::End);
        label.set_width_chars(26);
        if let Some(item) = list_item.downcast_ref::<ListItem>() {
            item.set_child(Some(&label));
        }
    });
    font_list_factory.connect_bind(|_, list_item| {
        if let Some(item) = list_item.downcast_ref::<ListItem>() {
            if let (Some(string_obj), Some(label)) = (
                item.item().and_downcast::<StringObject>(),
                item.child().and_downcast::<Label>(),
            ) {
                let family = string_obj.string();
                label.set_text(&family);
                let mut desc = pango::FontDescription::new();
                desc.set_family(&family);
                let attrs = pango::AttrList::new();
                attrs.insert(pango::AttrFontDesc::new(&desc));
                label.set_attributes(Some(&attrs));
            }
        }
    });
    font_dropdown.set_list_factory(Some(&font_list_factory));

    if let Some(pos) = font_names
        .iter()
        .position(|f| f == &initial_config.font_family)
    {
        font_dropdown.set_selected(pos as u32);
    }

    // --- Font size SpinButton ---
    let size_adj = Adjustment::new(
        initial_config.font_size as f64,
        8.0,
        72.0,
        1.0,
        4.0,
        0.0,
    );
    let size_spin = SpinButton::new(Some(&size_adj), 1.0, 0);
    size_spin.set_tooltip_text(Some("Tamaño de letra (pt)"));
    size_spin.set_width_chars(3);

    toolbar.append(&font_dropdown);
    toolbar.append(&size_spin);
    toolbar.append(&Separator::new(Orientation::Vertical));

    // --- Zoom controls ---
    let zoom_out_btn = Button::with_label("−");
    zoom_out_btn.set_tooltip_text(Some("Alejar (Ctrl+-)"));

    let zoom_reset_btn = Button::with_label(&format!("{}%", initial_config.zoom_percent));
    zoom_reset_btn.add_css_class("zoom-label");
    zoom_reset_btn.set_tooltip_text(Some("Restablecer zoom al 100% (Ctrl+0)"));

    let zoom_in_btn = Button::with_label("+");
    zoom_in_btn.set_tooltip_text(Some("Acercar (Ctrl++)"));

    toolbar.append(&zoom_out_btn);
    toolbar.append(&zoom_reset_btn);
    toolbar.append(&zoom_in_btn);

    // Spacer to push Search & Theme selector to the right
    let spacer = GtkBox::new(Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    toolbar.append(&spacer);

    // --- Search toggle button (magnifying glass) ---
    let search_toggle_btn = ToggleButton::builder()
        .icon_name("system-search-symbolic")
        .tooltip_text("Buscar texto (Ctrl+F)")
        .build();
    toolbar.append(&search_toggle_btn);

    // --- Theme dropdown ---
    let theme_labels: Vec<&str> = Theme::ALL.iter().map(|t| t.label()).collect();
    let theme_model = StringList::new(&theme_labels);
    let theme_dropdown = DropDown::new(Some(theme_model), gtk4::Expression::NONE);
    theme_dropdown.set_selected(initial_config.theme.to_index());
    theme_dropdown.set_tooltip_text(Some("Tema (Ctrl+Tab para ocultar barra)"));

    toolbar.append(&theme_dropdown);

    // Scrollable wrapper with overflow arrows for narrow windows
    let toolbar_outer = GtkBox::new(Orientation::Horizontal, 0);
    toolbar_outer.add_css_class("toolbar-outer");

    let left_arrow_btn = Button::from_icon_name("pan-start-symbolic");
    left_arrow_btn.add_css_class("toolbar-scroll-arrow");
    left_arrow_btn.set_tooltip_text(Some("Desplazar barra a la izquierda"));
    left_arrow_btn.set_visible(false);

    let right_arrow_btn = Button::from_icon_name("pan-end-symbolic");
    right_arrow_btn.add_css_class("toolbar-scroll-arrow");
    right_arrow_btn.set_tooltip_text(Some("Desplazar barra a la derecha"));
    right_arrow_btn.set_visible(false);

    let toolbar_scroll = ScrolledWindow::builder()
        .hscrollbar_policy(PolicyType::External)
        .vscrollbar_policy(PolicyType::Never)
        .propagate_natural_width(false)
        .propagate_natural_height(true)
        .hexpand(true)
        .child(&toolbar)
        .build();

    let hadj = toolbar_scroll.hadjustment();
    let update_overflow_arrows = {
        let hadj = hadj.clone();
        let left_arrow_btn = left_arrow_btn.clone();
        let right_arrow_btn = right_arrow_btn.clone();
        Rc::new(move || {
            let val = hadj.value();
            let page = hadj.page_size();
            let upper = hadj.upper();
            left_arrow_btn.set_visible(val > 0.5);
            right_arrow_btn.set_visible(upper - (val + page) > 0.5);
        })
    };

    {
        let update = update_overflow_arrows.clone();
        hadj.connect_value_notify(move |_| update());
    }
    {
        let update = update_overflow_arrows.clone();
        hadj.connect_upper_notify(move |_| update());
    }
    {
        let update = update_overflow_arrows.clone();
        hadj.connect_page_size_notify(move |_| update());
    }
    {
        let hadj = hadj.clone();
        left_arrow_btn.connect_clicked(move |_| {
            let target = (hadj.value() - 140.0).max(0.0);
            hadj.set_value(target);
        });
    }
    {
        let hadj = hadj.clone();
        right_arrow_btn.connect_clicked(move |_| {
            let max_val = (hadj.upper() - hadj.page_size()).max(0.0);
            let target = (hadj.value() + 140.0).min(max_val);
            hadj.set_value(target);
        });
    }

    // Mouse wheel scrolls the top toolbar horizontally when hovering over it
    let toolbar_scroll_ctrl = EventControllerScroll::new(EventControllerScrollFlags::BOTH_AXES);
    {
        let hadj = hadj.clone();
        toolbar_scroll_ctrl.connect_scroll(move |ctrl, dx, dy| {
            if ctrl.current_event_state().contains(ModifierType::CONTROL_MASK) {
                return Propagation::Proceed;
            }
            let max_val = (hadj.upper() - hadj.page_size()).max(0.0);
            if max_val <= 0.5 {
                return Propagation::Proceed;
            }
            let delta = if dx.abs() > dy.abs() { dx } else { dy };
            let target = (hadj.value() + delta * 48.0).clamp(0.0, max_val);
            hadj.set_value(target);
            Propagation::Stop
        });
    }
    toolbar_outer.add_controller(toolbar_scroll_ctrl);

    // Prevent mouse wheel scrolling over the font-size SpinButton from changing the value
    // (still allowing horizontal scroll of the toolbar when it overflows)
    let spin_block_scroll = EventControllerScroll::new(EventControllerScrollFlags::BOTH_AXES);
    spin_block_scroll.set_propagation_phase(PropagationPhase::Capture);
    {
        let hadj = hadj.clone();
        spin_block_scroll.connect_scroll(move |ctrl, dx, dy| {
            if ctrl.current_event_state().contains(ModifierType::CONTROL_MASK) {
                return Propagation::Proceed;
            }
            let max_val = (hadj.upper() - hadj.page_size()).max(0.0);
            if max_val > 0.5 {
                let delta = if dx.abs() > dy.abs() { dx } else { dy };
                let target = (hadj.value() + delta * 48.0).clamp(0.0, max_val);
                hadj.set_value(target);
            }
            Propagation::Stop
        });
    }
    size_spin.add_controller(spin_block_scroll);

    toolbar_outer.append(&left_arrow_btn);
    toolbar_outer.append(&toolbar_scroll);
    toolbar_outer.append(&right_arrow_btn);

    revealer.set_child(Some(&toolbar_outer));
    root_box.append(&revealer);

    // --- Search bar wrapped in a Revealer (Ctrl + F) ---
    let search_revealer = Revealer::builder()
        .transition_type(RevealerTransitionType::SlideDown)
        .transition_duration(200)
        .reveal_child(false)
        .build();

    let search_bar = GtkBox::new(Orientation::Horizontal, 6);
    search_bar.add_css_class("search-bar");

    let search_entry = SearchEntry::builder()
        .placeholder_text("Buscar en la nota…")
        .hexpand(true)
        .build();

    let match_count_label = Label::new(None);
    match_count_label.add_css_class("search-count");
    match_count_label.set_xalign(0.5);

    let case_btn = ToggleButton::with_label("Aa");
    case_btn.set_tooltip_text(Some("Distinguir mayúsculas y minúsculas"));

    let prev_match_btn = Button::from_icon_name("go-up-symbolic");
    prev_match_btn.set_tooltip_text(Some("Coincidencia anterior (Shift+Enter)"));

    let next_match_btn = Button::from_icon_name("go-down-symbolic");
    next_match_btn.set_tooltip_text(Some("Siguiente coincidencia (Enter)"));

    let close_search_btn = Button::from_icon_name("window-close-symbolic");
    close_search_btn.set_tooltip_text(Some("Cerrar búsqueda (Esc)"));

    search_bar.append(&search_entry);
    search_bar.append(&match_count_label);
    search_bar.append(&case_btn);
    search_bar.append(&prev_match_btn);
    search_bar.append(&next_match_btn);
    search_bar.append(&close_search_btn);

    search_revealer.set_child(Some(&search_bar));
    root_box.append(&search_revealer);

    // --- Text Editor ---
    let buffer = TextBuffer::new(None);
    let bold_tag = TextTag::builder()
        .name("bold")
        .weight(pango::Weight::Bold.into_glib())
        .build();
    let italic_tag = TextTag::builder()
        .name("italic")
        .style(pango::Style::Italic)
        .build();

    let initial_search_colors = theme::search_colors(initial_config.theme);
    let search_match_tag = TextTag::builder()
        .name("search-match")
        .background(initial_search_colors.match_bg)
        .foreground(initial_search_colors.match_fg)
        .build();
    let search_current_tag = TextTag::builder()
        .name("search-current")
        .background(initial_search_colors.current_bg)
        .foreground(initial_search_colors.current_fg)
        .build();

    let tag_table = buffer.tag_table();
    tag_table.add(&bold_tag);
    tag_table.add(&italic_tag);
    tag_table.add(&search_match_tag);
    tag_table.add(&search_current_tag);

    let text_view = TextView::builder()
        .buffer(&buffer)
        .wrap_mode(WrapMode::WordChar)
        .left_margin(36)
        .right_margin(36)
        .top_margin(24)
        .bottom_margin(24)
        .vexpand(true)
        .hexpand(true)
        .build();
    text_view.add_css_class("notas-editor");

    let scrolled = ScrolledWindow::builder()
        .child(&text_view)
        .vexpand(true)
        .hexpand(true)
        .build();
    scrolled.add_css_class("notas-scroll");

    root_box.append(&scrolled);
    window.set_child(Some(&root_box));

    // --- Formatting helpers ---
    let toggle_format = {
        let buffer = buffer.clone();
        let state = state.clone();
        let bold_tag = bold_tag.clone();
        let italic_tag = italic_tag.clone();
        let bold_btn = bold_btn.clone();
        let italic_btn = italic_btn.clone();
        let syncing_ui = syncing_ui.clone();
        let update_title = update_title.clone();

        Rc::new(move |is_bold: bool| {
            let tag = if is_bold { &bold_tag } else { &italic_tag };

            if let Some((start, end)) = buffer.selection_bounds() {
                let all_tagged = range_fully_has_tag(&start, &end, tag);
                if all_tagged {
                    buffer.remove_tag(tag, &start, &end);
                } else {
                    buffer.apply_tag(tag, &start, &end);
                }
                {
                    let mut st = state.borrow_mut();
                    if is_bold {
                        st.active_bold = !all_tagged;
                    } else {
                        st.active_italic = !all_tagged;
                    }
                    st.modified = true;
                }
                syncing_ui.set(true);
                if is_bold {
                    bold_btn.set_active(!all_tagged);
                } else {
                    italic_btn.set_active(!all_tagged);
                }
                syncing_ui.set(false);
                update_title();
            } else {
                let new_val = {
                    let mut st = state.borrow_mut();
                    if is_bold {
                        st.active_bold = !st.active_bold;
                        st.active_bold
                    } else {
                        st.active_italic = !st.active_italic;
                        st.active_italic
                    }
                };
                syncing_ui.set(true);
                if is_bold {
                    bold_btn.set_active(new_val);
                } else {
                    italic_btn.set_active(new_val);
                }
                syncing_ui.set(false);
            }
        })
    };

    // Apply active bold/italic tags to newly inserted text (after default handler)
    {
        let state = state.clone();
        let bold_tag = bold_tag.clone();
        let italic_tag = italic_tag.clone();
        buffer.connect_local("insert-text", true, move |values| {
            let st = state.borrow();
            if st.loading_file {
                return None;
            }
            let active_bold = st.active_bold;
            let active_italic = st.active_italic;
            drop(st);

            let buf = values[0].get::<TextBuffer>().ok()?;
            let iter = values[1].get::<TextIter>().ok()?;
            let text = values[2].get::<String>().ok()?;
            let char_count = text.chars().count() as i32;
            if char_count > 0 {
                let mut start = iter;
                start.backward_chars(char_count);
                if active_bold {
                    buf.apply_tag(&bold_tag, &start, &iter);
                } else {
                    buf.remove_tag(&bold_tag, &start, &iter);
                }
                if active_italic {
                    buf.apply_tag(&italic_tag, &start, &iter);
                } else {
                    buf.remove_tag(&italic_tag, &start, &iter);
                }
            }
            None
        });
    }

    // Track buffer modifications
    {
        let state = state.clone();
        let update_title = update_title.clone();
        buffer.connect_changed(move |_| {
            let mut st = state.borrow_mut();
            if !st.loading_file && !st.modified {
                st.modified = true;
                drop(st);
                update_title();
            }
        });
    }

    // Sync B / I toggle state when cursor moves
    {
        let state = state.clone();
        let bold_tag = bold_tag.clone();
        let italic_tag = italic_tag.clone();
        let bold_btn = bold_btn.clone();
        let italic_btn = italic_btn.clone();
        let syncing_ui = syncing_ui.clone();

        buffer.connect_mark_set(move |buf, iter, mark| {
            if mark.name().as_deref() != Some("insert") {
                return;
            }
            if state.borrow().loading_file {
                return;
            }

            // Inspect character right before the cursor (or at cursor if at start)
            let mut probe = *iter;
            if probe.offset() > 0 && !buf.has_selection() {
                probe.backward_char();
            }
            let is_bold = probe.has_tag(&bold_tag);
            let is_italic = probe.has_tag(&italic_tag);

            {
                let mut st = state.borrow_mut();
                st.active_bold = is_bold;
                st.active_italic = is_italic;
            }

            syncing_ui.set(true);
            bold_btn.set_active(is_bold);
            italic_btn.set_active(is_italic);
            syncing_ui.set(false);
        });
    }

    // --- File operations ---
    let write_to_path = {
        let buffer = buffer.clone();
        let bold_tag = bold_tag.clone();
        let italic_tag = italic_tag.clone();
        let state = state.clone();
        let update_title = update_title.clone();

        Rc::new(move |path: PathBuf| -> bool {
            let is_md = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("md"))
                .unwrap_or(false);

            let content = if is_md {
                markdown::buffer_to_markdown(&buffer, &bold_tag, &italic_tag)
            } else {
                markdown::buffer_to_plain_text(&buffer)
            };

            if fs::write(&path, content).is_ok() {
                {
                    let mut st = state.borrow_mut();
                    st.config.add_recent_file(&path);
                    st.current_file = Some(path);
                    st.modified = false;
                }
                update_title();
                true
            } else {
                false
            }
        })
    };

    let do_save_as = {
        let window = window.clone();
        let state = state.clone();
        let write_to_path = write_to_path.clone();

        Rc::new(move |close_after: bool| {
            let filters = gio::ListStore::new::<FileFilter>();

            let md_filter = FileFilter::new();
            md_filter.set_name(Some("Markdown (*.md)"));
            md_filter.add_pattern("*.md");
            filters.append(&md_filter);

            let txt_filter = FileFilter::new();
            txt_filter.set_name(Some("Texto plano (*.txt)"));
            txt_filter.add_pattern("*.txt");
            filters.append(&txt_filter);

            let initial_name = state
                .borrow()
                .current_file
                .as_ref()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| "nota.md".to_string());

            let dialog = FileDialog::builder()
                .title("Guardar como")
                .initial_name(&initial_name)
                .filters(&filters)
                .default_filter(&md_filter)
                .build();

            let write_to_path = write_to_path.clone();
            let window_for_close = window.clone();
            let state_for_close = state.clone();
            dialog.save(Some(&window), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(mut path) = file.path() {
                        if path.extension().is_none() {
                            path.set_extension("md");
                        }
                        if write_to_path(path) && close_after {
                            let mut st = state_for_close.borrow_mut();
                            st.config.save();
                            st.force_close = true;
                            drop(st);
                            window_for_close.destroy();
                        }
                    }
                }
            });
        })
    };

    let do_save = {
        let window = window.clone();
        let state = state.clone();
        let write_to_path = write_to_path.clone();
        let do_save_as = do_save_as.clone();

        Rc::new(move |close_after: bool| {
            let existing = state.borrow().current_file.clone();
            if let Some(path) = existing {
                if write_to_path(path) && close_after {
                    let mut st = state.borrow_mut();
                    st.config.save();
                    st.force_close = true;
                    drop(st);
                    window.destroy();
                }
            } else {
                do_save_as(close_after);
            }
        })
    };

    let do_open = {
        let window = window.clone();
        let buffer = buffer.clone();
        let bold_tag = bold_tag.clone();
        let italic_tag = italic_tag.clone();
        let state = state.clone();
        let update_title = update_title.clone();

        Rc::new(move || {
            let filters = gio::ListStore::new::<FileFilter>();

            let both_filter = FileFilter::new();
            both_filter.set_name(Some("Notas (*.md, *.txt)"));
            both_filter.add_pattern("*.md");
            both_filter.add_pattern("*.txt");
            filters.append(&both_filter);

            let md_filter = FileFilter::new();
            md_filter.set_name(Some("Markdown (*.md)"));
            md_filter.add_pattern("*.md");
            filters.append(&md_filter);

            let txt_filter = FileFilter::new();
            txt_filter.set_name(Some("Texto plano (*.txt)"));
            txt_filter.add_pattern("*.txt");
            filters.append(&txt_filter);

            let dialog = FileDialog::builder()
                .title("Abrir nota")
                .filters(&filters)
                .default_filter(&both_filter)
                .build();

            let buffer = buffer.clone();
            let bold_tag = bold_tag.clone();
            let italic_tag = italic_tag.clone();
            let state = state.clone();
            let update_title = update_title.clone();

            dialog.open(Some(&window), gio::Cancellable::NONE, move |res| {
                if let Ok(file) = res {
                    if let Some(path) = file.path() {
                        load_file_into_editor(
                            &path,
                            &buffer,
                            &bold_tag,
                            &italic_tag,
                            &state,
                            update_title.as_ref(),
                        );
                    }
                }
            });
        })
    };

    // --- Zoom helper ---
    let set_zoom = {
        let state = state.clone();
        let zoom_reset_btn = zoom_reset_btn.clone();
        let apply_style = apply_style.clone();

        Rc::new(move |new_zoom: u32| {
            let clamped = new_zoom.clamp(50, 300);
            state.borrow_mut().config.zoom_percent = clamped;
            zoom_reset_btn.set_label(&format!("{clamped}%"));
            apply_style();
        })
    };

    // --- Search helpers ---
    let search_state = Rc::new(RefCell::new(SearchState {
        matches: Vec::new(),
        current_index: None,
    }));

    let clear_search_tags = {
        let buffer = buffer.clone();
        let search_match_tag = search_match_tag.clone();
        let search_current_tag = search_current_tag.clone();
        Rc::new(move || {
            let start = buffer.start_iter();
            let end = buffer.end_iter();
            buffer.remove_tag(&search_match_tag, &start, &end);
            buffer.remove_tag(&search_current_tag, &start, &end);
        })
    };

    let focus_match = {
        let buffer = buffer.clone();
        let text_view = text_view.clone();
        let search_current_tag = search_current_tag.clone();
        let match_count_label = match_count_label.clone();
        let search_state = search_state.clone();

        Rc::new(move |index: usize, scroll: bool| {
            let (total, range) = {
                let mut ss = search_state.borrow_mut();
                if ss.matches.is_empty() {
                    ss.current_index = None;
                    return;
                }
                let idx = index % ss.matches.len();
                ss.current_index = Some(idx);
                (ss.matches.len(), ss.matches[idx])
            };

            let buf_start = buffer.start_iter();
            let buf_end = buffer.end_iter();
            buffer.remove_tag(&search_current_tag, &buf_start, &buf_end);

            let mut m_start = buffer.iter_at_offset(range.0);
            let m_end = buffer.iter_at_offset(range.1);
            buffer.apply_tag(&search_current_tag, &m_start, &m_end);

            if scroll {
                text_view.scroll_to_iter(&mut m_start, 0.15, false, 0.0, 0.5);
            }

            let shown_idx = search_state.borrow().current_index.unwrap_or(0) + 1;
            match_count_label.set_text(&format!("{shown_idx} de {total}"));
        })
    };

    let perform_search = {
        let buffer = buffer.clone();
        let search_entry = search_entry.clone();
        let case_btn = case_btn.clone();
        let search_match_tag = search_match_tag.clone();
        let match_count_label = match_count_label.clone();
        let search_state = search_state.clone();
        let clear_search_tags = clear_search_tags.clone();
        let focus_match = focus_match.clone();

        Rc::new(move |jump_to_nearest: bool| {
            clear_search_tags();
            let query = search_entry.text();
            if query.is_empty() {
                let mut ss = search_state.borrow_mut();
                ss.matches.clear();
                ss.current_index = None;
                match_count_label.set_text("");
                return;
            }

            let flags = if case_btn.is_active() {
                TextSearchFlags::empty()
            } else {
                TextSearchFlags::CASE_INSENSITIVE
            };

            let mut matches = Vec::new();
            let mut iter = buffer.start_iter();
            while let Some((m_start, m_end)) = iter.forward_search(&query, flags, None) {
                buffer.apply_tag(&search_match_tag, &m_start, &m_end);
                matches.push((m_start.offset(), m_end.offset()));
                iter = m_end;
            }

            if matches.is_empty() {
                let mut ss = search_state.borrow_mut();
                ss.matches.clear();
                ss.current_index = None;
                match_count_label.set_text("Sin resultados");
                return;
            }

            let target_idx = if jump_to_nearest {
                let cursor_offset = buffer.iter_at_mark(&buffer.get_insert()).offset();
                matches
                    .iter()
                    .position(|(start, _)| *start >= cursor_offset)
                    .unwrap_or(0)
            } else {
                search_state
                    .borrow()
                    .current_index
                    .unwrap_or(0)
                    .min(matches.len() - 1)
            };

            {
                let mut ss = search_state.borrow_mut();
                ss.matches = matches;
                ss.current_index = Some(target_idx);
            }

            focus_match(target_idx, jump_to_nearest);
        })
    };

    let go_next_match = {
        let search_state = search_state.clone();
        let focus_match = focus_match.clone();
        Rc::new(move || {
            let next_idx = {
                let ss = search_state.borrow();
                if ss.matches.is_empty() {
                    return;
                }
                match ss.current_index {
                    Some(i) => (i + 1) % ss.matches.len(),
                    None => 0,
                }
            };
            focus_match(next_idx, true);
        })
    };

    let go_prev_match = {
        let search_state = search_state.clone();
        let focus_match = focus_match.clone();
        Rc::new(move || {
            let prev_idx = {
                let ss = search_state.borrow();
                if ss.matches.is_empty() {
                    return;
                }
                let len = ss.matches.len();
                match ss.current_index {
                    Some(i) => (i + len - 1) % len,
                    None => len - 1,
                }
            };
            focus_match(prev_idx, true);
        })
    };

    let open_search = {
        let search_revealer = search_revealer.clone();
        let search_toggle_btn = search_toggle_btn.clone();
        let search_entry = search_entry.clone();
        let buffer = buffer.clone();
        let syncing_ui = syncing_ui.clone();
        let perform_search = perform_search.clone();

        Rc::new(move || {
            if let Some((start, end)) = buffer.selection_bounds() {
                let selected = buffer.text(&start, &end, false);
                if !selected.is_empty() && !selected.contains('\n') && selected.len() <= 120 {
                    search_entry.set_text(&selected);
                }
            }
            search_revealer.set_reveal_child(true);
            syncing_ui.set(true);
            search_toggle_btn.set_active(true);
            syncing_ui.set(false);
            search_entry.grab_focus();
            search_entry.select_region(0, -1);
            perform_search(true);
        })
    };

    let close_search = {
        let search_revealer = search_revealer.clone();
        let search_toggle_btn = search_toggle_btn.clone();
        let text_view = text_view.clone();
        let syncing_ui = syncing_ui.clone();
        let clear_search_tags = clear_search_tags.clone();

        Rc::new(move || {
            search_revealer.set_reveal_child(false);
            syncing_ui.set(true);
            search_toggle_btn.set_active(false);
            syncing_ui.set(false);
            clear_search_tags();
            text_view.grab_focus();
        })
    };

    // Re-run search when buffer edits happen while search bar is visible
    {
        let search_revealer = search_revealer.clone();
        let perform_search = perform_search.clone();
        buffer.connect_changed(move |_| {
            if search_revealer.reveals_child() {
                perform_search(false);
            }
        });
    }

    // --- Connect toolbar controls ---
    {
        let do_open = do_open.clone();
        open_btn.connect_clicked(move |_| do_open());
    }
    {
        let do_save = do_save.clone();
        save_btn.connect_clicked(move |_| do_save(false));
    }
    {
        let do_save_as = do_save_as.clone();
        let save_popover = save_popover.clone();
        save_as_menu_btn.connect_clicked(move |_| {
            save_popover.popdown();
            do_save_as(false);
        });
    }
    // Populate recent files list whenever the popover opens
    {
        let recent_list_box = recent_list_box.clone();
        let recent_popover_clone = recent_popover.clone();
        let state = state.clone();
        let buffer = buffer.clone();
        let bold_tag = bold_tag.clone();
        let italic_tag = italic_tag.clone();
        let update_title = update_title.clone();

        recent_popover.connect_show(move |_| {
            while let Some(child) = recent_list_box.first_child() {
                recent_list_box.remove(&child);
            }

            let recents: Vec<PathBuf> = state
                .borrow()
                .config
                .recent_files
                .iter()
                .map(PathBuf::from)
                .filter(|p| p.exists())
                .collect();

            if recents.is_empty() {
                let empty_label = Label::new(Some("Sin archivos recientes"));
                empty_label.add_css_class("popover-empty");
                recent_list_box.append(&empty_label);
                return;
            }

            for path in recents {
                let display_name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("Nota")
                    .to_string();
                let full_path_str = path.to_string_lossy().to_string();

                let label = Label::new(Some(&display_name));
                label.set_xalign(0.0);
                label.set_ellipsize(pango::EllipsizeMode::Middle);
                label.set_max_width_chars(32);

                let item_btn = Button::new();
                item_btn.set_child(Some(&label));
                item_btn.add_css_class("popover-list-btn");
                item_btn.set_tooltip_text(Some(&full_path_str));

                let pop = recent_popover_clone.clone();
                let buffer = buffer.clone();
                let bold_tag = bold_tag.clone();
                let italic_tag = italic_tag.clone();
                let state = state.clone();
                let update_title = update_title.clone();

                item_btn.connect_clicked(move |_| {
                    pop.popdown();
                    load_file_into_editor(
                        &path,
                        &buffer,
                        &bold_tag,
                        &italic_tag,
                        &state,
                        update_title.as_ref(),
                    );
                });

                recent_list_box.append(&item_btn);
            }
        });
    }
    {
        let toggle_format = toggle_format.clone();
        let syncing_ui = syncing_ui.clone();
        let text_view = text_view.clone();
        bold_btn.connect_toggled(move |_| {
            if !syncing_ui.get() {
                toggle_format(true);
                text_view.grab_focus();
            }
        });
    }
    {
        let toggle_format = toggle_format.clone();
        let syncing_ui = syncing_ui.clone();
        let text_view = text_view.clone();
        italic_btn.connect_toggled(move |_| {
            if !syncing_ui.get() {
                toggle_format(false);
                text_view.grab_focus();
            }
        });
    }
    {
        let state = state.clone();
        let apply_style = apply_style.clone();
        let font_names = Rc::new(font_names);
        font_dropdown.connect_selected_notify(move |dd| {
            let idx = dd.selected() as usize;
            if let Some(family) = font_names.get(idx) {
                state.borrow_mut().config.font_family = family.clone();
                apply_style();
            }
        });
    }
    {
        let state = state.clone();
        let apply_style = apply_style.clone();
        size_spin.connect_value_changed(move |spin| {
            state.borrow_mut().config.font_size = spin.value_as_int().clamp(8, 72) as u32;
            apply_style();
        });
    }
    {
        let state = state.clone();
        let set_zoom = set_zoom.clone();
        zoom_out_btn.connect_clicked(move |_| {
            let cur = state.borrow().config.zoom_percent;
            set_zoom(cur.saturating_sub(10));
        });
    }
    {
        let set_zoom = set_zoom.clone();
        zoom_reset_btn.connect_clicked(move |_| {
            set_zoom(100);
        });
    }
    {
        let state = state.clone();
        let set_zoom = set_zoom.clone();
        zoom_in_btn.connect_clicked(move |_| {
            let cur = state.borrow().config.zoom_percent;
            set_zoom(cur.saturating_add(10));
        });
    }
    {
        let state = state.clone();
        let apply_style = apply_style.clone();
        let search_match_tag = search_match_tag.clone();
        let search_current_tag = search_current_tag.clone();
        theme_dropdown.connect_selected_notify(move |dd| {
            let selected = Theme::from_index(dd.selected());
            state.borrow_mut().config.theme = selected;
            let sc = theme::search_colors(selected);
            search_match_tag.set_background(Some(sc.match_bg));
            search_match_tag.set_foreground(Some(sc.match_fg));
            search_current_tag.set_background(Some(sc.current_bg));
            search_current_tag.set_foreground(Some(sc.current_fg));
            apply_style();
        });
    }

    // --- Connect search controls ---
    {
        let open_search = open_search.clone();
        let close_search = close_search.clone();
        let syncing_ui = syncing_ui.clone();
        search_toggle_btn.connect_toggled(move |btn| {
            if !syncing_ui.get() {
                if btn.is_active() {
                    open_search();
                } else {
                    close_search();
                }
            }
        });
    }
    {
        let perform_search = perform_search.clone();
        search_entry.connect_search_changed(move |_| {
            perform_search(true);
        });
    }
    {
        let go_next_match = go_next_match.clone();
        search_entry.connect_activate(move |_| {
            go_next_match();
        });
    }
    {
        let close_search = close_search.clone();
        search_entry.connect_stop_search(move |_| {
            close_search();
        });
    }
    {
        let search_key_ctrl = EventControllerKey::new();
        search_key_ctrl.set_propagation_phase(PropagationPhase::Capture);
        let go_prev_match = go_prev_match.clone();
        let close_search = close_search.clone();
        search_key_ctrl.connect_key_pressed(move |_, key, _keycode, modifiers| {
            let shift = modifiers.contains(ModifierType::SHIFT_MASK);
            match key {
                Key::Return | Key::KP_Enter if shift => {
                    go_prev_match();
                    Propagation::Stop
                }
                Key::Escape => {
                    close_search();
                    Propagation::Stop
                }
                _ => Propagation::Proceed,
            }
        });
        search_entry.add_controller(search_key_ctrl);
    }
    {
        let perform_search = perform_search.clone();
        case_btn.connect_toggled(move |_| {
            perform_search(true);
        });
    }
    {
        let go_prev_match = go_prev_match.clone();
        prev_match_btn.connect_clicked(move |_| {
            go_prev_match();
        });
    }
    {
        let go_next_match = go_next_match.clone();
        next_match_btn.connect_clicked(move |_| {
            go_next_match();
        });
    }
    {
        let close_search = close_search.clone();
        close_search_btn.connect_clicked(move |_| {
            close_search();
        });
    }

    // --- Global keyboard shortcuts (Capture phase so Ctrl+Tab always works) ---
    let key_controller = EventControllerKey::new();
    key_controller.set_propagation_phase(PropagationPhase::Capture);
    {
        let revealer = revealer.clone();
        let search_revealer = search_revealer.clone();
        let open_search = open_search.clone();
        let close_search = close_search.clone();
        let go_next_match = go_next_match.clone();
        let go_prev_match = go_prev_match.clone();
        let do_save = do_save.clone();
        let do_save_as = do_save_as.clone();
        let do_open = do_open.clone();
        let toggle_format = toggle_format.clone();
        let state = state.clone();
        let set_zoom = set_zoom.clone();

        key_controller.connect_key_pressed(move |_, key, _keycode, modifiers| {
            let ctrl = modifiers.contains(ModifierType::CONTROL_MASK);
            let shift = modifiers.contains(ModifierType::SHIFT_MASK);

            if !ctrl {
                if search_revealer.reveals_child() {
                    match key {
                        Key::Escape => {
                            close_search();
                            return Propagation::Stop;
                        }
                        Key::F3 => {
                            if shift {
                                go_prev_match();
                            } else {
                                go_next_match();
                            }
                            return Propagation::Stop;
                        }
                        _ => {}
                    }
                }
                return Propagation::Proceed;
            }

            match key {
                Key::Tab | Key::ISO_Left_Tab => {
                    revealer.set_reveal_child(!revealer.reveals_child());
                    Propagation::Stop
                }
                Key::f | Key::F => {
                    open_search();
                    Propagation::Stop
                }
                Key::s | Key::S => {
                    if shift {
                        do_save_as(false);
                    } else {
                        do_save(false);
                    }
                    Propagation::Stop
                }
                Key::o | Key::O => {
                    do_open();
                    Propagation::Stop
                }
                Key::b | Key::B => {
                    toggle_format(true);
                    Propagation::Stop
                }
                Key::i | Key::I => {
                    toggle_format(false);
                    Propagation::Stop
                }
                Key::plus | Key::equal | Key::KP_Add => {
                    let cur = state.borrow().config.zoom_percent;
                    set_zoom(cur.saturating_add(10));
                    Propagation::Stop
                }
                Key::minus | Key::KP_Subtract => {
                    let cur = state.borrow().config.zoom_percent;
                    set_zoom(cur.saturating_sub(10));
                    Propagation::Stop
                }
                Key::_0 | Key::KP_0 => {
                    set_zoom(100);
                    Propagation::Stop
                }
                _ => Propagation::Proceed,
            }
        });
    }
    window.add_controller(key_controller);

    // Zoom with Ctrl + Scroll anywhere in the window
    let zoom_scroll_ctrl = EventControllerScroll::new(EventControllerScrollFlags::VERTICAL);
    zoom_scroll_ctrl.set_propagation_phase(PropagationPhase::Capture);
    {
        let state = state.clone();
        let set_zoom = set_zoom.clone();
        zoom_scroll_ctrl.connect_scroll(move |ctrl, _dx, dy| {
            if !ctrl.current_event_state().contains(ModifierType::CONTROL_MASK) {
                return Propagation::Proceed;
            }
            let cur = state.borrow().config.zoom_percent;
            if dy < 0.0 {
                set_zoom(cur.saturating_add(10));
            } else if dy > 0.0 {
                set_zoom(cur.saturating_sub(10));
            }
            Propagation::Stop
        });
    }
    window.add_controller(zoom_scroll_ctrl);

    // Prevent closing with unsaved changes; always persist config on close
    {
        let state = state.clone();
        let do_save = do_save.clone();
        window.connect_close_request(move |win| {
            let (modified, force_close) = {
                let st = state.borrow();
                st.config.save();
                (st.modified, st.force_close)
            };

            if !modified || force_close {
                return Propagation::Proceed;
            }

            let dialog = AlertDialog::builder()
                .modal(true)
                .message("Hay cambios sin guardar")
                .detail("Debes guardar tus cambios antes de cerrar la nota.")
                .buttons(["Cancelar", "Salir sin guardar", "Guardar y salir"])
                .cancel_button(0)
                .default_button(2)
                .build();

            let win_clone = win.clone();
            let state_clone = state.clone();
            let do_save_clone = do_save.clone();
            dialog.choose(Some(win), gio::Cancellable::NONE, move |res| match res {
                Ok(2) => {
                    do_save_clone(true);
                }
                Ok(1) => {
                    state_clone.borrow_mut().force_close = true;
                    win_clone.destroy();
                }
                _ => {}
            });

            Propagation::Stop
        });
    }

    // Focus the editor on startup
    window.present();
    text_view.grab_focus();
}

fn range_fully_has_tag(start: &TextIter, end: &TextIter, tag: &TextTag) -> bool {
    let mut iter = *start;
    if iter == *end {
        return false;
    }
    while iter < *end {
        if !iter.has_tag(tag) {
            return false;
        }
        if !iter.forward_char() {
            break;
        }
    }
    true
}

fn load_file_into_editor(
    path: &Path,
    buffer: &TextBuffer,
    bold_tag: &TextTag,
    italic_tag: &TextTag,
    state: &Rc<RefCell<AppState>>,
    update_title: &dyn Fn(),
) {
    if let Ok(content) = fs::read_to_string(path) {
        let is_md = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("md"))
            .unwrap_or(false);

        state.borrow_mut().loading_file = true;
        if is_md {
            markdown::load_markdown_into_buffer(buffer, &content, bold_tag, italic_tag);
        } else {
            buffer.set_text(&content);
        }
        {
            let mut st = state.borrow_mut();
            st.loading_file = false;
            st.config.add_recent_file(path);
            st.current_file = Some(path.to_path_buf());
            st.modified = false;
            st.active_bold = false;
            st.active_italic = false;
        }
        update_title();
    }
}
