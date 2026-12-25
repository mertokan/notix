// Otomatik yedek: not klasoru kendi git deposu. Her yazimdan `delay` sonra tek
// commit (debounce); git yoksa sessizce atlanir. Ust depoya bulasmasin diye hep
// dir/.git kullanilir, yoksa once init edilir; baskasinin deposuna dokunulmaz (foreign).
// Ayri thread: uygulama bloklanmaz.
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Once, OnceLock};
use std::time::{Duration, Instant};

// Yalin "git" Windows'ta once exe'nin yanindaki git.exe'yi calistirir (std'nin arama sirasi);
// PATH'i kendimiz gezip tam yol veriyoruz. None = git yok.
fn git_exe() -> Option<&'static PathBuf> {
    static G: OnceLock<Option<PathBuf>> = OnceLock::new();
    G.get_or_init(|| {
        if !cfg!(windows) {
            return Some("git".into());
        }
        std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join("git.exe")).find(|p| p.is_absolute() && p.is_file())
    })
    .as_ref()
}

struct State {
    on: bool,
    due: Option<Instant>,
    closed: bool,
}

pub struct Backup {
    dir: PathBuf,
    delay: Duration,
    state: Mutex<State>,
    wake: Condvar,
    started: Once,
}

impl Backup {
    pub fn new(dir: PathBuf, delay: Duration) -> Arc<Self> {
        Arc::new(Backup {
            dir,
            delay,
            state: Mutex::new(State { on: true, due: None, closed: false }),
            wake: Condvar::new(),
            started: Once::new(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set(&self, on: bool) {
        let mut st = self.lock();
        st.on = on;
        if !on {
            st.due = None;
        }
    }

    pub fn close(&self) {
        self.lock().closed = true;
        self.wake.notify_all();
    }

    // Her yazimdan sonra cagrilir: sayaci sifirlar. Thread ilk yazimda acilir.
    pub fn touch(self: &Arc<Self>) {
        let mut st = self.lock();
        if !st.on {
            return;
        }
        st.due = Some(Instant::now() + self.delay);
        drop(st);
        self.wake.notify_all();
        self.started.call_once(|| {
            let me = Arc::clone(self);
            std::thread::spawn(move || me.worker());
        });
    }

    fn worker(&self) {
        let mut st = self.lock();
        loop {
            if st.closed {
                return;
            }
            match st.due {
                None => st = self.wake.wait(st).unwrap_or_else(|e| e.into_inner()),
                Some(t) if Instant::now() >= t => {
                    st.due = None;
                    drop(st);
                    self.commit();
                    st = self.lock();
                }
                Some(t) => {
                    st = self.wake.wait_timeout(st, t - Instant::now()).unwrap_or_else(|e| e.into_inner()).0;
                }
            }
        }
    }

    fn git(&self, args: &[&str]) -> bool {
        let Some(exe) = git_exe() else { return false };
        let mut c = Command::new(exe);
        c.arg("-C").arg(&self.dir).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // pencere acma
        c.status().map(|s| s.success()).unwrap_or(false)
    }

    fn git_out(&self, args: &[&str]) -> Option<String> {
        let mut c = Command::new(git_exe()?);
        c.arg("-C").arg(&self.dir).args(args).stdin(Stdio::null()).stderr(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000);
        let o = c.output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
    }

    /// Klasor Notix'in acmadigi bir git deposuysa yedek atlanir: add -A o deponun her seyini commit'ler,
    /// commit hook'larini calistirir. Bizim depo = notix.backup isareti; eski surumun actigi (yalniz Notix
    /// commit'li ya da bos) depo ilk bakista isaretlenir. Burada sadece config/log: ikisi de hook calistirmaz.
    pub fn foreign(&self) -> bool {
        if !self.dir.join(".git").exists() {
            return false;
        }
        if self.git_out(&["config", "--local", "--get", "notix.backup"]).is_some_and(|v| v.trim() == "true") {
            return false;
        }
        match self.git_out(&["log", "--branches", "--no-show-signature", "--format=%ae"]) {
            Some(who) if who.lines().all(|e| e.is_empty() || e == "notix@local") => {
                self.git(&["config", "--local", "notix.backup", "true"]);
                false
            }
            _ => true,
        }
    }

    fn commit(&self) {
        if self.foreign() {
            return;
        }
        if !self.dir.join(".git").exists() && !(self.git(&["init", "-q"]) && self.git(&["config", "--local", "notix.backup", "true"])) {
            return;
        }
        if self.git(&["add", "-A"]) {
            // Commit mesaji yerel saatle; degisiklik yoksa commit zaten basarisiz olur, sorun degil.
            let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
            self.git(&["-c", "user.name=Notix", "-c", "user.email=notix@local", "commit", "-q", "-m", &stamp]);
        }
    }
}
