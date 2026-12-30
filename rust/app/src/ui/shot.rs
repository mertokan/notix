// `notix --shot <klasor>`: ornek not klasorunde (NOTIX_DIR) ekranlarin PNG'sini kaydedip cikar.
// Gorsel dogrulama icin; normal kullanimda hic calismaz.
use super::project::{Edit, MemEdit, Rename};
use super::{quick, App, Confirm, Screen};
use crate::update::Check;
use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

type Setup = fn(&mut App);

pub struct Driver {
    dir: PathBuf,
    step: usize,
    wait: u32,
    pending: Option<Arc<AtomicBool>>,
    t0: std::time::Instant,
    test: usize,
    tframe: u32,
    selftest: bool,
}

fn look(a: &mut App, lang: &str, theme: &str, accent: &str) {
    a.cfg.lang = lang.into();
    a.cfg.theme = theme.into();
    a.cfg.accent = accent.into();
    (a.doc, a.guide, a.confirm, a.edit, a.mem_edit, a.rename) = (None, None, None, None, None, None);
    a.settings.open = false;
    a.hit = None;
    a.find.clear();
    a.hot.clear();
    a.clear_toast();
}

fn proj(a: &mut App) {
    a.open("notix");
}

const STEPS: &[(&str, Setup)] = &[
    ("proj-dark-en", |a| { look(a, "en", "dark", "patina"); proj(a) }),
    ("proj-light-en", |a| { look(a, "en", "light", "patina"); proj(a) }),
    ("proj-paper-en", |a| { look(a, "en", "paper", "patina"); proj(a) }),
    ("proj-forest-blue-en", |a| { look(a, "en", "forest", "blue"); proj(a) }),
    ("proj-dark-ja", |a| { look(a, "ja", "dark", "patina"); proj(a) }),
    ("proj-dark-ru", |a| { look(a, "ru", "dark", "patina"); proj(a) }),
    ("proj-dark-zh", |a| { look(a, "zh", "dark", "patina"); proj(a) }),
    ("proj-dark-tr-hit", |a| { look(a, "tr", "dark", "patina"); a.go_hit("notix", "Bellek panelini yaz @2020-01-01"); }),
    ("add-multi-tr", |a| { look(a, "tr", "dark", "patina"); proj(a); a.add.text = "bir\niki\nuc".into(); a.focus_add_again(); a.scroll_end = true }),
    ("mem-hidden-tr", |a| { look(a, "tr", "dark", "patina"); proj(a); a.toggle_mem(); a.add.text.clear(); a.add.day = Some(1) }),
    ("mem-shown-tr", |a| { look(a, "tr", "light", "patina"); proj(a); a.toggle_mem(); a.add.day = None }),
    ("today-dark-en", |a| { look(a, "en", "dark", "patina"); a.add.text.clear(); a.set_screen(Screen::Today) }),
    ("trash-dark-en", |a| { look(a, "en", "dark", "patina"); a.set_screen(Screen::Trash) }),
    ("settings-dark-en", |a| { look(a, "en", "dark", "patina"); proj(a); a.settings.open = true }),
    ("settings-update-en", |a| { look(a, "en", "dark", "patina"); proj(a); a.update = Some("9.9.9".into()); a.settings.open = true }),
    ("proj-update-tr", |a| { look(a, "tr", "dark", "patina"); proj(a); a.update = Some("9.9.9".into()) }),
    ("doc-dark-en", |a| { look(a, "en", "dark", "patina"); proj(a); a.open_doc() }),
    ("search-dark-en", |a| { look(a, "en", "dark", "patina"); proj(a); a.find = "task".into() }),
    ("edit-dark-en", |a| {
        look(a, "en", "dark", "patina");
        proj(a);
        let t = "Bellek panelini yaz @2020-01-01".to_string();
        a.edit = Some(Edit { slug: "notix".into(), i: 6, expect: t.clone(), text: t, fresh: true });
    }),
    ("memedit-dark-en", |a| {
        look(a, "en", "dark", "patina");
        proj(a);
        let t = a.loaded.as_ref().map(|l| l.mem.text.clone()).unwrap_or_default();
        a.mem_edit = Some(MemEdit { slug: "notix".into(), expect: t.clone(), text: t });
    }),
    ("confirm-dark-en", |a| {
        look(a, "en", "dark", "patina");
        proj(a);
        a.confirm = Some(Confirm::DelLine { i: 6, text: "Bellek panelini yaz @2020-01-01".into() });
    }),
    ("changed-dark-en", |a| {
        look(a, "en", "dark", "patina");
        proj(a);
        a.hot.insert("Fix `store.js` conflict handling @2026-11-12".into(), std::time::Instant::now());
        a.hot.insert("future task @2099-12-31".into(), std::time::Instant::now());
        a.say("File changed · 2 lines".into());
    }),
    ("guide1-dark-en", |a| { look(a, "en", "dark", "patina"); proj(a); a.guide = Some(0) }),
    ("guide4-dark-en", |a| { look(a, "en", "dark", "patina"); proj(a); a.guide = Some(3) }),
    ("quick-dark-en", |a| { look(a, "en", "dark", "patina"); proj(a); a.quick_shot_pending = true }),
];

impl Driver {
    pub fn from_args() -> Option<Driver> {
        let args: Vec<String> = std::env::args().collect();
        let i = args.iter().position(|a| a == "--shot");
        let selftest = args.iter().any(|a| a == "--selftest");
        if i.is_none() && !selftest {
            return None;
        }
        let dir = i.and_then(|i| args.get(i + 1)).filter(|d| !d.starts_with("--"));
        // testler not klasorundeki notix.md'yi yazar: gercek notlara asla dusmesin
        let env = ["NOTIX_DIR", "NOTIX_HOME"].iter().all(|k| std::env::var_os(k).is_some_and(|v| !v.is_empty()));
        let (Some(dir), true) = (dir, env) else {
            eprintln!("NOTIX_DIR=<gecici> NOTIX_HOME=<gecici> notix --shot <klasor> [--selftest]: iki degisken ve klasor zorunlu");
            std::process::exit(2);
        };
        let dir = PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        Some(Driver { dir, step: if selftest { STEPS.len() } else { 0 }, wait: 0, pending: None, t0: std::time::Instant::now(), test: 0, tframe: 0, selftest })
    }
}

// resimler arka planda cozuldugu icin kare degil sure bekler
const WAIT_MS: u128 = 1200;

/// ui()'nin sonunda her karede: sirayla kurar, bekler, goruntu ister, sonunda kapatir.
pub fn step(app: &mut App, ctx: &egui::Context) {
    let Some(mut d) = app.shot.take() else { return };
    ctx.request_repaint();
    if let Some(flag) = &d.pending {
        if !flag.load(Ordering::SeqCst) {
            app.shot = Some(d);
            return;
        }
        d.pending = None;
        d.step += 1;
        d.wait = 0;
    }
    let Some((name, setup)) = STEPS.get(d.step) else {
        if d.selftest && run_tests(app, &mut d) {
            app.shot = Some(d);
            return;
        }
        // testlerden kalan taslak cikista soru acmasin
        (app.edit, app.mem_edit, app.doc) = (None, None, None);
        app.quit(ctx);
        app.shot = Some(d);
        return;
    };
    if d.wait == 0 {
        d.t0 = std::time::Instant::now();
        setup(app);
        if app.quick_shot_pending {
            app.quick_shot_pending = false;
            let flag = Arc::new(AtomicBool::new(false));
            quick::open(app, ctx);
            app.quick.lock().unwrap().shot = Some((d.dir.join(format!("{name}.png")), flag.clone()));
            d.pending = Some(flag);
            app.shot = Some(d);
            return;
        }
    }
    d.wait += 1;
    if d.wait > 3 && d.t0.elapsed().as_millis() > WAIT_MS && d.pending.is_none() {
        let flag = Arc::new(AtomicBool::new(false));
        let (path, f) = (d.dir.join(format!("{name}.png")), flag.clone());
        ctx.request_screenshot(move |img| {
            let raw: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
            let r = image::save_buffer(&path, &raw, img.size[0] as u32, img.size[1] as u32, image::ColorType::Rgba8);
            println!("shot {} {}x{} ok={}", path.display(), img.size[0], img.size[1], r.is_ok());
            f.store(true, Ordering::SeqCst);
        });
        d.pending = Some(flag);
    }
    app.shot = Some(d);
}

// --- etkilesim testleri (--selftest): gercek olay akisi, sonuc dosyadan ve App durumundan okunur ---
struct Test {
    name: &'static str,
    setup: fn(&mut App),
    /// (tus, degistiriciler, kaçinci karede)
    key: Option<(egui::Key, egui::Modifiers, u32)>,
    check: fn(&mut App) -> bool,
}

fn click(a: &mut App, pos: egui::Pos2) {
    a.inject.push(egui::Event::PointerMoved(pos));
    a.inject.extend([true, false].map(|pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }));
}

fn line_of(a: &App, text: &str) -> usize {
    a.loaded.as_ref().and_then(|l| l.project.items.iter().find(|x| x.text().starts_with(text)).map(|x| x.i())).unwrap_or(0)
}
fn edit(a: &mut App, line: &str, text: &str) {
    let (i, slug) = (line_of(a, line), a.cur.clone().unwrap_or_default());
    a.edit = Some(Edit { slug, i, expect: line.into(), text: text.into(), fresh: true });
}
fn file(a: &App) -> String {
    a.store.read("notix").unwrap_or_default()
}

const TESTS: &[Test] = &[
    Test {
        name: "Shift+Enter alt satir ekler, kaydetmez",
        setup: |a| {
            look(a, "en", "dark", "patina");
            proj(a);
            let i = line_of(a, "future task");
            a.edit = Some(Edit { slug: "notix".into(), i, expect: "future task @2099-12-31".into(), text: "multi".into(), fresh: true });
        },
        key: Some((egui::Key::Enter, egui::Modifiers::SHIFT, 10)),
        check: |a| a.edit.as_ref().is_some_and(|e| e.text.contains('\n')) && !file(a).contains("multi"),
    },
    Test {
        name: "disaridan degisiklik: reload(poll) satiri amber isaretler + toast",
        setup: |a| {
            a.clear_toast();
            let f = file(a).replace("- [ ] Bellek panelini yaz", "- [x] Bellek panelini yaz");
            std::fs::write(a.store.dir().join("notix.md"), f).ok();
            a.reload(true);
        },
        key: None,
        check: |a| a.hot.keys().any(|k| k.starts_with("Bellek panelini")) && a.toast_text().is_some_and(|t| t.contains('1')),
    },
    Test {
        name: "satir duzenle + Enter kaydeder",
        setup: |a| {
            look(a, "en", "dark", "patina");
            proj(a);
            let i = line_of(a, "future task");
            a.edit = Some(Edit { slug: "notix".into(), i, expect: "future task @2099-12-31".into(), text: "future edited @2099-12-31".into(), fresh: true });
        },
        key: Some((egui::Key::Enter, egui::Modifiers::NONE, 10)),
        check: |a| a.edit.is_none() && file(a).contains("- [ ] future edited @2099-12-31"),
    },
    Test {
        name: "duzenle + Esc vazgecer",
        setup: |a| {
            let i = line_of(a, "future edited");
            a.edit = Some(Edit { slug: "notix".into(), i, expect: "future edited @2099-12-31".into(), text: "SHOULD NOT SAVE".into(), fresh: true });
        },
        key: Some((egui::Key::Escape, egui::Modifiers::NONE, 10)),
        check: |a| a.edit.is_none() && !file(a).contains("SHOULD NOT SAVE"),
    },
    Test {
        name: "ekleme satirinda Enter gorev ekler (bellegin ustune)",
        setup: |a| {
            a.add.text = "added by selftest".into();
            a.focus_add_again();
        },
        key: Some((egui::Key::Enter, egui::Modifiers::NONE, 10)),
        check: |a| {
            let f = file(a);
            a.add.text.is_empty() && f.find("- [ ] added by selftest").is_some_and(|p| f.find("## Memory").is_some_and(|m| p < m))
        },
    },
    Test {
        name: "expect uyusmazligi 409: dosya ezilmez, toast gelir",
        setup: |a| {
            let i = line_of(a, "added by selftest");
            let f = file(a).replace("added by selftest", "changed by AI");
            std::fs::write(a.store.dir().join("notix.md"), f).ok();
            a.update_task(i, "added by selftest", notix_core::TaskUpdate { done: Some(true), ..Default::default() });
        },
        key: None,
        check: |a| {
            let f = file(a);
            f.contains("- [ ] changed by AI") && !f.contains("[x] changed by AI") && a.toast_text().is_some_and(|t| t.contains(&a.t("changedRefreshed")))
        },
    },
    Test {
        name: "belge modu 409'da kapanmaz, yazilan kalir",
        setup: |a| {
            a.open_doc();
            if let Some(d) = a.doc.as_mut() {
                d.text.push_str("
user typed text
");
            }
            let f = file(a) + "
external line
";
            std::fs::write(a.store.dir().join("notix.md"), f).ok();
            a.save_doc_for_test();
        },
        key: None,
        check: |a| a.doc.as_ref().is_some_and(|d| d.text.contains("user typed text")) && !file(a).contains("user typed text"),
    },
    Test {
        name: "bellek 409'da editor acik kalir",
        setup: |a| {
            a.doc = None;
            a.reload(false);
            let t = a.loaded.as_ref().map(|l| l.mem.text.clone()).unwrap_or_default();
            a.mem_edit = Some(MemEdit { slug: "notix".into(), expect: t.clone(), text: "my memory edit".into() });
            let f = file(a).replace("check this later", "AI changed memory");
            std::fs::write(a.store.dir().join("notix.md"), f).ok();
            a.save_mem_for_test();
        },
        key: None,
        check: |a| a.mem_edit.as_ref().is_some_and(|m| m.text == "my memory edit") && !file(a).contains("my memory edit"),
    },
    Test {
        name: "kisayol N ekleme kutusuna odaklar, harf yazilmaz",
        setup: |a| {
            a.mem_edit = None;
            a.reload(false);
        },
        key: Some((egui::Key::N, egui::Modifiers::NONE, 10)),
        check: |a| a.add.text.is_empty(),
    },
    Test {
        name: "Enter ile acilan onay diyalogu kendiliginden onaylanmaz",
        setup: |a| {
            a.edit = None;
            let i = line_of(a, "future edited");
            a.confirm = Some(Confirm::DelLine { i, text: "future edited @2099-12-31".into() });
        },
        key: Some((egui::Key::Enter, egui::Modifiers::NONE, 1)),
        check: |a| a.confirm.is_some() && file(a).contains("future edited"),
    },
    Test {
        name: "onay diyalogunda odaktaki OK + Enter onaylar (satir silinir)",
        setup: |_| {},
        key: Some((egui::Key::Enter, egui::Modifiers::NONE, 10)),
        check: |a| a.confirm.is_none() && !file(a).contains("future edited"),
    },
    Test {
        name: "Esc arama kutusunu temizler",
        setup: |a| {
            look(a, "en", "dark", "patina");
            proj(a);
            a.find = "zzq".into();
            a.focus_find = true;
        },
        key: Some((egui::Key::Escape, egui::Modifiers::NONE, 10)),
        check: |a| a.find.is_empty(),
    },
    Test {
        name: "bellek editoru tiklaninca acik kalir",
        setup: |a| {
            let t = a.loaded.as_ref().map(|l| l.mem.text.clone()).unwrap_or_default();
            a.mem_edit = Some(MemEdit { slug: "notix".into(), expect: t.clone(), text: t + " taslak" });
        },
        key: None,
        check: |a| {
            click(a, a.rects["mem"].center());
            a.mem_edit.is_some()
        },
    },
    Test {
        name: "bellek editorunde Esc: degismis taslak sorulur, onaylaninca atilir",
        setup: |_| {},
        key: Some((egui::Key::Escape, egui::Modifiers::NONE, 10)),
        check: |a| {
            let asked = matches!(a.confirm, Some(Confirm::Discard(_))) && a.mem_edit.is_some();
            if let Some(c) = a.confirm.take() {
                a.run_confirm(c);
            }
            asked && a.mem_edit.is_none() && !file(a).contains("taslak")
        },
    },
    Test {
        name: "ekleme kutusunda Ctrl+K baglanti ekler, aramaya gitmez",
        setup: |a| {
            a.add.text = "etiket".into();
            a.focus_add_again();
        },
        key: Some((egui::Key::K, egui::Modifiers::CTRL, 10)),
        check: |a| std::mem::take(&mut a.add.text).contains("](https://)"),
    },
    Test {
        name: "ad degistirme kutusu acilir",
        setup: |a| {
            a.store.create("Bravo").ok();
            a.store.create("Charlie").ok();
            a.open("charlie");
            a.rename = Some(Rename { slug: "charlie".into(), title: "Charlie".into(), text: "Charlie Two".into(), fresh: true });
        },
        key: None,
        check: |a| a.rename.is_some(),
    },
    Test {
        name: "ad degistirirken baska projeye tiklamak kendi projesini adlandirir",
        setup: |a| {
            // liste: notix (acik isi var), bravo, charlie
            let row = a.rects["projects"].min + egui::vec2(40.0, 32.0 + 15.0);
            click(a, row);
        },
        key: None,
        check: |a| a.cur.as_deref() == Some("bravo") && a.store.read("bravo").is_ok_and(|t| t == "# Bravo\n\n") && a.store.read("charlie-two").is_ok_and(|t| t.contains("# Charlie Two")),
    },
    Test {
        name: "satir duzenlerken proje degisince kendi projesine kaydedilir",
        setup: |a| {
            a.store.add_task("bravo", "line one", notix_core::Kind::Task).ok();
            a.open("bravo");
            edit(a, "line one", "line edited");
            a.open("notix");
        },
        key: None,
        check: |a| a.cur.as_deref() == Some("notix") && a.edit.is_none() && a.store.read("bravo").is_ok_and(|t| t.contains("- [ ] line edited")) && !file(a).contains("line edited"),
    },
    Test {
        name: "kaydedilmemis bellek: gezinme sorar, hicbir projeye yazilmaz",
        setup: |a| {
            a.mem_edit = Some(MemEdit { slug: "notix".into(), expect: String::new(), text: "bellek taslagi".into() });
            a.open("bravo");
        },
        key: None,
        check: |a| {
            matches!(a.confirm, Some(Confirm::Discard(_)))
                && a.cur.as_deref() == Some("notix")
                && a.mem_edit.is_some()
                && !file(a).contains("bellek taslagi")
                && a.store.read("bravo").is_ok_and(|t| !t.contains("bellek taslagi"))
        },
    },
    Test {
        name: "sorudan Esc: taslak ve ekran yerinde kalir",
        setup: |_| {},
        key: Some((egui::Key::Escape, egui::Modifiers::NONE, 10)),
        check: |a| a.confirm.is_none() && a.mem_edit.as_ref().is_some_and(|m| m.text == "bellek taslagi") && a.cur.as_deref() == Some("notix"),
    },
    Test {
        name: "tepsiden cikis kaydedilmemis metinde sorar",
        setup: |a| a.quit(&egui::Context::default()),
        key: None,
        check: |a| !a.quitting && matches!(a.confirm, Some(Confirm::Discard(_))),
    },
    Test {
        name: "soru onaylaninca yarim kalan gezinme tamamlanir",
        setup: |a| a.open("bravo"),
        key: Some((egui::Key::Enter, egui::Modifiers::NONE, 10)),
        check: |a| a.confirm.is_none() && a.mem_edit.is_none() && a.cur.as_deref() == Some("bravo"),
    },
    Test {
        name: "satir 409: yazilan kutuda kalir, kutu tasinan satiri izler",
        setup: |a| {
            edit(a, "line edited", "typed text");
            let f = a.store.read("bravo").unwrap_or_default().replace("- [ ] line edited", "- [ ] ai line\n- [ ] line edited");
            std::fs::write(a.store.dir().join("bravo.md"), f).ok();
        },
        key: Some((egui::Key::Enter, egui::Modifiers::NONE, 10)),
        check: |a| {
            let i = line_of(a, "line edited");
            a.edit.as_ref().is_some_and(|e| e.text == "typed text" && e.i == i) && a.store.read("bravo").is_ok_and(|t| !t.contains("typed text"))
        },
    },
    Test {
        name: "satir yok olunca yazilan kutuda kalir",
        setup: |a| {
            std::fs::write(a.store.dir().join("bravo.md"), "# Bravo\n\n- [ ] ai line\n").ok();
        },
        key: Some((egui::Key::Enter, egui::Modifiers::NONE, 10)),
        check: |a| a.edit.as_ref().is_some_and(|e| e.text == "typed text" && e.i == usize::MAX) && a.store.read("bravo").is_ok_and(|t| t == "# Bravo\n\n- [ ] ai line\n"),
    },
    Test {
        name: "satirsiz kalan kutu odakta, Esc kapatir",
        setup: |_| {},
        key: Some((egui::Key::Escape, egui::Modifiers::NONE, 10)),
        check: |a| a.edit.is_none(),
    },
    Test {
        name: "satir duzenlerken Belge: once satir kaydedilir, expect bayatlamaz",
        setup: |a| {
            edit(a, "ai line", "ai edited");
            a.open_doc();
        },
        key: None,
        check: |a| a.store.read("bravo").is_ok_and(|t| t.contains("ai edited") && a.doc.as_ref().is_some_and(|d| d.expect == t)),
    },
    Test {
        name: "belge acikken gezinme: degismemis belge kapanir, degismis belge sorar",
        setup: |a| {
            a.open("notix");
            let closed = a.doc.is_none();
            a.open_doc();
            if let Some(d) = a.doc.as_mut().filter(|_| closed) {
                d.text.push_str("belge taslagi");
            }
            a.set_screen(Screen::Today);
        },
        key: None,
        check: |a| {
            let asked = matches!(a.confirm.take(), Some(Confirm::Discard(_)));
            asked && a.screen == Screen::Project && a.doc.take().is_some_and(|d| d.text.ends_with("belge taslagi"))
        },
    },
    Test {
        name: "hizli ekleme kisayolu tek harfi kabul etmez",
        setup: |a| a.settings.cap = Some("quickAdd"),
        key: Some((egui::Key::N, egui::Modifiers::NONE, 10)),
        check: |a| a.settings.cap.take().is_some() && a.cfg.quick_add == crate::config::Config::default().quick_add,
    },
    Test {
        name: "okuma hatasi acik projeyi kapatmaz, toast gelir",
        setup: |a| {
            a.open("bravo");
            // dosya yerine klasor: okuma NotFound disinda bir hata verir
            let f = a.store.dir().join("bravo.md");
            std::fs::remove_file(&f).and_then(|()| std::fs::create_dir(&f)).ok();
            a.clear_toast();
            a.reload(true);
        },
        key: None,
        check: |a| a.loaded.is_some() && a.cur.as_deref() == Some("bravo") && a.toast_text().is_some(),
    },
    Test {
        name: "dosya silinince karsilama ekranina donulur",
        setup: |a| {
            std::fs::remove_dir(a.store.dir().join("bravo.md")).ok();
            a.reload(true);
        },
        key: None,
        check: |a| a.screen == Screen::Welcome && a.loaded.is_none(),
    },
    Test {
        name: "tarih dugmesi gorevin sonuna tarih yazar, bellek gizleme hatirlanir",
        setup: |a| {
            a.store.create("Tarihli").ok();
            a.store.set_memory("tarihli", "bilgi", None, Some("Memory")).ok();
            a.open("tarihli");
            a.toggle_mem();
            a.add = super::project::Add { text: "sut al".into(), day: Some(0), ..Default::default() };
            a.focus_add_again();
        },
        key: Some((egui::Key::Enter, egui::Modifiers::NONE, 10)),
        check: |a| {
            let f = std::fs::read_to_string(a.store.dir().join("tarihli.md")).unwrap_or_default();
            let gizli = a.loaded.as_ref().is_some_and(|l| l.mem_hidden);
            a.toggle_mem();
            gizli && a.add.day.is_none() && f.contains(&format!("- [ ] sut al @{}\n", notix_core::today()))
        },
    },
    Test {
        name: "not satiri duzenlenir ve silinir",
        setup: |a| {
            a.store.create("Notlu").ok();
            a.store.add_task("notlu", "ilk not", notix_core::Kind::Note).ok();
            a.open("notlu");
            let i = a.loaded.as_ref().and_then(|l| l.project.items.iter().find(|x| x.text() == "ilk not").map(|x| x.i())).unwrap_or(0);
            a.edit = Some(Edit { slug: "notlu".into(), i, expect: "ilk not".into(), text: "yeni not".into(), fresh: true });
        },
        key: Some((egui::Key::Enter, egui::Modifiers::NONE, 10)),
        check: |a| {
            let oku = |a: &App| std::fs::read_to_string(a.store.dir().join("notlu.md")).unwrap_or_default();
            let duzenlendi = oku(a).contains("yeni not") && !oku(a).contains("ilk not");
            let i = oku(a).lines().position(|l| l == "yeni not").unwrap_or(0);
            a.run_confirm(Confirm::DelLine { i, text: "yeni not".into() });
            duzenlendi && !oku(a).contains("yeni not")
        },
    },
    Test {
        name: "guncelleme: yeni surum toast + durum; acilis denetimi sessiz, elle denetim 'guncel' der",
        setup: |a| {
            a.clear_toast();
            a.on_update(Check::New("9.9.9".into()));
        },
        key: None,
        check: |a| {
            let yeni = a.update.as_deref() == Some("9.9.9") && a.toast_text().is_some_and(|t| t.contains("9.9.9"));
            a.clear_toast();
            a.on_update(Check::New("9.9.9".into()));
            let tekrarsiz = a.toast_text().is_none();
            a.on_update(Check::Current);
            let sessiz = a.toast_text().is_none();
            a.update_asked = true;
            a.on_update(Check::Current);
            yeni && tekrarsiz && sessiz && !a.update_asked && a.toast_text() == Some(a.t("upToDate"))
        },
    },
    Test {
        name: "guncelleme kurulumu: hata toast verir; kaydedilmemis metin varken uygulama kapanmaz",
        setup: |a| {
            a.updating = true;
            a.on_installed(false, &egui::Context::default());
        },
        key: None,
        check: |a| {
            let hata = !a.updating && !a.installed && !a.can_update() && a.toast_text() == Some(a.t("installFailed"));
            a.store.create("Delta").ok();
            a.open("delta");
            a.mem_edit = Some(MemEdit { slug: "delta".into(), text: "taslak".into(), expect: String::new() });
            a.on_installed(true, &egui::Context::default());
            let bekler = a.installed && !a.quitting && a.mem_edit.is_some() && a.toast_text() == Some(a.t("restartNote"));
            (a.installed, a.install_failed, a.mem_edit) = (false, false, None);
            hata && bekler
        },
    },
];

/// true: testler suruyor. Her testte: kur → 8 kare bekle (odak oturur) → tus → 4 kare → kontrol.
fn run_tests(app: &mut App, d: &mut Driver) -> bool {
    let Some(t) = TESTS.get(d.test) else { return false };
    if d.tframe == 0 {
        (t.setup)(app);
    }
    d.tframe += 1;
    if let Some((k, m, at)) = t.key {
        if d.tframe == at {
            app.inject.extend([true, false].map(|pressed| egui::Event::Key { key: k, physical_key: Some(k), pressed, repeat: false, modifiers: m }));
        }
    }
    if d.tframe == 16 {
        let ok = (t.check)(app);
        println!("TEST {} : {}", if ok { "PASS" } else { "FAIL" }, t.name);
        d.test += 1;
        d.tframe = 0;
    }
    true
}
