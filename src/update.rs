//! Updating the app from Settings: get the newest code from GitHub with git, then run install.sh.
//! No GUI code lives here. The slow work runs on a background thread so the window stays usable.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// The folder this copy was built from (normally ~/money-owed). Updates are built there too.
const SOURCE_DIR: &str = env!("CARGO_MANIFEST_DIR");
/// The commit this copy was built from. install.sh sets it; a plain `cargo build` does not.
const BUILT_COMMIT: Option<&str> = option_env!("MONEY_OWED_COMMIT");
const BRANCH: &str = "main";

pub enum Status {
    Idle,
    Checking,
    UpToDate,
    /// An update is ready. Holds one line per change, newest first.
    Available(Vec<String>),
    Installing,
    /// Installed; the new version starts when the app is reopened.
    Installed,
    Failed(String),
}

pub struct Updater {
    pub status: Status,
    log: PathBuf,
    running: Option<Receiver<Status>>,
}

impl Updater {
    pub fn new(log: PathBuf) -> Self {
        Updater { status: Status::Idle, log, running: None }
    }

    pub fn check(&mut self) {
        self.status = Status::Checking;
        self.start(|_| check(Path::new(SOURCE_DIR), BUILT_COMMIT));
    }

    pub fn install(&mut self) {
        self.status = Status::Installing;
        self.start(|log| install(Path::new(SOURCE_DIR), log).map(|()| Status::Installed));
    }

    fn start(&mut self, job: impl FnOnce(&Path) -> Result<Status, String> + Send + 'static) {
        let (tx, rx) = channel();
        let log = self.log.clone();
        self.running = Some(rx);
        std::thread::spawn(move || {
            tx.send(job(&log).unwrap_or_else(Status::Failed)).ok();
        });
    }

    /// Picks up the result of the background work. Returns true while it is still going.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = &self.running else { return false };
        match rx.try_recv() {
            Ok(status) => self.status = status,
            Err(TryRecvError::Empty) => return true,
            Err(TryRecvError::Disconnected) => {
                self.status = Status::Failed("The update stopped unexpectedly. Please try again.".into());
            }
        }
        self.running = None;
        false
    }

    /// The newest line of install output, to show that something is happening.
    pub fn progress(&self) -> String {
        last_lines(&self.log, 1)
    }
}

/// For example "0.2.0 (1a2b3c4)".
pub fn version() -> String {
    match BUILT_COMMIT.and_then(|c| c.get(..7)) {
        Some(commit) => format!("{} ({commit})", env!("CARGO_PKG_VERSION")),
        None => env!("CARGO_PKG_VERSION").to_string(),
    }
}

/// Starts the newly installed copy. The caller then closes this one.
pub fn start_new_version() -> Result<(), String> {
    let home = std::env::var_os("HOME").ok_or("Close Money Owed and open it again from your menu.")?;
    Command::new(Path::new(&home).join(".local/bin/money-owed"))
        .stdin(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Could not restart ({e}). Close Money Owed and open it again from your menu."))
}

/// `installed` is the commit the running app was built from. It is compared instead of the folder's
/// own commit, so an update that was downloaded but failed to build is still offered again.
fn check(src: &Path, installed: Option<&str>) -> Result<Status, String> {
    fetch(src)?;
    let newest = git(src, &["rev-parse", "FETCH_HEAD"])?;
    let installed = installed.unwrap_or("HEAD");
    if git(src, &["merge-base", "--is-ancestor", &newest, installed]).is_ok() {
        return Ok(Status::UpToDate);
    }
    let changes = git(src, &["log", "--no-merges", "--format=%s", &format!("{installed}..{newest}")])
        .unwrap_or_default();
    Ok(Status::Available(changes.lines().map(str::to_string).collect()))
}

fn install(src: &Path, log: &Path) -> Result<(), String> {
    // Output goes to a file, not a pipe, so the build can finish even if the app is closed.
    if let Some(dir) = log.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
    }
    let out = File::create(log).map_err(|e| format!("Could not write {}: {e}", log.display()))?;
    let err = out.try_clone().map_err(|e| e.to_string())?;

    fetch(src)?;
    // Only moves forward. git refuses, and changes nothing, if the folder has edits in the way.
    git(src, &["merge", "--ff-only", "FETCH_HEAD"]).map_err(|e| {
        format!("The files in {} were changed, so the update can't be applied.\n{e}", src.display())
    })?;

    let status = Command::new("bash")
        .arg("install.sh")
        .current_dir(src)
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .status()
        .map_err(|e| format!("Could not run install.sh: {e}"))?;
    if status.success() {
        return Ok(());
    }
    Err(format!(
        "The new version did not build. You can keep using this one.\n{}\nFull details: {}",
        last_lines(log, 5),
        log.display()
    ))
}

fn fetch(src: &Path) -> Result<(), String> {
    if !src.join(".git").exists() {
        return Err(format!(
            "The Money Owed folder is missing from {}. Install the app again using the steps in the README.",
            src.display()
        ));
    }
    git(src, &["fetch", "origin", BRANCH]).map(|_| ()).map_err(|e| {
        if e.contains("Could not resolve host") || e.contains("Failed to connect") {
            "Could not reach GitHub. Check your internet connection and try again.".into()
        } else if e.contains("could not read Username") || e.contains("Authentication failed") {
            format!(
                "GitHub asked for a sign-in. Open a terminal, run this once, then try again:\ncd {} && git pull",
                src.display()
            )
        } else {
            format!("Could not get the update from GitHub.\n{e}")
        }
    })
}

fn git(src: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        // Give up on a stalled connection instead of waiting forever.
        .args(["-c", "http.lowSpeedLimit=1", "-c", "http.lowSpeedTime=30"])
        .args(args)
        .current_dir(src)
        // There is no terminal to type a password into, so fail instead of waiting for one.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Could not run git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn last_lines(path: &Path, count: usize) -> String {
    let text = fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(dir: &Path, args: &[&str]) -> String {
        let id = ["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"];
        git(dir, &[&id[..], args].concat()).unwrap()
    }

    fn publish(origin: &Path, install_sh: &str, message: &str) {
        fs::write(origin.join("install.sh"), install_sh).unwrap();
        run(origin, &["add", "."]);
        run(origin, &["commit", "-m", message]);
    }

    /// A pretend GitHub repository and a clone of it, like ~/money-owed.
    fn setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("money-owed-update-{name}-{}", std::process::id()));
        fs::remove_dir_all(&root).ok();
        let origin = root.join("origin");
        fs::create_dir_all(&origin).unwrap();
        run(&origin, &["init", "-b", "main"]);
        publish(&origin, "echo one", "First");
        run(&root, &["clone", "origin", "copy"]);
        let copy = root.join("copy");
        (root, origin, copy)
    }

    #[test]
    fn finds_and_installs_an_update() {
        let (root, origin, copy) = setup("ok");
        let log = root.join("data/update.log");
        let built = run(&copy, &["rev-parse", "HEAD"]);
        assert!(matches!(check(&copy, Some(&built)), Ok(Status::UpToDate)));

        publish(&origin, "echo installing; touch installed", "Add interest");
        let Ok(Status::Available(changes)) = check(&copy, Some(&built)) else { panic!("no update found") };
        assert_eq!(changes, ["Add interest"]);
        install(&copy, &log).unwrap();
        assert!(copy.join("installed").exists());
        assert_eq!(last_lines(&log, 1), "installing");
        assert!(matches!(check(&copy, None), Ok(Status::UpToDate)));
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn failed_build_is_reported_and_offered_again() {
        let (root, origin, copy) = setup("fail");
        let built = run(&copy, &["rev-parse", "HEAD"]);
        publish(&origin, "echo broken build; exit 1", "Bad");
        let error = install(&copy, &root.join("update.log")).unwrap_err();
        assert!(error.contains("broken build"), "{error}");
        assert!(matches!(check(&copy, Some(&built)), Ok(Status::Available(_))));
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn keeps_local_edits() {
        let (root, origin, copy) = setup("edits");
        publish(&origin, "echo two", "Second");
        fs::write(copy.join("install.sh"), "my edit").unwrap();
        assert!(install(&copy, &root.join("update.log")).is_err());
        assert_eq!(fs::read_to_string(copy.join("install.sh")).unwrap(), "my edit");
        fs::remove_dir_all(root).ok();
    }

    #[test]
    fn missing_folder_is_explained() {
        let error = check(Path::new("/nonexistent/money-owed"), None).err().unwrap();
        assert!(error.contains("missing"), "{error}");
    }
}
