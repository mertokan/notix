mod common;
use common::tmp;
use notix_core::{Kind, Store};
use std::process::Command;
use std::time::{Duration, Instant};

fn git_log(dir: &std::path::Path) -> Option<String> {
    let o = Command::new("git").arg("-C").arg(dir).args(["log", "--oneline"]).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}

fn git(dir: &std::path::Path, args: &[&str]) {
    assert!(Command::new("git").arg("-C").arg(dir).args(args).output().unwrap().status.success(), "{args:?}");
}

// Icinde tek commit olan depo; yazar e-postasi deponun kimin oldugunu belirler.
fn depo(email: &str) -> std::path::PathBuf {
    let d = tmp();
    std::fs::write(d.join("eski.md"), "# Eski\n").unwrap();
    git(&d, &["init", "-q"]);
    git(&d, &["add", "-A"]);
    git(&d, &["-c", "user.name=x", "-c", &format!("user.email={email}"), "-c", "commit.gpgsign=false", "commit", "-q", "-m", "ilk"]);
    d
}

#[test]
fn baskasinin_deposuna_commit_atilmaz_eski_notix_deposu_surer() {
    if Command::new("git").arg("--version").output().is_err() {
        return;
    }
    let say = |d: &std::path::Path| git_log(d).unwrap().lines().count();
    let (yabanci, eski, bos) = (depo("biri@ornek.com"), depo("notix@local"), tmp());
    git(&bos, &["init", "-q"]);
    assert!(!Store::with_backup_delay(&bos, Duration::from_secs(3600)).backup_foreign()); // commit'siz depo benimsenir
    let y = Store::with_backup_delay(&yabanci, Duration::from_millis(300));
    let e = Store::with_backup_delay(&eski, Duration::from_millis(300));
    assert!(y.backup_foreign());
    assert!(!e.backup_foreign()); // isaretsiz ama yalniz Notix commit'li: eski surumun deposu
    y.create("Yeni").unwrap();
    e.create("Yeni").unwrap();
    let t = Instant::now();
    while say(&eski) < 2 && t.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(say(&eski), 2);
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(say(&yabanci), 1);
    // kullanici kendi deposunu acikca isaretlerse yedek orada da calisir
    git(&yabanci, &["config", "notix.backup", "true"]);
    assert!(!y.backup_foreign());
}

#[test]
fn yazimlar_tek_commit_olur_ve_kapaliyken_olmaz() {
    if Command::new("git").arg("--version").output().is_err() {
        return; // git yoksa uygulama zaten sessizce atlar
    }
    let s = Store::with_backup_delay(tmp(), Duration::from_millis(300));
    let slug = s.create("Yedekli").unwrap();
    s.add_task(&slug, "a", Kind::Task).unwrap();
    s.add_task(&slug, "b", Kind::Task).unwrap();
    let t = Instant::now();
    while git_log(s.dir()).is_none_or(|l| l.is_empty()) && t.elapsed() < Duration::from_secs(15) {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(git_log(s.dir()).unwrap().lines().count(), 1); // ardisik yazimlar tek commit

    s.set_backup(false);
    s.add_task(&slug, "c", Kind::Task).unwrap();
    std::thread::sleep(Duration::from_millis(1200));
    assert_eq!(git_log(s.dir()).unwrap().lines().count(), 1);
}
