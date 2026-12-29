// Guncelleme: denetim GitHub'in son surum API'sini sorar (server.js checkUpdate ile ayni adres ve
// karsilastirma); kurulum yalniz kullanici isteyince release dosyasini indirip calisan exe'nin yerine koyar.
// shortcut: HTTP/arsiv crate'i yerine isletim sisteminin curl ve tar'i (Windows 10+ ve macOS'ta hazir);
// curl olmayan Linux'ta denetim ve kurulum calismaz, o zaman in-process istemci eklenir.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

const API: &str = "https://api.github.com/repos/mertokan/notix/releases/latest";
/// Indirme sayfasi sabit: API cevabindaki adres acilmaz.
pub const PAGE: &str = "https://github.com/mertokan/notix/releases/latest";

#[derive(Debug, Clone, PartialEq)]
pub enum Check {
    /// daha yeni surum var ("0.4.2")
    New(String),
    Current,
    Failed,
}

/// curl/tar: Windows'ta System32'deki tam yolla (yalin ad once exe'nin yanindaki ayni adli dosyayi calistirir).
fn sys(name: &str) -> Command {
    #[cfg(windows)]
    let mut c = Command::new(crate::config::system_exe(&format!(r"System32\{name}.exe")));
    #[cfg(not(windows))]
    let mut c = Command::new(name);
    c.stdin(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // konsol penceresi acilmasin
    c
}

const CURL: [&str; 7] = ["-sSfL", "--proto", "=https", "--proto-redir", "=https", "-A", "notix"];

pub fn check() -> Check {
    let mut c = sys("curl");
    c.args(CURL).args(["--max-time", "8", "--max-filesize", "1000000", "-H", "accept: application/vnd.github+json", API]);
    match c.output().ok().filter(|o| o.status.success()).and_then(|o| latest(&o.stdout)) {
        Some(v) if newer(&v, env!("CARGO_PKG_VERSION")) => Check::New(v),
        Some(_) => Check::Current,
        None => Check::Failed,
    }
}

/// sayi.sayi.sayi: surum ekrana basilir ve indirme adresine girer, baska hicbir sey kabul edilmez.
fn version_ok(v: &str) -> bool {
    let num = |p: &str| !p.is_empty() && p.len() <= 5 && p.bytes().all(|b| b.is_ascii_digit());
    v.split('.').count() == 3 && v.split('.').all(num)
}

/// Cevaptaki surum ("v0.4.2" -> "0.4.2"); guvenilmez girdi.
fn latest(body: &[u8]) -> Option<String> {
    let j: serde_json::Value = serde_json::from_slice(body).ok()?;
    let v = j.get("tag_name")?.as_str()?.trim_start_matches('v');
    version_ok(v).then(|| v.to_string())
}

/// Bu platformun release dosyasi (ad eki, uzanti); None = hazir derleme yok, yalniz indirme sayfasi.
fn asset() -> Option<(&'static str, &'static str)> {
    if cfg!(all(windows, target_arch = "x86_64")) {
        Some(("windows-x64", "zip"))
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some(("macos-arm64", "tar.gz"))
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some(("linux-x64", "tar.gz"))
    } else {
        None
    }
}

pub fn can_install() -> bool {
    asset().is_some()
}

/// Yer degistiren exe'nin yolu: Linux'ta current_exe() tasinan eski dosyayi gosterir, yol degisimden once alinir.
static SWAPPED: OnceLock<PathBuf> = OnceLock::new();
static RELAUNCH: AtomicBool = AtomicBool::new(false);

/// Arka plandaki indirme ile "guncelle" ayni klasoru kullanir: ikincisi birincinin bitmesini bekler.
static BUSY: Mutex<()> = Mutex::new(());

/// exe'nin klasoru: ayni surucude ki yer degistirme tek rename olsun; yazilamiyorsa indirme basinda biter
fn work_dir(exe: &Path) -> Result<PathBuf, &'static str> {
    Ok(exe.parent().ok_or("exe klasoru yok")?.join(".notix-update"))
}

/// Surumu onceden indirir, kurmaz: "guncelle"ye basinca beklenmesin. Inmisse hemen doner.
pub fn download(v: &str) -> Result<(), &'static str> {
    let _busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    let exe = std::env::current_exe().map_err(|_| "exe yolu yok")?;
    fetch(v, &work_dir(&exe)?).map(drop)
}

/// Surumu (inmemisse indirip) calisan exe'nin yerine koyar; eskisi yaninda `notix.old` olarak kalir (elle geri donus).
/// Adres API cevabindan alinmaz: bu deponun release adresi + dogrulanmis surumle kurulur.
/// shortcut: imza/ozet dogrulamasi yok (derlemeler imzasiz), guven = https + GitHub; imzali derleme gelince imza kontrolu.
pub fn install(v: &str) -> Result<(), &'static str> {
    let _busy = BUSY.lock().unwrap_or_else(|e| e.into_inner());
    let exe = std::env::current_exe().map_err(|_| "exe yolu yok")?;
    let work = work_dir(&exe)?;
    let r = fetch(v, &work).and_then(|new| swap(&exe, &new));
    let _ = std::fs::remove_dir_all(&work);
    r
}

/// Yeni exe'yi `work` icine indirir. `hazir-<surum>` adi yalniz tam cikarilmis dosyaya verilir: yarida kesilen indirme hazir sayilmaz.
fn fetch(v: &str, work: &Path) -> Result<PathBuf, &'static str> {
    let (name, ext) = asset().ok_or("bu platform icin derleme yok")?;
    if !version_ok(v) {
        return Err("surum gecersiz");
    }
    let ready = work.join(format!("hazir-{v}"));
    if ready.is_file() {
        return Ok(ready);
    }
    let _ = std::fs::remove_dir_all(work);
    std::fs::create_dir_all(work).map_err(|_| "klasore yazilamiyor")?;
    let r = fetch_new(v, name, ext, work).and_then(|new| std::fs::rename(new, &ready).map_err(|_| "indirilen dosya tasinamadi"));
    if r.is_err() {
        let _ = std::fs::remove_dir_all(work);
    }
    r.map(|()| ready)
}

fn fetch_new(v: &str, name: &str, ext: &str, work: &Path) -> Result<PathBuf, &'static str> {
    let ok = |c: &mut Command| c.stdout(Stdio::null()).status().is_ok_and(|s| s.success());
    let (folder, bin) = (format!("notix-rs-v{v}-{name}"), if cfg!(windows) { "notix.exe" } else { "notix" });
    let archive = work.join(format!("a.{ext}"));
    let url = format!("https://github.com/mertokan/notix/releases/download/v{v}/{folder}.{ext}");
    if !ok(sys("curl").args(CURL).args(["--max-time", "600", "--max-filesize", "200000000", "-o"]).arg(&archive).arg(url)) {
        return Err("indirilemedi");
    }
    // yalniz tek uye cikarilir: arsivdeki baska yol klasore yazilamaz
    if !ok(sys("tar").arg("-xf").arg(&archive).arg("-C").arg(work).arg(format!("{folder}/{bin}"))) {
        return Err("arsiv acilamadi");
    }
    let new = work.join(folder).join(bin);
    if !std::fs::metadata(&new).is_ok_and(|m| m.is_file() && m.len() > 1_000_000) {
        return Err("arsivde exe yok");
    }
    let _ = std::fs::remove_file(&archive);
    Ok(new)
}

fn swap(exe: &Path, new: &Path) -> Result<(), &'static str> {
    // calisan exe silinemez ama tasinabilir; yenisi yerlesmezse eskisi geri konur
    let old = exe.with_extension("old");
    // onceki guncellemenin notix.old'u hala calisiyor olabilir (acik --mcp sunuculari): o da silinemez,
    // bos bir ada cekilir; calismayan eski kopyalar sonraki kurulumda temizlenir
    let stale = |n: u32| exe.with_extension(format!("old-{n}"));
    (0..50).for_each(|n| drop(std::fs::remove_file(stale(n))));
    if std::fs::remove_file(&old).is_err() && old.exists() {
        let free = (0..50).map(stale).find(|p| !p.exists()).ok_or("eski kopyalar temizlenemedi")?;
        std::fs::rename(&old, free).map_err(|_| "eski kopya tasinamadi")?;
    }
    std::fs::rename(exe, &old).map_err(|_| "eski exe tasinamadi")?;
    if std::fs::rename(new, exe).is_err() {
        let _ = std::fs::rename(&old, exe);
        return Err("yeni exe yerlestirilemedi");
    }
    let _ = SWAPPED.set(exe.to_path_buf());
    Ok(())
}

/// Arayuz kapanirken yeni exe'yi baslatsin diye isaretler (cikis iptal edilebilir, o yuzden kurulumdan ayri).
pub fn relaunch_on_exit() {
    RELAUNCH.store(true, Ordering::SeqCst);
}

/// main'de, pencere kapandiktan sonra: baslatilacak yeni exe (kurulum yapildi ve cikis onun icinse).
pub fn relaunch_exe() -> Option<&'static PathBuf> {
    SWAPPED.get().filter(|_| RELAUNCH.load(Ordering::SeqCst))
}

/// Beta (0.4.3-beta.1) kendi numarasinin kararli surumunden eski sayilir (server.js newer ile ayni).
fn newer(a: &str, b: &str) -> bool {
    let n = |s: &str| {
        let core = s.split('-').next().unwrap_or(s);
        (core.split('.').map(|p| p.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>(), !s.contains('-'))
    };
    n(a) > n(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cevaptan_surum_okunur_bozuk_olan_reddedilir() {
        assert_eq!(latest(br#"{"tag_name":"v0.4.2","html_url":"https://x"}"#).as_deref(), Some("0.4.2"));
        // surum indirme adresine de girer: yol ya da sorgu tasiyan hicbir sey gecmemeli
        for bad in ["../../x", "1.2.3/../..", "1.2.3?x", "1.2", "1.2.3.4", "1.2.x", "+1.2.3", ""] {
            assert!(!version_ok(bad) && install(bad).is_err() && download(bad).is_err(), "{bad}");
        }
        for bad in [&br#"{"tag_name":"v0.4"}"#[..], br#"{"tag_name":"v1.2.3-beta"}"#, br#"{"tag_name":"<b>1.2.3"}"#, br#"{"tag_name":7}"#, b"{}", b"<html>"] {
            assert_eq!(latest(bad), None, "{}", String::from_utf8_lossy(bad));
        }
    }

    #[test]
    fn surum_sayisal_karsilastirilir() {
        assert!(newer("0.4.10", "0.4.9"));
        assert!(newer("1.0.0", "0.9.9"));
        assert!(!newer("0.4.1", "0.4.1"));
        assert!(!newer("0.4.0", "0.4.1"));
        assert!(!newer("0.4.2", "0.4.3-beta.1") && newer("0.4.3", "0.4.3-beta.1"));
    }

    // Aga cikar: elle `cargo test -p notix canli -- --ignored`.
    #[test]
    #[ignore]
    fn canli_denetim_cevap_alir() {
        assert_ne!(check(), Check::Failed);
        // olmayan surum: indirme 404, calisan exe'ye dokunulmaz
        let exe = std::env::current_exe().unwrap();
        assert_eq!(download("0.0.1"), Err("indirilemedi"));
        assert_eq!(install("0.0.1"), Err("indirilemedi"));
        assert!(exe.is_file() && !exe.with_extension("old").exists() && !exe.with_file_name(".notix-update").exists());
    }
}
