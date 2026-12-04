//! install.sh on the machines of tests/install_test.sh (NSH-128 to NSH-130):
//! run by sh, and by dash as Debian runs it when dash is here; shellcheck
//! too when it is installed.

use std::path::Path;
use std::process::Command;

fn found(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
}

fn run(shell: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = Command::new("sh").arg(dir.join("tests/install_test.sh")).env("TEST_SH", shell).current_dir(dir).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{shell}: {text}");
}

#[test]
fn install_sh_checks_the_system_then_installs_on_each_machine() {
    run("sh");
    if found("dash") {
        run("dash");
    }
}

#[test]
fn install_sh_is_posix_sh() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scripts = [dir.join("install.sh"), dir.join("tests/install_test.sh")];
    for script in &scripts {
        let out = Command::new("sh").arg("-n").arg(script).output().unwrap();
        assert!(out.status.success(), "{}: {out:?}", script.display());
    }
    if found("shellcheck") {
        // The harness's functions run from its cases, which shellcheck's notes miss.
        for (script, level) in scripts.iter().zip(["style", "warning"]) {
            let out = Command::new("shellcheck").args(["-s", "sh", "-S", level]).arg(script).output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
        }
    } else {
        eprintln!("no shellcheck; skipped");
    }
}
