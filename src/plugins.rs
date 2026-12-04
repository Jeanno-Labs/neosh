//! Plugins (NSH-66 to NSH-68): `plugins=(…)` in `~/.neoshrc` names what to
//! load — a plugin known by name, a file or folder, or a git repo cloned once.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use brush_core::builtins::{BoxFuture, ContentOptions, ContentType, Registration};
use brush_core::commands::{CommandArg, ExecutionContext};
use brush_core::ExecutionResult;
use crate::errors::Extensions as SE;

/// NSH-69: a plugin known by a short name: the project it is, whether it
/// is a program (NSH-113) rather than a repo cloned (NSH-67), and what it
/// does (as setup offers it, NSH-78).
pub struct Known {
    pub name: &'static str,
    pub project: &'static str,
    pub program: bool,
    pub what: &'static str,
}

pub const KNOWN: &[Known] = &[
    Known { name: "z", project: "rupa/z", program: false, what: "jump to folders you use often, as z proj" },
    Known { name: "fzf", project: "junegunn/fzf", program: true, what: "fuzzy finder: ^R searches history, ^T pastes a path, Alt-C goes to a folder" },
];

/// NSH-113: fzf's own bash setup (`fzf --bash`, its keys), after the
/// defaults the owner's zsh has, each where rg is there and it is unset.
const FZF: &str = r#"if command -v rg >/dev/null 2>&1; then
  [[ -n ${FZF_DEFAULT_COMMAND+x} ]] || export FZF_DEFAULT_COMMAND='rg --files'
  [[ -n ${FZF_DEFAULT_OPTS+x} ]] || export FZF_DEFAULT_OPTS='-m --height 50% --border'
fi
eval "$({fzf} --bash)""#;

/// NSH-113: fzf's Alt-C for bash is a readline macro, which neosh's line
/// editor cannot play; it becomes a command that goes to the folder, as
/// zsh's does. Only while the macro is fzf's.
const FZF_ALT_C: &str = r#"if declare -F __fzf_cd__ >/dev/null && [[ $(bind -s 2>/dev/null) == *__fzf_cd__* ]]; then
  __neosh_fzf_cd() { local to; to=$(__fzf_cd__) && eval "$to"; }
  bind -r '\ec'
  bind -m emacs-standard -x '"\ec": __neosh_fzf_cd'
  bind -m vi-command -x '"\ec": __neosh_fzf_cd'
  bind -m vi-insert -x '"\ec": __neosh_fzf_cd'
fi"#;

/// What each loaded plugin was, and where it came from, for `plugin list`.
static LOADED: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

#[derive(Debug, PartialEq)]
pub enum Source {
    Path(PathBuf),
    /// A repo: where to clone it from, and its `owner/repo` name.
    Repo { url: String, name: String },
    /// NSH-113: a program, installed with Homebrew, whose shell setup is loaded.
    Program(&'static str),
}

/// NSH-66: what an entry names; `None` when it is none of these.
pub fn source_of(entry: &str, home: Option<&Path>) -> Option<Source> {
    if let Some(known) = KNOWN.iter().find(|k| k.name == entry) {
        return if known.program { Some(Source::Program(known.name)) } else { source_of(known.project, home) };
    }
    if let Some(rest) = entry.strip_prefix("~/") {
        return home.map(|h| Source::Path(h.join(rest)));
    }
    if entry.starts_with('/') || entry.starts_with("./") || entry.starts_with("../") {
        return Some(Source::Path(PathBuf::from(entry)));
    }
    let is_url = ["https://", "http://", "ssh://", "file://", "git@"].iter().any(|p| entry.starts_with(p));
    if is_url {
        let path = entry.trim_end_matches('/').trim_end_matches(".git");
        let parts: Vec<&str> = path.rsplit(['/', ':']).take(2).collect();
        if parts.len() == 2 && parts.iter().all(|p| !p.is_empty()) {
            return Some(Source::Repo { url: entry.to_string(), name: format!("{}/{}", parts[1], parts[0]) });
        }
        return None;
    }
    let mut parts = entry.split('/');
    let (owner, repo) = (parts.next()?, parts.next()?);
    let word = |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) && w != "." && w != "..";
    (parts.next().is_none() && word(owner) && word(repo))
        .then(|| Source::Repo { url: format!("https://github.com/{owner}/{repo}.git"), name: format!("{owner}/{repo}") })
}

/// NSH-66: the file a plugin folder is loaded by.
pub fn file_in(dir: &Path) -> Option<PathBuf> {
    let base = dir.file_name()?.to_string_lossy().into_owned();
    let stem = base.strip_suffix(".git").unwrap_or(&base).to_string();
    [format!("{stem}.plugin.sh"), format!("{stem}.plugin.bash"), "plugin.sh".into(), "init.sh".into(), format!("{stem}.sh")]
        .into_iter()
        .map(|f| dir.join(f))
        .find(|f| f.is_file())
}

/// Where repos are cloned (NSH-67).
fn plugins_dir(home: &Path) -> PathBuf {
    home.join(".neosh").join("plugins")
}

/// The entries `plugins` names: an array, or words.
fn entries(shell: &brush_core::Shell<SE>) -> Vec<String> {
    let mut names = Vec::new();
    match shell.env_var("plugins").map(|v| v.value().clone()) {
        Some(brush_core::ShellValue::IndexedArray(a)) => names.extend(a.values().cloned()),
        Some(brush_core::ShellValue::String(s)) => names.extend(s.split_whitespace().map(String::from)),
        _ => {}
    }
    let mut seen = std::collections::HashSet::new();
    names.retain(|n| !n.is_empty() && seen.insert(n.clone()));
    names
}

fn say(line: &str) {
    eprintln!("neosh: {line}");
}

/// NSH-66 to NSH-68: loads what `plugins` names, once the rc has run; what
/// cannot load is said in a line and the rest still load.
pub async fn load(shell: &mut brush_core::Shell<SE>) {
    shell.register_builtin(
        "plugin",
        Registration { execute_func: execute, content_func: content, disabled: false, special_builtin: false, declaration_builtin: false },
    );
    let home = std::env::var_os("HOME").map(PathBuf::from);
    for entry in entries(shell) {
        let file = match source_of(&entry, home.as_deref()) {
            None => {
                say(&format!("plugin {entry}: no such plugin (known: {}; or a path, or owner/repo)", KNOWN.iter().map(|k| k.name).collect::<Vec<_>>().join(", ")));
                continue;
            }
            Some(Source::Path(path)) if path.is_dir() => match file_in(&path) {
                Some(f) => f,
                None => {
                    say(&format!("plugin {entry}: no plugin file in {} (looked for <name>.plugin.sh, plugin.sh, init.sh)", path.display()));
                    continue;
                }
            },
            Some(Source::Program(name)) => {
                let Some(bin) = program(shell, name) else { continue };
                let script = FZF.replace("{fzf}", &format!("'{}'", bin.display().to_string().replace('\'', r"'\''")));
                let params = shell.default_exec_params();
                match shell.run_string(script, &brush_core::SourceInfo::from(name), &params).await {
                    Ok(_) => LOADED.lock().unwrap_or_else(|e| e.into_inner()).push((entry.clone(), bin.display().to_string())),
                    Err(e) => say(&format!("plugin {entry}: {e}")),
                }
                continue;
            }
            Some(Source::Path(path)) if path.is_file() => path,
            Some(Source::Path(path)) => {
                say(&format!("plugin {entry}: {} is not there", path.display()));
                continue;
            }
            Some(Source::Repo { url, name }) => {
                let Some(home) = home.as_deref() else {
                    say(&format!("plugin {entry}: HOME is not set, so it has nowhere to go"));
                    continue;
                };
                let dir = plugins_dir(home).join(&name);
                // NSH-67: cloned the first time, never fetched again at start.
                if !dir.is_dir() {
                    say(&format!("installing plugin {name} from {url}…"));
                    let _ = std::fs::create_dir_all(dir.parent().unwrap_or(home));
                    let ok = std::process::Command::new("git")
                        .args(["clone", "--quiet", "--depth", "1", &url])
                        .arg(&dir)
                        .stdin(std::process::Stdio::null())
                        .status()
                        .is_ok_and(|s| s.success());
                    if !ok {
                        let _ = std::fs::remove_dir_all(&dir);
                        say(&format!("plugin {entry}: could not clone {url}; starting without it"));
                        continue;
                    }
                }
                match file_in(&dir) {
                    Some(f) => f,
                    None => {
                        say(&format!("plugin {entry}: no plugin file in {} (looked for <name>.plugin.sh, plugin.sh, init.sh)", dir.display()));
                        continue;
                    }
                }
            }
        };
        let params = shell.default_exec_params();
        match shell.source_script(&file, std::iter::empty::<String>(), &params).await {
            Ok(_) => LOADED.lock().unwrap_or_else(|e| e.into_inner()).push((entry.clone(), file.display().to_string())),
            Err(e) => say(&format!("plugin {entry}: {e}")),
        }
    }
}

/// NSH-113, NSH-130: the program a plugin is, installed by neosh's
/// installer when it is not on the shell's `PATH` or is too old; none,
/// said, when it cannot be.
fn program(shell: &brush_core::Shell<SE>, name: &str) -> Option<PathBuf> {
    let found = shell.find_first_executable_in_path(name);
    let bin = crate::setup::bin_dir();
    let beside = || bin.as_ref().map(|b| b.join(name)).filter(|p| p.is_file() && new_enough(name, p));
    if let Some(found) = found.filter(|p| new_enough(name, p)).or_else(beside) {
        return Some(found);
    }
    say(&format!("installing plugin {name}…"));
    match crate::setup::deps(&[name]).then(|| beside().or_else(|| shell.find_first_executable_in_path(name).filter(|p| new_enough(name, p)))).flatten() {
        Some(bin) => Some(bin),
        None => {
            say(&format!("plugin {name}: {name} could not be installed; starting without it"));
            None
        }
    }
}

/// NSH-130: whether the program `name` at `bin` is new enough for its
/// plugin: fzf 0.48 is the first with `--bash`.
pub fn new_enough(name: &str, bin: &Path) -> bool {
    if name != "fzf" {
        return true;
    }
    let out = std::process::Command::new(bin).arg("--version").stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let mut parts = text.split_whitespace().next().unwrap_or("").split('.').map(|n| n.parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) >= (0, 48)
}

/// NSH-113: fzf's Alt-C made to work, however fzf was loaded (by
/// `plugins`, or `eval "$(fzf --bash)"` in the rc).
pub async fn fzf_keys(shell: &mut brush_core::Shell<SE>) {
    if shell.func_mut("__fzf_cd__").is_none() {
        return;
    }
    let params = shell.default_exec_params();
    let _ = shell.run_string(FZF_ALT_C.to_string(), &brush_core::SourceInfo::from("neosh"), &params).await;
}

fn content(_name: &str, kind: ContentType, _options: &ContentOptions) -> Result<String, brush_core::Error> {
    Ok(match kind {
        ContentType::ShortUsage => "plugin [list | update]\n".to_string(),
        ContentType::ShortDescription => "plugin - list the plugins loaded, or update the cloned ones\n".to_string(),
        _ => USAGE.to_string(),
    })
}

const USAGE: &str = "plugin list     the plugins loaded, and where from\n\
plugin update   pull every plugin cloned from git (they count from the next neosh)\n\
\n\
Name plugins in ~/.neoshrc:  plugins=(z ~/my/plugin owner/repo)\n";

fn execute(context: ExecutionContext<'_, SE>, args: Vec<CommandArg>) -> BoxFuture<'_, Result<ExecutionResult, brush_core::Error>> {
    Box::pin(async move {
        let _ = &context;
        let sub = args.get(1).and_then(|a| if let CommandArg::String(s) = a { Some(s.as_str()) } else { None });
        match sub {
            Some("list") => {
                let loaded = LOADED.lock().unwrap_or_else(|e| e.into_inner());
                if loaded.is_empty() {
                    println!("No plugins loaded. Name them in ~/.neoshrc: plugins=(z)");
                }
                let wide = loaded.iter().map(|(n, _)| n.chars().count()).max().unwrap_or(0);
                for (name, from) in loaded.iter() {
                    println!("{name:<wide$}  {from}");
                }
                Ok(ExecutionResult::success())
            }
            Some("update") => Ok(if update() { ExecutionResult::success() } else { ExecutionResult::general_error() }),
            _ => {
                print!("{USAGE}");
                Ok(if sub.is_none() { ExecutionResult::success() } else { ExecutionResult::general_error() })
            }
        }
    })
}

/// NSH-67: pulls every cloned plugin; whether all of them updated.
fn update() -> bool {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return false };
    let mut repos: Vec<PathBuf> = std::fs::read_dir(plugins_dir(&home))
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|owner| std::fs::read_dir(owner.path()).into_iter().flatten().flatten().map(|r| r.path()))
        .filter(|p| p.join(".git").exists())
        .collect();
    repos.sort();
    if repos.is_empty() {
        println!("No plugins cloned from git.");
        return true;
    }
    let mut all = true;
    for repo in repos {
        let name = repo.strip_prefix(plugins_dir(&home)).unwrap_or(&repo).display().to_string();
        let ok = std::process::Command::new("git")
            .args(["-C"])
            .arg(&repo)
            .args(["pull", "--quiet", "--ff-only"])
            .stdin(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        println!("{name}: {}", if ok { "up to date" } else { "could not update" });
        all &= ok;
    }
    if all {
        println!("Updates count from the next neosh.");
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    // NSH-66
    #[test]
    fn an_entry_is_a_built_in_a_path_or_a_repo() {
        let home = Path::new("/h");
        // NSH-69: a known name is its repo.
        assert_eq!(
            source_of("z", Some(home)),
            Some(Source::Repo { url: "https://github.com/rupa/z.git".into(), name: "rupa/z".into() })
        );
        // NSH-113: fzf is a program, not a repo.
        assert_eq!(source_of("fzf", Some(home)), Some(Source::Program("fzf")));
        assert_eq!(source_of("~/x/p", Some(home)), Some(Source::Path("/h/x/p".into())));
        assert_eq!(source_of("/opt/p.sh", Some(home)), Some(Source::Path("/opt/p.sh".into())));
        assert_eq!(source_of("./p", Some(home)), Some(Source::Path("./p".into())));
        assert_eq!(
            source_of("zsh-users/zsh-z", Some(home)),
            Some(Source::Repo { url: "https://github.com/zsh-users/zsh-z.git".into(), name: "zsh-users/zsh-z".into() })
        );
        assert_eq!(
            source_of("https://gitlab.com/me/thing.git", Some(home)),
            Some(Source::Repo { url: "https://gitlab.com/me/thing.git".into(), name: "me/thing".into() })
        );
        assert_eq!(
            source_of("git@github.com:me/thing.git", Some(home)),
            Some(Source::Repo { url: "git@github.com:me/thing.git".into(), name: "me/thing".into() })
        );
        for nothing in ["nosuch", "a/b/c", "a/..", "a b/c"] {
            assert_eq!(source_of(nothing, Some(home)), None, "{nothing}");
        }
    }

    // NSH-66
    #[test]
    fn a_folder_is_loaded_by_its_plugin_file() {
        let base = std::env::temp_dir().join(format!("neosh-plugin-test-{}", std::process::id()));
        let dir = base.join("thing");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(file_in(&dir), None);
        std::fs::write(dir.join("init.sh"), "").unwrap();
        assert_eq!(file_in(&dir), Some(dir.join("init.sh")));
        std::fs::write(dir.join("thing.plugin.sh"), "").unwrap();
        assert_eq!(file_in(&dir), Some(dir.join("thing.plugin.sh")));
        let _ = std::fs::remove_dir_all(&base);
    }
}
