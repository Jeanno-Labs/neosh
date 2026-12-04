//! Tab completion as zsh has it out of the box (NSH-95 to NSH-99):
//! bash-completion's definitions loaded at start, carapace's candidates
//! with what each is, and zsh's matchers when nothing starts with the word.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::Duration;

use brush_interactive::Candidate;
use crate::errors::Extensions as SE;

type Shell = brush_core::Shell<SE>;

/// NSH-99: how long Tab waits for carapace before going on without it.
pub const CARAPACE_WAIT: Duration = Duration::from_millis(500);

/// NSH-95: where bash-completion v2 is, by Homebrew (Apple silicon, Intel,
/// Linux) or the system, first found first.
const BASH_COMPLETION: &[&str] = &[
    "/opt/homebrew/share/bash-completion/bash_completion",
    "/usr/local/share/bash-completion/bash_completion",
    "/home/linuxbrew/.linuxbrew/share/bash-completion/bash_completion",
    "/usr/share/bash-completion/bash_completion",
];

/// NSH-95: git's own completion as Apple's git has it, which nothing loads.
const APPLE_GIT: &[&str] = &[
    "/Library/Developer/CommandLineTools/usr/share/git-core/git-completion.bash",
    "/Applications/Xcode.app/Contents/Developer/usr/share/git-core/git-completion.bash",
];

/// NSH-99: what `NEOSH_COMPLETION` asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// bash-completion and carapace (the default).
    All,
    /// bash-completion only.
    Bash,
    /// Neither.
    Off,
}

pub fn mode(value: Option<&str>) -> Mode {
    match value.map(str::trim) {
        Some("off") => Mode::Off,
        Some("bash") => Mode::Bash,
        _ => Mode::All,
    }
}

/// NSH-95: bash-completion's script, when there is one.
pub fn bash_completion(homebrew: Option<&str>) -> Option<PathBuf> {
    let own = homebrew.map(|p| PathBuf::from(p).join("share/bash-completion/bash_completion"));
    own.into_iter().chain(BASH_COMPLETION.iter().map(PathBuf::from)).find(|p| p.is_file())
}

/// NSH-95: what bash-completion is loaded with: its script, the folders of
/// completions programs install (Homebrew's `etc/bash_completion.d`), each
/// of their files and whether it is named for a command on `PATH`, and
/// Apple's git completion, which nothing else loads.
#[derive(Debug, Default)]
pub struct Plan {
    pub script: PathBuf,
    pub compat: Vec<PathBuf>,
    pub files: Vec<(PathBuf, bool)>,
    pub apple_git: Option<PathBuf>,
}

/// NSH-95: the plan for bash-completion at `script`, with `PATH`'s folders.
pub fn plan(script: &Path, path: &[PathBuf], compat_set: bool) -> Plan {
    let mut plan = Plan { script: script.to_path_buf(), ..Plan::default() };
    // bash-completion loads `BASH_COMPLETION_COMPAT_DIR` itself, set.
    if !compat_set {
        let prefix = script.parent().and_then(Path::parent).and_then(Path::parent);
        let dirs = prefix.map(|p| p.join("etc/bash_completion.d")).into_iter().chain([PathBuf::from("/etc/bash_completion.d")]);
        for dir in dirs {
            if dir.is_dir() && !plan.compat.contains(&dir) {
                let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect();
                files.sort();
                for file in files {
                    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let command = path.iter().any(|d| d.join(&name).is_file());
                    plan.files.push((file, command));
                }
                plan.compat.push(dir);
            }
        }
    }
    plan.apple_git = APPLE_GIT.iter().map(PathBuf::from).find(|p| cfg!(target_os = "macos") && p.is_file());
    plan
}

/// NSH-95: what an interactive neosh runs to load bash-completion. It loads
/// what it has for a command at the command's first Tab; the files programs
/// install are loaded the same way when named for a command, so starting
/// stays quick, and at once otherwise (`google-cloud-sdk`, `git-prompt.sh`).
pub fn startup(plan: &Plan) -> String {
    let q = |p: &Path| quote(&p.display().to_string());
    let mut text = String::new();
    if !plan.compat.is_empty() {
        // bash-completion would load them all now; neosh does, as above.
        text.push_str("BASH_COMPLETION_COMPAT_DIR=/nonexistent/neosh\n");
    }
    text.push_str(&format!(". {} 2>/dev/null\n", q(&plan.script)));
    if !plan.compat.is_empty() {
        text.push_str("unset BASH_COMPLETION_COMPAT_DIR\n");
        for (file, _) in plan.files.iter().filter(|(_, command)| !command) {
            text.push_str(&format!(". {} 2>/dev/null\n", q(file)));
        }
        let dirs: Vec<String> = plan.compat.iter().map(|d| q(d)).collect();
        text.push_str(&format!(
            "_neosh_compat=({})\n_neosh_comp_load() {{\n  local cmd=${{1##*/}} dir\n  for dir in \"${{_neosh_compat[@]}}\"; do\n    [[ -f $dir/$cmd ]] && . \"$dir/$cmd\" 2>/dev/null && complete -p -- \"$cmd\" &>/dev/null && return 124\n  done\n  _comp_complete_load \"$@\"\n}}\ncomplete -D -F _neosh_comp_load\n",
            dirs.join(" ")
        ));
    }
    if let Some(git) = &plan.apple_git {
        text.push_str(&format!(
            "if ! complete -p git &>/dev/null; then\n  _neosh_git_load() {{ . {} 2>/dev/null && return 124; }}\n  complete -F _neosh_git_load git gitk\nfi\n",
            q(git)
        ));
    }
    text
}

/// NSH-95: loads bash-completion into an interactive shell, after the rc
/// and plugins, unless `NEOSH_COMPLETION=off` or the rc loaded it; what the
/// rc set with `complete` is kept.
pub async fn load(shell: &mut Shell) {
    if mode(shell.env_str("NEOSH_COMPLETION").as_deref()) == Mode::Off || shell.env_var("BASH_COMPLETION_VERSINFO").is_some() {
        return;
    }
    let Some(script) = bash_completion(std::env::var("HOMEBREW_PREFIX").ok().as_deref()) else {
        return;
    };
    let path: Vec<PathBuf> = std::env::split_paths(shell.env_str("PATH").as_deref().unwrap_or("")).collect();
    let plan = plan(&script, &path, shell.env_var("BASH_COMPLETION_COMPAT_DIR").is_some());
    let kept = shell.completion_config().clone();
    let params = shell.default_exec_params();
    let _ = shell.run_string(startup(&plan), &brush_core::SourceInfo::from("neosh"), &params).await;
    let config = shell.completion_config_mut();
    for (name, spec) in kept.iter() {
        config.set(name, spec.clone());
    }
    if kept.default.is_some() {
        config.default = kept.default.clone();
    }
}

/// The aids neosh gives brush's Tab (NSH-96 to NSH-98).
pub fn aids() -> brush_interactive::Aids {
    brush_interactive::Aids { described, matching: rank, command_word }
}

fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// The command being typed at the cursor, as far as Tab needs it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Words {
    /// The command's words before the cursor's, unquoted, assignments left out.
    pub before: Vec<String>,
    /// The word at the cursor up to it, unquoted, and where it starts.
    pub current: String,
    pub start: usize,
    /// Whether it holds a quote, or follows a redirection.
    pub quoted: bool,
    pub redirected: bool,
}

/// The words of the command the cursor is in (NSH-96).
pub fn words(line: &str, pos: usize) -> Words {
    let before = line.get(..pos).unwrap_or(line);
    let mut w = Words::default();
    let (mut word, mut started, mut start) = (String::new(), false, 0);
    let (mut single, mut double, mut escaped, mut quoted, mut redirect) = (false, false, false, false, false);
    let finish = |w: &mut Words, word: &mut String, started: &mut bool, quoted: &mut bool, redirect: &mut bool| {
        if *started {
            let assignment = w.before.is_empty() && is_assignment(word);
            if !*redirect && !assignment {
                w.before.push(std::mem::take(word));
            }
            *redirect = false;
        }
        word.clear();
        *started = false;
        *quoted = false;
    };
    for (i, c) in before.char_indices() {
        if !started && !(c.is_whitespace() && !single && !double && !escaped) {
            start = i;
        }
        if escaped {
            escaped = false;
            word.push(c);
            started = true;
        } else if single {
            if c == '\'' { single = false } else { word.push(c) }
        } else if double {
            match c {
                '"' => double = false,
                '\\' => escaped = true,
                _ => word.push(c),
            }
        } else {
            match c {
                '\\' => {
                    escaped = true;
                    started = true;
                }
                '\'' | '"' => {
                    if c == '\'' { single = true } else { double = true }
                    quoted = true;
                    started = true;
                }
                c if c.is_whitespace() => finish(&mut w, &mut word, &mut started, &mut quoted, &mut redirect),
                '|' | '&' | ';' | '(' | ')' | '`' | '{' | '}' => {
                    finish(&mut w, &mut word, &mut started, &mut quoted, &mut redirect);
                    w.before.clear();
                    redirect = false;
                }
                '<' | '>' => {
                    // `2>` redirects; the 2 is no word.
                    if word.chars().all(|d| d.is_ascii_digit()) {
                        word.clear();
                        started = false;
                    }
                    finish(&mut w, &mut word, &mut started, &mut quoted, &mut redirect);
                    redirect = true;
                }
                _ => {
                    word.push(c);
                    started = true;
                }
            }
        }
    }
    if !started && !single && !double {
        start = before.len();
    }
    w.current = word;
    w.start = start;
    w.quoted = quoted || single || double;
    w.redirected = redirect;
    w
}

fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        name.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// Whether the word starting at `at` is where a command goes (NSH-98).
pub fn command_word(line: &str, at: usize) -> bool {
    let w = words(line, at);
    w.before.is_empty() && !w.redirected
}

/// NSH-98: zsh's usual `matcher-list`: the candidates starting with the
/// typed word, in any case when it is in lower case; when none, those holding
/// it; when none, those holding its letters in order. Within a folder
/// (`src/ma`), the part after the last `/` is what is matched. Best first,
/// each with the characters matched.
pub fn rank(typed: &str, candidates: &[String]) -> Vec<(usize, Vec<usize>)> {
    let cut = typed.rfind('/').map_or(0, |i| i + 1);
    let (base, tail) = typed.split_at(cut);
    let fold = !tail.chars().any(char::is_uppercase);
    let tail: Vec<char> = tail.chars().collect();
    let skip = base.chars().count();
    let names: Vec<Option<Vec<char>>> = candidates
        .iter()
        .map(|c| {
            let rest = c.strip_prefix(base)?;
            let rest = rest.strip_suffix(' ').unwrap_or(rest);
            let rest = rest.strip_suffix('/').unwrap_or(rest);
            Some(rest.chars().collect())
        })
        .collect();
    let same = |t: char, c: char| t == c || (fold && c.to_lowercase().eq(t.to_lowercase()));
    let shift = |found: Vec<usize>| found.into_iter().map(|i| i + skip).collect::<Vec<_>>();
    // Starting with it.
    let found: Vec<(usize, Vec<usize>)> = names
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let n = n.as_ref()?;
            (n.len() >= tail.len() && tail.iter().zip(n).all(|(t, c)| same(*t, *c))).then(|| (i, shift((0..tail.len()).collect())))
        })
        .collect();
    if !found.is_empty() || tail.is_empty() {
        return found;
    }
    // Holding it.
    let found: Vec<(usize, Vec<usize>)> = names
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let n = n.as_ref()?;
            let at = (0..n.len().saturating_sub(tail.len()) + 1).find(|&s| n.len() >= s + tail.len() && tail.iter().zip(&n[s..]).all(|(t, c)| same(*t, *c)))?;
            Some((i, shift((at..at + tail.len()).collect())))
        })
        .collect();
    if !found.is_empty() {
        return found;
    }
    // Its letters in order, the tightest first.
    let mut found: Vec<((usize, usize), usize, Vec<usize>)> = names
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let n = n.as_ref()?;
            let mut at = Vec::with_capacity(tail.len());
            let mut from = 0;
            for t in &tail {
                let k = (from..n.len()).find(|&k| same(*t, n[k]))?;
                at.push(k);
                from = k + 1;
            }
            let (first, last) = (at.first().copied().unwrap_or(0), at.last().copied().unwrap_or(0));
            Some(((last - first, first), i, shift(at)))
        })
        .collect();
    found.sort_by_key(|(tight, i, _)| (*tight, *i));
    found.into_iter().map(|(_, i, at)| (i, at)).collect()
}

/// NSH-96: carapace's candidates, with what each is, for a command it
/// knows; none for the command word, a redirection, a quoted word, or with
/// `NEOSH_COMPLETION` `off` or `bash`.
fn described(line: &str, pos: usize, shell: &mut dyn std::any::Any) -> Option<(usize, Vec<Candidate>)> {
    let shell = shell.downcast_mut::<Shell>()?;
    let w = words(line, pos);
    // NSH-124: `cd -<Tab>` offers the directory stack, as zsh does.
    if w.before.len() == 1 && w.before[0] == "cd" && !w.quoted && (w.current == "-" || crate::cd::stack_index(&w.current).is_some()) {
        let dirs: Vec<String> = shell.directory_stack().iter().rev().map(|d| shell.tilde_shorten(d.to_string_lossy().into_owned())).collect();
        let found = stack_candidates(&w.current, &dirs);
        return (!found.is_empty()).then_some((w.start, found));
    }
    if mode(shell.env_str("NEOSH_COMPLETION").as_deref()) != Mode::All {
        return None;
    }
    if w.before.is_empty() || w.quoted || w.redirected {
        return None;
    }
    let command = w.before[0].rsplit('/').next().unwrap_or_default().to_string();
    let bin = shell.find_first_executable_in_path("carapace")?;
    if !knows(&bin, &command) {
        return None;
    }
    let env: Vec<(String, String)> = shell
        .env()
        .iter_exported()
        .filter(|(_, v)| v.value().is_set())
        .map(|(k, v)| (k.clone(), v.value().to_cow_str(shell).into_owned()))
        .collect();
    let dir = shell.working_dir().to_path_buf();
    let ask = |word: &str| -> Vec<Value> {
        let mut args: Vec<String> = vec![command.clone(), "export".into(), command.clone()];
        args.extend(w.before[1..].iter().cloned());
        args.push(word.to_string());
        run(&bin, &args, &dir, &env, CARAPACE_WAIT).map(|out| values(&out)).unwrap_or_default()
    };
    // The word's folder, flag or `key=` first, so case and inner matches
    // count; then the word itself, for completers that need it (brew's search).
    let base = query(&w.current);
    let mut tries = vec![base.clone()];
    if base != w.current {
        tries.push(w.current.clone());
    }
    for word in tries {
        let found = ask(&word);
        let chosen = rank(&w.current, &found.iter().map(|v| v.value.clone()).collect::<Vec<_>>());
        if !chosen.is_empty() {
            return Some((w.start, chosen.into_iter().map(|(i, at)| candidate(&found[i], at)).collect()));
        }
    }
    None
}

/// NSH-124: `-1`, `-2`… for the stack's directories (newest first, as
/// `dirs -v` numbers them), each shown as its number with the directory
/// beside it, those starting with what is typed.
pub fn stack_candidates(typed: &str, dirs: &[String]) -> Vec<Candidate> {
    dirs.iter()
        .enumerate()
        .map(|(i, dir)| (format!("-{}", i + 1), dir))
        .filter(|(value, _)| value.starts_with(typed))
        .map(|(value, dir)| Candidate { display: Some(value[1..].to_string()), value, description: Some(dir.clone()), matched: Vec::new(), space: true })
        .collect()
}

/// What carapace is asked to complete for the typed word (NSH-96).
pub fn query(word: &str) -> String {
    if let Some(i) = word.rfind(['/', '=', ':', ',', '@']) {
        return word[..=i].to_string();
    }
    if word.starts_with("--") {
        "--".into()
    } else if word.starts_with('-') {
        "-".into()
    } else {
        String::new()
    }
}

/// One of carapace's values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Value {
    pub value: String,
    pub display: String,
    pub description: String,
    pub space: bool,
}

/// NSH-96: the values in carapace's `export` JSON.
pub fn values(json: &str) -> Vec<Value> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let nospace = v["nospace"].as_str().unwrap_or("").to_string();
    let text = |x: &serde_json::Value, k: &str| x[k].as_str().unwrap_or("").to_string();
    v["values"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| {
                    let value = text(x, "value");
                    let space = !(nospace == "*" || value.chars().last().is_some_and(|c| nospace.contains(c)));
                    Value { display: text(x, "display"), description: text(x, "description"), value, space }
                })
                .filter(|x| !x.value.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// A value as Tab offers it: quoted, its matched characters on what is shown.
fn candidate(v: &Value, matched: Vec<usize>) -> Candidate {
    let shown = if v.display.is_empty() { &v.value } else { &v.display };
    // What is shown is the value's end (a file's name): the matches move with it.
    let offset = if v.value.ends_with(shown.as_str()) { v.value.chars().count() - shown.chars().count() } else { 0 };
    let matched = matched.into_iter().filter_map(|i| i.checked_sub(offset)).collect();
    Candidate {
        value: brush_core::escape::quote_if_needed(&v.value, brush_core::escape::QuoteMode::BackslashEscape).into_owned(),
        display: (shown != &v.value).then(|| shown.clone()),
        description: Some(v.description.clone()).filter(|d| !d.trim().is_empty()),
        matched,
        space: v.space,
    }
}

/// NSH-96: whether carapace has a completer of its own for the command
/// (`carapace --list --names`, asked once).
fn knows(bin: &Path, command: &str) -> bool {
    static NAMES: OnceLock<HashSet<String>> = OnceLock::new();
    NAMES
        .get_or_init(|| {
            let out = run(bin, &["--list".into(), "--names".into()], Path::new("/"), &std::env::vars().collect::<Vec<_>>(), Duration::from_secs(2));
            out.map(|o| o.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()).unwrap_or_default()
        })
        .contains(command)
}

/// NSH-99: runs a program for what it prints, given up after `wait`.
fn run(bin: &Path, args: &[String], dir: &Path, env: &[(String, String)], wait: Duration) -> Option<String> {
    let mut child = Command::new(bin)
        .args(args)
        .current_dir(dir)
        .env_clear()
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut text = String::new();
        let _ = std::io::Read::read_to_string(&mut out, &mut text);
        let _ = tx.send(text);
    });
    match rx.recv_timeout(wait) {
        Ok(text) => {
            let _ = child.wait();
            Some(text)
        }
        Err(_) => {
            let _ = child.kill();
            let _ = child.wait();
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    // NSH-98
    #[test]
    fn matching_is_zsh_s_ladder() {
        let c = s(&["dowry", "Downloads/", "Desktop/", "docs/", "myDocuments/"]);
        // Lower case matches any case; a prefix wins over the rest.
        assert_eq!(rank("dow", &c), vec![(0, vec![0, 1, 2]), (1, vec![0, 1, 2])]);
        // Upper case is as typed.
        assert_eq!(rank("Dow", &c), vec![(1, vec![0, 1, 2])]);
        // Inside the name, when nothing starts with it.
        assert_eq!(rank("ocu", &c), vec![(4, vec![3, 4, 5])]);
        // Letters in order, the tightest first.
        assert_eq!(rank("dl", &c), vec![(1, vec![0, 4])]);
        assert_eq!(rank("dt", &s(&["data-tool", "Desktop/"])), vec![(0, vec![0, 2]), (1, vec![0, 4])]);
        assert!(rank("zz", &c).is_empty());
        // In a folder, the name is matched; the indices count the folder.
        assert_eq!(rank("src/MA", &s(&["src/Main.rs", "src/lib.rs"])), vec![]);
        assert_eq!(rank("src/ma", &s(&["src/Main.rs", "src/lib.rs"])), vec![(0, vec![4, 5])]);
        assert_eq!(rank("src/lb", &s(&["src/Main.rs", "src/lib.rs"])), vec![(1, vec![4, 6])]);
        // The space brush puts after a word does not count.
        assert_eq!(rank("ls", &s(&["ls "])), vec![(0, vec![0, 1])]);
        // An empty word takes all.
        assert_eq!(rank("", &s(&["a", "b"])).len(), 2);
    }

    // NSH-126
    #[test]
    fn the_hint_is_the_one_completion_or_their_common_start() {
        use brush_interactive::hinter::{Strategy, from_candidates, strategy};
        assert_eq!(from_candidates("Doc", &s(&["Documents/"])), "uments/");
        assert_eq!(from_candidates("gr", &s(&["grep ", "groups "])), "");
        assert_eq!(from_candidates("rea", &s(&["readme.md ", "readme.txt "])), "dme.");
        assert_eq!(from_candidates("ls", &s(&["ls "])), "", "nothing but a space");
        assert_eq!(from_candidates("dow", &s(&["Downloads/"])), "", "only what starts as typed");
        assert_eq!(from_candidates("a", &s(&["ab ", "Ab "])), "", "not when some do not fit");
        assert_eq!(from_candidates("x", &[]), "");
        assert_eq!(from_candidates("", &s(&["only/"])), "only/");
        assert_eq!(strategy(None), Strategy::Both);
        assert_eq!(strategy(Some("history")), Strategy::History);
        assert_eq!(strategy(Some("off")), Strategy::Off);
    }

    // NSH-124
    #[test]
    fn cd_minus_offers_the_stack_numbered() {
        let dirs = s(&["~/a", "/b", "~/c", "~/d", "~/e", "~/f", "~/g", "~/h", "~/i", "~/j"]);
        let all = stack_candidates("-", &dirs);
        assert_eq!(all.len(), 10);
        assert_eq!(all[0], Candidate { value: "-1".into(), display: Some("1".into()), description: Some("~/a".into()), matched: vec![], space: true });
        let ones: Vec<String> = stack_candidates("-1", &dirs).into_iter().map(|c| c.value).collect();
        assert_eq!(ones, ["-1", "-10"]);
        assert!(stack_candidates("-", &[]).is_empty());
    }

    // NSH-96
    #[test]
    fn the_command_and_word_at_the_cursor() {
        let w = words("git checkout ma", 15);
        assert_eq!(w.before, s(&["git", "checkout"]));
        assert_eq!((w.current.as_str(), w.start), ("ma", 13));
        let w = words("cd /tmp && FOO=1 git ", 21);
        assert_eq!(w.before, s(&["git"]));
        assert_eq!((w.current.as_str(), w.start), ("", 21));
        let w = words("ls My\\ Do", 9);
        assert_eq!(w.current, "My Do");
        assert_eq!(w.start, 3);
        assert!(!w.quoted);
        assert!(words("ls 'My", 6).quoted);
        assert!(words("echo hi > fi", 12).redirected);
        assert!(words("echo hi 2>fi", 12).redirected);
        assert_eq!(words("echo hi 2>fi x", 14).before, s(&["echo", "hi"]));
        assert!(command_word("ls | gr", 5));
        assert!(command_word("gi", 0));
        assert!(!command_word("git ch", 4));
    }

    // NSH-96
    #[test]
    fn carapace_is_asked_for_the_word_s_folder_flag_or_key() {
        assert_eq!(query("ma"), "");
        assert_eq!(query("src/ma"), "src/");
        assert_eq!(query("--al"), "--");
        assert_eq!(query("-l"), "-");
        assert_eq!(query("--color=al"), "--color=");
        assert_eq!(query("host:/v"), "host:/");
    }

    // NSH-96, NSH-97
    #[test]
    fn carapace_s_values_become_candidates_with_descriptions() {
        let json = r#"{"nospace":"/","values":[{"value":"src/my file.rs","display":"my file.rs","tag":"files"},{"value":"src/","display":"src/"},{"value":"checkout","display":"checkout","description":"Switch branches"}]}"#;
        let v = values(json);
        assert_eq!(v.len(), 3);
        assert!(v[0].space && !v[1].space);
        let c = candidate(&v[0], vec![4, 5]);
        assert_eq!(c.value, "src/my\\ file.rs");
        assert_eq!(c.display.as_deref(), Some("my file.rs"));
        assert_eq!(c.matched, vec![0, 1]);
        let c = candidate(&v[2], vec![0]);
        assert_eq!((c.description.as_deref(), c.display), (Some("Switch branches"), None));
        assert!(values("not json").is_empty());
    }

    // NSH-95, NSH-99
    #[test]
    fn bash_completion_is_loaded_unless_off() {
        assert_eq!(mode(None), Mode::All);
        assert_eq!(mode(Some("off")), Mode::Off);
        assert_eq!(mode(Some("bash")), Mode::Bash);
        let plan = Plan {
            script: "/x/share/bash-completion/bash_completion".into(),
            compat: vec!["/x/etc/bash_completion.d".into()],
            files: vec![("/x/etc/bash_completion.d/gh".into(), true), ("/x/etc/bash_completion.d/google-cloud-sdk".into(), false)],
            apple_git: Some("/y/git-completion.bash".into()),
        };
        let text = startup(&plan);
        assert!(text.starts_with("BASH_COMPLETION_COMPAT_DIR=/nonexistent/neosh\n. '/x/share/bash-completion/bash_completion' 2>/dev/null\nunset BASH_COMPLETION_COMPAT_DIR\n"), "{text}");
        // Named for a command: at its first Tab; else now.
        assert!(text.contains(". '/x/etc/bash_completion.d/google-cloud-sdk'"), "{text}");
        assert!(!text.contains("bash_completion.d/gh'"), "{text}");
        assert!(text.contains("_neosh_compat=('/x/etc/bash_completion.d')") && text.contains("complete -D -F _neosh_comp_load"), "{text}");
        assert!(text.contains("complete -F _neosh_git_load git gitk"), "{text}");
        let plain = Plan { script: "/x/b".into(), ..Plan::default() };
        assert_eq!(startup(&plain), ". '/x/b' 2>/dev/null\n");
    }

    // NSH-95
    #[test]
    fn programs_completions_load_at_first_tab_when_named_for_a_command() {
        let root = std::env::temp_dir().join(format!("neosh-plan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["share/bash-completion", "etc/bash_completion.d", "bin"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        for f in ["share/bash-completion/bash_completion", "etc/bash_completion.d/tool", "etc/bash_completion.d/tool-extras", "bin/tool"] {
            std::fs::write(root.join(f), "").unwrap();
        }
        let script = root.join("share/bash-completion/bash_completion");
        let found = plan(&script, &[root.join("bin")], false);
        assert_eq!(found.compat.first(), Some(&root.join("etc/bash_completion.d")));
        assert!(found.files.contains(&(root.join("etc/bash_completion.d/tool"), true)));
        assert!(found.files.contains(&(root.join("etc/bash_completion.d/tool-extras"), false)));
        // Set by the user, bash-completion loads them itself.
        assert!(plan(&script, &[], true).compat.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    // NSH-99
    #[test]
    fn a_slow_helper_is_given_up() {
        let at = std::time::Instant::now();
        let out = run(Path::new("/bin/sleep"), &["5".into()], Path::new("/"), &[], Duration::from_millis(200));
        assert!(out.is_none());
        assert!(at.elapsed() < Duration::from_secs(2));
        let out = run(Path::new("/bin/echo"), &["hi".into()], Path::new("/"), &[], Duration::from_secs(2));
        assert_eq!(out.as_deref(), Some("hi\n"));
    }
}
