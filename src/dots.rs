//! NSH-87: `...` is `../..`, `....` is `../../..`, as zsh's frameworks have it.

/// The line with each unquoted word of three or more dots (alone or before a
/// `/`) made parent directories, `None` when it has none. A comment and what
/// follows a here-document's `<<` are left as they are.
pub fn expand(line: &str) -> Option<String> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let (mut single, mut double, mut changed) = (false, false, false);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let starts_word = !single && !double && i.checked_sub(1).is_none_or(|j| chars[j].is_whitespace() || ";|&(".contains(chars[j]));
        match c {
            '\\' if !single => {
                out.extend(&chars[i..(i + 2).min(chars.len())]);
                i += 2;
                continue;
            }
            '\'' if !double => single = !single,
            '"' if !single => double = !double,
            '#' if starts_word => break,
            '<' if !single && !double && chars.get(i + 1) == Some(&'<') => break,
            '.' if starts_word => {
                let n = chars[i..].iter().take_while(|&&c| c == '.').count();
                let ends = chars.get(i + n).is_none_or(|c| c.is_whitespace() || "/;|&)<>".contains(*c));
                if n >= 3 && ends {
                    out += "..";
                    out += &"/..".repeat(n - 2);
                    changed = true;
                    i += n;
                    continue;
                }
            }
            _ => {}
        }
        out.push(c);
        i += 1;
    }
    if !changed {
        return None;
    }
    out.extend(&chars[i..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::expand;

    // NSH-87
    #[test]
    fn three_dots_or_more_are_parent_directories() {
        assert_eq!(expand("...").as_deref(), Some("../.."));
        assert_eq!(expand("....").as_deref(), Some("../../.."));
        assert_eq!(expand("cd .../src").as_deref(), Some("cd ../../src"));
        assert_eq!(expand("ls ... && cd ....;pwd").as_deref(), Some("ls ../.. && cd ../../..;pwd"));
        assert_eq!(expand("(cd ...)").as_deref(), Some("(cd ../..)"));
        assert_eq!(expand("ls ... # ...").as_deref(), Some("ls ../.. # ..."));
        assert_eq!(expand("cat <<EOF ...\n...\nEOF").as_deref(), None);
        assert_eq!(expand("ls ... <<EOF\n...\nEOF").as_deref(), Some("ls ../.. <<EOF\n...\nEOF"));
        for alone in ["..", ".", "echo '...'", "echo \"...\"", "echo \\...", "git diff a...b", "echo ...x", "x=...", "echo wait..."] {
            assert_eq!(expand(alone), None, "{alone}");
        }
    }
}
