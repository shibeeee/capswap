#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use capswap::keys::{self, Key, combo_name, parse_combo};
use capswap::platform::{self, Command, Event, Hook};
use capswap::profile::{Binding, Mode, Profile, clean, conflict, split_list};
use capswap::store::{Entry, Settings, Store, Theme};
use capswap::VERSION;
use slint::{CloseRequestResponse, ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel, Weak};

slint::include_modules!();

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if platform::already_running() {
        return Ok(());
    }
    let ui = MainWindow::new()?;
    let tray = Tray::new()?;
    let store = Store::open(platform::data_dir())?;
    let first_run = store.is_first_run();
    let background = std::env::args().any(|a| a == "--background");

    let weak = ui.as_weak();
    let hook = Hook::start(move |event| {
        let _ = weak.upgrade_in_event_loop(move |_| with_app(|app| app.on_event(event)));
    });
    let app = App {
        settings: store.load_settings(),
        signature: store.signature(),
        entries: store.load(),
        store,
        hook,
        ui: ui.as_weak(),
        tray: tray.as_weak(),
        rows: Rc::new(VecModel::default()),
        current: 0,
        active: vec![],
        draft: Draft::default(),
        new_profile: None,
    };
    APP.set(Some(app));
    connect(&ui, &tray);
    with_app(|app| app.start(first_run));

    // Picks up files edited by hand.
    let watch = Timer::default();
    watch.start(TimerMode::Repeated, Duration::from_secs(2), || with_app(App::check_files));

    tray.show()?;
    if !background {
        with_app(App::show);
    }
    slint::run_event_loop_until_quit()?;
    // Drops the hook, which lets go of any key still held.
    APP.take();
    Ok(())
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn with_app(f: impl FnOnce(&mut App)) {
    APP.with(|cell| {
        if let Ok(mut app) = cell.try_borrow_mut()
            && let Some(app) = app.as_mut()
        {
            f(app);
        }
    });
}

/// The key being added or edited.
#[derive(Default)]
struct Draft {
    /// Its place in the profile. `None` when it is new.
    index: Option<usize>,
    from: Option<Key>,
    to: Option<Vec<Key>>,
}

struct App {
    store: Store,
    settings: Settings,
    signature: Vec<(std::path::PathBuf, u64, Option<std::time::SystemTime>)>,
    entries: Vec<Entry>,
    hook: Hook,
    ui: Weak<MainWindow>,
    tray: Weak<Tray>,
    rows: Rc<VecModel<KeyRow>>,
    current: usize,
    active: Vec<String>,
    draft: Draft,
    new_profile: Option<Profile>,
}

/// Connects every button to the app.
fn connect(ui: &MainWindow, tray: &Tray) {
    let g = ui.global::<Ui>();
    g.on_set_enabled(|on| with_app(|a| a.set_enabled(on)));
    g.on_select(|i| with_app(|a| a.select(i as usize)));
    g.on_set_profile_enabled(|on| with_app(|a| a.change_profile(|p| p.enabled = on)));
    g.on_new_profile(|| with_app(|a| a.start_profile(Profile::default(), true)));
    g.on_duplicate(|| {
        with_app(|a| {
            let Some(e) = a.entries.get(a.current) else { return };
            let mut copy = e.profile.clone();
            copy.name += " copy";
            a.start_profile(copy, false);
        })
    });
    g.on_edit_details(|| with_app(App::edit_details));
    g.on_save_details(|name, text| with_app(|a| a.save_details(&name, &text)));
    g.on_delete_profile(|| with_app(App::delete_profile));
    g.on_set_key_enabled(|i, on| with_app(|a| a.change_profile(|p| p.keys[i as usize].enabled = on)));

    g.on_add_key(|| with_app(|a| a.edit_key(None)));
    g.on_edit_key(|i| with_app(|a| a.edit_key(Some(i as usize))));
    g.on_record(|what| with_app(|a| a.record(what)));
    g.on_pick_target(|name| with_app(|a| a.pick_target(&name)));
    g.on_save_key(|| with_app(App::save_key));
    g.on_remove_key(|| with_app(App::remove_key));

    g.on_edit_apps(|| {
        with_app(|a| {
            let chosen = a.entries.get(a.current).map(|e| e.profile.apps.clone()).unwrap_or_default();
            a.show_apps(chosen);
            a.global(|g| g.set_open(Open::Apps));
        })
    });
    g.on_choose_app(|i, on| with_app(|a| a.choose_app(i as usize, on)));
    g.on_add_app(|text| with_app(|a| a.add_apps(&text)));
    g.on_save_apps(|| {
        with_app(|a| {
            let apps = a.chosen_apps();
            a.close_dialog();
            a.change_profile(|p| p.apps = apps);
        })
    });
    g.on_close_dialog(|| with_app(App::close_dialog));
    g.on_close_message(|| with_app(|a| a.global(|g| g.set_message("".into()))));

    g.on_set_autostart(|on| {
        with_app(|a| {
            let result = platform::set_starts_with_windows(on);
            a.report("Could not change whether Capswap starts with Windows", result);
            a.global(|g| g.set_autostart(platform::starts_with_windows()));
        })
    });
    g.on_set_theme(|i| {
        with_app(|a| {
            a.settings.theme = [Theme::System, Theme::Light, Theme::Dark][i as usize];
            a.save_settings();
        })
    });
    g.on_clear_shortcut(|which| with_app(|a| a.set_shortcut(which, String::new())));
    g.on_restart_as_admin(|| {
        if platform::restart_as_admin() {
            let _ = slint::quit_event_loop();
        }
    });
    g.on_open_folder(|| with_app(|a| platform::open_folder(&a.store.profiles_dir())));

    ui.on_dark_changed(|| with_app(|a| a.style_title_bar()));
    ui.window().on_close_requested(|| {
        with_app(|a| {
            a.close_dialog();
            a.hook.send(Command::Watch(false));
        });
        CloseRequestResponse::HideWindow
    });

    tray.on_open(|| with_app(App::show));
    tray.on_toggle(|| with_app(|a| a.set_enabled(!a.settings.enabled)));
    tray.on_quit(|| {
        let _ = slint::quit_event_loop();
    });
}

impl App {
    fn global(&self, f: impl FnOnce(Ui)) {
        if let Some(ui) = self.ui.upgrade() {
            f(ui.global::<Ui>());
        }
    }

    fn report(&self, what: &str, result: std::io::Result<()>) {
        if let Err(error) = result {
            self.global(|g| g.set_message(format!("{what}. {error}").into()));
        }
    }

    fn start(&mut self, first_run: bool) {
        if first_run {
            self.save_settings();
        }
        let rows = ModelRc::from(self.rows.clone());
        self.global(|g| {
            g.set_keys(rows);
            g.set_version(VERSION.into());
            g.set_autostart(platform::starts_with_windows());
            g.set_admin(platform::is_admin());
            g.set_theme(self.settings.theme as i32);
        });
        self.current = self.entries.iter().position(|e| e.profile.enabled).unwrap_or(0);
        self.apply_theme();
        self.show_shortcuts();
        self.show_enabled();
        self.hook.send(Command::Enabled(self.settings.enabled));
        self.profiles_changed();
    }

    fn show(&mut self) {
        let Some(ui) = self.ui.upgrade() else { return };
        let _ = ui.show();
        self.hook.send(Command::Watch(true));
        self.style_title_bar();
        // The window exists only once the event loop has had a turn.
        Timer::single_shot(Duration::from_millis(30), || {
            with_app(|a| {
                a.style_title_bar();
                platform::trace(format!("show: {:?}", a.window()));
                if let Some(window) = a.window() {
                    platform::bring_to_front(window);
                }
            })
        });
    }

    fn window(&self) -> Option<isize> {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let ui = self.ui.upgrade()?;
        let handle = ui.window().window_handle();
        match handle.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
            _ => None,
        }
    }

    fn apply_theme(&self) {
        let Some(ui) = self.ui.upgrade() else { return };
        use slint::language::ColorScheme;
        ui.invoke_set_scheme(match self.settings.theme {
            Theme::System => ColorScheme::Unknown,
            Theme::Light => ColorScheme::Light,
            Theme::Dark => ColorScheme::Dark,
        });
        self.style_title_bar();
    }

    fn style_title_bar(&self) {
        if let (Some(ui), Some(window)) = (self.ui.upgrade(), self.window()) {
            let c = ui.get_title_bar();
            platform::style_title_bar(window, ui.get_dark(), [c.red(), c.green(), c.blue()]);
        }
    }

    fn save_settings(&mut self) {
        let result = self.store.save_settings(&self.settings);
        self.report("Could not save your settings", result);
        self.apply_theme();
    }

    // Profiles

    /// Hands the profiles to the keyboard thread and redraws.
    fn profiles_changed(&mut self) {
        self.current = self.current.min(self.entries.len().saturating_sub(1));
        self.hook.send(Command::Profiles(self.entries.iter().map(|e| e.profile.clone()).collect()));
        self.redraw();
    }

    fn redraw(&self) {
        let profile = self.entries.get(self.current).map(|e| &e.profile);
        let all: Vec<Profile> = self.entries.iter().map(|e| e.profile.clone()).collect();
        let row = |p: &Profile| ProfileRow {
            name: p.name.as_str().into(),
            enabled: p.enabled,
            active: p.enabled && self.active.contains(&p.name),
        };
        self.global(|g| {
            g.set_profiles(model(all.iter().map(row)));
            g.set_current(self.current as i32);
            let text = |f: fn(&Profile) -> &str| SharedString::from(profile.map(f).unwrap_or_default());
            g.set_name(if profile.is_some() { text(|p| &p.name) } else { "No profiles".into() });
            g.set_description(text(|p| &p.description));
            g.set_profile_enabled(profile.is_some_and(|p| p.enabled));
            g.set_apps(match profile {
                Some(p) if !p.apps.is_empty() => p.apps.join(", ").into(),
                _ => "Every app".into(),
            });
        });
        let keys = profile.map(|p| p.keys.as_slice()).unwrap_or_default();
        self.rows.set_vec(keys.iter().map(|b| key_row(b, conflict(&all, self.current, b))).collect::<Vec<_>>());
    }

    fn select(&mut self, index: usize) {
        self.current = index;
        self.global(|g| g.set_page(Page::Profile));
        self.redraw();
    }

    fn change_profile(&mut self, change: impl FnOnce(&mut Profile)) {
        if let Some(entry) = self.entries.get_mut(self.current) {
            change(&mut entry.profile);
            let result = self.store.save(entry);
            self.report("Could not save this profile", result);
            self.signature = self.store.signature();
            self.profiles_changed();
        }
    }

    fn start_profile(&mut self, mut profile: Profile, enabled: bool) {
        profile.enabled = enabled;
        self.global(|g| {
            g.set_details_is_new(true);
            g.set_details_name(profile.name.as_str().into());
            g.set_details_description(profile.description.as_str().into());
            g.set_open(Open::Details);
        });
        self.new_profile = Some(profile);
    }

    fn edit_details(&mut self) {
        let Some(p) = self.entries.get(self.current).map(|e| &e.profile) else { return };
        self.global(|g| {
            g.set_details_is_new(false);
            g.set_details_name(p.name.as_str().into());
            g.set_details_description(p.description.as_str().into());
            g.set_open(Open::Details);
        });
    }

    fn save_details(&mut self, name: &str, description: &str) {
        let (name, description) = (clean(name), clean(description));
        if name.is_empty() {
            return;
        }
        if let Some(mut profile) = self.new_profile.take() {
            (profile.name, profile.description) = (name, description);
            let entry = Entry { path: self.store.new_path(&profile.name), profile };
            let result = self.store.save(&entry);
            self.report("Could not save this profile", result);
            self.entries.push(entry);
            self.signature = self.store.signature();
            self.current = self.entries.len() - 1;
            self.global(|g| g.set_page(Page::Profile));
            self.profiles_changed();
        } else {
            self.change_profile(|p| (p.name, p.description) = (name, description));
        }
        self.close_dialog();
    }

    fn delete_profile(&mut self) {
        self.close_dialog();
        let Some(entry) = self.entries.get(self.current) else { return };
        if let Err(error) = platform::recycle(&entry.path) {
            return self.report("Could not delete this profile", Err(error));
        }
        self.entries.remove(self.current);
        self.signature = self.store.signature();
        self.profiles_changed();
    }

    fn check_files(&mut self) {
        let busy = self.ui.upgrade().is_some_and(|ui| ui.global::<Ui>().get_open() != Open::Nothing);
        if busy || self.store.signature() == self.signature {
            return;
        }
        let path = self.entries.get(self.current).map(|e| e.path.clone());
        self.signature = self.store.signature();
        self.entries = self.store.load();
        self.current = self.entries.iter().position(|e| Some(&e.path) == path.as_ref()).unwrap_or(0);
        self.profiles_changed();
    }

    // Keys

    fn edit_key(&mut self, index: Option<usize>) {
        let Some(entry) = self.entries.get(self.current) else { return };
        let b = index.and_then(|i| entry.profile.keys.get(i));
        self.draft = Draft {
            index: b.and(index),
            from: b.and_then(|b| b.from.value),
            to: b.and_then(|b| b.to.value.clone()),
        };
        self.global(|g| {
            g.set_key_is_new(b.is_none());
            g.set_key_mode(b.map_or(0, |b| b.mode as i32));
            g.set_key_interval(b.map_or(60, |b| b.interval) as f32);
            g.set_key_pass(b.is_some_and(|b| b.pass));
            g.set_key_note(b.map(|b| b.note.as_str()).unwrap_or_default().into());
            g.set_key_problem("".into());
            g.set_open(Open::Key);
        });
        self.show_draft();
    }

    fn show_draft(&self) {
        let from: Vec<Cap> = self.draft.from.iter().map(|k| cap(*k)).collect();
        let to = self.draft.to.as_ref().map(|t| caps(t)).unwrap_or_default();
        self.global(|g| {
            g.set_key_from(model(from));
            g.set_key_to(model(to));
        });
    }

    fn pick_target(&mut self, name: &str) {
        self.stop_recording();
        self.draft.to = if name == "none" { Some(vec![]) } else { parse_combo(name) };
        self.show_draft();
    }

    fn save_key(&mut self) {
        let problem = |text: &str| self.global(|g| g.set_key_problem(text.into()));
        let Some(ui) = self.ui.upgrade() else { return };
        let Some(from) = self.draft.from else { return problem("Choose the key you press.") };
        let Some(to) = self.draft.to.clone() else { return problem("Choose what the app gets.") };
        let Some(entry) = self.entries.get(self.current) else { return };
        let taken = |(i, b): (usize, &Binding)| Some(i) != self.draft.index && b.from.value == Some(from);
        if entry.profile.keys.iter().enumerate().any(taken) {
            return problem(&format!("{} is already in this profile.", from.label()));
        }
        let g = ui.global::<Ui>();
        let mut b = Binding::new(from, to);
        b.mode = [Mode::Hold, Mode::Tap, Mode::Toggle, Mode::Repeat][g.get_key_mode() as usize];
        b.interval = (g.get_key_interval() / 10.0).round() as u32 * 10;
        b.pass = g.get_key_pass();
        b.note = clean(&g.get_key_note());
        let index = self.draft.index;
        self.close_dialog();
        self.change_profile(|p| match index {
            Some(i) => p.keys[i].replace(b),
            None => p.keys.push(b),
        });
    }

    fn remove_key(&mut self) {
        let index = self.draft.index;
        self.close_dialog();
        if let Some(i) = index {
            self.change_profile(|p| _ = p.keys.remove(i));
        }
    }

    // Catching keys

    fn record(&mut self, what: Recording) {
        self.global(|g| g.set_recording(what));
        self.hook.send(match what {
            Recording::App => Command::PickApp,
            Recording::From => Command::Record { combo: false },
            _ => Command::Record { combo: true },
        });
    }

    fn stop_recording(&mut self) {
        self.global(|g| g.set_recording(Recording::Nothing));
        self.hook.send(Command::StopRecording);
    }

    fn close_dialog(&mut self) {
        self.stop_recording();
        self.new_profile = None;
        self.global(|g| g.set_open(Open::Nothing));
    }

    fn on_event(&mut self, event: Event) {
        match event {
            Event::TogglePressed => self.set_enabled(!self.settings.enabled),
            Event::OpenPressed => self.show(),
            Event::Active(names) => {
                self.active = names;
                let active = &self.active;
                self.global(|g| {
                    let rows = g.get_profiles();
                    for i in 0..rows.row_count() {
                        let Some(mut row) = rows.row_data(i) else { continue };
                        row.active = row.enabled && active.iter().any(|n| *n == row.name.as_str());
                        rows.set_row_data(i, row);
                    }
                });
            }
            Event::Recorded(keys) => self.recorded(keys),
            Event::PickedApp(exe) => {
                self.global(|g| g.set_recording(Recording::Nothing));
                if let Some(exe) = exe {
                    self.add_apps(&exe);
                }
                if let Some(window) = self.window() {
                    platform::bring_to_front(window);
                }
            }
            Event::Key(key, down) => {
                for i in 0..self.rows.row_count() {
                    let Some(mut row) = self.rows.row_data(i) else { continue };
                    let from = self.entries.get(self.current).and_then(|e| e.profile.keys.get(i)?.from.value);
                    if from.is_some_and(|f| f == key || f == key.either_side()) && row.pressed != down {
                        row.pressed = down;
                        self.rows.set_row_data(i, row);
                    }
                }
            }
        }
    }

    fn recorded(&mut self, keys: Option<Vec<Key>>) {
        let Some(ui) = self.ui.upgrade() else { return };
        let g = ui.global::<Ui>();
        let what = g.get_recording();
        g.set_recording(Recording::Nothing);
        let Some(keys) = keys else { return };
        g.set_key_problem("".into());
        match what {
            Recording::From => self.draft.from = keys.first().copied(),
            Recording::To => self.draft.to = Some(keys),
            Recording::ToggleShortcut | Recording::OpenShortcut => return self.set_shortcut(what, combo_name(&keys)),
            _ => {}
        }
        self.show_draft();
    }

    // Apps

    /// Lists the open apps, and the chosen ones whether they are open or not.
    fn show_apps(&self, chosen: Vec<String>) {
        let is = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        let mut rows: Vec<AppRow> = Vec::new();
        let running = platform::running_apps();
        for app in &chosen {
            let title = running.iter().find(|r| is(&r.exe, app)).map(|r| r.title.as_str()).unwrap_or_default();
            rows.push(AppRow { exe: app.as_str().into(), title: title.into(), chosen: true });
        }
        for app in running.iter().filter(|r| !chosen.iter().any(|c| is(c, &r.exe))) {
            rows.push(AppRow { exe: app.exe.as_str().into(), title: app.title.as_str().into(), chosen: false });
        }
        self.global(|g| {
            g.set_chosen_apps(chosen.len() as i32);
            g.set_app_rows(model(rows));
        });
    }

    fn chosen_apps(&self) -> Vec<String> {
        let Some(ui) = self.ui.upgrade() else { return vec![] };
        ui.global::<Ui>().get_app_rows().iter().filter(|r| r.chosen).map(|r| r.exe.into()).collect()
    }

    fn choose_app(&self, index: usize, on: bool) {
        self.global(|g| {
            let rows = g.get_app_rows();
            if let Some(mut row) = rows.row_data(index) {
                row.chosen = on;
                rows.set_row_data(index, row);
            }
        });
        self.global(|g| g.set_chosen_apps(self.chosen_apps().len() as i32));
    }

    fn add_apps(&self, text: &str) {
        let mut chosen = self.chosen_apps();
        for app in split_list(&clean(text)) {
            if !chosen.iter().any(|c| c.eq_ignore_ascii_case(&app)) {
                chosen.insert(0, app);
            }
        }
        self.show_apps(chosen);
    }

    // Settings

    fn set_enabled(&mut self, on: bool) {
        self.settings.enabled = on;
        self.hook.send(Command::Enabled(on));
        self.save_settings();
        self.show_enabled();
    }

    fn show_enabled(&self) {
        self.global(|g| g.set_enabled(self.settings.enabled));
        if let Some(tray) = self.tray.upgrade() {
            tray.set_enabled(self.settings.enabled);
        }
    }

    fn set_shortcut(&mut self, which: Recording, keys: String) {
        let (this, other) = match which {
            Recording::ToggleShortcut => (&mut self.settings.toggle_shortcut, &mut self.settings.open_shortcut),
            _ => (&mut self.settings.open_shortcut, &mut self.settings.toggle_shortcut),
        };
        if *other == keys {
            other.clear();
        }
        *this = keys;
        self.save_settings();
        self.show_shortcuts();
    }

    fn show_shortcuts(&self) {
        let keys = |text: &str| parse_combo(text).unwrap_or_default();
        let (toggle, open) = (keys(&self.settings.toggle_shortcut), keys(&self.settings.open_shortcut));
        self.global(|g| {
            g.set_toggle_shortcut(model(toggle.iter().map(|k| cap(*k))));
            g.set_open_shortcut(model(open.iter().map(|k| cap(*k))));
        });
        self.hook.send(Command::Shortcuts { toggle, open });
    }
}

fn model<T: Clone + 'static>(items: impl IntoIterator<Item = T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from_iter(items))
}

fn key_row(b: &Binding, warning: Option<String>) -> KeyRow {
    let unknown = |text: &str| Cap { label: text.into(), glyph: Glyph::None };
    let mut how = match b.mode {
        Mode::Hold => String::new(),
        Mode::Tap => "Tap".into(),
        Mode::Toggle => "Toggle".into(),
        Mode::Repeat => format!("Repeats every {} ms", b.interval),
    };
    if b.pass {
        how = if how.is_empty() { "Also sends the original key".into() } else { how + ", also sends the original key" };
    }
    let to = match &b.to.value {
        Some(keys) => caps(keys),
        None => vec![unknown(&b.to.text)],
    };
    KeyRow {
        from: b.from.value.map_or_else(|| unknown(&b.from.text), cap),
        to: model(to),
        how: how.into(),
        note: b.note.as_str().into(),
        warning: warning.unwrap_or_default().into(),
        enabled: b.enabled,
        pressed: false,
    }
}

/// An empty list blocks the key.
fn caps(keys: &[Key]) -> Vec<Cap> {
    if keys.is_empty() {
        return vec![Cap { label: "Nothing".into(), glyph: Glyph::Blocked }];
    }
    keys.iter().map(|k| cap(*k)).collect()
}

fn cap(key: Key) -> Cap {
    let glyph = match key {
        keys::LBUTTON => Glyph::MouseLeft,
        keys::RBUTTON => Glyph::MouseRight,
        keys::MBUTTON => Glyph::MouseMiddle,
        keys::XBUTTON1 | keys::XBUTTON2 => Glyph::MouseSide,
        keys::WHEEL_UP => Glyph::MouseUp,
        keys::WHEEL_DOWN => Glyph::MouseDown,
        _ => Glyph::None,
    };
    Cap { label: key.label().into(), glyph }
}
