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
    let scripts = [dir.join("install.sh"), dir.join("tests/install_test.sh"), dir.join("uninstall.sh")];
    for script in &scripts {
        let out = Command::new("sh").arg("-n").arg(script).output().unwrap();
        assert!(out.status.success(), "{}: {out:?}", script.display());
    }
    if found("shellcheck") {
        // The harness's functions run from its cases, which shellcheck's notes miss.
        for (script, level) in scripts.iter().zip(["style", "warning", "style"]) {
            let out = Command::new("shellcheck").args(["-s", "sh", "-S", level]).arg(script).output().unwrap();
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stdout));
        }
    } else {
        eprintln!("no shellcheck; skipped");
    }
}

/// NSH-135: `uninstall.sh --all --yes` takes a home back to before the install:
/// what the installer put in ~/.local/bin and the settings, moved aside.
#[test]
fn uninstall_sh_all_takes_the_home_back() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let home = std::env::temp_dir().join(format!("neosh-uninstall-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let bin = home.join(".local/bin");
    let node = home.join(".local/share/neosh-node/bin");
    let navi = home.join(".local/share/navi/.git");
    // A single-file navi too (NSH-140); only one is there for real.
    let navi_file = home.join(".local/share/navi-bin");
    let mine = home.join(".local/share/other");
    for d in [&bin, &node, &navi, &navi_file, &mine, &home.join(".neosh/plugins"), &home.join(".config/neosh/starship"), &home.join(".navi")] {
        std::fs::create_dir_all(d).unwrap();
    }
    let write = |p: &Path, s: &str| std::fs::write(p, s).unwrap();
    write(&bin.join("neosh"), "neosh is a bash-compatible shell with navi inside");
    write(&bin.join("navi"), "# installed by navi's install.sh");
    write(&navi.join("navi-install"), "");
    write(&navi_file.join(".navi-install"), "");
    write(&navi_file.join("navi"), "navi");
    for p in ["starship", "fzf", "carapace", "zoxide"] {
        write(&bin.join(p), p);
    }
    for p in ["node", "npm", "npx"] {
        write(&node.join(p), p);
        std::os::unix::fs::symlink(node.join(p), bin.join(p)).unwrap();
    }
    write(&home.join(".neoshrc"), "");
    write(&home.join(".navi/config.json"), "{}");
    let out = Command::new("sh")
        .arg(dir.join("uninstall.sh"))
        .args(["--all", "--yes"])
        .env("HOME", &home)
        .env("USER", "nobody-neosh-test")
        .env_remove("NEOSH_BIN_DIR")
        .env_remove("NEOSH_SRC")
        .env_remove("NAVI_SRC")
        .env_remove("NAVI_BINARY_DIR")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{text}");
    let left: Vec<String> = std::fs::read_dir(&bin).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, ["zoxide"], "{text}");
    for gone in [".local/share/neosh-node", ".local/share/navi", ".local/share/navi-bin", ".neoshrc", ".neosh", ".config/neosh", ".navi"] {
        assert!(!home.join(gone).exists(), "{gone} is still there\n{text}");
    }
    assert!(mine.exists());
    let kept = std::fs::read_dir(&home).unwrap().map(|e| e.unwrap().path()).find(|p| p.to_string_lossy().contains("neosh-uninstalled-")).expect(&text);
    assert!(kept.join(".navi/config.json").exists() && kept.join("neosh/starship").exists() && kept.join(".neoshrc").exists(), "{text}");
    std::fs::remove_dir_all(&home).unwrap();
}
