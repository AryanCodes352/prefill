use ratatui::style::{Color, Modifier, Style};

/// Complete color palette for a light or dark `ruy` TUI theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub name: &'static str,
    pub label: &'static str,
    pub is_light: bool,
    pub bg_canvas: Color,
    pub bg_surface: Color,
    pub bg_card: Color,
    pub bg_pill: Color,
    pub bg_code: Color,
    pub bg_select: Color,
    pub border_dim: Color,
    pub border_active: Color,
    pub border_busy: Color,
    pub border_steer: Color,
    pub accent: Color,
    pub status_ok: Color,
    pub status_warn: Color,
    pub status_err: Color,
    pub syn_keyword: Color,
    pub syn_string: Color,
    pub syn_comment: Color,
    pub syn_type: Color,
    pub syn_number: Color,
    pub syn_func: Color,
    pub syn_meta: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_dim: Color,
    pub code_text: Color,
    pub inline_code_fg: Color,
    pub math_fg: Color,
}

impl Theme {
    pub const fn think_style(&self) -> Style {
        Style::new()
            .fg(self.text_dim)
            .add_modifier(Modifier::ITALIC)
    }
    pub const fn prompt_style(&self) -> Style {
        Style::new().fg(self.text_secondary)
    }
    pub const fn bold_primary(&self) -> Style {
        Style::new()
            .fg(self.text_primary)
            .add_modifier(Modifier::BOLD)
    }
    pub const fn dim_style(&self) -> Style {
        Style::new().fg(self.text_dim)
    }
    pub const fn secondary_style(&self) -> Style {
        Style::new().fg(self.text_secondary)
    }
    pub const fn keycap_style(&self) -> Style {
        Style::new().fg(self.text_secondary).bg(self.bg_pill)
    }
    pub const fn contrast_fg(&self) -> Color {
        if self.is_light {
            Color::Rgb(250, 250, 252)
        } else {
            Color::Rgb(17, 17, 19)
        }
    }
}

pub const DARK_THEMES: &[Theme] = &[
    // 1. Default — inherits terminal background, calm neutral charcoal surfaces
    Theme {
        name: "default",
        label: "Default (Terminal)",
        is_light: false,
        bg_canvas: Color::Reset,
        bg_surface: Color::Rgb(26, 26, 30),
        bg_card: Color::Rgb(24, 24, 28),
        bg_pill: Color::Rgb(36, 36, 42),
        bg_code: Color::Rgb(22, 22, 26),
        bg_select: Color::Rgb(42, 42, 50),
        border_dim: Color::Rgb(54, 54, 62),
        border_active: Color::Rgb(118, 118, 130),
        border_busy: Color::Rgb(204, 154, 86),
        border_steer: Color::Rgb(156, 146, 178),
        accent: Color::Rgb(214, 158, 92),
        status_ok: Color::Rgb(112, 178, 136),
        status_warn: Color::Rgb(212, 160, 84),
        status_err: Color::Rgb(212, 108, 116),
        syn_keyword: Color::Rgb(204, 152, 112),
        syn_string: Color::Rgb(138, 184, 142),
        syn_comment: Color::Rgb(106, 108, 118),
        syn_type: Color::Rgb(142, 172, 198),
        syn_number: Color::Rgb(198, 168, 122),
        syn_func: Color::Rgb(166, 186, 206),
        syn_meta: Color::Rgb(168, 154, 186),
        text_primary: Color::Rgb(228, 228, 232),
        text_secondary: Color::Rgb(154, 154, 164),
        text_dim: Color::Rgb(100, 100, 110),
        code_text: Color::Rgb(214, 214, 220),
        inline_code_fg: Color::Rgb(216, 186, 144),
        math_fg: Color::Rgb(214, 198, 168),
    },
    // 2. Graphite — solid matte charcoal with cool slate-blue accent
    Theme {
        name: "graphite",
        label: "Graphite",
        is_light: false,
        bg_canvas: Color::Rgb(20, 20, 23),
        bg_surface: Color::Rgb(28, 28, 33),
        bg_card: Color::Rgb(25, 25, 30),
        bg_pill: Color::Rgb(38, 38, 45),
        bg_code: Color::Rgb(24, 24, 28),
        bg_select: Color::Rgb(46, 48, 58),
        border_dim: Color::Rgb(54, 56, 66),
        border_active: Color::Rgb(120, 146, 174),
        border_busy: Color::Rgb(196, 156, 98),
        border_steer: Color::Rgb(152, 142, 178),
        accent: Color::Rgb(128, 164, 202),
        status_ok: Color::Rgb(116, 182, 144),
        status_warn: Color::Rgb(208, 164, 96),
        status_err: Color::Rgb(214, 112, 122),
        syn_keyword: Color::Rgb(144, 176, 212),
        syn_string: Color::Rgb(140, 186, 150),
        syn_comment: Color::Rgb(104, 108, 120),
        syn_type: Color::Rgb(194, 168, 128),
        syn_number: Color::Rgb(184, 154, 196),
        syn_func: Color::Rgb(162, 188, 214),
        syn_meta: Color::Rgb(158, 150, 182),
        text_primary: Color::Rgb(230, 232, 238),
        text_secondary: Color::Rgb(156, 160, 172),
        text_dim: Color::Rgb(100, 104, 116),
        code_text: Color::Rgb(216, 220, 228),
        inline_code_fg: Color::Rgb(164, 192, 220),
        math_fg: Color::Rgb(198, 190, 214),
    },
    // 3. Tokyo Night — deep indigo-slate, muted periwinkle
    Theme {
        name: "tokyo-night",
        label: "Tokyo Night",
        is_light: false,
        bg_canvas: Color::Rgb(26, 27, 38),
        bg_surface: Color::Rgb(34, 36, 52),
        bg_card: Color::Rgb(31, 33, 46),
        bg_pill: Color::Rgb(44, 47, 68),
        bg_code: Color::Rgb(22, 23, 33),
        bg_select: Color::Rgb(51, 56, 82),
        border_dim: Color::Rgb(59, 64, 92),
        border_active: Color::Rgb(122, 162, 247),
        border_busy: Color::Rgb(224, 175, 104),
        border_steer: Color::Rgb(187, 154, 247),
        accent: Color::Rgb(122, 162, 247),
        status_ok: Color::Rgb(158, 206, 106),
        status_warn: Color::Rgb(224, 175, 104),
        status_err: Color::Rgb(247, 118, 142),
        syn_keyword: Color::Rgb(187, 154, 247),
        syn_string: Color::Rgb(158, 206, 106),
        syn_comment: Color::Rgb(86, 95, 137),
        syn_type: Color::Rgb(125, 207, 255),
        syn_number: Color::Rgb(255, 158, 100),
        syn_func: Color::Rgb(122, 162, 247),
        syn_meta: Color::Rgb(115, 218, 202),
        text_primary: Color::Rgb(192, 202, 245),
        text_secondary: Color::Rgb(144, 154, 194),
        text_dim: Color::Rgb(86, 95, 137),
        code_text: Color::Rgb(192, 202, 245),
        inline_code_fg: Color::Rgb(125, 207, 255),
        math_fg: Color::Rgb(224, 175, 104),
    },
    // 4. Catppuccin Mocha — warm cozy dark pastels
    Theme {
        name: "catppuccin-mocha",
        label: "Catppuccin Mocha",
        is_light: false,
        bg_canvas: Color::Rgb(30, 30, 46),
        bg_surface: Color::Rgb(40, 40, 58),
        bg_card: Color::Rgb(36, 36, 54),
        bg_pill: Color::Rgb(49, 50, 68),
        bg_code: Color::Rgb(24, 24, 37),
        bg_select: Color::Rgb(60, 62, 84),
        border_dim: Color::Rgb(69, 71, 90),
        border_active: Color::Rgb(180, 190, 254),
        border_busy: Color::Rgb(249, 226, 175),
        border_steer: Color::Rgb(203, 166, 247),
        accent: Color::Rgb(250, 179, 135),
        status_ok: Color::Rgb(166, 227, 161),
        status_warn: Color::Rgb(249, 226, 175),
        status_err: Color::Rgb(243, 139, 168),
        syn_keyword: Color::Rgb(203, 166, 247),
        syn_string: Color::Rgb(166, 227, 161),
        syn_comment: Color::Rgb(108, 112, 134),
        syn_type: Color::Rgb(249, 226, 175),
        syn_number: Color::Rgb(250, 179, 135),
        syn_func: Color::Rgb(137, 180, 250),
        syn_meta: Color::Rgb(148, 226, 213),
        text_primary: Color::Rgb(205, 214, 244),
        text_secondary: Color::Rgb(166, 173, 200),
        text_dim: Color::Rgb(108, 112, 134),
        code_text: Color::Rgb(205, 214, 244),
        inline_code_fg: Color::Rgb(250, 179, 135),
        math_fg: Color::Rgb(249, 226, 175),
    },
    // 5. Gruvbox Dark — warm retro earthy contrast
    Theme {
        name: "gruvbox-dark",
        label: "Gruvbox Dark",
        is_light: false,
        bg_canvas: Color::Rgb(29, 32, 33),
        bg_surface: Color::Rgb(40, 40, 40),
        bg_card: Color::Rgb(36, 36, 36),
        bg_pill: Color::Rgb(60, 56, 54),
        bg_code: Color::Rgb(25, 27, 28),
        bg_select: Color::Rgb(68, 63, 60),
        border_dim: Color::Rgb(80, 73, 69),
        border_active: Color::Rgb(168, 153, 132),
        border_busy: Color::Rgb(215, 153, 33),
        border_steer: Color::Rgb(211, 134, 155),
        accent: Color::Rgb(215, 153, 33),
        status_ok: Color::Rgb(152, 151, 26),
        status_warn: Color::Rgb(215, 153, 33),
        status_err: Color::Rgb(204, 36, 29),
        syn_keyword: Color::Rgb(251, 73, 52),
        syn_string: Color::Rgb(184, 187, 38),
        syn_comment: Color::Rgb(146, 131, 116),
        syn_type: Color::Rgb(250, 189, 47),
        syn_number: Color::Rgb(211, 134, 155),
        syn_func: Color::Rgb(131, 165, 152),
        syn_meta: Color::Rgb(142, 192, 124),
        text_primary: Color::Rgb(235, 219, 178),
        text_secondary: Color::Rgb(189, 174, 147),
        text_dim: Color::Rgb(146, 131, 116),
        code_text: Color::Rgb(235, 219, 178),
        inline_code_fg: Color::Rgb(250, 189, 47),
        math_fg: Color::Rgb(215, 153, 33),
    },
    // 6. Nord — arctic matte slate & frost
    Theme {
        name: "nord",
        label: "Nord",
        is_light: false,
        bg_canvas: Color::Rgb(46, 52, 64),
        bg_surface: Color::Rgb(59, 66, 82),
        bg_card: Color::Rgb(53, 60, 74),
        bg_pill: Color::Rgb(67, 76, 94),
        bg_code: Color::Rgb(41, 46, 57),
        bg_select: Color::Rgb(76, 86, 106),
        border_dim: Color::Rgb(76, 86, 106),
        border_active: Color::Rgb(136, 192, 208),
        border_busy: Color::Rgb(235, 203, 139),
        border_steer: Color::Rgb(180, 142, 173),
        accent: Color::Rgb(136, 192, 208),
        status_ok: Color::Rgb(163, 190, 140),
        status_warn: Color::Rgb(235, 203, 139),
        status_err: Color::Rgb(191, 97, 106),
        syn_keyword: Color::Rgb(129, 161, 193),
        syn_string: Color::Rgb(163, 190, 140),
        syn_comment: Color::Rgb(108, 120, 142),
        syn_type: Color::Rgb(143, 188, 187),
        syn_number: Color::Rgb(180, 142, 173),
        syn_func: Color::Rgb(136, 192, 208),
        syn_meta: Color::Rgb(208, 135, 112),
        text_primary: Color::Rgb(236, 239, 244),
        text_secondary: Color::Rgb(216, 222, 233),
        text_dim: Color::Rgb(126, 138, 160),
        code_text: Color::Rgb(229, 233, 240),
        inline_code_fg: Color::Rgb(143, 188, 187),
        math_fg: Color::Rgb(235, 203, 139),
    },
];
