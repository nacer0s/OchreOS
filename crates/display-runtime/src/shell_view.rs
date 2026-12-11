//! Forma shell rendering over the software canvas.
//!
//! This is the compositor-owned view layer. The shell state machine decides
//! focus and navigation; this module turns that state into Material 3
//! Expressive surfaces using the shared Forma palette.

use crate::canvas::{Canvas, Rect, blend};
use ochre_forma::font::text_width;
use ochre_forma::palette::ColorScheme;
use ochre_forma::shape::Point;
use ochre_forma::shape::ShapeKind;
use ochre_forma_shell::{
    App, FilesState, Focus, KEY_ENTER, KEY_ESC, KEY_F2, NOTIFICATION_COUNT, Overlay, SETTINGS_ROWS,
    SettingsState, ShellEvent, ShellState, notification,
};

const MARGIN: u32 = 24;
const STATUS_HEIGHT: u32 = 52;
const WINDOW_TITLE_HEIGHT: u32 = 64;

pub fn draw(canvas: &mut Canvas, state: &ShellState) {
    let scheme = state.scheme;
    draw_wallpaper(canvas, &scheme);
    draw_window(canvas, state);
    draw_status_bar(canvas, state);
    draw_dock(canvas, state);
    match state.overlay {
        Overlay::None => {}
        Overlay::Launcher => draw_launcher(canvas, state),
        Overlay::QuickSettings => draw_quick_settings(canvas, state),
        Overlay::Notifications => draw_notifications(canvas, state),
        Overlay::Lock => draw_lock(canvas, state),
        Overlay::Power => draw_power(canvas, state),
    }
    draw_footer(canvas, state);
    draw_pointer(canvas, state);
}

fn draw_wallpaper(canvas: &mut Canvas, scheme: &ColorScheme) {
    let top = scheme.surface_container_lowest;
    let bottom = scheme.surface;
    canvas.fill_vertical_gradient(top, bottom);
    let width = canvas.width();
    let height = canvas.height();
    canvas.fill_shape(
        ShapeKind::Cookie12Sided,
        width - width / 7,
        height / 5,
        width / 2,
        blend(top, scheme.primary, 42),
    );
    canvas.fill_shape(
        ShapeKind::Clover4Leaf,
        width / 8,
        height - height / 5,
        width / 2,
        blend(top, scheme.tertiary, 26),
    );
    canvas.fill_shape(
        ShapeKind::Flower,
        width / 2,
        height + height / 8,
        width / 2,
        blend(top, scheme.secondary, 22),
    );
    // A soft vignette keeps the center content readable.
    let mut y = 0;
    while y < height {
        let distance = (y as i64 - height as i64 / 2).unsigned_abs() as u32;
        let alpha = (distance * 46 / height.max(1)) as u8;
        canvas.blend_rect(
            Rect::new(0, y, width, 1),
            scheme.surface_container_lowest,
            alpha,
        );
        y += 1;
    }
}

fn draw_status_bar(canvas: &mut Canvas, state: &ShellState) {
    let scheme = state.scheme;
    let bar = status_rect(canvas.width());
    canvas.blend_rounded_rect(bar, STATUS_HEIGHT / 2, scheme.surface_container, 228);
    canvas.fill_circle(bar.x + 30, bar.center_y(), 6, scheme.primary);
    canvas.draw_text(bar.x + 46, bar.y + 18, 2, "OCHREOS", scheme.on_surface);

    let title = state.app.title();
    canvas.draw_text_centered(
        bar.center_x(),
        bar.y + 18,
        2,
        title,
        scheme.on_surface_variant,
    );

    let time = clock_text(state);
    canvas.draw_text_right(
        bar.right() - 108,
        bar.y + 18,
        2,
        time.as_str(),
        scheme.on_surface,
    );
    draw_icon(
        canvas,
        Icon::Wifi,
        bar.right() - 76,
        bar.y + 12,
        28,
        scheme.on_surface_variant,
        scheme.surface_container,
    );
    draw_icon(
        canvas,
        Icon::Battery,
        bar.right() - 40,
        bar.y + 13,
        26,
        scheme.on_surface_variant,
        scheme.surface_container,
    );
    if state.notifications_active > 0 {
        canvas.fill_circle(bar.right() - 50, bar.y + 12, 5, scheme.error);
        canvas.fill_circle(bar.right() - 50, bar.y + 12, 2, scheme.on_error);
    }
}

fn draw_window(canvas: &mut Canvas, state: &ShellState) {
    let scheme = state.scheme;
    let window = window_rect(canvas.width(), canvas.height());
    draw_shadow(canvas, window, 36);
    canvas.fill_rounded_rect(window, 36, scheme.surface_container_high);
    canvas.blend_rounded_rect(window, 36, scheme.outline_variant, 140);

    let title = Rect::new(window.x, window.y, window.width, WINDOW_TITLE_HEIGHT);
    let dot_colors = [scheme.error, scheme.tertiary, scheme.primary];
    let mut index = 0;
    while index < 3 {
        canvas.fill_circle(
            title.x + 36 + index as u32 * 24,
            title.center_y(),
            6,
            dot_colors[index],
        );
        index += 1;
    }
    canvas.draw_text_centered(
        title.center_x(),
        title.y + 24,
        2,
        state.app.title(),
        scheme.on_surface_variant,
    );
    draw_icon(
        canvas,
        Icon::Close,
        window.right() - 48,
        window.y + 22,
        20,
        scheme.on_surface_variant,
        scheme.surface_container_high,
    );

    let content = Rect::new(
        window.x + 32,
        window.y + WINDOW_TITLE_HEIGHT + 8,
        window.width - 64,
        window.height - WINDOW_TITLE_HEIGHT - 40,
    );
    match state.app {
        App::Home => draw_home(canvas, state, content),
        App::Terminal => draw_terminal(canvas, state, content),
        App::Files => draw_files(canvas, state, content),
        App::Settings => draw_settings(canvas, state, content),
    }
}

fn draw_home(canvas: &mut Canvas, state: &ShellState, area: Rect) {
    let scheme = state.scheme;
    canvas.draw_text(area.x, area.y + 4, 4, "Welcome back", scheme.on_surface);
    canvas.draw_text(
        area.x,
        area.y + 46,
        2,
        "Forma desktop shell - software rendered",
        scheme.on_surface_variant,
    );

    let cards = [
        (
            "Terminal",
            "Run Rust shell built-ins",
            scheme.primary_container,
            scheme.on_primary_container,
            Icon::Terminal,
        ),
        (
            "Files",
            "Browse the home space",
            scheme.secondary_container,
            scheme.on_secondary_container,
            Icon::Files,
        ),
        (
            "Settings",
            "Theme and motion settings",
            scheme.tertiary_container,
            scheme.on_tertiary_container,
            Icon::Settings,
        ),
    ];
    let card_top = area.y + 104;
    let mut index = 0;
    while index < cards.len() {
        let (title, description, container, on_container, icon) = cards[index];
        let card = home_card_rect(canvas.width(), canvas.height(), index);
        let selected = state.home_card == index;
        if selected {
            canvas.fill_rounded_rect(card.expand(3), 31, scheme.primary);
        }
        canvas.fill_rounded_rect(card, 28, container);
        draw_icon(
            canvas,
            icon,
            card.x + 28,
            card.y + 28,
            52,
            on_container,
            container,
        );
        canvas.draw_text(card.x + 28, card.y + 104, 3, title, on_container);
        canvas.draw_text(card.x + 28, card.y + 142, 2, description, on_container);
        let hint = if selected {
            "ENTER TO OPEN"
        } else {
            "ARROW TO SELECT"
        };
        canvas.draw_text(card.x + 28, card.bottom() - 36, 1, hint, on_container);
        index += 1;
    }

    let card_height = home_card_rect(canvas.width(), canvas.height(), 0).height;
    let activity = Rect::new(area.x, card_top + card_height + 24, area.width, 88);
    canvas.fill_rounded_rect(activity, 24, scheme.surface_container_low);
    canvas.fill_circle(activity.x + 32, activity.center_y(), 16, scheme.primary);
    canvas.draw_text(
        activity.x + 62,
        activity.y + 20,
        2,
        "DISPLAY FOUNDATION VERIFIED",
        scheme.on_surface,
    );
    canvas.draw_text(
        activity.x + 62,
        activity.y + 46,
        2,
        "DRM KMS 1280x800 - evdev input - screendump captured",
        scheme.on_surface_variant,
    );
}

fn draw_terminal(canvas: &mut Canvas, state: &ShellState, area: Rect) {
    let scheme = state.scheme;
    let terminal = Rect::new(area.x, area.y, area.width, area.height);
    canvas.fill_rounded_rect(terminal, 24, scheme.inverse_surface);
    let text_color = scheme.inverse_on_surface;
    let accent = scheme.inverse_primary;
    let border = Rect::new(
        area.x + 8,
        area.y + 8,
        area.width.saturating_sub(16),
        area.height.saturating_sub(16),
    );
    canvas.blend_rounded_rect(border, 20, accent, 28);

    let mut line_y = terminal.y + 24;
    let line_height = 26;
    let mut index = 0;
    while index < state.terminal.line_count {
        let line = state.terminal.lines[index];
        let color = if line.as_str().starts_with('>') {
            accent
        } else {
            text_color
        };
        canvas.draw_text(terminal.x + 28, line_y, 2, line.as_str(), color);
        line_y += line_height;
        index += 1;
    }
    let prompt_y = line_y + 4;
    canvas.draw_text(terminal.x + 28, prompt_y, 2, ">", accent);
    canvas.draw_text(
        terminal.x + 52,
        prompt_y,
        2,
        state.terminal.input.as_str(),
        text_color,
    );
    let input_width = text_width(state.terminal.input.as_str(), 2);
    let cursor_x = terminal.x + 52 + input_width + 2;
    if (state.uptime_seconds / 2).is_multiple_of(2) {
        canvas.fill_rect(Rect::new(cursor_x, prompt_y, 10, 14), accent);
    }

    let footer = Rect::new(
        terminal.x + 20,
        terminal.bottom() - 44,
        terminal.width.saturating_sub(40),
        28,
    );
    canvas.blend_rounded_rect(footer, 14, accent, 26);
    canvas.draw_text(
        footer.x + 14,
        footer.y + 8,
        1,
        "TYPE HELP - F1 APPS - F2 SETTINGS - ESC HOME",
        text_color,
    );
}

fn draw_files(canvas: &mut Canvas, state: &ShellState, area: Rect) {
    let scheme = state.scheme;
    let sidebar_width = 300;
    let sidebar = Rect::new(area.x, area.y, sidebar_width, area.height);
    canvas.fill_rounded_rect(sidebar, 24, scheme.surface_container_low);
    canvas.draw_text(
        sidebar.x + 24,
        sidebar.y + 24,
        3,
        "Files",
        scheme.on_surface,
    );
    canvas.draw_text(
        sidebar.x + 24,
        sidebar.y + 60,
        2,
        state.files.path(),
        scheme.on_surface_variant,
    );

    let entries = ochre_forma_shell::FilesState::entries(state.files.directory);
    let mut index = 0;
    while index < entries.len() {
        let row = Rect::new(
            sidebar.x + 12,
            sidebar.y + 96 + index as u32 * 48,
            sidebar.width - 24,
            40,
        );
        if state.files.selected == index {
            canvas.fill_rounded_rect(row, 20, scheme.primary_container);
        }
        let label_color = if state.files.selected == index {
            scheme.on_primary_container
        } else {
            scheme.on_surface
        };
        let icon = if entries[index].ends_with('/') {
            Icon::Folder
        } else {
            Icon::File
        };
        draw_icon(
            canvas,
            icon,
            row.x + 14,
            row.y + 10,
            20,
            label_color,
            if state.files.selected == index {
                scheme.primary_container
            } else {
                scheme.surface_container_low
            },
        );
        canvas.draw_text(row.x + 46, row.y + 13, 2, entries[index], label_color);
        index += 1;
    }

    let preview = Rect::new(
        area.x + sidebar_width + 24,
        area.y,
        area.width - sidebar_width - 24,
        area.height,
    );
    canvas.fill_rounded_rect(preview, 24, scheme.surface_container);
    let name = if state.files.preview {
        state.files.selected_name()
    } else {
        "Select a file"
    };
    canvas.draw_text(preview.x + 28, preview.y + 24, 3, name, scheme.on_surface);
    canvas.draw_text(
        preview.x + 28,
        preview.y + 64,
        2,
        state.files.preview_text(),
        scheme.on_surface_variant,
    );
    if state.files.preview {
        let paper = Rect::new(
            preview.x + 28,
            preview.y + 108,
            preview.width.saturating_sub(56),
            preview.height.saturating_sub(148),
        );
        canvas.fill_rounded_rect(paper, 16, scheme.surface_container_lowest);
        canvas.draw_text(
            paper.x + 20,
            paper.y + 20,
            2,
            "FORM A PREVIEW",
            scheme.primary,
        );
        let mut line = 0;
        while line < 8 {
            canvas.fill_rounded_rect(
                Rect::new(
                    paper.x + 20,
                    paper.y + 56 + line * 20,
                    paper.width.saturating_sub(48 + (line % 3) * 60),
                    8,
                ),
                4,
                scheme.surface_variant,
            );
            line += 1;
        }
    }
}

fn draw_settings(canvas: &mut Canvas, state: &ShellState, area: Rect) {
    let scheme = state.scheme;
    canvas.draw_text(area.x, area.y + 2, 4, "Settings", scheme.on_surface);
    canvas.draw_text(
        area.x,
        area.y + 44,
        2,
        "Material 3 Expressive preferences",
        scheme.on_surface_variant,
    );
    let mut index = 0;
    while index < SETTINGS_ROWS {
        let row = Rect::new(
            area.x,
            area.y + 84 + index as u32 * 56,
            area.width.min(760),
            48,
        );
        let selected = state.settings.selected == index;
        if selected {
            canvas.fill_rounded_rect(row, 24, scheme.secondary_container);
        }
        let label_color = if selected {
            scheme.on_secondary_container
        } else {
            scheme.on_surface
        };
        canvas.draw_text(
            row.x + 20,
            row.y + 17,
            2,
            SettingsState::label(index),
            label_color,
        );
        if index == 4 {
            let track = Rect::new(row.right() - 220, row.y + 18, 160, 12);
            canvas.fill_rounded_rect(track, 6, scheme.surface_variant);
            canvas.fill_rounded_rect(
                Rect::new(
                    track.x,
                    track.y,
                    track.width * state.settings.brightness as u32 / 100,
                    track.height,
                ),
                6,
                scheme.primary,
            );
            let mut text = [0_u8; 4];
            let value = format_u32(&mut text, state.settings.brightness as u32);
            canvas.draw_text_right(row.right() - 24, row.y + 17, 2, value, label_color);
        } else if index != 6 {
            draw_switch(
                canvas,
                Rect::new(row.right() - 88, row.y + 8, 64, 32),
                state.settings.enabled(index),
                if selected {
                    scheme.primary
                } else {
                    scheme.secondary
                },
                scheme.surface_container_highest,
                scheme.on_primary,
            );
        }
        index += 1;
    }

    let panel = Rect::new(area.x + 800, area.y + 84, 300, 220);
    if panel.right() < area.right() {
        canvas.fill_rounded_rect(panel, 28, scheme.tertiary_container);
        draw_icon(
            canvas,
            Icon::Settings,
            panel.x + 28,
            panel.y + 28,
            52,
            scheme.on_tertiary_container,
            scheme.tertiary_container,
        );
        canvas.draw_text(
            panel.x + 28,
            panel.y + 100,
            3,
            "Forma 0.1",
            scheme.on_tertiary_container,
        );
        canvas.draw_text(
            panel.x + 28,
            panel.y + 136,
            2,
            "HCT palette - springs - shapes",
            scheme.on_tertiary_container,
        );
        canvas.draw_text(
            panel.x + 28,
            panel.y + 160,
            2,
            "SEED #C66B27",
            scheme.on_tertiary_container,
        );
    }
}

fn draw_dock(canvas: &mut Canvas, state: &ShellState) {
    let scheme = state.scheme;
    let dock = dock_rect(canvas.width(), canvas.height());
    let height = dock.height;
    draw_shadow(canvas, dock, height / 2);
    canvas.blend_rounded_rect(dock, height / 2, scheme.surface_container_high, 244);
    canvas.blend_rounded_rect(dock.inset(1), (height - 2) / 2, scheme.outline_variant, 120);

    let mut index = 0;
    while index < App::ALL.len() {
        let app = App::ALL[index];
        let item = dock_item_rect(canvas.width(), canvas.height(), index);
        let center_x = item.center_x();
        let active = state.app == app;
        let selected = state.dock_index == index;
        if selected && (state.focus == ochre_forma_shell::Focus::Dock || active) {
            canvas.fill_rounded_rect(item, 40, scheme.primary_container);
            if state.focus == ochre_forma_shell::Focus::Dock {
                canvas.blend_rounded_rect(item.expand(2), 42, scheme.primary, 200);
            }
        }
        let color = if selected && state.focus == ochre_forma_shell::Focus::Dock {
            scheme.on_primary_container
        } else if active {
            scheme.primary
        } else {
            scheme.on_surface_variant
        };
        let background = if selected && (state.focus == ochre_forma_shell::Focus::Dock || active) {
            scheme.primary_container
        } else {
            scheme.surface_container_high
        };
        draw_icon(
            canvas,
            icon_for_app(app),
            center_x - 22,
            dock.y + 18,
            44,
            color,
            background,
        );
        canvas.draw_text_centered(center_x, dock.y + 68, 1, app.dock_label(), color);
        index += 1;
    }
}

fn draw_footer(canvas: &mut Canvas, state: &ShellState) {
    if state.overlay != Overlay::None {
        return;
    }
    let scheme = state.scheme;
    let hint = match state.focus {
        ochre_forma_shell::Focus::Dock => "ARROWS SELECT - ENTER OPEN - TAB WINDOW",
        ochre_forma_shell::Focus::Window => match state.app {
            App::Home => "ARROWS SELECT - ENTER OPEN - F1 APPS",
            App::Terminal => "TYPE HELP - F2 QUICK SETTINGS - F4 LOCK",
            App::Files => "UP DOWN SELECT - ENTER OPEN - F1 APPS",
            App::Settings => "UP DOWN SELECT - ENTER CHANGE - F1 APPS",
        },
    };
    canvas.blend_rounded_rect(
        Rect::new(24, 70, text_width(hint, 1) + 24, 20),
        10,
        scheme.surface_container_lowest,
        170,
    );
    canvas.draw_text(36, 77, 1, hint, scheme.on_surface_variant);
}

fn draw_launcher(canvas: &mut Canvas, state: &ShellState) {
    let scheme = state.scheme;
    draw_scrim(canvas, scheme, 120);
    let panel = launcher_panel(canvas.width(), canvas.height());
    draw_shadow(canvas, panel, 40);
    canvas.fill_rounded_rect(panel, 40, scheme.surface_container_high);
    canvas.draw_text(panel.x + 40, panel.y + 32, 4, "Apps", scheme.on_surface);
    canvas.draw_text(
        panel.x + 40,
        panel.y + 76,
        2,
        "Forma launcher - every tile is a compositor surface",
        scheme.on_surface_variant,
    );
    let mut index = 0;
    while index < App::LAUNCHER.len() {
        let app = App::LAUNCHER[index];
        let tile = launcher_tile(canvas.width(), canvas.height(), index);
        let selected = state.launcher_index == index;
        let container = if selected {
            scheme.primary_container
        } else {
            scheme.surface_container_low
        };
        if selected {
            canvas.fill_rounded_rect(tile.expand(2), 30, scheme.primary);
        }
        canvas.fill_rounded_rect(tile, 28, container);
        let color = if selected {
            scheme.on_primary_container
        } else {
            scheme.on_surface
        };
        draw_icon(
            canvas,
            icon_for_app(app),
            tile.x + 24,
            tile.y + 24,
            56,
            color,
            container,
        );
        canvas.draw_text(tile.x + 24, tile.y + 96, 3, app.title(), color);
        canvas.draw_text(
            tile.x + 24,
            tile.y + 126,
            2,
            app_description(app),
            if selected {
                scheme.on_primary_container
            } else {
                scheme.on_surface_variant
            },
        );
        index += 1;
    }
    canvas.draw_text(
        panel.x + 40,
        panel.bottom() - 34,
        1,
        "ARROWS SELECT - ENTER OPEN - ESC CLOSE",
        scheme.on_surface_variant,
    );
}

fn draw_quick_settings(canvas: &mut Canvas, state: &ShellState) {
    let scheme = state.scheme;
    draw_scrim(canvas, scheme, 96);
    let panel = quick_settings_panel(canvas.width());
    draw_shadow(canvas, panel, 36);
    canvas.fill_rounded_rect(panel, 36, scheme.surface_container_high);
    canvas.draw_text(
        panel.x + 32,
        panel.y + 28,
        4,
        "Quick settings",
        scheme.on_surface,
    );
    canvas.draw_text(
        panel.x + 32,
        panel.y + 72,
        2,
        "F2 toggles this surface",
        scheme.on_surface_variant,
    );
    let mut index = 0;
    while index < 6 {
        let row = quick_settings_row(canvas.width(), index);
        let selected = state.settings.selected == index;
        if selected {
            canvas.fill_rounded_rect(row, 24, scheme.secondary_container);
        }
        let color = if selected {
            scheme.on_secondary_container
        } else {
            scheme.on_surface
        };
        canvas.draw_text(
            row.x + 20,
            row.y + 20,
            2,
            SettingsState::label(index),
            color,
        );
        if index == 4 {
            let track = Rect::new(row.right() - 176, row.y + 22, 140, 12);
            canvas.fill_rounded_rect(track, 6, scheme.surface_variant);
            canvas.fill_rounded_rect(
                Rect::new(
                    track.x,
                    track.y,
                    track.width * state.settings.brightness as u32 / 100,
                    track.height,
                ),
                6,
                scheme.primary,
            );
        } else {
            draw_switch(
                canvas,
                Rect::new(row.right() - 88, row.y + 12, 64, 32),
                state.settings.enabled(index),
                scheme.primary,
                scheme.surface_container_highest,
                scheme.on_primary,
            );
        }
        index += 1;
    }
    canvas.draw_text(
        panel.x + 32,
        panel.bottom() - 36,
        1,
        "UP DOWN SELECT - ENTER TOGGLE - ESC CLOSE",
        scheme.on_surface_variant,
    );
}

fn draw_notifications(canvas: &mut Canvas, state: &ShellState) {
    let scheme = state.scheme;
    draw_scrim(canvas, scheme, 96);
    let panel = notifications_panel(canvas.width());
    draw_shadow(canvas, panel, 36);
    canvas.fill_rounded_rect(panel, 36, scheme.surface_container_high);
    canvas.draw_text(
        panel.x + 32,
        panel.y + 28,
        4,
        "Notifications",
        scheme.on_surface,
    );
    if state.notifications_active == 0 {
        canvas.draw_text(
            panel.x + 32,
            panel.y + 120,
            2,
            "All caught up.",
            scheme.on_surface_variant,
        );
    }
    let mut index = 0;
    while index < state.notifications_active && index < NOTIFICATION_COUNT {
        let (title, body) = notification(index);
        let card = notification_card(canvas.width(), index);
        let selected = state.notification_index == index;
        canvas.fill_rounded_rect(
            card,
            24,
            if selected {
                scheme.primary_container
            } else {
                scheme.surface_container_low
            },
        );
        let color = if selected {
            scheme.on_primary_container
        } else {
            scheme.on_surface
        };
        canvas.fill_circle(card.x + 28, card.y + 30, 12, scheme.primary);
        canvas.draw_text(card.x + 52, card.y + 20, 2, title, color);
        canvas.draw_text_clipped(
            card.x + 24,
            card.y + 56,
            2,
            body,
            color,
            card.width.saturating_sub(48),
        );
        index += 1;
    }
    canvas.draw_text(
        panel.x + 32,
        panel.bottom() - 36,
        1,
        "ENTER DISMISS - ESC CLOSE",
        scheme.on_surface_variant,
    );
}

fn draw_lock(canvas: &mut Canvas, state: &ShellState) {
    let scheme = state.scheme;
    canvas.fill_vertical_gradient(scheme.surface_container_lowest, scheme.surface_container);
    canvas.fill_shape(
        ShapeKind::Clover8Leaf,
        canvas.width() / 2,
        canvas.height() + 80,
        canvas.width(),
        blend(scheme.surface, scheme.primary, 34),
    );
    draw_icon(
        canvas,
        Icon::Lock,
        canvas.width() / 2 - 28,
        canvas.height() / 3 - 120,
        56,
        scheme.primary,
        scheme.surface_container,
    );
    canvas.draw_text_centered(
        canvas.width() / 2,
        canvas.height() / 3 - 40,
        12,
        clock_text(state).as_str(),
        scheme.on_surface,
    );
    canvas.draw_text_centered(
        canvas.width() / 2,
        canvas.height() / 3 + 120,
        3,
        "FORMA SHELL",
        scheme.on_surface_variant,
    );
    canvas.draw_text_centered(
        canvas.width() / 2,
        canvas.height() - 160,
        2,
        "PRESS ENTER TO UNLOCK",
        scheme.primary,
    );
    canvas.draw_text_centered(
        canvas.width() / 2,
        canvas.height() - 80,
        1,
        "OCHREOS - RUST FIRST - MATERIAL 3 EXPRESSIVE",
        scheme.on_surface_variant,
    );
}

fn draw_power(canvas: &mut Canvas, state: &ShellState) {
    let scheme = state.scheme;
    draw_scrim(canvas, scheme, 140);
    let panel = power_panel(canvas.width(), canvas.height());
    draw_shadow(canvas, panel, 36);
    canvas.fill_rounded_rect(panel, 36, scheme.surface_container_high);
    canvas.draw_text(panel.x + 36, panel.y + 28, 4, "Power", scheme.on_surface);
    canvas.draw_text(
        panel.x + 36,
        panel.y + 72,
        2,
        "Choose what this session should do",
        scheme.on_surface_variant,
    );
    let options = [("Restart", Icon::Restart), ("Power off", Icon::Power)];
    let mut index = 0;
    while index < 2 {
        let option = power_option(canvas.width(), canvas.height(), index);
        let selected = state.power_index == index;
        if selected {
            canvas.fill_rounded_rect(option, 24, scheme.primary_container);
        }
        let color = if selected {
            scheme.on_primary_container
        } else {
            scheme.on_surface
        };
        draw_icon(
            canvas,
            options[index].1,
            option.x + 20,
            option.y + 12,
            36,
            color,
            if selected {
                scheme.primary_container
            } else {
                scheme.surface_container_high
            },
        );
        canvas.draw_text(option.x + 72, option.y + 20, 3, options[index].0, color);
        index += 1;
    }
    canvas.draw_text(
        panel.x + 36,
        panel.bottom() - 32,
        1,
        "ENTER CONFIRM - ESC CANCEL",
        scheme.on_surface_variant,
    );
}

fn status_rect(width: u32) -> Rect {
    Rect::new(MARGIN, 16, width - MARGIN * 2, STATUS_HEIGHT)
}

fn window_rect(width: u32, height: u32) -> Rect {
    let margin = 80;
    let top = 104;
    Rect::new(margin, top, width - margin * 2, height - top - 148)
}

fn content_rect(width: u32, height: u32) -> Rect {
    let window = window_rect(width, height);
    Rect::new(
        window.x + 32,
        window.y + WINDOW_TITLE_HEIGHT + 8,
        window.width - 64,
        window.height - WINDOW_TITLE_HEIGHT - 40,
    )
}

fn home_card_rect(width: u32, height: u32, index: usize) -> Rect {
    let area = content_rect(width, height);
    let gap = 24;
    let card_width = (area.width - gap * 2) / 3;
    Rect::new(
        area.x + index as u32 * (card_width + gap),
        area.y + 104,
        card_width,
        250,
    )
}

fn settings_row_rect(width: u32, height: u32, index: usize) -> Rect {
    let area = content_rect(width, height);
    Rect::new(
        area.x,
        area.y + 84 + index as u32 * 56,
        area.width.min(760),
        48,
    )
}

fn files_entry_rect(width: u32, height: u32, index: usize) -> Rect {
    let area = content_rect(width, height);
    Rect::new(area.x + 12, area.y + 96 + index as u32 * 48, 300 - 24, 40)
}

fn dock_rect(width: u32, height: u32) -> Rect {
    Rect::new((width - 584) / 2, height - 96 - 24, 584, 96)
}

fn dock_item_rect(width: u32, height: u32, index: usize) -> Rect {
    let dock = dock_rect(width, height);
    let item_width = dock.width / 4;
    let center_x = dock.x + item_width * index as u32 + item_width / 2;
    Rect::new(center_x - 62, dock.y + 8, 124, dock.height - 16)
}

fn launcher_panel(width: u32, height: u32) -> Rect {
    Rect::new((width - 900) / 2, (height - 560) / 2, 900, 560)
}

fn launcher_tile(width: u32, height: u32, index: usize) -> Rect {
    let panel = launcher_panel(width, height);
    let gap = 24;
    let tile_width = (panel.width - 80 - gap) / 2;
    let tile_height = 160;
    let column = index as u32 % 2;
    let row = index as u32 / 2;
    Rect::new(
        panel.x + 40 + column * (tile_width + gap),
        panel.y + 116 + row * (tile_height + gap),
        tile_width,
        tile_height,
    )
}

fn quick_settings_panel(width: u32) -> Rect {
    Rect::new(width - 480, 100, 440, 620)
}

fn quick_settings_row(width: u32, index: usize) -> Rect {
    let panel = quick_settings_panel(width);
    Rect::new(
        panel.x + 20,
        panel.y + 112 + index as u32 * 64,
        panel.width - 40,
        56,
    )
}

fn notifications_panel(width: u32) -> Rect {
    Rect::new(width - 500, 100, 460, 560)
}

fn notification_card(width: u32, index: usize) -> Rect {
    let panel = notifications_panel(width);
    Rect::new(
        panel.x + 20,
        panel.y + 100 + index as u32 * 128,
        panel.width - 40,
        112,
    )
}

fn power_panel(width: u32, height: u32) -> Rect {
    Rect::new((width - 520) / 2, (height - 300) / 2, 520, 300)
}

fn power_option(width: u32, height: u32, index: usize) -> Rect {
    let panel = power_panel(width, height);
    Rect::new(
        panel.x + 24,
        panel.y + 112 + index as u32 * 72,
        panel.width - 48,
        60,
    )
}

/// Translates a pointer click into the same actions as keyboard navigation.
pub fn pointer_click(state: &mut ShellState, width: u32, height: u32) -> ShellEvent {
    let x = state.pointer_x.clamp(0, width.saturating_sub(1) as i32) as u32;
    let y = state.pointer_y.clamp(0, height.saturating_sub(1) as i32) as u32;
    state.show_pointer();
    match state.overlay {
        Overlay::None => {
            if status_rect(width).contains(x, y) {
                return state.handle_key(KEY_F2, 1);
            }
            let dock = dock_rect(width, height);
            if dock.contains(x, y) {
                let item_width = dock.width / 4;
                let index = ((x - dock.x) / item_width).min(3) as usize;
                state.dock_index = index;
                state.focus = Focus::Dock;
                return state.handle_key(KEY_ENTER, 1);
            }
            let window = window_rect(width, height);
            if window.contains(x, y) {
                if x >= window.right().saturating_sub(72) && y <= window.y + WINDOW_TITLE_HEIGHT {
                    return state.handle_key(KEY_ESC, 1);
                }
                match state.app {
                    App::Home => {
                        let mut index = 0;
                        while index < 3 {
                            if home_card_rect(width, height, index).contains(x, y) {
                                state.home_card = index;
                                return state.handle_key(KEY_ENTER, 1);
                            }
                            index += 1;
                        }
                    }
                    App::Settings => {
                        let mut index = 0;
                        while index < SETTINGS_ROWS {
                            if settings_row_rect(width, height, index).contains(x, y) {
                                state.settings.selected = index;
                                return state.handle_key(KEY_ENTER, 1);
                            }
                            index += 1;
                        }
                    }
                    App::Files => {
                        let mut index = 0;
                        let count = FilesState::entries(state.files.directory).len();
                        while index < count {
                            if files_entry_rect(width, height, index).contains(x, y) {
                                state.files.selected = index;
                                state.files.preview = false;
                                return state.handle_key(KEY_ENTER, 1);
                            }
                            index += 1;
                        }
                    }
                    App::Terminal => {}
                }
                state.focus = Focus::Window;
                state.dirty = true;
                return ShellEvent::Redraw;
            }
            ShellEvent::None
        }
        Overlay::Launcher => {
            if launcher_panel(width, height).contains(x, y) {
                let mut index = 0;
                while index < App::LAUNCHER.len() {
                    if launcher_tile(width, height, index).contains(x, y) {
                        state.launcher_index = index;
                        return state.handle_key(KEY_ENTER, 1);
                    }
                    index += 1;
                }
                return ShellEvent::Redraw;
            }
            state.handle_key(KEY_ESC, 1)
        }
        Overlay::QuickSettings => {
            if quick_settings_panel(width).contains(x, y) {
                let mut index = 0;
                while index < 6 {
                    if quick_settings_row(width, index).contains(x, y) {
                        state.settings.selected = index;
                        return state.handle_key(KEY_ENTER, 1);
                    }
                    index += 1;
                }
                return ShellEvent::Redraw;
            }
            state.handle_key(KEY_ESC, 1)
        }
        Overlay::Notifications => {
            if notifications_panel(width).contains(x, y) {
                let mut index = 0;
                while index < state.notifications_active {
                    if notification_card(width, index).contains(x, y) {
                        state.notification_index = index;
                        return state.handle_key(KEY_ENTER, 1);
                    }
                    index += 1;
                }
                return ShellEvent::Redraw;
            }
            state.handle_key(KEY_ESC, 1)
        }
        Overlay::Lock => state.handle_key(KEY_ENTER, 1),
        Overlay::Power => {
            if power_panel(width, height).contains(x, y) {
                let mut index = 0;
                while index < 2 {
                    if power_option(width, height, index).contains(x, y) {
                        state.power_index = index;
                        return state.handle_key(KEY_ENTER, 1);
                    }
                    index += 1;
                }
                return ShellEvent::Redraw;
            }
            state.handle_key(KEY_ESC, 1)
        }
    }
}

fn draw_pointer(canvas: &mut Canvas, state: &ShellState) {
    if !state.pointer_visible {
        return;
    }
    let x = state.pointer_x.max(0) as u32;
    let y = state.pointer_y.max(0) as u32;
    let outline = [
        Point::new(x as f32, y as f32),
        Point::new(x as f32, y as f32 + 20.0),
        Point::new(x as f32 + 5.0, y as f32 + 15.0),
        Point::new(x as f32 + 9.0, y as f32 + 23.0),
        Point::new(x as f32 + 13.0, y as f32 + 21.0),
        Point::new(x as f32 + 9.0, y as f32 + 13.0),
        Point::new(x as f32 + 15.0, y as f32 + 13.0),
    ];
    let fill = [
        Point::new(x as f32 + 2.0, y as f32 + 3.0),
        Point::new(x as f32 + 2.0, y as f32 + 16.0),
        Point::new(x as f32 + 6.0, y as f32 + 12.0),
        Point::new(x as f32 + 9.0, y as f32 + 19.0),
        Point::new(x as f32 + 11.0, y as f32 + 18.0),
        Point::new(x as f32 + 8.0, y as f32 + 11.0),
        Point::new(x as f32 + 13.0, y as f32 + 11.0),
    ];
    canvas.fill_polygon(&outline, state.scheme.inverse_surface);
    canvas.fill_polygon(&fill, state.scheme.inverse_on_surface);
}

fn draw_scrim(canvas: &mut Canvas, scheme: ColorScheme, alpha: u8) {
    canvas.blend_rect(
        Rect::new(0, 0, canvas.width(), canvas.height()),
        scheme.surface_container_lowest,
        alpha,
    );
}

fn draw_shadow(canvas: &mut Canvas, rect: Rect, radius: u32) {
    let mut layer = 0;
    while layer < 4 {
        let offset = (layer + 1) * 3;
        canvas.blend_rounded_rect(
            Rect::new(rect.x, rect.y + offset, rect.width, rect.height),
            radius,
            0x000000,
            (14 + layer * 8) as u8,
        );
        layer += 1;
    }
}

fn draw_switch(
    canvas: &mut Canvas,
    rect: Rect,
    enabled: bool,
    track_color: u32,
    off_color: u32,
    knob_color: u32,
) {
    canvas.fill_rounded_rect(
        rect,
        rect.height / 2,
        if enabled { track_color } else { off_color },
    );
    let knob_x = if enabled {
        rect.right() - rect.height / 2
    } else {
        rect.x + rect.height / 2
    };
    canvas.fill_circle(
        knob_x,
        rect.center_y(),
        rect.height / 2 - 6,
        if enabled { knob_color } else { track_color },
    );
}

#[derive(Clone, Copy)]
enum Icon {
    Terminal,
    Files,
    Folder,
    File,
    Settings,
    Home,
    Wifi,
    Battery,
    Lock,
    Power,
    Restart,
    Close,
}

fn icon_for_app(app: App) -> Icon {
    match app {
        App::Home => Icon::Home,
        App::Terminal => Icon::Terminal,
        App::Files => Icon::Files,
        App::Settings => Icon::Settings,
    }
}

fn app_description(app: App) -> &'static str {
    match app {
        App::Home => "Desktop overview",
        App::Terminal => "Rust command shell",
        App::Files => "Browse the home space",
        App::Settings => "Theme and motion",
    }
}

fn draw_icon(
    canvas: &mut Canvas,
    icon: Icon,
    x: u32,
    y: u32,
    size: u32,
    color: u32,
    background: u32,
) {
    let unit = (size / 10).max(1);
    let center_x = x + size / 2;
    let center_y = y + size / 2;
    match icon {
        Icon::Terminal => {
            canvas.fill_rounded_rect(Rect::new(x, y, size, size), unit * 2, color);
            canvas.fill_rounded_rect(
                Rect::new(x + unit, y + unit, size - unit * 2, size - unit * 2),
                unit,
                background,
            );
            canvas.draw_text(x + unit * 2, y + unit * 2, unit.max(1), ">_", color);
        }
        Icon::Files | Icon::Folder => {
            canvas.fill_rounded_rect(
                Rect::new(x + unit, y + unit * 2, size - unit * 2, size - unit * 3),
                unit * 2,
                color,
            );
            canvas.fill_rounded_rect(
                Rect::new(x + unit * 2, y + unit, size / 2, unit * 3),
                unit,
                color,
            );
            canvas.fill_rounded_rect(
                Rect::new(x + unit * 2, y + unit * 3, size - unit * 4, size - unit * 4),
                unit,
                background,
            );
        }
        Icon::File => {
            canvas.fill_rounded_rect(
                Rect::new(x + unit * 2, y + unit, size - unit * 4, size - unit * 2),
                unit,
                color,
            );
            canvas.fill_rect(
                Rect::new(x + unit * 3, y + unit * 4, size - unit * 6, unit),
                background,
            );
            canvas.fill_rect(
                Rect::new(x + unit * 3, y + unit * 6, size - unit * 6, unit),
                background,
            );
        }
        Icon::Settings => {
            canvas.stroke_circle(center_x, center_y, size / 2, unit * 2, color);
            let mut index = 0;
            while index < 4 {
                let angle_x = [0_i32, 1, 0, -1][index];
                let angle_y = [1_i32, 0, -1, 0][index];
                canvas.draw_line(
                    center_x as i32 + angle_x * (size as i32 / 2 - unit as i32),
                    center_y as i32 + angle_y * (size as i32 / 2 - unit as i32),
                    center_x as i32 + angle_x * (size as i32 / 2 + unit as i32),
                    center_y as i32 + angle_y * (size as i32 / 2 + unit as i32),
                    unit,
                    color,
                );
                index += 1;
            }
        }
        Icon::Home => {
            canvas.fill_rounded_rect(
                Rect::new(x + unit, y + unit * 2, size - unit * 2, size - unit * 3),
                unit * 2,
                color,
            );
            canvas.fill_rect(
                Rect::new(x + unit * 3, y + unit * 3, unit * 2, unit * 2),
                background,
            );
            canvas.fill_rect(
                Rect::new(x + size - unit * 5, y + unit * 3, unit * 2, unit * 2),
                background,
            );
            canvas.fill_rect(
                Rect::new(x + unit * 3, y + size - unit * 4, unit * 2, unit * 2),
                background,
            );
            canvas.fill_rect(
                Rect::new(x + size - unit * 5, y + size - unit * 4, unit * 2, unit * 2),
                background,
            );
        }
        Icon::Wifi => {
            let bars = 3;
            let mut index = 0;
            while index < bars {
                let width = size - index as u32 * unit * 2;
                let bar = Rect::new(
                    center_x - width / 2,
                    y + unit + index as u32 * unit * 2,
                    width,
                    unit,
                );
                canvas.fill_rounded_rect(bar, unit / 2, color);
                index += 1;
            }
            canvas.fill_circle(center_x, y + size - unit, unit, color);
        }
        Icon::Battery => {
            canvas.fill_rounded_rect(
                Rect::new(x, y + unit, size - unit * 2, size - unit * 2),
                unit,
                color,
            );
            canvas.fill_rounded_rect(
                Rect::new(x + unit, y + unit * 2, size - unit * 4, size - unit * 4),
                unit / 2,
                background,
            );
            canvas.fill_rounded_rect(
                Rect::new(
                    x + unit,
                    y + unit * 2,
                    (size - unit * 4) * 3 / 5,
                    size - unit * 4,
                ),
                unit / 2,
                color,
            );
            canvas.fill_rounded_rect(
                Rect::new(x + size - unit * 2, y + unit * 3, unit * 2, size - unit * 6),
                unit / 2,
                color,
            );
        }
        Icon::Lock => {
            canvas.stroke_circle(center_x, y + size / 2 - unit, size / 3, unit * 2, color);
            canvas.fill_rounded_rect(
                Rect::new(x + unit * 2, y + size / 2, size - unit * 4, size / 2 - unit),
                unit,
                color,
            );
            canvas.fill_circle(center_x, y + size / 2 + size / 6, unit, background);
        }
        Icon::Power => {
            canvas.stroke_circle(center_x, center_y + unit, size / 2 - unit, unit * 2, color);
            canvas.fill_rect(
                Rect::new(center_x - unit / 2, y + unit, unit.max(2), size / 2),
                color,
            );
        }
        Icon::Restart => {
            canvas.stroke_circle(center_x, center_y, size / 2 - unit, unit * 2, color);
            canvas.fill_rect(Rect::new(center_x + size / 4, y, unit * 2, unit * 4), color);
            canvas.fill_rect(
                Rect::new(center_x + size / 4, y + unit, unit * 5, unit * 2),
                color,
            );
        }
        Icon::Close => {
            canvas.draw_line(
                (x + unit * 2) as i32,
                (y + unit * 2) as i32,
                (x + size - unit * 2) as i32,
                (y + size - unit * 2) as i32,
                unit,
                color,
            );
            canvas.draw_line(
                (x + size - unit * 2) as i32,
                (y + unit * 2) as i32,
                (x + unit * 2) as i32,
                (y + size - unit * 2) as i32,
                unit,
                color,
            );
        }
    }
}

/// Formats the boot-relative clock into a fixed buffer.
pub fn clock_text(state: &ShellState) -> ClockText {
    let mut buffer = ClockText::new();
    buffer.push_two(state.clock_hour() as u8);
    buffer.push(b':');
    buffer.push_two(state.clock_minute() as u8);
    buffer
}

pub struct ClockText {
    bytes: [u8; 5],
    len: usize,
}

impl ClockText {
    fn new() -> Self {
        Self {
            bytes: [0; 5],
            len: 0,
        }
    }

    fn push(&mut self, byte: u8) {
        if self.len < self.bytes.len() {
            self.bytes[self.len] = byte;
            self.len += 1;
        }
    }

    fn push_two(&mut self, value: u8) {
        self.push(b'0' + value / 10);
        self.push(b'0' + value % 10);
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
}

fn format_u32(buffer: &mut [u8; 4], value: u32) -> &str {
    let mut length = 0;
    let mut remaining = value.min(999);
    loop {
        buffer[length] = b'0' + (remaining % 10) as u8;
        length += 1;
        remaining /= 10;
        if remaining == 0 || length == buffer.len() {
            break;
        }
    }
    let mut index = 0;
    while index < length / 2 {
        buffer.swap(index, length - 1 - index);
        index += 1;
    }
    core::str::from_utf8(&buffer[..length]).unwrap_or("")
}

trait ExpandRect {
    fn expand(self, amount: u32) -> Rect;
}

impl ExpandRect for Rect {
    fn expand(self, amount: u32) -> Rect {
        Rect::new(
            self.x.saturating_sub(amount),
            self.y.saturating_sub(amount),
            self.width + amount * 2,
            self.height + amount * 2,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_clock_with_leading_zero() {
        let mut state = ShellState::new();
        state.uptime_seconds = 0;
        assert_eq!(clock_text(&state).as_str(), "09:41");
        state.uptime_seconds = 60;
        assert_eq!(clock_text(&state).as_str(), "09:42");
    }

    #[test]
    fn clock_wraps_minutes_and_hours() {
        let mut state = ShellState::new();
        state.uptime_seconds = 19 * 60;
        assert_eq!(clock_text(&state).as_str(), "10:00");
        state.uptime_seconds = 859 * 60;
        assert_eq!(clock_text(&state).as_str(), "00:00");
    }

    #[test]
    fn format_u32_formats_small_numbers() {
        let mut buffer = [0_u8; 4];
        assert_eq!(format_u32(&mut buffer, 0), "0");
        assert_eq!(format_u32(&mut buffer, 70), "70");
        assert_eq!(format_u32(&mut buffer, 100), "100");
    }
}
