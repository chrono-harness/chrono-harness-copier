//! Run the registered template checks inside their owned staging directory.
use crate::policy;
use std::{
    env,
    ffi::{OsStr, OsString},
    fs::{self, File},
    io::{self, Write},
    os::unix::process::{CommandExt, ExitStatusExt},
    path::{Path, PathBuf},
    process::{Command, ExitCode, ExitStatus, Stdio},
};

pub(crate) type Result<T> = std::result::Result<T, Failure>;
pub(crate) enum Failure {
    Child(u8),
    Native(Box<dyn std::error::Error>),
}
impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Native(error.into())
    }
}
impl From<serde_json::Error> for Failure {
    fn from(error: serde_json::Error) -> Self {
        Self::Native(error.into())
    }
}

pub(crate) fn succeed(status: ExitStatus) -> Result<()> {
    let code = status
        .code()
        .unwrap_or_else(|| 128 + status.signal().unwrap_or(0)) as u8;
    policy::continue_after(code).map_err(Failure::Child)
}
pub(crate) fn run(c: &mut Command) -> Result<()> {
    succeed(c.status()?)
}
pub(crate) fn require(condition: bool) -> Result<()> {
    if condition {
        Ok(())
    } else {
        Err(Failure::Child(1))
    }
}
pub(crate) fn say(message: &str) -> Result<()> {
    eprintln!("{message}");
    Err(Failure::Child(1))
}
pub(crate) fn copier(root: &Path) -> Command {
    let mut cmd = Command::new("uv");
    cmd.args([
        "run",
        "--no-project",
        "--python",
        ">=3.11",
        "--with-requirements",
    ])
    .arg(root.join("tests/requirements.txt"))
    .args(["--", "copier"]);
    cmd
}

pub(crate) fn rejected(
    cmd: &mut Command,
    log: &Path,
    unexpected: &str,
    needle: &str,
) -> Result<()> {
    let dest = File::create(log)?;
    let status = cmd.stdout(dest.try_clone()?).stderr(dest).status()?;
    if status.success() {
        return say(unexpected);
    }
    let content = fs::read(log)?;
    if !content
        .windows(needle.len())
        .any(|s| s == needle.as_bytes())
    {
        io::stderr().write_all(&content)?;
        return Err(Failure::Child(1));
    }
    Ok(())
}

pub(crate) fn compare_renders(left: &Path, right: &Path, stage: &Path) -> Result<()> {
    run(Command::new("diff")
        .args(["-r", "-x", "template-answers.yml"])
        .arg(left)
        .arg(right))?;
    let compare = tempfile::Builder::new()
        .prefix("compare-")
        .tempdir_in(stage)?;
    let strip = |root: &Path, name: &str| -> Result<PathBuf> {
        let result = compare.path().join(name);
        let file = root.join(".chrono-harness/template-answers.yml");
        run(Command::new("sed")
            .arg("/^_commit: /d")
            .arg(file)
            .stdout(File::create(&result)?))?;
        Ok(result)
    };
    run(Command::new("diff")
        .arg("-u")
        .arg(strip(left, "left")?)
        .arg(strip(right, "right")?))
}

pub(crate) fn file_sha(file: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    Ok(Sha256::digest(fs::read(file)?)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
pub(crate) fn roadmap_sha(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut digest = Sha256::new();
    for line in fs::read_to_string(path)?.split_inclusive('\n') {
        let text = line.strip_suffix('\n').unwrap_or(line);
        if let Some(pin) =
            text.strip_prefix("        uses: chrono-harness/chrono-harness-host-release@")
        {
            if pin.len() == 40
                && pin
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
            {
                digest.update(b"        uses: chrono-harness/chrono-harness-host-release@PINNED");
                if line.ends_with('\n') {
                    digest.update(b"\n");
                }
                continue;
            }
        }
        digest.update(line.as_bytes());
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn execute(script: &Path, first: Option<&OsStr>) -> Result<()> {
    let managed = first == Some(OsStr::new("--managed-scratch"));
    let actions = env::var_os("GITHUB_ACTIONS").as_deref() == Some(OsStr::new("true"));
    let checkout = Path::new(".git").is_dir() && !Path::new(".git").is_symlink();
    let physical = ["target", "target/native-checks", "copier-renders"]
        .iter()
        .all(|p| !Path::new(p).is_symlink());
    if policy::acquire_lease(managed, actions, checkout, physical) {
        let err = Command::new("chrono-host-bootstrap")
            .args([
                "native-scratch",
                "run",
                "bash",
                "./tests/check.sh",
                "--managed-scratch",
            ])
            .exec();
        if err.kind() == io::ErrorKind::NotFound {
            eprintln!(
                "{}: line 5: exec: chrono-host-bootstrap: not found",
                script.display()
            );
            return Err(Failure::Child(127));
        }
        return Err(err.into());
    }
    let root = env::current_dir()?;
    if managed {
        let Some(stage) = env::var_os("CHRONO_NATIVE_SCRATCH").filter(|s| !s.is_empty()) else {
            eprintln!(
                "{}: line 13: CHRONO_NATIVE_SCRATCH: missing managed render directory",
                script.display()
            );
            return Err(Failure::Child(1));
        };
        return crate::cases::check(&root, Path::new(&stage));
    }
    let variable = |name: &str| env::var_os(name).filter(|n| !n.is_empty());
    let mut parent = variable("TMPDIR").unwrap_or_else(|| OsString::from("/tmp"));
    if let Some(location) = variable("RUNNER_TEMP").filter(|_| actions) {
        parent = location;
    } else if Path::new(".git").is_file() && !Path::new("copier-renders").is_symlink() {
        let dir = Command::new("git")
            .args(["rev-parse", "--absolute-git-dir"])
            .stderr(Stdio::null())
            .output();
        if let Ok(dir) = dir {
            use std::os::unix::ffi::OsStrExt;
            let dir_path = Path::new(OsStr::from_bytes(
                dir.stdout.strip_suffix(b"\n").unwrap_or(&dir.stdout),
            ));
            if dir.status.success() && dir_path.join("commondir").is_file() {
                parent = root.join("copier-renders").into_os_string();
                fs::create_dir_all(&parent)?;
            }
        }
    }
    let stage = tempfile::Builder::new()
        .prefix("copier-check.")
        .rand_bytes(8)
        .tempdir_in(fs::canonicalize(parent)?)?;
    if first == Some(OsStr::new("--release-diagnostics")) {
        return crate::cases::release_hosts(&root, stage.path()).map(|_| ());
    }
    crate::cases::check(&root, stage.path())
}
pub fn check(script: &Path, first: Option<&OsStr>) -> ExitCode {
    match execute(script, first) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Child(code)) => ExitCode::from(code),
        Err(Failure::Native(error)) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
