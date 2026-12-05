//! `ls` in colour by file type, as zsh setups have it (NSH-137): on macOS
//! `CLICOLOR` and `LSCOLORS` (oh-my-zsh's), elsewhere `ls --color=auto`;
//! and `LS_COLORS` in the palette, for GNU `ls` and the tools that read it
//! (eza, fd, tree). Whatever the environment or the rc sets is kept.

use brush_core::{Shell, ShellExtensions, ShellVariable};
use brush_interactive::theme::{Role, Theme};
use std::sync::Mutex;

/// oh-my-zsh's: folders bold cyan, links magenta, programs red.
pub const BSD: &str = "Gxfxcxdxbxegedabagacad";

/// The alias that turns colour on, where `ls` needs one (not macOS, whose
/// `ls` reads `CLICOLOR` and only lately takes `--color`).
pub const fn alias() -> Option<&'static str> {
    if cfg!(target_os = "macos") { None } else { Some("ls --color=auto") }
}

/// `LS_COLORS` in the theme's colours; none without colour.
pub fn gnu(theme: Theme) -> Option<String> {
    if theme == Theme::Plain {
        return None;
    }
    let p = |r: Role| theme.paint(r).sgr();
    let (dir, link, exe, bad) = (p(Role::Dir), p(Role::Branch), p(Role::Ok), p(Role::Status));
    Some(format!("di={dir}:ln={link}:ex={exe}:or={bad}:mi={bad}:so=35:pi=33:bd=34;46:cd=34;43:su=30;41:sg=30;46:tw=30;42:ow=34;42"))
}

/// What neosh last set `LS_COLORS` to ("" for nothing); none before the
/// first prompt. A palette changed at the prompt changes it; one of yours
/// is never touched.
static SET: Mutex<Option<String>> = Mutex::new(None);

fn put<SE: ShellExtensions>(s: &mut Shell<SE>, name: &str, value: &str) {
    let mut v = ShellVariable::new(value);
    v.export();
    let _ = s.env_mut().set_global(name, v);
}

/// Before each prompt: what is unset, set; `LS_COLORS` in the palette of now.
pub fn refresh<SE: ShellExtensions>(s: &mut Shell<SE>) {
    let theme = Theme::of_shell(s);
    let mut set = SET.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if set.is_none() && theme != Theme::Plain {
        for (name, value) in [("CLICOLOR", "1"), ("LSCOLORS", BSD)] {
            if s.env_str(name).is_none() {
                put(s, name, value);
            }
        }
    }
    let have = s.env_str("LS_COLORS").map(|v| v.into_owned());
    let ours = have.as_ref().is_none_or(|h| !h.is_empty() && set.as_ref() == Some(h));
    if !ours {
        set.get_or_insert_with(String::new);
        return;
    }
    let want = gnu(theme);
    if want != have {
        match &want {
            Some(v) => put(s, "LS_COLORS", v),
            None => {
                let _ = s.env_mut().unset("LS_COLORS");
            }
        }
    }
    *set = Some(want.unwrap_or_default());
}
