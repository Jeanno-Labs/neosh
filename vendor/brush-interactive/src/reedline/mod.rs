mod completer;
mod edit_mode;
mod highlighter;
pub mod hinter;
mod history;
mod input_backend;
mod prompt;
mod validator;

pub use input_backend::ReedlineInputBackend;
pub use completer::{Aids, Candidate, set_aids};
pub use validator::{Completes, set_completes};

/// neosh: a theme's paint as reedline draws it (NSH-90).
pub(crate) fn style(paint: crate::theme::Paint) -> nu_ansi_term::Style {
    use crate::theme::Color;
    use nu_ansi_term::Color as C;
    let color = |c: Color| match c {
        Color::Rgb(crate::theme::Rgb(r, g, b)) => C::Rgb(r, g, b),
        Color::Fixed(n) => C::Fixed(n),
        Color::Ansi(n) => [
            C::Black, C::Red, C::Green, C::Yellow, C::Blue, C::Magenta, C::Cyan, C::White,
            C::DarkGray, C::LightRed, C::LightGreen, C::LightYellow, C::LightBlue, C::LightMagenta, C::LightCyan, C::LightGray,
        ][usize::from(n.min(15))],
    };
    let mut style = nu_ansi_term::Style::new();
    style.foreground = paint.fg.map(color);
    style.background = paint.bg.map(color);
    style.is_bold = paint.bold;
    style.is_dimmed = paint.dim;
    style.is_italic = paint.italic && crate::theme::italics();
    style.is_underline = paint.underline;
    style.is_reverse = paint.reverse;
    style
}
