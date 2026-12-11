//! Host-testable Forma shell state.
//!
//! The display runtime owns pixels and Linux input; this crate owns navigation,
//! focus, overlay, app, and power state so behavior can be tested without a VM.
//! It is `no_std` compatible and uses fixed-size buffers only.

#![cfg_attr(not(test), no_std)]

use ochre_forma::OCHRE_SEED;
use ochre_forma::palette::ColorScheme;

pub const EV_KEY: u16 = 1;

pub const KEY_ESC: u16 = 1;
pub const KEY_BACKSPACE: u16 = 14;
pub const KEY_TAB: u16 = 15;
pub const KEY_ENTER: u16 = 28;
pub const KEY_LEFTSHIFT: u16 = 42;
pub const KEY_RIGHTSHIFT: u16 = 54;
pub const KEY_F1: u16 = 59;
pub const KEY_F2: u16 = 60;
pub const KEY_F3: u16 = 61;
pub const KEY_F4: u16 = 62;
pub const KEY_F5: u16 = 63;
pub const KEY_HOME: u16 = 102;
pub const KEY_UP: u16 = 103;
pub const KEY_LEFT: u16 = 105;
pub const KEY_RIGHT: u16 = 106;
pub const KEY_DOWN: u16 = 108;
pub const KEY_LEFTMETA: u16 = 125;

/// The four dock applications, also used by the launcher and Home cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Home,
    Terminal,
    Files,
    Settings,
}

impl App {
    pub const ALL: [App; 4] = [App::Home, App::Terminal, App::Files, App::Settings];
    pub const LAUNCHER: [App; 4] = [App::Terminal, App::Files, App::Settings, App::Home];

    pub const fn title(self) -> &'static str {
        match self {
            App::Home => "Home",
            App::Terminal => "Terminal",
            App::Files => "Files",
            App::Settings => "Settings",
        }
    }

    pub const fn dock_label(self) -> &'static str {
        match self {
            App::Home => "Home",
            App::Terminal => "Terminal",
            App::Files => "Files",
            App::Settings => "Settings",
        }
    }
}

/// Shell overlays are compositor-owned surfaces above the app window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    None,
    Launcher,
    QuickSettings,
    Notifications,
    Lock,
    Power,
}

impl Overlay {
    pub const fn name(self) -> &'static str {
        match self {
            Overlay::None => "none",
            Overlay::Launcher => "launcher",
            Overlay::QuickSettings => "quick-settings",
            Overlay::Notifications => "notifications",
            Overlay::Lock => "lock",
            Overlay::Power => "power",
        }
    }
}

/// Input focus between the app window and the dock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Window,
    Dock,
}

/// What the shell asks the runtime to do after a key press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShellEvent {
    None,
    Redraw,
    App(App),
    Overlay(Overlay),
    Command,
    PowerOff,
    Restart,
}

/// A fixed-capacity ASCII text buffer.
#[derive(Clone, Copy)]
pub struct TextBuffer<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> TextBuffer<N> {
    pub const fn new() -> Self {
        Self {
            bytes: [0; N],
            len: 0,
        }
    }

    pub fn clear(&mut self) {
        self.bytes = [0; N];
        self.len = 0;
    }

    pub fn push_str(&mut self, text: &str) {
        for byte in text.bytes() {
            self.push_byte(byte);
        }
    }

    pub fn push_byte(&mut self, byte: u8) {
        if self.len < N {
            self.bytes[self.len] = byte;
            self.len += 1;
        }
    }

    pub fn push_char(&mut self, character: char) {
        let mut buffer = [0_u8; 4];
        self.push_str(character.encode_utf8(&mut buffer));
    }

    pub fn backspace(&mut self) {
        if self.len > 0 {
            self.len -= 1;
            self.bytes[self.len] = 0;
        }
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn truncate(&mut self, length: usize) {
        self.len = length.min(self.len);
        self.bytes[self.len..].fill(0);
    }
}

impl<const N: usize> Default for TextBuffer<N> {
    fn default() -> Self {
        Self::new()
    }
}

pub const TERMINAL_LINES: usize = 12;
pub const TERMINAL_LINE_LEN: usize = 56;

/// Terminal scrollback and input state.
#[derive(Clone, Copy)]
pub struct Terminal {
    pub input: TextBuffer<96>,
    pub lines: [TextBuffer<TERMINAL_LINE_LEN>; TERMINAL_LINES],
    pub line_count: usize,
    pub history: [TextBuffer<96>; 4],
    pub history_count: usize,
}

impl Terminal {
    pub const fn new() -> Self {
        Self {
            input: TextBuffer::new(),
            lines: [TextBuffer::new(); TERMINAL_LINES],
            line_count: 0,
            history: [TextBuffer::new(); 4],
            history_count: 0,
        }
    }

    pub fn push_line(&mut self, text: &str) {
        if self.line_count == TERMINAL_LINES {
            let mut index = 1;
            while index < TERMINAL_LINES {
                self.lines[index - 1] = self.lines[index];
                index += 1;
            }
            self.line_count -= 1;
        }
        let mut line = TextBuffer::new();
        line.push_str(text);
        self.lines[self.line_count] = line;
        self.line_count += 1;
    }

    fn remember(&mut self) {
        if self.input.is_empty() {
            return;
        }
        let mut index = self.history_count.min(self.history.len() - 1);
        while index > 0 {
            self.history[index] = self.history[index - 1];
            index -= 1;
        }
        self.history[0] = self.input;
        self.history_count = (self.history_count + 1).min(self.history.len());
    }

    fn recall(&mut self, offset: usize) {
        if offset < self.history_count {
            self.input = self.history[offset];
        }
    }
}

impl Default for Terminal {
    fn default() -> Self {
        Self::new()
    }
}

pub const SETTINGS_ROWS: usize = 7;

/// Settings app and quick-settings toggles.
#[derive(Clone, Copy)]
pub struct SettingsState {
    pub dark: bool,
    pub wifi: bool,
    pub bluetooth: bool,
    pub night_light: bool,
    pub reduce_motion: bool,
    pub brightness: u8,
    pub selected: usize,
}

impl SettingsState {
    pub const fn new() -> Self {
        Self {
            dark: true,
            wifi: true,
            bluetooth: false,
            night_light: false,
            reduce_motion: false,
            brightness: 70,
            selected: 0,
        }
    }

    pub const fn label(row: usize) -> &'static str {
        match row {
            0 => "Dark theme",
            1 => "Wi-Fi",
            2 => "Bluetooth",
            3 => "Night light",
            4 => "Brightness",
            5 => "Reduce motion",
            6 => "About Forma",
            _ => "",
        }
    }

    pub const fn enabled(&self, row: usize) -> bool {
        match row {
            0 => self.dark,
            1 => self.wifi,
            2 => self.bluetooth,
            3 => self.night_light,
            5 => self.reduce_motion,
            _ => false,
        }
    }

    pub fn toggle(&mut self, row: usize) {
        match row {
            0 => self.dark = !self.dark,
            1 => self.wifi = !self.wifi,
            2 => self.bluetooth = !self.bluetooth,
            3 => self.night_light = !self.night_light,
            5 => self.reduce_motion = !self.reduce_motion,
            _ => {}
        }
    }

    pub fn adjust_brightness(&mut self, direction: i32) {
        let value = self.brightness as i32 + direction * 10;
        self.brightness = value.clamp(20, 100) as u8;
    }
}

impl Default for SettingsState {
    fn default() -> Self {
        Self::new()
    }
}

/// Virtual file browser state. Entries are static demo content until a Rust
/// filesystem client API exists.
#[derive(Clone, Copy)]
pub struct FilesState {
    pub directory: u8,
    pub selected: usize,
    pub preview: bool,
}

impl FilesState {
    pub const fn new() -> Self {
        Self {
            directory: 0,
            selected: 0,
            preview: false,
        }
    }

    pub fn entries(directory: u8) -> &'static [&'static str] {
        match directory {
            0 => &["Documents/", "Pictures/", "notes.txt", "welcome.md"],
            1 => &["../", "ideas.txt", "draft.md"],
            2 => &["../", "wallpaper.ppm", "screenshot.ppm"],
            _ => &[],
        }
    }

    pub fn selected_name(&self) -> &'static str {
        Self::entries(self.directory)
            .get(self.selected)
            .copied()
            .unwrap_or("")
    }

    pub fn preview_text(&self) -> &'static str {
        match (self.directory, self.selected_name()) {
            (0, "notes.txt") => "Forma shell notes: use F1 for apps, F2 for settings.",
            (0, "welcome.md") => "Welcome to OchreOS. This desktop is rendered by Rust.",
            (1, "ideas.txt") => "Idea: connect the terminal to a real process service.",
            (1, "draft.md") => "Draft: compositor surfaces need a client protocol.",
            (2, "wallpaper.ppm") => "A generated Ochre wallpaper lives here in a future build.",
            (2, "screenshot.ppm") => "QEMU screendumps are captured by the build tool.",
            _ => "Directory. Press Enter to open or backspace to go up.",
        }
    }

    pub fn move_selection(&mut self, direction: i32) {
        let count = Self::entries(self.directory).len();
        if count == 0 {
            self.selected = 0;
            return;
        }
        let value = self.selected as i32 + direction;
        self.selected = value.rem_euclid(count as i32) as usize;
    }

    pub fn activate(&mut self) {
        match self.selected_name() {
            "Documents/" => {
                self.directory = 1;
                self.selected = 0;
                self.preview = false;
            }
            "Pictures/" => {
                self.directory = 2;
                self.selected = 0;
                self.preview = false;
            }
            "../" => {
                self.directory = 0;
                self.selected = 0;
                self.preview = false;
            }
            "" => {}
            _ => self.preview = true,
        }
    }

    pub fn go_up(&mut self) {
        if self.directory != 0 {
            self.directory = 0;
            self.selected = 0;
            self.preview = false;
        }
    }

    pub fn path(&self) -> &'static str {
        match self.directory {
            0 => "/home/ochre",
            1 => "/home/ochre/Documents",
            2 => "/home/ochre/Pictures",
            _ => "/",
        }
    }
}

impl Default for FilesState {
    fn default() -> Self {
        Self::new()
    }
}

pub const NOTIFICATION_COUNT: usize = 3;

/// Notification records are static shell-owned content for now.
pub fn notification(index: usize) -> (&'static str, &'static str) {
    match index {
        0 => ("Forma", "Compositor surfaces are live in QEMU."),
        1 => ("Build", "Kernel 7.3.8 and initramfs are pinned."),
        2 => ("Network", "DNS for ochreos.nacer0s.com is pending."),
        _ => ("OchreOS", "No new notifications."),
    }
}

/// The complete shell state rendered by the display runtime.
#[derive(Clone, Copy)]
pub struct ShellState {
    pub app: App,
    pub overlay: Overlay,
    pub focus: Focus,
    pub dock_index: usize,
    pub home_card: usize,
    pub launcher_index: usize,
    pub notification_index: usize,
    pub notifications_active: usize,
    pub power_index: usize,
    pub settings: SettingsState,
    pub terminal: Terminal,
    pub files: FilesState,
    pub shift: bool,
    pub scheme: ColorScheme,
    pub last_command: TextBuffer<48>,
    pub uptime_seconds: u64,
    pub pointer_x: i32,
    pub pointer_y: i32,
    pub pointer_visible: bool,
    pub dirty: bool,
}

impl ShellState {
    pub fn new() -> Self {
        let settings = SettingsState::new();
        let scheme = if settings.dark {
            ColorScheme::dark(OCHRE_SEED)
        } else {
            ColorScheme::light(OCHRE_SEED)
        };
        let mut terminal = Terminal::new();
        terminal.push_line("OchreOS Forma terminal 0.1");
        terminal.push_line("Type help and press Enter.");
        Self {
            app: App::Home,
            overlay: Overlay::None,
            focus: Focus::Window,
            dock_index: 0,
            home_card: 0,
            launcher_index: 0,
            notification_index: 0,
            notifications_active: NOTIFICATION_COUNT,
            power_index: 0,
            settings,
            terminal,
            files: FilesState::new(),
            shift: false,
            scheme,
            last_command: TextBuffer::new(),
            uptime_seconds: 0,
            pointer_x: 640,
            pointer_y: 400,
            pointer_visible: false,
            dirty: true,
        }
    }

    pub fn set_dark(&mut self, dark: bool) {
        if self.settings.dark != dark {
            self.settings.dark = dark;
            self.scheme = if dark {
                ColorScheme::dark(OCHRE_SEED)
            } else {
                ColorScheme::light(OCHRE_SEED)
            };
            self.dirty = true;
        }
    }

    /// Advances the boot-relative clock and returns whether a redraw is needed.
    pub fn tick(&mut self, uptime_seconds: u64) -> bool {
        if self.uptime_seconds / 60 != uptime_seconds / 60 {
            self.uptime_seconds = uptime_seconds;
            self.dirty = true;
            return true;
        }
        self.uptime_seconds = uptime_seconds;
        false
    }

    /// Moves the relative pointer and clamps it to the scanout.
    pub fn move_pointer(&mut self, dx: i32, dy: i32, width: u32, height: u32) {
        let max_x = width.saturating_sub(1) as i32;
        let max_y = height.saturating_sub(1) as i32;
        self.pointer_x = (self.pointer_x + dx).clamp(0, max_x);
        self.pointer_y = (self.pointer_y + dy).clamp(0, max_y);
        self.pointer_visible = true;
        self.dirty = true;
    }

    /// Shows the pointer without moving it; used for absolute devices later.
    pub fn show_pointer(&mut self) {
        if !self.pointer_visible {
            self.pointer_visible = true;
            self.dirty = true;
        }
    }

    pub const fn clock_hour(&self) -> u32 {
        ((9 + (41 + self.uptime_seconds / 60) / 60) % 24) as u32
    }

    pub const fn clock_minute(&self) -> u32 {
        ((41 + self.uptime_seconds / 60) % 60) as u32
    }

    pub fn open_app(&mut self, app: App) -> ShellEvent {
        self.app = app;
        self.focus = Focus::Window;
        self.overlay = Overlay::None;
        self.dirty = true;
        ShellEvent::App(app)
    }

    fn set_overlay(&mut self, overlay: Overlay) -> ShellEvent {
        self.overlay = overlay;
        self.dirty = true;
        ShellEvent::Overlay(overlay)
    }

    fn toggle_overlay(&mut self, overlay: Overlay) -> ShellEvent {
        if self.overlay == overlay {
            self.set_overlay(Overlay::None)
        } else {
            self.set_overlay(overlay)
        }
    }

    fn run_terminal_command(&mut self) -> ShellEvent {
        let command = self.terminal.input;
        self.terminal.remember();
        self.terminal.input.clear();
        self.last_command.clear();
        self.last_command.push_str(command.as_str());
        let line = command.as_str().trim();
        if line.is_empty() {
            self.dirty = true;
            return ShellEvent::None;
        }
        let mut echo = TextBuffer::<TERMINAL_LINE_LEN>::new();
        echo.push_str("> ");
        echo.push_str(line);
        self.terminal.push_line(echo.as_str());

        if line == "help" {
            self.terminal.push_line("help  about  uname  date  clear");
            self.terminal.push_line("echo <text>  theme  files  lock");
            self.terminal.push_line("poweroff  reboot");
        } else if line == "about" {
            self.terminal
                .push_line("OchreOS: Rust-first Linux with Forma");
            self.terminal
                .push_line("Shell 0.1, Linux 7.3.8, software render");
        } else if line == "uname" {
            self.terminal.push_line("OchreOS 0.1 x86_64 forma");
        } else if line == "date" {
            let mut output = TextBuffer::<TERMINAL_LINE_LEN>::new();
            output.push_str("boot uptime ");
            write_decimal(&mut output, self.uptime_seconds as u32);
            output.push_str(" seconds");
            self.terminal.push_line(output.as_str());
        } else if line == "clear" {
            self.terminal.line_count = 0;
        } else if let Some(text) = line.strip_prefix("echo ") {
            self.terminal.push_line(text);
        } else if line == "theme" {
            let dark = !self.settings.dark;
            self.set_dark(dark);
            self.terminal.push_line(if dark {
                "theme: dark ochre"
            } else {
                "theme: light ochre"
            });
        } else if line == "files" {
            return self.open_app(App::Files);
        } else if line == "lock" {
            return self.set_overlay(Overlay::Lock);
        } else if line == "poweroff" {
            return ShellEvent::PowerOff;
        } else if line == "reboot" {
            return ShellEvent::Restart;
        } else {
            self.terminal.push_line("command not found");
        }
        self.dirty = true;
        ShellEvent::Command
    }

    /// Handles one Linux evdev key event. Returns the resulting shell action.
    pub fn handle_key(&mut self, code: u16, value: i32) -> ShellEvent {
        if code == KEY_LEFTSHIFT || code == KEY_RIGHTSHIFT {
            self.shift = value != 0;
            return ShellEvent::None;
        }
        // Ignore releases; repeats (2) are useful for typing and navigation.
        if value == 0 {
            return ShellEvent::None;
        }

        if self.overlay == Overlay::Lock {
            if code == KEY_ENTER {
                self.shift = false;
                return self.set_overlay(Overlay::None);
            }
            return ShellEvent::None;
        }

        match code {
            KEY_F1 => return self.toggle_overlay(Overlay::Launcher),
            KEY_F2 => return self.toggle_overlay(Overlay::QuickSettings),
            KEY_F3 => return self.toggle_overlay(Overlay::Notifications),
            KEY_F4 => {
                self.shift = false;
                return self.set_overlay(Overlay::Lock);
            }
            KEY_F5 => return self.toggle_overlay(Overlay::Power),
            KEY_ESC => {
                if self.overlay != Overlay::None {
                    self.shift = false;
                    return self.set_overlay(Overlay::None);
                }
                if self.app != App::Home {
                    self.shift = false;
                    return self.open_app(App::Home);
                }
                return ShellEvent::None;
            }
            _ => {}
        }

        if self.overlay != Overlay::None {
            return self.handle_overlay_key(code);
        }

        if code == KEY_TAB {
            self.focus = match self.focus {
                Focus::Window => Focus::Dock,
                Focus::Dock => Focus::Window,
            };
            self.dirty = true;
            return ShellEvent::Redraw;
        }

        match self.focus {
            Focus::Dock => self.handle_dock_key(code),
            Focus::Window => self.handle_window_key(code),
        }
    }

    fn handle_dock_key(&mut self, code: u16) -> ShellEvent {
        match code {
            KEY_LEFT => {
                self.dock_index = (self.dock_index + App::ALL.len() - 1) % App::ALL.len();
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_RIGHT => {
                self.dock_index = (self.dock_index + 1) % App::ALL.len();
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_UP | KEY_ENTER => {
                let app = App::ALL[self.dock_index];
                self.open_app(app)
            }
            KEY_DOWN => {
                self.focus = Focus::Window;
                self.dirty = true;
                ShellEvent::Redraw
            }
            _ => ShellEvent::None,
        }
    }

    fn handle_window_key(&mut self, code: u16) -> ShellEvent {
        match self.app {
            App::Home => self.handle_home_key(code),
            App::Terminal => self.handle_terminal_key(code),
            App::Files => self.handle_files_key(code),
            App::Settings => self.handle_settings_key(code),
        }
    }

    fn handle_home_key(&mut self, code: u16) -> ShellEvent {
        match code {
            KEY_LEFT => {
                self.home_card = (self.home_card + 2) % 3;
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_RIGHT => {
                self.home_card = (self.home_card + 1) % 3;
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_ENTER => {
                let app = match self.home_card {
                    0 => App::Terminal,
                    1 => App::Files,
                    _ => App::Settings,
                };
                self.open_app(app)
            }
            KEY_DOWN => {
                self.focus = Focus::Dock;
                self.dirty = true;
                ShellEvent::Redraw
            }
            _ => ShellEvent::None,
        }
    }

    fn handle_terminal_key(&mut self, code: u16) -> ShellEvent {
        match code {
            KEY_ENTER => self.run_terminal_command(),
            KEY_BACKSPACE => {
                if !self.terminal.input.is_empty() {
                    self.terminal.input.backspace();
                    self.dirty = true;
                    ShellEvent::Redraw
                } else {
                    ShellEvent::None
                }
            }
            KEY_UP => {
                self.terminal.recall(0);
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_DOWN => {
                self.terminal.input.clear();
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_TAB => {
                self.focus = Focus::Dock;
                self.dirty = true;
                ShellEvent::Redraw
            }
            _ => {
                if let Some(character) = key_to_char(code, self.shift) {
                    self.terminal.input.push_char(character);
                    self.dirty = true;
                    ShellEvent::Redraw
                } else {
                    ShellEvent::None
                }
            }
        }
    }

    fn handle_files_key(&mut self, code: u16) -> ShellEvent {
        match code {
            KEY_UP => {
                self.files.move_selection(-1);
                self.files.preview = false;
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_DOWN => {
                self.files.move_selection(1);
                self.files.preview = false;
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_ENTER | KEY_RIGHT => {
                self.files.activate();
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_LEFT | KEY_BACKSPACE => {
                self.files.go_up();
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_TAB => {
                self.focus = Focus::Dock;
                self.dirty = true;
                ShellEvent::Redraw
            }
            _ => ShellEvent::None,
        }
    }

    fn handle_settings_key(&mut self, code: u16) -> ShellEvent {
        match code {
            KEY_UP => {
                self.settings.selected =
                    (self.settings.selected + SETTINGS_ROWS - 1) % SETTINGS_ROWS;
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_DOWN => {
                self.settings.selected = (self.settings.selected + 1) % SETTINGS_ROWS;
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_ENTER | KEY_RIGHT => {
                let selected = self.settings.selected;
                if selected == 4 {
                    self.settings.adjust_brightness(1);
                } else if selected == 0 {
                    let dark = !self.settings.dark;
                    self.set_dark(dark);
                } else {
                    self.settings.toggle(selected);
                }
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_LEFT => {
                if self.settings.selected == 4 {
                    self.settings.adjust_brightness(-1);
                    self.dirty = true;
                    return ShellEvent::Redraw;
                }
                self.focus = Focus::Dock;
                self.dirty = true;
                ShellEvent::Redraw
            }
            KEY_TAB => {
                self.focus = Focus::Dock;
                self.dirty = true;
                ShellEvent::Redraw
            }
            _ => ShellEvent::None,
        }
    }

    fn handle_overlay_key(&mut self, code: u16) -> ShellEvent {
        match self.overlay {
            Overlay::Launcher => match code {
                KEY_LEFT => {
                    if self.launcher_index % 2 == 1 {
                        self.launcher_index -= 1;
                    }
                    self.dirty = true;
                    ShellEvent::Redraw
                }
                KEY_RIGHT => {
                    if self.launcher_index.is_multiple_of(2) && self.launcher_index < 3 {
                        self.launcher_index += 1;
                    }
                    self.dirty = true;
                    ShellEvent::Redraw
                }
                KEY_UP => {
                    if self.launcher_index >= 2 {
                        self.launcher_index -= 2;
                    }
                    self.dirty = true;
                    ShellEvent::Redraw
                }
                KEY_DOWN => {
                    if self.launcher_index < 2 {
                        self.launcher_index += 2;
                    }
                    self.dirty = true;
                    ShellEvent::Redraw
                }
                KEY_ENTER => {
                    let app = App::LAUNCHER[self.launcher_index];
                    self.open_app(app)
                }
                _ => ShellEvent::None,
            },
            Overlay::QuickSettings => match code {
                KEY_UP => {
                    self.settings.selected = (self.settings.selected + 5) % 6;
                    self.dirty = true;
                    ShellEvent::Redraw
                }
                KEY_DOWN => {
                    self.settings.selected = (self.settings.selected + 1) % 6;
                    self.dirty = true;
                    ShellEvent::Redraw
                }
                KEY_ENTER | KEY_RIGHT => {
                    let selected = self.settings.selected;
                    if selected == 4 {
                        self.settings.adjust_brightness(1);
                    } else if selected == 0 {
                        let dark = !self.settings.dark;
                        self.set_dark(dark);
                    } else {
                        self.settings.toggle(selected);
                    }
                    self.dirty = true;
                    ShellEvent::Redraw
                }
                KEY_LEFT => {
                    if self.settings.selected == 4 {
                        self.settings.adjust_brightness(-1);
                        self.dirty = true;
                        ShellEvent::Redraw
                    } else {
                        ShellEvent::None
                    }
                }
                _ => ShellEvent::None,
            },
            Overlay::Notifications => match code {
                KEY_DOWN => {
                    if self.notifications_active > 0 {
                        self.notification_index =
                            (self.notification_index + 1) % self.notifications_active;
                    }
                    self.dirty = true;
                    ShellEvent::Redraw
                }
                KEY_UP => {
                    if self.notifications_active > 0 {
                        self.notification_index =
                            (self.notification_index + self.notifications_active - 1)
                                % self.notifications_active;
                    }
                    self.dirty = true;
                    ShellEvent::Redraw
                }
                KEY_ENTER => {
                    if self.notifications_active > 0 {
                        self.notifications_active -= 1;
                        self.notification_index = self
                            .notification_index
                            .min(self.notifications_active.saturating_sub(1));
                    }
                    self.dirty = true;
                    ShellEvent::Redraw
                }
                _ => ShellEvent::None,
            },
            Overlay::Power => match code {
                KEY_UP | KEY_DOWN | KEY_TAB => {
                    self.power_index = (self.power_index + 1) % 2;
                    self.dirty = true;
                    ShellEvent::Redraw
                }
                KEY_ENTER => {
                    if self.power_index == 0 {
                        ShellEvent::Restart
                    } else {
                        ShellEvent::PowerOff
                    }
                }
                _ => ShellEvent::None,
            },
            Overlay::Lock | Overlay::None => ShellEvent::None,
        }
    }
}

impl Default for ShellState {
    fn default() -> Self {
        Self::new()
    }
}

/// Maps a Linux key code to printable ASCII for the terminal.
pub fn key_to_char(code: u16, shift: bool) -> Option<char> {
    let character = match code {
        2..=11 => {
            const DIGITS: [char; 10] = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'];
            DIGITS[(code - 2) as usize]
        }
        12 => '-',
        13 => '=',
        16 => 'q',
        17 => 'w',
        18 => 'e',
        19 => 'r',
        20 => 't',
        21 => 'y',
        22 => 'u',
        23 => 'i',
        24 => 'o',
        25 => 'p',
        26 => '[',
        27 => ']',
        30 => 'a',
        31 => 's',
        32 => 'd',
        33 => 'f',
        34 => 'g',
        35 => 'h',
        36 => 'j',
        37 => 'k',
        38 => 'l',
        39 => ';',
        40 => '\'',
        41 => '`',
        43 => '\\',
        44 => 'z',
        45 => 'x',
        46 => 'c',
        47 => 'v',
        48 => 'b',
        49 => 'n',
        50 => 'm',
        51 => ',',
        52 => '.',
        53 => '/',
        57 => ' ',
        _ => return None,
    };
    if !shift {
        return Some(character);
    }
    Some(match character {
        '1' => '!',
        '2' => '@',
        '3' => '#',
        '4' => '$',
        '5' => '%',
        '6' => '^',
        '7' => '&',
        '8' => '*',
        '9' => '(',
        '0' => ')',
        '-' => '_',
        '=' => '+',
        '[' => '{',
        ']' => '}',
        ';' => ':',
        '\'' => '"',
        '`' => '~',
        '\\' => '|',
        ',' => '<',
        '.' => '>',
        '/' => '?',
        letter => letter.to_ascii_uppercase(),
    })
}

fn write_decimal(buffer: &mut TextBuffer<TERMINAL_LINE_LEN>, value: u32) {
    let mut digits = [0_u8; 10];
    let mut count = 0;
    let mut remaining = value;
    loop {
        digits[count] = b'0' + (remaining % 10) as u8;
        count += 1;
        remaining /= 10;
        if remaining == 0 {
            break;
        }
    }
    while count > 0 {
        count -= 1;
        buffer.push_byte(digits[count]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(shell: &mut ShellState, code: u16) -> ShellEvent {
        shell.handle_key(code, 1)
    }

    fn type_text(shell: &mut ShellState, text: &str) {
        for character in text.chars() {
            let code = (0_u16..=255)
                .find(|code| key_to_char(*code, false) == Some(character))
                .unwrap_or(0);
            if code != 0 {
                press(shell, code);
            }
        }
    }

    #[test]
    fn opens_and_closes_launcher() {
        let mut shell = ShellState::new();
        assert_eq!(
            press(&mut shell, KEY_F1),
            ShellEvent::Overlay(Overlay::Launcher)
        );
        assert_eq!(shell.overlay, Overlay::Launcher);
        assert_eq!(
            press(&mut shell, KEY_ESC),
            ShellEvent::Overlay(Overlay::None)
        );
        assert_eq!(shell.overlay, Overlay::None);
    }

    #[test]
    fn launcher_opens_terminal_and_typing_runs_commands() {
        let mut shell = ShellState::new();
        press(&mut shell, KEY_F1);
        assert_eq!(press(&mut shell, KEY_ENTER), ShellEvent::App(App::Terminal));
        assert_eq!(shell.app, App::Terminal);
        assert_eq!(shell.overlay, Overlay::None);

        type_text(&mut shell, "help");
        assert_eq!(shell.terminal.input.as_str(), "help");
        assert_eq!(press(&mut shell, KEY_ENTER), ShellEvent::Command);
        assert_eq!(shell.last_command.as_str(), "help");
        assert!(shell.terminal.line_count >= 4);
        assert_eq!(shell.terminal.input.as_str(), "");
    }

    #[test]
    fn terminal_can_echo_and_clear() {
        let mut shell = ShellState::new();
        shell.open_app(App::Terminal);
        type_text(&mut shell, "echo hello world");
        press(&mut shell, KEY_ENTER);
        let last = shell.terminal.lines[shell.terminal.line_count - 1];
        assert_eq!(last.as_str(), "hello world");
        type_text(&mut shell, "clear");
        press(&mut shell, KEY_ENTER);
        assert_eq!(shell.terminal.line_count, 0);
    }

    #[test]
    fn dock_navigation_and_enter_opens_apps() {
        let mut shell = ShellState::new();
        press(&mut shell, KEY_TAB);
        assert_eq!(shell.focus, Focus::Dock);
        press(&mut shell, KEY_RIGHT);
        assert_eq!(shell.dock_index, 1);
        assert_eq!(press(&mut shell, KEY_ENTER), ShellEvent::App(App::Terminal));
        assert_eq!(shell.app, App::Terminal);
    }

    #[test]
    fn settings_toggle_updates_scheme() {
        let mut shell = ShellState::new();
        shell.open_app(App::Settings);
        assert!(shell.scheme.is_dark);
        assert_eq!(press(&mut shell, KEY_ENTER), ShellEvent::Redraw);
        assert!(!shell.settings.dark);
        assert!(!shell.scheme.is_dark);
        assert_ne!(shell.scheme.surface, 0);
        press(&mut shell, KEY_DOWN);
        press(&mut shell, KEY_DOWN);
        press(&mut shell, KEY_DOWN);
        press(&mut shell, KEY_DOWN);
        assert_eq!(shell.settings.selected, 4);
        let before = shell.settings.brightness;
        press(&mut shell, KEY_RIGHT);
        assert!(shell.settings.brightness > before);
    }

    #[test]
    fn files_navigation_opens_directories_and_previews() {
        let mut shell = ShellState::new();
        shell.open_app(App::Files);
        assert_eq!(shell.files.selected_name(), "Documents/");
        press(&mut shell, KEY_ENTER);
        assert_eq!(shell.files.directory, 1);
        assert_eq!(shell.files.selected_name(), "../");
        press(&mut shell, KEY_DOWN);
        press(&mut shell, KEY_ENTER);
        assert!(shell.files.preview);
        press(&mut shell, KEY_BACKSPACE);
        assert_eq!(shell.files.directory, 0);
    }

    #[test]
    fn notification_dismissal_reduces_count() {
        let mut shell = ShellState::new();
        press(&mut shell, KEY_F3);
        assert_eq!(shell.notifications_active, NOTIFICATION_COUNT);
        press(&mut shell, KEY_ENTER);
        assert_eq!(shell.notifications_active, NOTIFICATION_COUNT - 1);
    }

    #[test]
    fn lock_ignores_shortcuts_until_enter() {
        let mut shell = ShellState::new();
        press(&mut shell, KEY_F4);
        assert_eq!(shell.overlay, Overlay::Lock);
        press(&mut shell, KEY_F1);
        assert_eq!(shell.overlay, Overlay::Lock);
        press(&mut shell, KEY_TAB);
        assert_eq!(shell.overlay, Overlay::Lock);
        assert_eq!(
            press(&mut shell, KEY_ENTER),
            ShellEvent::Overlay(Overlay::None)
        );
        assert_eq!(shell.overlay, Overlay::None);
    }

    #[test]
    fn power_menu_requests_power_off() {
        let mut shell = ShellState::new();
        press(&mut shell, KEY_F5);
        assert_eq!(shell.overlay, Overlay::Power);
        assert_eq!(press(&mut shell, KEY_ENTER), ShellEvent::Restart);
        assert_eq!(press(&mut shell, KEY_DOWN), ShellEvent::Redraw);
        assert_eq!(press(&mut shell, KEY_ENTER), ShellEvent::PowerOff);
    }

    #[test]
    fn key_mapping_handles_shift_and_letters() {
        assert_eq!(key_to_char(30, false), Some('a'));
        assert_eq!(key_to_char(30, true), Some('A'));
        assert_eq!(key_to_char(2, true), Some('!'));
        assert_eq!(key_to_char(57, false), Some(' '));
        assert_eq!(key_to_char(KEY_ENTER, false), None);
    }

    #[test]
    fn pointer_moves_and_clamps() {
        let mut shell = ShellState::new();
        assert!(!shell.pointer_visible);
        shell.move_pointer(50, -20, 1280, 800);
        assert!(shell.pointer_visible);
        assert_eq!((shell.pointer_x, shell.pointer_y), (690, 380));
        shell.move_pointer(-5000, 5000, 1280, 800);
        assert_eq!((shell.pointer_x, shell.pointer_y), (0, 799));
    }

    #[test]
    fn text_buffer_is_bounded() {
        let mut buffer = TextBuffer::<4>::new();
        buffer.push_str("abcdef");
        assert_eq!(buffer.as_str(), "abcd");
        buffer.backspace();
        assert_eq!(buffer.as_str(), "abc");
        buffer.truncate(1);
        assert_eq!(buffer.as_str(), "a");
    }
}
