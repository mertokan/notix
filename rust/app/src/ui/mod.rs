// Arayuz. SOZLESME (patron yazdi): App::new imzasi main.rs'le bagli.
// Electron surumunun (public/app.js) ekran ekran karsiligi; mantik orada, gorunum style.css'te.
mod guide;
mod i18n;
mod md;
mod project;
mod quick;
mod screens;
mod settings;
mod shot;
mod theme;
mod w;

use crate::config::Config;
use crate::desktop::{Desktop, Event};
use crate::update::Check;
use eframe::egui::{self, vec2, Align, Align2, Key, Modifiers, Rect, Stroke};
use i18n::I18n;
use notix_core::{Due, Hit, Memory, Project, Store, Summary, TrashEntry};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use theme::Pal;

#[derive(Clone, Copy, PartialEq)]
pub enum Screen {
    Welcome,
    Project,
    Today,
    Trash,
}

pub enum Confirm {
    DelLine { i: usize, text: String },
    TrashProject(String),
    Purge(TrashEntry),
    /// dosyalar + okunamayan/gecersiz oldugu icin atlanan sayisi
    Import(BTreeMap<String, String>, usize),
    /// kaydedilmemis metni at, sonra yarim kalan gezinmeyi yap
    Discard(Box<dyn FnOnce(&mut App)>),
}

pub struct Loaded {
    pub project: Project,
    pub mem: Memory,
    /// bellek paneli bu projede daraltilmis
    pub mem_hidden: bool,
}

pub struct App {
    pub store: Arc<Store>,
    pub cfg: Config,
    desktop: Desktop,
    pub i18n: Arc<I18n>,
    fonts: theme::Fonts,
    pub pal: Pal,
    applied: (String, String, bool, String),
    pub quick: Arc<Mutex<quick::State>>,
    pub shot: Option<shot::Driver>,
    pub quick_shot_pending: bool,
    /// --selftest: bir sonraki kareye verilecek olaylar
    pub inject: Vec<egui::Event>,
    /// denetimin buldugu yeni surum ("0.4.2")
    pub update: Option<String>,
    /// denetimi kullanici istedi: "guncel" / "denetlenemedi" de soylenir
    pub update_asked: bool,
    /// son denetim: uygulama gunlerce tepside kalir, yalniz acilista sormak yetmez
    update_at: Instant,
    /// "guncelle" suruyor (indirme)
    pub updating: bool,
    /// kurulum basarisiz: dugme indirme sayfasini acar
    pub install_failed: bool,
    /// yeni exe yerinde, yeniden baslatma bekliyor
    pub installed: bool,
    quitting: bool,
    visible: bool,

    pub screen: Screen,
    pub cur: Option<String>,
    pub loaded: Option<Loaded>,
    pub projects: Vec<Summary>,
    pub due: Vec<Due>,
    pub bin: Vec<TrashEntry>,
    pub hits: Vec<Hit>,
    last_find: String,
    pub find: String,
    pub new_project: String,
    pub hide_done: bool,
    snap: Snap,
    pub hot: HashMap<String, Instant>,
    pub hit: Option<String>,
    scroll_to_hit: bool,

    pub edit: Option<project::Edit>,
    pub rename: Option<project::Rename>,
    pub mem_edit: Option<project::MemEdit>,
    pub doc: Option<project::Doc>,
    pub add: project::Add,

    pub confirm: Option<Confirm>,
    toast: Option<(String, Instant)>,
    pub settings: settings::State,
    pub guide: Option<usize>,
    pub rects: HashMap<&'static str, Rect>,
    focus_add: bool,
    /// satir eklendi: listenin sonu gorunsun
    pub scroll_end: bool,
    focus_find: bool,
    pub media: HashMap<String, Option<Arc<[u8]>>>,
    last_poll: Instant,
    next_notify: Instant,
}

/// Kucuk kalici bayraklar (rehber goruldu, bitmisleri gizle): Config::home() altinda bos dosya.
pub fn flag(name: &str) -> bool {
    Config::home().join(name).exists()
}

/// Bellegi gizlenen projenin isaret dosyasi (slug: a-z 0-9 -).
pub fn mem_flag(slug: &str) -> String {
    format!("mem-hide-{slug}")
}

pub fn set_flag(name: &str, on: bool) {
    let f = Config::home().join(name);
    if on {
        let _ = std::fs::create_dir_all(Config::home());
        let _ = std::fs::write(f, "");
    } else {
        let _ = std::fs::remove_file(f);
    }
}

/// Bir sonraki acilista acilacak proje (Electron'daki location.hash karsiligi).
fn remember_project(slug: &str) {
    let _ = std::fs::create_dir_all(Config::home());
    let _ = std::fs::write(Config::home().join("last-project"), slug);
}

/// Satir metni -> (acik, bitmis) sayisi: ayni metin iki gorevde olabilir (Electron'daki snap).
type Snap = HashMap<String, (usize, usize)>;

fn snapshot(items: &[notix_core::Item]) -> Snap {
    let mut s = Snap::new();
    for x in items {
        if let notix_core::Item::Task { text, done, .. } = x {
            let c = s.entry(text.clone()).or_default();
            if *done { c.1 += 1 } else { c.0 += 1 }
        }
    }
    s
}

fn changed(old: &Snap, new: &Snap) -> Vec<String> {
    let grew = |t: &String, n: &(usize, usize)| {
        let o = old.get(t).copied().unwrap_or_default();
        n.0 > o.0 || n.1 > o.1
    };
    new.iter().filter(|(t, n)| grew(t, n)).map(|(t, _)| t.clone()).collect()
}

/// Secilen .md/.json dosyalari -> {slug: icerik}; ikinci deger okunamayan/gecersiz sayisi.
fn read_import(paths: &[std::path::PathBuf]) -> (BTreeMap<String, String>, usize) {
    let (mut files, mut bad) = (BTreeMap::new(), 0);
    for path in paths {
        let Ok(text) = std::fs::read_to_string(path) else {
            bad += 1;
            continue;
        };
        if path.extension().is_none_or(|e| e != "json") {
            files.extend(path.file_stem().map(|s| (s.to_string_lossy().into_owned(), text)));
            continue;
        }
        let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        let Some(obj) = v.get("files").unwrap_or(&v).as_object() else {
            bad += 1;
            continue;
        };
        for (k, v) in obj {
            match v.as_str() {
                Some(s) => drop(files.insert(k.clone(), s.to_string())),
                None => bad += 1,
            }
        }
    }
    (files, bad)
}

impl App {
    pub fn new(cc: &eframe::CreationContext, store: Store, cfg: Config) -> App {
        // tepsi/izleme baslamadan ve klasore dokunulmadan once: ortam eksikse burada cikar
        let shot = shot::Driver::from_args();
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let store = Arc::new(store);
        let desktop = Desktop::start(cc.egui_ctx.clone(), &cfg, store.dir());
        let lang = cfg.lang();
        let pal = theme::palette(&cfg.theme, &cfg.accent, true);
        let mut app = App {
            store,
            cfg,
            desktop,
            i18n: Arc::new(I18n::new(&lang)),
            fonts: theme::Fonts::new(),
            pal,
            applied: Default::default(),
            quick: Arc::new(Mutex::new(quick::State::default())),
            quitting: false,
            visible: true,
            screen: Screen::Welcome,
            cur: None,
            loaded: None,
            projects: vec![],
            due: vec![],
            bin: vec![],
            hits: vec![],
            last_find: String::new(),
            find: String::new(),
            new_project: String::new(),
            hide_done: flag("hide-done"),
            snap: Snap::new(),
            hot: HashMap::new(),
            hit: None,
            scroll_to_hit: false,
            edit: None,
            rename: None,
            mem_edit: None,
            doc: None,
            add: Default::default(),
            confirm: None,
            toast: None,
            settings: Default::default(),
            guide: None,
            rects: HashMap::new(),
            focus_add: false,
            scroll_end: false,
            focus_find: false,
            media: HashMap::new(),
            last_poll: Instant::now(),
            next_notify: Instant::now() + Duration::from_secs(10),
            shot,
            quick_shot_pending: false,
            inject: vec![],
            update: None,
            update_asked: false,
            update_at: Instant::now(),
            updating: false,
            install_failed: false,
            installed: false,
        };
        app.refresh_lists();
        if app.shot.is_none() {
            if let Some(s) = std::fs::read_to_string(Config::home().join("last-project")).ok().filter(|s| app.projects.iter().any(|p| p.slug == s.trim())) {
                app.open(s.trim());
            }
            app.guide = (!flag("guide-seen")).then_some(0);
            // --shot disinda: testler aga cikmasin
            if app.cfg.auto_update {
                app.desktop.check_update();
            }
        }
        app
    }

    pub fn t(&self, k: &str) -> String {
        self.i18n.t(k, &[])
    }
    pub fn tf(&self, k: &str, args: &[(&str, &str)]) -> String {
        self.i18n.t(k, args)
    }
    pub fn say(&mut self, msg: String) {
        self.toast = Some((msg, Instant::now()));
    }
    /// 409'larin cogu "arada degismis"; ad cakismasi da 409 ama tazelemek cozmez.
    pub fn fail(&mut self, e: notix_core::Error) {
        let msg = if e.code == notix_core::Code::Conflict && e.message != "bu isimde proje var" {
            self.t("changedRefreshed")
        } else {
            self.tf("failed", &[("e", &self.i18n.te(&e))])
        };
        self.say(msg);
        self.reload(false);
    }

    pub fn busy(&self) -> bool {
        self.edit.is_some() || self.rename.is_some() || self.mem_edit.is_some() || self.doc.is_some()
    }
    pub fn searching(&self) -> bool {
        self.find.trim().chars().count() > 1
    }

    /// Okuma hatasi "bos liste" gibi gorunmesin: None'da cagiran eskisini korur, hata toast'ta.
    fn ok_or_say<T>(&mut self, r: notix_core::Result<T>) -> Option<T> {
        r.map_err(|e| self.say(self.tf("failed", &[("e", &self.i18n.te(&e))]))).ok()
    }

    pub fn refresh_lists(&mut self) {
        if let Some(v) = self.ok_or_say(self.store.list()) {
            self.projects = v;
        }
        if let Some(v) = self.ok_or_say(self.store.due(&notix_core::today())) {
            self.due = v;
        }
        if let Some(v) = self.ok_or_say(self.store.trash()) {
            self.bin = v;
        }
        if self.searching() {
            self.refresh_hits();
        }
    }

    fn refresh_hits(&mut self) {
        if let Some(v) = self.ok_or_say(self.store.search(self.find.trim())) {
            self.hits = v;
        }
    }

    fn unsaved(&self) -> bool {
        self.edit.is_some() || self.mem_edit.as_ref().is_some_and(|m| m.text != m.expect) || self.doc.as_ref().is_some_and(|d| d.text != d.expect)
    }

    /// Gezinmeden once acik duzenlemeleri kapatir. false: kaydedilmemis metin soruldu, onaylanirsa `then` calisir.
    pub fn settle(&mut self, then: impl FnOnce(&mut App) + 'static) -> bool {
        self.commit_edit();
        self.commit_rename();
        if self.unsaved() {
            // soru baska pencerenin altinda kalmasin
            (self.settings.open, self.guide) = (false, None);
            self.confirm = Some(Confirm::Discard(Box::new(then)));
            return false;
        }
        (self.mem_edit, self.doc) = (None, None);
        true
    }

    pub fn open(&mut self, slug: &str) {
        let mut slug = slug.to_string();
        let same = self.cur.as_ref() == Some(&slug);
        let again = slug.clone();
        if !self.settle(move |a| a.open(&again)) {
            return;
        }
        if same {
            // bekleyen ad degisikligi bu projenin dosya adini degistirmis olabilir
            slug = self.cur.clone().unwrap_or(slug);
        } else {
            self.hit = None;
            self.hot.clear();
            self.snap.clear();
            self.loaded = None; // okuma basarisiz olursa oncekinin satirlari bu projeninmis gibi durmasin
            remember_project(&slug);
        }
        self.cur = Some(slug);
        self.screen = Screen::Project;
        self.reload(false);
    }

    /// Acik projeyi yeniden okur. poll=true: disaridan gelen degisiklik (amber isaret + toast).
    pub fn reload(&mut self, poll: bool) {
        self.refresh_lists();
        // gosterilemeyen resim yeniden denensin: dosya satirdan sonra gelmis olabilir
        self.media.retain(|_, b| b.is_some());
        let Some(slug) = self.cur.clone() else { return };
        match self.store.parse(&slug).and_then(|p| Ok((p, self.store.memory(&slug)?))) {
            Ok((project, mem)) => {
                let snap = snapshot(&project.items);
                if poll && self.loaded.is_some() {
                    let hot = changed(&self.snap, &snap);
                    if !hot.is_empty() {
                        let n = hot.len().to_string();
                        self.say(self.tf("fileChanged", &[("n", &n)]));
                    }
                    for t in hot {
                        self.hot.insert(t, Instant::now());
                    }
                }
                self.snap = snap;
                if let Some(e) = &mut self.edit {
                    // acik kutu satirini izlesin, yerine gecen baska satira yapismasin
                    let same = project.items.iter().filter(|x| x.text() == e.expect);
                    e.i = same.map(|x| x.i()).min_by_key(|i| i.abs_diff(e.i)).unwrap_or(usize::MAX);
                }
                self.loaded = Some(Loaded { mem_hidden: flag(&mem_flag(&project.slug)), project, mem });
            }
            // dosya disaridan silindi/tasindi; kaydedilmemis metin varsa ekranda kalsin
            Err(e) if e.code == notix_core::Code::Missing && !self.unsaved() => {
                (self.rename, self.mem_edit, self.doc) = (None, None, None);
                self.loaded = None;
                self.cur = None;
                self.screen = Screen::Welcome;
            }
            Err(e) => self.say(self.tf("failed", &[("e", &self.i18n.te(&e))])),
        }
    }

    pub fn go_hit(&mut self, slug: &str, text: &str) {
        let (s, t) = (slug.to_string(), text.to_string());
        if !self.settle(move |a| a.go_hit(&s, &t)) {
            return;
        }
        self.find.clear();
        self.open(slug);
        self.hit = Some(text.to_string());
        self.scroll_to_hit = true;
    }

    pub fn take_scroll_to_hit(&mut self) -> bool {
        std::mem::take(&mut self.scroll_to_hit)
    }

    pub fn set_screen(&mut self, s: Screen) {
        if !self.settle(move |a| a.set_screen(s)) {
            return;
        }
        self.find.clear();
        self.cur = None;
        self.loaded = None;
        self.screen = s;
        self.refresh_lists();
    }

    /// Ayar degisti: kaydet, masaustune bildir, kisayol baglanamadiysa uyar.
    pub fn save_cfg(&mut self) {
        if let Err(e) = self.cfg.save() {
            self.say(self.tf("failed", &[("e", &e.to_string())]));
        }
        self.store.set_backup(self.cfg.backup);
        if !self.desktop.apply(&self.cfg) {
            self.say(self.tf("keyTaken", &[("k", &self.cfg.quick_add.clone())]));
        }
    }

    fn sync_theme(&mut self, ctx: &egui::Context) {
        let sys = theme::dark_system(ctx);
        let lang = self.cfg.lang();
        let key = (self.cfg.theme.clone(), self.cfg.accent.clone(), sys, lang.clone());
        if key == self.applied {
            return;
        }
        if self.applied.3 != lang {
            self.i18n = Arc::new(I18n::new(&lang));
            self.fonts.install(ctx, &lang);
        }
        self.pal = theme::palette(&self.cfg.theme, &self.cfg.accent, sys);
        theme::apply(ctx, &self.pal);
        self.applied = key;
    }

    // --- uygulama ici kisayollar (find/add/hideDone/help) + yakalama modu ---
    fn shortcuts(&mut self, ctx: &egui::Context) {
        let evs: Vec<egui::Event> = ctx.input(|i| i.events.clone());
        for ev in evs {
            let egui::Event::Key { key, pressed: true, modifiers, repeat: false, .. } = ev else { continue };
            if matches!(key, Key::Escape) && self.settings.cap.is_some() {
                self.settings.cap = None;
                ctx.input_mut(|i| i.events.clear());
                return;
            }
            let Some(a) = accel(key, modifiers) else { continue };
            if let Some(name) = self.settings.cap {
                ctx.input_mut(|i| i.events.clear());
                // uygun degilse yakalama surer
                if name != "quickAdd" || global_ok(&a) {
                    self.settings.cap = None;
                    self.set_key(name, a);
                }
                return;
            }
            if self.guide.is_some() || self.confirm.is_some() || (ctx.egui_wants_keyboard_input() && !modifiers.ctrl && !modifiers.alt && !modifiers.mac_cmd) {
                continue;
            }
            // yazi kutusunda Ctrl+B/I/K bicimlendirmedir (md_keys), arama kisayolu yutmasin
            if modifiers.ctrl && matches!(key, Key::B | Key::I | Key::K) && ["add_text", "mem_edit", "doc_text"].iter().any(|n| ctx.memory(|m| m.has_focus(egui::Id::unique(*n)))) {
                continue;
            }
            let c = &self.cfg;
            let hit = if a == c.find {
                Some(0)
            } else if a == c.add {
                Some(1)
            } else if a == c.hide_done {
                Some(2)
            } else if a == c.help {
                Some(3)
            } else {
                None
            };
            if let Some(h) = hit {
                // yazilacak harf kutuya dusmesin
                ctx.input_mut(|i| i.events.retain(|e| !matches!(e, egui::Event::Text(_))));
                match h {
                    0 => self.focus_find = true,
                    1 => self.focus_add = self.screen == Screen::Project,
                    2 => self.toggle_done(),
                    _ => self.settings.open = true,
                }
                return;
            }
        }
    }

    pub fn toast_text(&self) -> Option<String> {
        self.toast.as_ref().map(|t| t.0.clone())
    }

    pub fn clear_toast(&mut self) {
        self.toast = None;
    }

    fn show_window(&mut self, ctx: &egui::Context) {
        self.visible = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    pub fn quit(&mut self, ctx: &egui::Context) {
        let c = ctx.clone();
        if !self.settle(move |a| a.quit(&c)) {
            self.show_window(ctx); // tepside gizliyken soru gorunmezdi
            return;
        }
        self.quitting = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub fn toggle_done(&mut self) {
        self.hide_done = !self.hide_done;
        set_flag("hide-done", self.hide_done);
    }

    pub fn focus_add_again(&mut self) {
        self.focus_add = true;
    }

    pub fn take_focus_add(&mut self) -> bool {
        std::mem::take(&mut self.focus_add)
    }

    pub fn rec(&mut self, name: &'static str, r: Rect) {
        self.rects.insert(name, r);
    }

    /// Acilistaki denetim yalniz yeni surumu soyler; kullanici istediyse "guncel" / "denetlenemedi" de.
    pub fn on_update(&mut self, c: Check) {
        let asked = std::mem::take(&mut self.update_asked);
        match c {
            Check::New(v) => {
                // ayni surum 6 saatte bir yeniden soylenmesin; kenar sutunundaki dugme zaten durur
                if asked || self.update.as_ref() != Some(&v) {
                    self.say(self.tf("updateAvail", &[("v", &v)]));
                }
                if self.cfg.auto_update && self.can_update() && self.shot.is_none() {
                    self.desktop.download_update(v.clone());
                }
                self.update = Some(v);
            }
            Check::Current if asked => self.say(self.t("upToDate")),
            Check::Failed if asked => self.say(self.t("updateFailed")),
            _ => {}
        }
    }

    /// Uygulama icinden kurulabilir mi (yoksa indirme sayfasi)
    pub fn can_update(&self) -> bool {
        crate::update::can_install() && !self.install_failed
    }

    pub fn start_update(&mut self) {
        if let Some(v) = self.update.clone().filter(|_| !self.updating && !self.installed) {
            self.updating = true;
            self.desktop.install_update(v);
        }
    }

    /// Yeni surum varken kenar sutununun ustunde kalici dugme: toast 3 saniyede gider, kaciran gormezdi.
    fn update_notice(&mut self, ui: &mut egui::Ui) {
        let Some(v) = self.update.clone() else { return };
        let p = self.pal;
        let can = self.can_update();
        let text = if self.installed {
            self.t("restartNote")
        } else if self.updating {
            self.t("updating")
        } else {
            self.tf(if can { "updateNow" } else { "newVersion" }, &[("v", &v)])
        };
        let label = egui::RichText::new(text).size(13.0).color(p.patina);
        let b = egui::Button::new(label).wrap().fill(p.raise).stroke(Stroke::new(1.0, p.patina)).min_size(vec2(ui.available_width(), 32.0));
        if ui.add_enabled(!self.updating && !self.installed, b).clicked() {
            if can {
                self.start_update();
            } else {
                Desktop::open_url(crate::update::PAGE);
            }
        }
    }

    /// Kurulum bitti: yeni exe ile yeniden baslar. Kaydedilmemis metin varsa kapatmaz, sonraki acilisa birakir.
    pub fn on_installed(&mut self, ok: bool, ctx: &egui::Context) {
        self.updating = false;
        if !ok {
            self.install_failed = true;
            return self.say(self.t("installFailed"));
        }
        self.installed = true;
        self.commit_edit();
        self.commit_rename();
        if self.unsaved() {
            self.say(self.t("restartNote"));
        } else {
            crate::update::relaunch_on_exit();
            self.quit(ctx);
        }
    }

    fn handle_events(&mut self, ctx: &egui::Context) {
        while let Ok(ev) = self.desktop.rx.try_recv() {
            match ev {
                Event::Quit => self.quit(ctx),
                Event::ShowWindow | Event::ShowToday => {
                    self.show_window(ctx);
                    if ev == Event::ShowToday {
                        self.set_screen(Screen::Today);
                    }
                }
                Event::QuickAdd => {
                    quick::open(self, ctx);
                }
                Event::Update(c) => self.on_update(c),
                Event::Installed(ok) => self.on_installed(ok, ctx),
                Event::FileChanged(slug) => {
                    if self.cur.as_deref() == Some(slug.as_str()) && !self.busy() {
                        self.reload(true);
                    } else {
                        self.refresh_lists();
                    }
                }
            }
        }
    }
}

/// egui tusundan Electron accelerator metni ("Control+Alt+N", "?"): yakalama de eslestirme de bunu kullanir.
pub fn accel(key: Key, m: Modifiers) -> Option<String> {
    // noktalama simgesi kalir ("?"), oklar vb. Electron adlariyla ("Up")
    let sym = key.symbol_or_name();
    let name = match sym {
        "+" => "Plus",
        s if s.is_ascii() => s,
        _ => key.name(),
    };
    if name.is_empty() {
        return None;
    }
    let named = name.chars().count() > 1 || name.chars().all(|c| c.is_ascii_alphanumeric());
    let mut v = vec![];
    if m.ctrl {
        v.push("Control".to_string());
    }
    if m.alt {
        v.push("Alt".into());
    }
    if m.shift && named {
        v.push("Shift".into());
    }
    if m.mac_cmd {
        v.push("Super".into());
    }
    v.push(if name.chars().count() == 1 { name.to_uppercase() } else { name.to_string() });
    Some(v.join("+"))
}

/// Hizli ekleme sistem genelinde yakalanir: degistiricisiz tek harf butun uygulamalarda yutulurdu.
fn global_ok(a: &str) -> bool {
    a.split('+').any(|p| matches!(p, "Control" | "Alt" | "Super") || p.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok()))
}

impl eframe::App for App {
    // ui() icinde degil: egui odagi (Esc, Tab) kare basinda isler, gercek tus gibi ondan once gelmeli
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        if raw.viewport_id == egui::ViewportId::ROOT {
            raw.events.append(&mut self.inject);
        }
    }

    fn logic(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        self.handle_events(ctx);
        if ctx.input(|i| i.viewport().close_requested()) && !self.quitting {
            // kapatmak = tepsiye gizlemek; cikis sadece tepsi menusunden
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.visible = false;
        }
        if Instant::now() >= self.next_notify {
            self.next_notify = Instant::now() + Duration::from_secs(3600);
            if self.shot.is_none() {
                self.desktop.notify_due(&self.store, &self.cfg);
            }
        }
        quick::drive(self, ctx);
        // pencere gizliyken de saatli isler ve olaylar donsun
        ctx.request_repaint_after(Duration::from_secs(5));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.rects.clear();
        self.sync_theme(&ctx);
        self.shortcuts(&ctx);
        // 5 sn'de bir yedek tazeleme (dosya izleme olayi kacarsa); duzenleme sirasinda ekrani ezme
        if self.last_poll.elapsed() > Duration::from_secs(5) {
            self.last_poll = Instant::now();
            if !self.busy() && !self.settings.open {
                self.reload(true);
            }
        }
        if self.shot.is_none() && self.cfg.auto_update && !self.updating && !self.installed && self.update_at.elapsed() > Duration::from_secs(6 * 3600) {
            self.update_at = Instant::now();
            self.desktop.check_update();
        }
        if self.searching() && self.find != self.last_find {
            self.refresh_hits();
        }
        self.last_find.clone_from(&self.find);
        self.hot.retain(|_, t| t.elapsed() < Duration::from_millis(2400));
        if !self.hot.is_empty() {
            ctx.request_repaint();
        }

        let p = self.pal;
        egui::Panel::left("side")
            .exact_size(250.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.rule)).inner_margin(egui::Margin::symmetric(14, 16)))
            .show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.ink).inner_margin(egui::Margin { left: 30, right: 14, top: 26, bottom: 0 }))
            .show(ui, |ui| self.main_panel(ui));

        self.overlays(&ctx);
        shot::step(self, &ctx);
        ctx.request_repaint_after(Duration::from_secs(5));
    }
}

impl App {
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        ui.spacing_mut().item_spacing.y = 12.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            let (r, _) = ui.allocate_exact_size(vec2(9.0, 9.0), egui::Sense::hover());
            ui.painter().rect_filled(r, 0.0, p.patina);
            ui.label(w::mono("N\u{2009}O\u{2009}T\u{2009}I\u{2009}X", 12.0, p.dim).strong());
        });
        self.update_notice(ui);
        let hint = self.t("newProject");
        let (r, plus, rect) = w::field(ui, &p, &mut self.new_project, &hint, Some("+"));
        self.rec("newp", rect);
        if (plus || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))) && !self.new_project.trim().is_empty() {
            let title = std::mem::take(&mut self.new_project);
            match self.store.create(&title) {
                Ok(slug) => {
                    self.find.clear();
                    self.open(&slug);
                }
                Err(e) => self.say(self.tf("failed", &[("e", &self.i18n.te(&e))])),
            }
        }
        let hint = self.tf("searchKey", &[("k", &self.cfg.find.clone())]);
        let mut find = std::mem::take(&mut self.find);
        let (fr, _, rect) = w::field(ui, &p, &mut find, &hint, None);
        self.rec("find", rect);
        if self.focus_find {
            self.focus_find = false;
            fr.request_focus();
        }
        // Esc'te egui odagi kare basinda alir: has_focus burada hep false
        if fr.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape)) {
            find.clear();
        }
        self.find = find;

        ui.spacing_mut().item_spacing.y = 1.0;
        ui.with_layout(egui::Layout::bottom_up(Align::Min), |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if w::link(ui, &p, &self.t("export"), w::Kind::Plain).clicked() {
                    self.export();
                }
                if w::link(ui, &p, &self.t("import"), w::Kind::Plain).clicked() {
                    self.import();
                }
            });
            let dir = self.store.dir().display().to_string();
            let wh = ui.add(egui::Label::new(w::mono(&dir, 11.0, p.faint)).sense(egui::Sense::click()));
            self.rec("where", wh.rect);
            if wh.on_hover_text(self.t("openDir")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                Desktop::open_folder(self.store.dir());
            }
            let n = if self.bin.is_empty() { String::new() } else { self.bin.len().to_string() };
            if w::proj_row(ui, &p, &self.t("trash"), &n, self.screen == Screen::Trash, self.bin.is_empty()).clicked() {
                self.set_screen(Screen::Trash);
            }
            ui.with_layout(egui::Layout::top_down(Align::Min), |ui| {
                let n = if self.due.is_empty() { String::new() } else { self.due.len().to_string() };
                let r = w::proj_row(ui, &p, &self.t("today"), &n, self.screen == Screen::Today, self.due.is_empty());
                self.rec("today", r.rect);
                if r.clicked() {
                    self.set_screen(Screen::Today);
                }
                let before = ui.cursor().min;
                egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("projects").show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    for s in self.projects.clone() {
                        let n = if s.open > 0 { s.open.to_string() } else { String::new() };
                        let on = self.screen == Screen::Project && self.cur.as_deref() == Some(&s.slug);
                        if w::proj_row(ui, &p, &s.title, &n, on, s.open == 0).clicked() {
                            self.find.clear();
                            self.open(&s.slug);
                        }
                    }
                });
                self.rec("projects", Rect::from_min_size(before, vec2(ui.available_width(), (ui.min_rect().bottom() - before.y).max(40.0))));
            });
        });
    }

    fn main_panel(&mut self, ui: &mut egui::Ui) {
        // ekleme kutusu hep pencerenin altinda: uzun bellekte asagi kaydirmak gerekmesin
        if self.screen == Screen::Project && self.loaded.is_some() && !self.searching() && self.doc.is_none() {
            egui::Panel::bottom("addbar")
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 16, top: 12, bottom: 12 }))
                .show(ui, |ui| self.add_row(ui));
        }
        egui::ScrollArea::vertical().auto_shrink([false, false]).id_salt("main").show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 16.0);
            ui.add_space(0.0);
            if self.searching() {
                self.search_view(ui);
            } else if let Some(d) = self.doc.as_ref().map(|d| d.slug.clone()) {
                self.doc_view(ui, &d);
            } else {
                match self.screen {
                    Screen::Project if self.loaded.is_some() => self.project_view(ui),
                    Screen::Today => self.today_view(ui),
                    Screen::Trash => self.trash_view(ui),
                    _ => self.welcome(ui),
                }
            }
            ui.add_space(64.0);
        });
    }

    fn welcome(&mut self, ui: &mut egui::Ui) {
        let p = self.pal;
        ui.add_space(4.0);
        let r = ui.label(egui::RichText::new(self.t("welcome")).color(p.dim));
        self.rec("empty", r.rect);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.label(w::mono(&self.cfg.quick_add, 11.0, p.dim).background_color(p.ink));
            ui.label(egui::RichText::new(self.t("welcomeKey")).size(13.0).color(p.faint));
        });
    }

    fn overlays(&mut self, ctx: &egui::Context) {
        let p = self.pal;
        // ayarlar dugmesi (koseden sabit)
        egui::Area::new(egui::Id::unique("corner")).anchor(Align2::RIGHT_BOTTOM, vec2(-16.0, -14.0)).order(egui::Order::Middle).show(ctx, |ui| {
            let label = format!("⚙ {}", self.t("settings"));
            let fr = egui::Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.rule)).corner_radius(6.0);
            let out = fr.show(ui, |ui| w::link(ui, &p, &label, w::Kind::Plain));
            self.rec("help", out.response.rect);
            if out.inner.on_hover_text(self.tf("settingsKey", &[("k", &self.cfg.help.clone())])).clicked() {
                self.settings.open = true;
            }
        });
        self.confirm_ui(ctx);
        settings::show(self, ctx);
        guide::show(self, ctx);
        // toast
        if let Some((msg, at)) = self.toast.clone() {
            if at.elapsed() > Duration::from_millis(3200) {
                self.toast = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(400));
                egui::Area::new(egui::Id::unique("toast")).anchor(Align2::RIGHT_BOTTOM, vec2(-16.0, -116.0)).order(egui::Order::Tooltip).interactable(false).show(ctx, |ui| {
                    ui.set_max_width(340.0);
                    let fr = egui::Frame::new().fill(p.panel).stroke(Stroke::new(1.0, p.rule)).corner_radius(6.0).inner_margin(egui::Margin::symmetric(12, 9));
                    let out = fr.show(ui, |ui| ui.label(w::mono(msg, 12.5, p.vellum)));
                    let r = out.response.rect;
                    ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(2.0, r.height())), 0.0, p.amber);
                });
            }
        }
    }

    fn confirm_ui(&mut self, ctx: &egui::Context) {
        let Some(c) = self.confirm.as_ref() else { return };
        let msg = match c {
            Confirm::DelLine { text, .. } => self.tf("confirmDel", &[("text", text)]),
            Confirm::TrashProject(s) => self.tf("confirmTrash", &[("slug", s)]),
            Confirm::Purge(b) => self.tf("confirmPurge", &[("title", &b.title), ("file", &b.file)]),
            Confirm::Import(f, _) => self.tf("confirmImport", &[("n", &f.len().to_string())]),
            Confirm::Discard(_) => self.t("unsaved"),
        };
        let mut answer = None;
        let m = egui::Modal::new(egui::Id::unique("confirm")).show(ctx, |ui| {
            ui.set_max_width(420.0);
            ui.label(msg);
            ui.add_space(8.0);
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                // Enter ile acan eylem (Tab + Enter) diyaloga da sizmasin: odak ancak ilk karede istenir
                let ok = ui.button("OK");
                if !ui.data(|d| d.get_temp::<bool>(egui::Id::unique("confirm_seen"))).unwrap_or(false) {
                    ok.request_focus();
                    ui.data_mut(|d| d.insert_temp(egui::Id::unique("confirm_seen"), true));
                }
                if ok.clicked() {
                    answer = Some(true);
                }
                if ui.button(self.t("cancel")).clicked() {
                    answer = Some(false);
                }
            });
        });
        if m.should_close() {
            answer = Some(false);
        }
        if answer.is_some() {
            ctx.data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("confirm_seen")));
        }
        match answer {
            Some(true) => {
                if let Some(c) = self.confirm.take() {
                    self.run_confirm(c);
                }
            }
            Some(false) => self.confirm = None,
            None => {}
        }
    }

    fn run_confirm(&mut self, c: Confirm) {
        match c {
            Confirm::DelLine { i, text } => self.update_task(i, &text, notix_core::TaskUpdate { remove: true, ..Default::default() }),
            Confirm::TrashProject(slug) => {
                let s = slug.clone();
                if !self.settle(move |a| a.run_confirm(Confirm::TrashProject(s))) {
                    return;
                }
                match self.store.remove(&slug) {
                    Ok(()) => {
                        self.set_screen(Screen::Welcome);
                        self.say(format!("{slug} → notes/.trash"));
                    }
                    Err(e) => self.fail(e),
                }
            }
            Confirm::Purge(b) => {
                if let Err(e) = self.store.purge(&b.file) {
                    self.say(self.tf("failed", &[("e", &self.i18n.te(&e))]));
                }
                self.refresh_lists();
            }
            Confirm::Import(files, bad) => {
                let (mut n, mut rep) = (0, 0);
                for (slug, body) in &files {
                    match self.store.import_file(slug, body) {
                        Ok(r) => {
                            n += 1;
                            rep += usize::from(r.replaced);
                        }
                        Err(e) => {
                            self.say(self.tf("failed", &[("e", &self.i18n.te(&e))]));
                            return;
                        }
                    }
                }
                let mut m = self.tf("imported", &[("n", &n.to_string())]);
                if rep > 0 {
                    m += &self.tf("importedRep", &[("n", &rep.to_string())]);
                }
                if bad > 0 {
                    m += &format!(" · {}", self.skipped(bad));
                }
                self.say(m);
                self.reload(false);
            }
            Confirm::Discard(then) => {
                (self.edit, self.mem_edit, self.doc) = (None, None, None);
                then(self);
            }
        }
    }

    // --- disa/ice aktarma: Electron'la ayni JSON ({version:1, files:{slug:icerik}}) ---
    fn export(&mut self) {
        let files = match self.store.export_all() {
            Ok(f) => f,
            Err(e) => return self.say(self.tf("failed", &[("e", &self.i18n.te(&e))])),
        };
        let name = format!("notix-{}.json", notix_core::today());
        let Some(path) = rfd::FileDialog::new().set_file_name(name).add_filter("JSON", &["json"]).save_file() else { return };
        let body = serde_json::json!({"version": 1, "files": files});
        match std::fs::write(path, serde_json::to_string_pretty(&body).unwrap_or_default()) {
            Ok(()) => self.say(self.tf("exported", &[("n", &files.len().to_string())])),
            Err(e) => self.say(self.tf("failed", &[("e", &e.to_string())])),
        }
    }

    fn import(&mut self) {
        let Some(paths) = rfd::FileDialog::new().add_filter("JSON / Markdown", &["json", "md"]).pick_files() else { return };
        let (files, bad) = read_import(&paths);
        if bad > 0 {
            self.say(self.skipped(bad));
        }
        if !files.is_empty() {
            self.confirm = Some(Confirm::Import(files, bad));
        }
    }

    fn skipped(&self, n: usize) -> String {
        let e = notix_core::Error { code: notix_core::Code::BadRequest, message: "gecersiz dosya".into() };
        self.tf("failed", &[("e", &format!("{} ({n})", self.i18n.te(&e)))])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ayni_metinli_gorevler_sahte_degisiklik_uretmez() {
        let task = |text: &str, done| notix_core::Item::Task { i: 0, done, text: text.into(), indent: 0 };
        let a = snapshot(&[task("ara", false), task("ara", true), task("b", false)]);
        assert!(changed(&a, &a).is_empty());
        let b = snapshot(&[task("ara", true), task("ara", true), task("b", false)]);
        assert_eq!(changed(&a, &b), ["ara"]);
        assert!(changed(&a, &snapshot(&[task("ara", true)])).is_empty(), "silinen satir isaretlenmez");
        assert_eq!(changed(&Snap::new(), &snapshot(&[task("yeni", false)])), ["yeni"]);
    }

    #[test]
    fn genel_kisayol_degistirici_ister() {
        for ok in ["Control+Alt+N", "Alt+Space", "Super+K", "F9", "Shift+F2"] {
            assert!(global_ok(ok), "{ok}");
        }
        for no in ["N", "F", "Shift+N", "?", "Delete", "Shift+Up"] {
            assert!(!global_ok(no), "{no}");
        }
    }

    #[test]
    fn ice_aktarma_gecersizleri_sayar() {
        let d = std::env::temp_dir().join(format!("notix-import-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let put = |n: &str, b: &[u8]| {
            std::fs::write(d.join(n), b).unwrap();
            d.join(n)
        };
        let paths = [
            put("a.md", b"# A"),
            put("latin.md", b"\xff\xfe"),
            put("bozuk.json", b"{"),
            put("dizi.json", b"[1]"),
            put("iyi.json", br##"{"version":1,"files":{"b":"# B","c":5}}"##),
            d.join("yok.md"),
        ];
        let (files, bad) = read_import(&paths);
        assert_eq!(files.keys().collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(bad, 5);
        let _ = std::fs::remove_dir_all(d);
    }

    #[cfg(windows)]
    #[test]
    fn sistem_dili_okunur() {
        let l = crate::config::system_lang().expect("reg query");
        assert!(l.len() >= 2 && l.chars().all(|c| c.is_ascii_alphabetic() || c == '-'), "{l}");
    }
}
