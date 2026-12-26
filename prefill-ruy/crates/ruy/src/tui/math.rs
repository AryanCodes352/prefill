/// Lightweight zero-dep LaTeX/KaTeX to Unicode math renderer for terminal output.
pub fn render_latex_math(expr: &str) -> String {
    let mut out = String::with_capacity(expr.len());
    let chars: Vec<char> = expr.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '\\' => {
                i += 1;
                if i >= chars.len() {
                    break;
                }
                if !chars[i].is_ascii_alphabetic() {
                    match chars[i] {
                        ',' | ';' | ':' | ' ' | '!' => out.push(' '),
                        '{' | '}' | '%' | '$' | '&' | '_' | '#' => out.push(chars[i]),
                        '\\' => out.push_str("  "),
                        other => out.push(other),
                    }
                    i += 1;
                    continue;
                }
                let start = i;
                while i < chars.len() && chars[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let cmd: String = chars[start..i].iter().collect();
                render_command(&cmd, &chars, &mut i, &mut out);
            }
            '^' => {
                i += 1;
                let arg = take_arg(&chars, &mut i);
                let rendered = render_latex_math(&arg);
                if let Some(sup) = to_superscript(&rendered) {
                    out.push_str(&sup);
                } else {
                    out.push('^');
                    wrap_if_needed(&mut out, &rendered);
                }
            }
            '_' => {
                i += 1;
                let arg = take_arg(&chars, &mut i);
                let rendered = render_latex_math(&arg);
                if let Some(sub) = to_subscript(&rendered) {
                    out.push_str(&sub);
                } else {
                    out.push('_');
                    wrap_if_needed(&mut out, &rendered);
                }
            }
            '{' | '}' => {
                i += 1;
            }
            ch => {
                out.push(ch);
                i += 1;
            }
        }
    }

    collapse_spaces(&out)
}

fn render_command(cmd: &str, chars: &[char], i: &mut usize, out: &mut String) {
    match cmd {
        "frac" | "dfrac" | "tfrac" => {
            let num = render_latex_math(&take_arg(chars, i));
            let den = render_latex_math(&take_arg(chars, i));
            wrap_if_needed(out, &num);
            out.push('/');
            wrap_if_needed(out, &den);
        }
        "sqrt" => {
            let arg = render_latex_math(&take_arg(chars, i));
            out.push('√');
            wrap_if_needed(out, &arg);
        }
        "text" | "mathrm" | "mathbf" | "mathit" | "mathcal" | "mathbb" | "operatorname" => {
            let arg = take_arg(chars, i);
            out.push_str(&render_latex_math(&arg));
        }
        "left" | "right" | "big" | "Big" | "bigg" | "Bigg" | "displaystyle" => {}
        "quad" | "qquad" => out.push_str("  "),
        _ => {
            if let Some(sym) = latex_symbol(cmd) {
                out.push_str(sym);
            } else {
                out.push_str(cmd);
            }
        }
    }
}

fn take_arg(chars: &[char], i: &mut usize) -> String {
    while *i < chars.len() && chars[*i].is_whitespace() {
        *i += 1;
    }
    if *i >= chars.len() {
        return String::new();
    }
    if chars[*i] == '{' {
        *i += 1;
        let mut depth = 1usize;
        let mut out = String::new();
        while *i < chars.len() && depth > 0 {
            match chars[*i] {
                '{' => {
                    depth += 1;
                    out.push('{');
                }
                '}' => {
                    depth -= 1;
                    if depth > 0 {
                        out.push('}');
                    }
                }
                ch => out.push(ch),
            }
            *i += 1;
        }
        out
    } else {
        let ch = chars[*i];
        *i += 1;
        ch.to_string()
    }
}

fn wrap_if_needed(out: &mut String, s: &str) {
    let simple = s.chars().count() <= 2 && !s.contains(' ') && !s.contains('+');
    if simple {
        out.push_str(s);
    } else {
        out.push('(');
        out.push_str(s);
        out.push(')');
    }
}

fn collapse_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_space = false;
    for ch in s.trim().chars() {
        if ch == ' ' {
            if !prev_space {
                out.push(' ');
            }
            prev_space = true;
        } else {
            out.push(ch);
            prev_space = false;
        }
    }
    out
}

fn to_superscript(s: &str) -> Option<String> {
    if s.is_empty() {
        return None;
    }
    s.chars()
        .map(|c| match c {
            '0' => Some('⁰'),
            '1' => Some('¹'),
            '2' => Some('²'),
            '3' => Some('³'),
            '4' => Some('⁴'),
            '5' => Some('⁵'),
            '6' => Some('⁶'),
            '7' => Some('⁷'),
            '8' => Some('⁸'),
            '9' => Some('⁹'),
            '+' => Some('⁺'),
            '-' => Some('⁻'),
            '=' => Some('⁼'),
            '(' => Some('⁽'),
            ')' => Some('⁾'),
            'n' => Some('ⁿ'),
            'i' => Some('ⁱ'),
            'x' => Some('ˣ'),
            'y' => Some('ʸ'),
            'T' => Some('ᵀ'),
            _ => None,
        })
        .collect()
}

fn to_subscript(s: &str) -> Option<String> {
    if s.is_empty() {
        return None;
    }
    s.chars()
        .map(|c| match c {
            '0' => Some('₀'),
            '1' => Some('₁'),
            '2' => Some('₂'),
            '3' => Some('₃'),
            '4' => Some('₄'),
            '5' => Some('₅'),
            '6' => Some('₆'),
            '7' => Some('₇'),
            '8' => Some('₈'),
            '9' => Some('₉'),
            '+' => Some('₊'),
            '-' => Some('₋'),
            '=' => Some('₌'),
            '(' => Some('₍'),
            ')' => Some('₎'),
            'i' => Some('ᵢ'),
            'j' => Some('ⱼ'),
            'k' => Some('ₖ'),
            'n' => Some('ₙ'),
            'm' => Some('ₘ'),
            'x' => Some('ₓ'),
            'a' => Some('ₐ'),
            'e' => Some('ₑ'),
            'o' => Some('ₒ'),
            _ => None,
        })
        .collect()
}

fn latex_symbol(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        // Greek lowercase
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" | "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" | "vartheta" => "θ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "rho" => "ρ",
        "sigma" => "σ",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" | "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        // Greek uppercase
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        // Operators & relations
        "times" => "×",
        "cdot" | "centerdot" => "·",
        "div" => "÷",
        "pm" => "±",
        "mp" => "∓",
        "le" | "leq" => "≤",
        "ge" | "geq" => "≥",
        "ne" | "neq" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "propto" => "∝",
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "sum" => "∑",
        "prod" => "∏",
        "int" => "∫",
        "oint" => "∮",
        "forall" => "∀",
        "exists" => "∃",
        "in" => "∈",
        "notin" => "∉",
        "subset" => "⊂",
        "subseteq" => "⊆",
        "supset" => "⊃",
        "supseteq" => "⊇",
        "cup" => "∪",
        "cap" => "∩",
        "emptyset" | "varnothing" => "∅",
        "neg" | "lnot" => "¬",
        "land" | "wedge" => "∧",
        "lor" | "vee" => "∨",
        "to" | "rightarrow" => "→",
        "leftarrow" => "←",
        "leftrightarrow" => "↔",
        "Rightarrow" | "implies" => "⇒",
        "Leftarrow" => "⇐",
        "Leftrightarrow" | "iff" => "⇔",
        "mapsto" => "↦",
        "dots" | "ldots" => "…",
        "cdots" => "⋯",
        "therefore" => "∴",
        "because" => "∵",
        "deg" => "°",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::render_latex_math;

    #[test]
    fn renders_fractions_roots_greek_and_scripts() {
        assert_eq!(render_latex_math(r"\frac{a + b}{2}"), "(a + b)/2");
        assert_eq!(render_latex_math(r"x^2 + y_i \le \infty"), "x² + yᵢ ≤ ∞");
        assert_eq!(render_latex_math(r"\sqrt{x^2 + 1}"), "√(x² + 1)");
        assert_eq!(
            render_latex_math(r"\sum_{i=0}^{n} \alpha_i \to \beta"),
            "∑ᵢ₌₀ⁿ αᵢ → β"
        );
    }
}
