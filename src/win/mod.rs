// Copyright (C) 2026 Bobby Voychin
// SPDX-License-Identifier: GPL-3.0-only

//! The Windows side: windows on the screen, mouse and keyboard, the tray icon and starting up.

mod desktop;
pub mod helper;
pub mod letters;
mod panel;
mod reader;
mod speedtest;
mod spoken;
mod startup;
mod store;
mod surface;
mod system;
mod tray;
mod web;

use crate::model::{SIZES, Section, Settings, part};
use crate::readings::{Held, Link, Readings, State, Way};
use crate::settings;
use crate::speedtest::Waits;
use crate::ui::canvas::Art;
use crate::ui::dash;
use crate::ui::menu::LOOKING;
use panel::Panel;
use reader::{Reader, Want};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::time::{Duration, Instant};
use surface::Surface;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SetErrorMode};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};
use windows::Win32::System::Recovery::{RESTART_NO_CRASH, RESTART_NO_HANG, RESTART_NO_REBOOT, RegisterApplicationRestart};
use windows::Win32::System::Threading::{
    CreateMutexW, GetCurrentProcess, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW,
    TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::NIN_SELECT;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

/// New numbers are ready.
const WM_READINGS: u32 = WM_APP + 1;
/// The tray icon was used.
const WM_TRAY: u32 = WM_APP + 2;
/// Towns were found, or not.
const WM_TOWNS: u32 = WM_APP + 3;
/// CyberDash was started a second time.
const WM_AGAIN: u32 = WM_APP + 4;
/// A screen reader wants something done.
const WM_SPOKEN: u32 = WM_APP + 5;
/// The speed test is a step further.
const WM_SPEED_TEST: u32 = WM_APP + 6;
/// The answer about a newer version is there.
const WM_UPDATE: u32 = WM_APP + 7;

const TIMER_HINT: usize = 1;
const TIMER_DESKTOP: usize = 2;
const TIMER_SAVE: usize = 3;
const TIMER_ALARM: usize = 4;

/// The light around a section that got too hot swells three times, slowly, and then stays.
const SWELL: f32 = 1.6;
const SWELLS: f32 = 3.0;

const CLASS: PCWSTR = w!("CyberDash");
/// Noted at the window of the dashboard: which settings file it uses.
const SETTINGS_ID: PCWSTR = w!("CyberDash settings");
/// Space kept to the edge of the screen on the first start.
const EDGE: i32 = 24;
/// After a start a place is kept this long for what was on the dashboard the last time: the network
/// and the helper for the temperature may still be starting too.
const SETTLED: Duration = Duration::from_secs(60);
/// Percent. Below this the text cannot be read, so on a very small screen it may take more room.
const SMALLEST: u16 = 60;

/// The dashboard stays under other windows, except when always on top or when the desktop is shown.
static FLOATS: AtomicBool = AtomicBool::new(false);
/// The window of the dashboard, for the few places that cannot ask the app.
static DASH: AtomicIsize = AtomicIsize::new(0);

fn dash_window() -> HWND {
    HWND(DASH.load(Relaxed) as _)
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

/// The windows of all copies that run now.
fn running() -> Vec<HWND> {
    let mut found = Vec::new();
    while found.len() < 50
        && let Ok(window) = unsafe { FindWindowExW(None, found.last().copied(), CLASS, w!("CyberDash")) }
    {
        found.push(window);
    }
    found
}

/// Lets the copy that already runs with these settings show itself. The one from the Store and an
/// installed one may each have a file of their own, and still only one of them runs: `any` finds it.
fn bring_forward(id: u64, any: bool) {
    unsafe {
        let all = running();
        let same = all.iter().find(|w| GetPropW(**w, SETTINGS_ID).0 as u64 == id);
        let Some(&first) = same.or(all.first().filter(|_| any)) else { return };
        let mut process = 0;
        GetWindowThreadProcessId(first, Some(&mut process));
        _ = AllowSetForegroundWindow(process);
        _ = PostMessageW(Some(first), WM_AGAIN, WPARAM(0), LPARAM(0));
    }
}

/// The installer asks for this before it replaces or removes the program. Ends every copy that
/// runs from the same file, and no other.
fn quit_the_running_ones() {
    let file = |process| {
        let mut name = [0u16; 1024];
        let mut n = name.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(name.as_mut_ptr()), &mut n) }.is_ok();
        ok.then(|| String::from_utf16_lossy(&name[..n as usize]).to_lowercase())
    };
    unsafe {
        let mine = file(GetCurrentProcess());
        for window in running() {
            let mut id = 0;
            GetWindowThreadProcessId(window, Some(&mut id));
            let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, id) else { continue };
            if mine.is_some() && file(process) == mine {
                _ = PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0));
                WaitForSingleObject(process, 5000);
            }
            _ = CloseHandle(process);
        }
    }
}

pub fn run() {
    // a file with the name of a Windows part, put beside the .exe, is never loaded
    _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
    let mut path = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(a) = args.next() {
        if a == "--settings" {
            path = args.next().map(PathBuf::from);
        } else if a == "--quit" {
            return quit_the_running_ones();
        } else if a == "--forget-start" {
            // the uninstaller asks for this
            return startup::forget();
        }
    }
    unsafe {
        // or Windows may ask for a disc when it is asked about an empty drive
        SetErrorMode(SEM_FAILCRITICALERRORS);
        let usual = system::settings_path();
        let Some(path) = path.map(|p| system::full_path(&p)).or_else(|| usual.clone()) else { return };
        // one copy for each settings file, so a separate file can be used for trying things out
        let id = system::file_id(&path);
        let is_usual = usual.is_some_and(|u| system::file_id(&u) == id);
        let name = if is_usual { "Local\\CyberDash".into() } else { format!("Local\\CyberDash {id:x}") };
        let only = CreateMutexW(None, false, &HSTRING::from(name));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return bring_forward(id, is_usual);
        }
        std::mem::forget(only);
        if is_usual && store::package().is_some() {
            // the Store closes the app to update it; only then Windows starts it again
            _ = RegisterApplicationRestart(None, RESTART_NO_CRASH | RESTART_NO_HANG | RESTART_NO_REBOOT);
        }
        if !is_usual {
            _ = startup::OWN_SETTINGS.set(path.clone());
        }
        let Ok(module) = GetModuleHandleW(None) else { return };
        let class = WNDCLASSW {
            lpfnWndProc: Some(on_message),
            hInstance: module.into(),
            lpszClassName: CLASS,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hIcon: LoadIconW(Some(module.into()), PCWSTR(1 as _)).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&class);
        let settings = settings::load(&path);
        FLOATS.store(settings.on_top, Relaxed);
        let Some(window) = make_window(w!("CyberDash"), WS_EX_NOACTIVATE) else { return };
        DASH.store(window.0 as isize, Relaxed);
        _ = SetPropW(window, SETTINGS_ID, Some(HANDLE(id as _)));
        APP.with(|a| *a.borrow_mut() = Some(App::new(window, settings, path)));
        with_app(|app| app.start());

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        with_app(|app| {
            app.tray.remove();
            app.save();
        });
        // All is saved. The usual way out first waits for every part of Windows that is just being
        // loaded, which took up to five seconds, for example while the antivirus looks at one.
        _ = TerminateProcess(GetCurrentProcess(), 0);
    }
}

fn make_window(title: PCWSTR, extra: WINDOW_EX_STYLE) -> Option<HWND> {
    unsafe {
        let module = GetModuleHandleW(None).ok()?;
        CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | extra, CLASS, title, WS_POPUP, 0, 0, 0, 0, None, None, Some(module.into()), None).ok()
    }
}

/// Nothing happens when a message arrives while another one is still being handled.
fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok().and_then(|mut a| a.as_mut().map(f)))
}

extern "system" fn on_message(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_DESTROY && hwnd == dash_window() {
        // even when the app is busy with something else at this moment, or it would run on unseen
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    if msg == WM_WINDOWPOSCHANGING && l.0 != 0 && !FLOATS.load(Relaxed) {
        // keep the dashboard on the desktop, whatever is clicked
        let is_dash = with_app(|a| a.dash == hwnd);
        if is_dash == Some(true) {
            let pos = unsafe { &mut *(l.0 as *mut WINDOWPOS) };
            pos.hwndInsertAfter = HWND_BOTTOM;
            pos.flags &= !SWP_NOZORDER;
        }
    }
    let done = with_app(|app| app.message(hwnd, msg, w, l)).flatten();
    done.unwrap_or_else(|| unsafe { DefWindowProcW(hwnd, msg, w, l) })
}

fn hand() {
    unsafe { _ = SetCursor(LoadCursorW(None, IDC_HAND).ok()) };
}

fn point(l: LPARAM) -> (i32, i32) {
    (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32)
}

struct App {
    art: Art,
    settings: Settings,
    path: PathBuf,
    unsaved: bool,
    now: Readings,
    /// For the moment after a town is chosen; otherwise the readings bring the time.
    clocks: system::Clocks,
    reader: Reader,
    dash: HWND,
    surface: Surface,
    at: (i32, i32),
    size: (i32, i32),
    scale: f32,
    /// The chosen size at the last drawing, and the largest one that fits now. In percent.
    chosen: u16,
    largest: u16,
    hints: Vec<dash::Hint>,
    spoken: spoken::Shared,
    /// Where the dashboard was taken hold of.
    held: Option<(i32, i32)>,
    dragged: bool,
    pointer: Option<(f32, f32)>,
    tip: Option<(HWND, Surface)>,
    menu: Option<Panel>,
    /// The About box or the question about the internet speed; one at a time.
    dialog: Option<Panel>,
    held_speed: Held,
    /// Where Cloudflare allows no more speed tests for now.
    waits: Waits,
    /// When the last alarm for heat started, while its light still moves.
    alarm: Option<Instant>,
    /// The cities Windows knows by itself, while the menu is open.
    cities: Vec<crate::model::Choice>,
    tray: tray::Tray,
    covered: bool,
    /// Until everything had time to come, see `SETTLED`.
    settling: Option<Instant>,
}

impl App {
    fn new(dash: HWND, mut settings: Settings, path: PathBuf) -> Self {
        settings.fresh |= !path.exists();
        App {
            art: {
                let mut art = Art::new();
                art.fonts.system = Some(letters::SYSTEM);
                art
            },
            reader: Reader::start(dash),
            settings,
            path,
            unsaved: false,
            now: Readings::default(),
            clocks: system::Clocks::default(),
            dash,
            surface: Surface::new(),
            at: (0, 0),
            size: (0, 0),
            scale: 1.0,
            chosen: 0,
            largest: 100,
            hints: Vec::new(),
            spoken: spoken::Spoken::new(dash, "CyberDash"),
            held: None,
            dragged: false,
            pointer: None,
            tip: None,
            menu: None,
            dialog: None,
            held_speed: Held::default(),
            waits: Waits::default(),
            alarm: None,
            cities: Vec::new(),
            tray: tray::Tray::new(dash),
            covered: false,
            settling: Some(Instant::now() + SETTLED),
        }
    }

    /// Opens or closes the one way to the internet.
    fn set_gate(&self) {
        web::allow(!self.settings.hat && !self.settings.fresh);
    }

    fn start(&mut self) {
        self.set_gate();
        self.tell_reader();
        // The picture comes first, in the size it had the last time, and the readings after it. The very
        // first time nobody knows that size.
        let known = self.settings.seen.is_some();
        if known {
            self.now.leave_old_towns(&self.settings);
            self.now.clock = self.clocks.of(&self.settings);
        } else {
            self.now = self.reader.first();
        }
        let start = self.settings.place.unwrap_or_else(|| {
            let area = desktop::work_area((0, 0));
            (area.right - EDGE, area.top + EDGE)
        });
        self.at = start;
        // moves it to its screen first, so the size of that screen is used
        unsafe { _ = SetWindowPos(self.dash, None, start.0, start.1, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER) };
        self.draw();
        unsafe { _ = ShowWindow(self.dash, SW_SHOWNOACTIVATE) };
        self.layer();
        if known {
            self.reader.begin();
        }
        self.tray.add();
        desktop::watch();
        startup::move_over();
    }

    /// Notes what is on the dashboard, for the next start.
    fn note_seen(&mut self) {
        if self.settling.is_none() && self.now.whole && !self.covered {
            let seen = Some(dash::seen(&self.settings, &self.now));
            self.unsaved |= seen != self.settings.seen;
            self.settings.seen = seen;
        }
    }

    fn save(&mut self) {
        self.note_seen();
        if std::mem::take(&mut self.unsaved) && settings::save(&self.path, &self.settings).is_err() {
            // something else holds the file or the disk is full: try again later
            self.unsaved = true;
            unsafe { SetTimer(Some(self.dash), TIMER_SAVE, 10_000, None) };
        }
    }

    /// Saves in a moment, so dragging a slider does not write the file every time.
    fn save_soon(&mut self) {
        self.unsaved = true;
        unsafe { SetTimer(Some(self.dash), TIMER_SAVE, 800, None) };
    }

    fn tell_reader(&self) {
        self.reader.want(Want::from(&self.settings, self.covered));
    }

    fn draw(&mut self) {
        let dpi = unsafe { GetDpiForWindow(self.dash) }.max(96) as f32 / 96.0;
        // never more than nine tenths of its screen, whatever size was chosen
        let area = desktop::work_area(self.settings.place.unwrap_or((0, 0)));
        let mut waiting = None;
        if let Some(seen) = self.settings.seen.as_ref().filter(|_| self.settling.is_some()) {
            waiting.insert(self.now.clone()).expect(seen);
        }
        let now = waiting.as_ref().unwrap_or(&self.now);
        let fits = |room: i32, needs: f32| room as f32 * 0.9 / (needs * dpi) * 100.0;
        let most = fits(area.bottom - area.top, dash::height(&self.settings, now)).min(fits(area.right - area.left, dash::WIDTH));
        self.largest = (most as u16).clamp(SMALLEST, *SIZES.end());
        self.scale = dpi * self.settings.size.min(self.largest) as f32 / 100.0;
        let picture = {
            let part = self.alarm.map_or(0.0, |a| a.elapsed().as_secs_f32() / SWELL);
            let swell = if part < SWELLS { 1.0 + (part * std::f32::consts::PI).sin().powi(2) } else { 1.0 };
            dash::draw(&mut self.art, &self.settings, now, self.scale, swell)
        };
        self.hints = picture.hints;
        let old = std::mem::replace(&mut self.size, (picture.pixmap.width() as i32, picture.pixmap.height() as i32));
        if self.chosen != self.settings.size && old != (0, 0) {
            self.keep_corner(old);
        }
        self.chosen = self.settings.size;
        // away from its own place only while that is off the screen, and back when it is not
        let home = self.settings.place.unwrap_or_else(|| {
            let area = desktop::work_area((0, 0));
            (area.right - EDGE - self.size.0, area.top + EDGE)
        });
        self.at = desktop::keep_visible(home, self.size);
        self.surface.show(self.dash, self.at, &picture.pixmap);
        let (at, size) = ((self.at.0 as f32, self.at.1 as f32), (self.size.0 as f32 / self.scale, self.size.1 as f32 / self.scale));
        spoken::update(&self.spoken, &picture.words, None, at, size, self.scale);
    }

    /// After a change of size, the corner nearest to the edges of the screen stays where it was.
    fn keep_corner(&mut self, old: (i32, i32)) {
        let area = desktop::work_area((self.at.0 + old.0 / 2, self.at.1 + old.1 / 2));
        let Some(place) = &mut self.settings.place else { return };
        if area.right - self.at.0 - old.0 < self.at.0 - area.left {
            place.0 += old.0 - self.size.0;
        }
        if area.bottom - self.at.1 - old.1 < self.at.1 - area.top {
            place.1 += old.1 - self.size.1;
        }
    }

    /// Puts the dashboard on top or under everything else.
    fn layer(&mut self) {
        let floats = self.settings.on_top || desktop::is_shown();
        FLOATS.store(floats, Relaxed);
        let after = if floats { HWND_TOPMOST } else { HWND_BOTTOM };
        unsafe {
            if !floats {
                _ = SetWindowPos(self.dash, Some(HWND_NOTOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
            }
            _ = SetWindowPos(self.dash, Some(after), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
        }
    }

    /// The user changed a setting.
    fn changed(&mut self) {
        self.settings.fresh = false;
        self.set_gate();
        self.tell_reader();
        self.layer();
        if self.now.leave_old_towns(&self.settings) {
            self.now.clock = self.clocks.of(&self.settings);
        }
        self.draw();
        self.save_soon();
    }

    fn message(&mut self, hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        if self.menu.as_ref().is_some_and(|p| p.hwnd == hwnd) || self.dialog.as_ref().is_some_and(|p| p.hwnd == hwnd) {
            return self.panel_message(hwnd, msg, w, l);
        }
        if hwnd != self.dash {
            return None;
        }
        match msg {
            WM_READINGS => {
                self.new_readings();
            }
            WM_LBUTTONDOWN => {
                self.hide_tip();
                self.close_menu();
                (self.held, self.dragged) = (Some(point(l)), false);
                unsafe { SetCapture(hwnd) };
            }
            WM_MOUSEMOVE => self.moved(point(l)),
            WM_LBUTTONUP | WM_CAPTURECHANGED => {
                if self.held.take().is_some() {
                    unsafe { _ = ReleaseCapture() };
                    if self.dragged {
                        self.settings.place = Some(self.at);
                        self.save_soon();
                    }
                    self.draw(); // the new screen may have another scale
                }
            }
            WM_MOUSELEAVE => {
                self.pointer = None;
                self.hide_tip();
            }
            WM_RBUTTONUP => {
                self.hide_tip();
                self.open_menu(None);
            }
            WM_GETOBJECT => return spoken::answer(&self.spoken, w, l),
            WM_AGAIN => self.open_menu(None),
            WM_TRAY => match l.0 as u32 & 0xffff {
                WM_CONTEXTMENU | NIN_SELECT | tray::NIN_KEYSELECT => {
                    let (x, y) = (w.0 as i16 as i32, (w.0 >> 16) as i16 as i32);
                    self.open_menu(Some((x, y)));
                }
                _ => {}
            },
            WM_TOWNS => {
                // only while it is still waited for: the box may be closed, or that of the other clock
                let menu = self.menu.as_mut().and_then(Panel::menu).filter(|m| m.note == LOOKING);
                if let (Some(found), Some(menu)) = (self.reader.towns(), menu) {
                    menu.note = match &found {
                        None => "No answer. Is the internet on?",
                        Some(t) if t.is_empty() => "Nothing found. Try the English name.",
                        _ => "",
                    };
                    menu.towns = found.unwrap_or_default();
                    self.draw_found();
                }
            }
            WM_SPEED_TEST => self.test_moved(),
            WM_UPDATE => self.update_found(),
            WM_TIMER => match w.0 {
                TIMER_HINT => {
                    unsafe { _ = KillTimer(Some(hwnd), TIMER_HINT) };
                    self.show_tip();
                }
                TIMER_DESKTOP => {
                    unsafe { _ = KillTimer(Some(hwnd), TIMER_DESKTOP) };
                    self.layer();
                }
                TIMER_ALARM => {
                    if self.covered || self.alarm.is_none_or(|a| a.elapsed().as_secs_f32() > SWELL * SWELLS) {
                        unsafe { _ = KillTimer(Some(hwnd), TIMER_ALARM) };
                        self.alarm = None;
                    }
                    if self.held.is_none() {
                        self.draw();
                    }
                }
                TIMER_SAVE => {
                    unsafe { _ = KillTimer(Some(hwnd), TIMER_SAVE) };
                    self.save();
                }
                _ => return None,
            },
            WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
                // drawing also brings it back to its own place when that screen is there again
                self.draw();
                return None;
            }
            WM_ENDSESSION => self.save(),
            // nothing on the dashboard can be pressed or filled in
            WM_SPOKEN => drop(self.spoken.wishes()),
            _ if msg == self.tray.restarted => {
                self.tray.add();
                // the desktop came with it, and the room without the taskbar is another
                self.layer();
                self.draw();
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    fn new_readings(&mut self) {
        let covered = desktop::is_covered(self.dash);
        let uncovered = self.covered && !covered;
        if covered != self.covered {
            self.covered = covered;
            self.tell_reader();
        }
        let mut now = self.reader.latest();
        let settled = self.settling.is_some_and(|t| t <= Instant::now()) && now.whole;
        if settled {
            self.settling = None;
        } else if self.settling.is_some() && !self.settings.on_top && self.held.is_none() && self.tip.is_none() && self.menu.is_none() && self.dialog.is_none()
        {
            // the desktop may have come after CyberDash and lie over it
            self.layer();
        }
        self.correct_speed(&now);
        let vpns = now.adapters.iter().filter(|a| a.link == Link::Vpn).map(|a| (a.id, a.title.as_str()));
        if self.settings.keep_vpns(vpns) {
            self.tell_reader();
            self.save_soon();
        }
        if self.settings.follow_main(&now) {
            self.tell_reader();
            self.save_soon();
        }
        let [first, second] = &now.completed;
        let completed = self.settings.complete_town(Section::Clock, first.as_ref()) | self.settings.complete_town(Section::Second, second.as_ref());
        if completed {
            self.tell_reader();
            self.save_soon();
        }
        let met = now.cpu.helper && self.settings.meet_helper();
        if met {
            self.tell_reader();
            self.save_soon();
        }
        // read before the last change
        if now.leave_old_towns(&self.settings) {
            now.clock = self.clocks.of(&self.settings);
        }
        // new drives or a first reading change the menu too
        let names = |r: &Readings| r.sections().into_iter().map(|s| (s, r.label(s), r.adapter(s).and_then(|n| n.network))).collect::<Vec<_>>();
        let menu_changes = self.menu.is_some() && (completed || met || names(&now) != names(&self.now));
        let same = now == self.now;
        let hot: Vec<_> = now.fried.iter().filter(|s| !self.now.fried.contains(s) && self.settings.shows(**s, part::TEMPERATURE)).copied().collect();
        self.now = now;
        for s in &hot {
            spoken::say(&self.spoken, &dash::alarm_words(*s, &self.now));
        }
        if !hot.is_empty() && !covered && desktop::may_move() {
            self.alarm = Some(Instant::now());
            unsafe { SetTimer(Some(self.dash), TIMER_ALARM, 100, None) };
        }
        if !covered && (!same || uncovered || settled) && self.held.is_none() {
            self.draw();
        }
        if self.settling.is_none() && !covered && (settled || self.settings.seen.is_none()) {
            self.save();
        }
        if menu_changes {
            self.draw_menu();
        }
        if self.look_at_wait() {
            self.draw_speed();
        }
        let ready = self.now.net.network.is_some() && self.now.net.state == State::Online && self.settings.has(Section::Net);
        if ready && !self.settings.asked && !covered && self.held.is_none() && self.menu.is_none() && self.dialog.is_none() {
            self.open_speed(true, Section::Net);
        }
    }

    /// A faster speed than the user typed, held for some seconds, counts from then on.
    fn correct_speed(&mut self, now: &Readings) {
        if self.dialog.as_ref().is_some_and(Panel::is_testing) {
            // the test itself says what it found
            self.held_speed = Held::default();
            return;
        }
        let Some(held) = self.held_speed.add(&now.net) else { return };
        let known = now.net.network.and_then(|n| self.settings.internet.get_mut(&n));
        if known.is_some_and(|v| v.correct(held)) {
            self.save_soon();
        }
    }

    fn moved(&mut self, (x, y): (i32, i32)) {
        if let Some((hx, hy)) = self.held {
            let (px, py) = desktop::pointer();
            let to = desktop::keep_visible((px - hx, py - hy), self.size);
            self.dragged |= to != self.at;
            self.at = to;
            unsafe { _ = SetWindowPos(self.dash, None, self.at.0, self.at.1, 0, 0, SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER) };
            return;
        }
        if self.pointer.is_none() {
            let mut t = TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: self.dash, dwHoverTime: 0 };
            unsafe { _ = TrackMouseEvent(&mut t) };
        }
        let at = (x as f32 / self.scale, y as f32 / self.scale);
        if self.pointer != Some(at) {
            self.pointer = Some(at);
            self.hide_tip();
            if self.hints.iter().any(|h| h.area.has(at.0, at.1)) {
                unsafe { SetTimer(Some(self.dash), TIMER_HINT, 450, None) };
            }
        }
    }

    fn hide_tip(&mut self) {
        if let Some((hwnd, _)) = self.tip.take() {
            unsafe { _ = DestroyWindow(hwnd) };
        }
        unsafe { _ = KillTimer(Some(self.dash), TIMER_HINT) };
    }

    fn show_tip(&mut self) {
        let Some((x, y)) = self.pointer else { return };
        let Some(text) = self.hints.iter().find(|h| h.area.has(x, y)).map(|h| h.text.clone()) else { return };
        let Some(hwnd) = make_window(w!("CyberDash hint"), WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOPMOST) else { return };
        let scale = unsafe { GetDpiForWindow(self.dash) }.max(96) as f32 / 96.0;
        let picture = panel::tip(&mut self.art, &text, scale);
        let (px, py) = desktop::pointer();
        let size = (picture.width() as i32, picture.height() as i32);
        let at = desktop::keep_visible((px, py + (20.0 * scale) as i32), size);
        let mut surface = Surface::new();
        surface.show(hwnd, at, &picture);
        unsafe { _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        self.tip = Some((hwnd, surface));
    }

    fn quit(&mut self) {
        self.close_menu();
        self.save();
        self.tray.remove();
        unsafe { PostQuitMessage(0) };
    }
}
