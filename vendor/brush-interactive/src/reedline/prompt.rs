use crate::input_backend::InteractivePrompt;

impl InteractivePrompt {
    /// neosh (NSH-107): where the prompt and its vi normal mode's part ways,
    /// at a character's start; the whole prompt when there is no such mode.
    fn shared(&self) -> usize {
        let Some(normal) = &self.vi_normal_prompt else {
            return self.prompt.len();
        };
        // NSH-139: never inside an escape (`ESC[1;38;2;` shared, the colour
        // not), which would leave its rest drawn as text.
        let (mut at, mut esc) = (0, None);
        for ((i, a), b) in self.prompt.char_indices().zip(normal.chars()) {
            if a != b {
                return esc.unwrap_or(i);
            }
            match a {
                '\x1b' => esc = Some(i),
                '[' | ';' | '0'..='9' | '?' | ' ' => {}
                _ => esc = None,
            }
            at = i + a.len_utf8();
        }
        esc.unwrap_or(at)
    }
}

impl reedline::Prompt for InteractivePrompt {
    fn render_prompt_left(&self) -> std::borrow::Cow<'_, str> {
        let prompt = &self.prompt[..self.shared()];
        // [Workaround: see https://github.com/nushell/reedline/issues/707]
        // If the prompt starts with a newline character, then there's a chance
        // that it won't be rendered correctly. For this specific case, insert
        // an extra space character before the newline.
        if prompt.starts_with('\n') {
            std::format!(" {prompt}").into()
        } else {
            prompt.into()
        }
    }

    fn render_prompt_right(&self) -> std::borrow::Cow<'_, str> {
        self.alt_side_prompt.as_str().into()
    }

    // neosh (NSH-107): what follows the shared part, by vi's mode.
    fn render_prompt_indicator(
        &self,
        prompt_mode: reedline::PromptEditMode,
    ) -> std::borrow::Cow<'_, str> {
        let at = self.shared();
        match (&self.vi_normal_prompt, prompt_mode) {
            (Some(normal), reedline::PromptEditMode::Vi(reedline::PromptViMode::Normal)) => {
                normal[at..].to_owned().into()
            }
            _ => self.prompt[at..].into(),
        }
    }

    fn render_prompt_multiline_indicator(&self) -> std::borrow::Cow<'_, str> {
        self.continuation_prompt.as_str().into()
    }

    fn render_prompt_history_search_indicator(
        &self,
        history_search: reedline::PromptHistorySearch,
    ) -> std::borrow::Cow<'_, str> {
        match history_search.status {
            reedline::PromptHistorySearchStatus::Passing => {
                if history_search.term.is_empty() {
                    "(rev search) ".into()
                } else {
                    std::format!("(rev search: {}) ", history_search.term).into()
                }
            }
            reedline::PromptHistorySearchStatus::Failing => {
                std::format!("(failing rev search: {}) ", history_search.term).into()
            }
        }
    }

    fn get_prompt_color(&self) -> reedline::Color {
        reedline::Color::Reset
    }

    fn get_prompt_multiline_color(&self) -> nu_ansi_term::Color {
        nu_ansi_term::Color::LightBlue
    }

    fn get_indicator_color(&self) -> reedline::Color {
        reedline::Color::Cyan
    }

    fn get_prompt_right_color(&self) -> reedline::Color {
        reedline::Color::AnsiValue(5)
    }

    fn right_prompt_on_last_line(&self) -> bool {
        false
    }
}
