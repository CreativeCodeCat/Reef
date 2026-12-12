use super::sys;
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::{
    fs,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn reef() -> &'static str {
    env!("CARGO_BIN_EXE_reef")
}

pub struct TempDir {
    pub path: PathBuf,
}

impl TempDir {
    pub fn new(prefix: &str) -> Self {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time")
            .as_nanos();
        let path = std::env::temp_dir().join(format!("{prefix}-{unique}"));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub fn run_reef_with_stdin(script: &str, stdin: &[u8]) -> std::process::Output {
    let mut child = Command::new(reef())
        .args(["-c", script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn reef");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(stdin)
        .expect("write stdin");
    child.wait_with_output().expect("wait for reef")
}

pub fn run_reef_with_nonblocking_stdin(stdin: &[u8]) -> std::process::Output {
    let mut command = Command::new(reef());
    unsafe {
        command.pre_exec(|| sys::set_nonblocking(0, true));
    }
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn reef with nonblocking stdin");
    let mut child_stdin = child.stdin.take().expect("stdin");
    std::thread::sleep(std::time::Duration::from_millis(100));
    child_stdin.write_all(stdin).expect("write delayed stdin");
    drop(child_stdin);
    child.wait_with_output().expect("wait for reef")
}

pub fn run_interactive(input: &[u8]) -> std::process::Output {
    // Point `HOME` at a fresh empty directory and drop `ENV` so the
    // spawned `reef -i` does NOT source the developer's personal
    // `~/.profile` / `~/.shrc`. On FreeBSD the default `~/.profile`
    // calls `fortune freebsd-tips` which prints a random tip on
    // every interactive login; that random text bleeds into stdout
    // and breaks word-counting assertions in tests that examine
    // command output (e.g. `fc_reexec_mode` counts occurrences of
    // "first"). Tests that specifically exercise startup-file
    // sourcing (`interactive_shell_sources_home_profile`, ...) set
    // `HOME` and `ENV` themselves and use `Command::new(reef())`
    // directly rather than this helper, so they are unaffected.
    let home = TempDir::new("reef-itest-home");
    let mut child = Command::new(reef())
        .arg("-i")
        .env("HOME", home.path())
        .env_remove("ENV")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    child.stdin.as_mut().unwrap().write_all(input).unwrap();
    child.wait_with_output().expect("wait")
}
