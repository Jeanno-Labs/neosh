use crate::theme::{Role, Theme};
use crate::{highlighting, refs};
use nu_ansi_term::Style;

pub(crate) struct ReedlineHighlighter<SE: brush_core::ShellExtensions> {
    pub shell: refs::ShellRef<SE>,
}

impl<SE: brush_core::ShellExtensions + 'static> reedline::Highlighter for ReedlineHighlighter<SE> {
    #[expect(clippy::significant_drop_tightening)]
    fn highlight(&self, line: &str, cursor: usize) -> reedline::StyledText {
        let mut shell = tokio::task::block_in_place(|| {
            tokio::runtime::Handle::current().block_on(self.shell.lock())
        });

        // neosh: the colours the shell's variables ask for now (NSH-92).
        let theme = Theme::of_shell(&shell);

        // neosh: a line for navi is words, not bash; its `?` is navi's (NSH-91).
        if super::validator::for_navi(line, &mut *shell) {
            let mut styled = reedline::StyledText::new();
            let lead = line.len() - line.trim_start().len();
            match line.get(lead..).and_then(|rest| rest.strip_prefix('?')) {
                Some(rest) => {
                    styled.push((Style::new(), line[..lead].to_owned()));
                    styled.push((super::style(theme.paint(Role::Navi)), "?".to_owned()));
                    styled.push((Style::new(), rest.to_owned()));
                }
                None => styled.push((Style::new(), line.to_owned())),
            }
            return styled;
        }

        let spans = highlighting::highlight_command(shell.as_ref(), line, cursor);

        let mut styled = reedline::StyledText::new();
        // neosh: brush can end a span inside a character (`志`), which would
        // panic; such a line is drawn plain instead.
        if spans.iter().any(|s| line.get(s.start..s.end).is_none()) {
            styled.push((Style::new(), line.to_owned()));
            return styled;
        }
        for span in spans {
            let style = super::style(theme.paint(kind_to_role(span.kind)));
            styled.push((style, span.text(line).to_owned()));
        }

        styled
    }
}

/// neosh: each kind's part of the theme (NSH-90).
const fn kind_to_role(kind: highlighting::HighlightKind) -> Role {
    use highlighting::HighlightKind as K;
    match kind {
        K::Default => Role::Text,
        K::Comment => Role::Comment,
        K::Arithmetic => Role::Arithmetic,
        K::Parameter => Role::Parameter,
        K::CommandSubstitution => Role::Substitution,
        K::Quoted => Role::Quoted,
        K::Operator => Role::Operator,
        K::Assignment => Role::Assignment,
        K::HyphenOption => Role::Option,
        K::Function => Role::Function,
        K::Keyword => Role::Keyword,
        K::Builtin => Role::Builtin,
        K::Alias => Role::Alias,
        K::ExternalCommand => Role::Command,
        K::NotFoundCommand => Role::NotFound,
        K::UnknownCommand => Role::Typing,
    }
}
