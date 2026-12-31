//! Órdenes de LaTeX que se cambian por un carácter, y las que nombran funciones u operadores.

/// Letras griegas, relaciones, operadores y espacios.
pub(super) fn simbolo(orden: &str) -> Option<&'static str> {
    Some(match orden {
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" => "ϵ",
        "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "vartheta" => "ϑ",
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
        "phi" => "ϕ",
        "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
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
        "ell" => "ℓ",
        "partial" => "∂",
        "infty" => "∞",
        "le" | "leq" => "≤",
        "ge" | "geq" => "≥",
        "ne" | "neq" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "propto" => "∝",
        "pm" => "±",
        "mp" => "∓",
        "cdot" => "·",
        "times" => "×",
        "div" => "÷",
        "circ" => "∘",
        "degree" => "°",
        "to" | "rightarrow" => "→",
        "Rightarrow" => "⇒",
        "leftarrow" => "←",
        "ldots" | "dots" | "cdots" => "…",
        "," => "\u{2009}",
        ":" => "\u{205F}",
        ";" => "\u{2005}",
        " " => "\u{00A0}",
        "quad" => "\u{2003}",
        "qquad" => "\u{2003}\u{2003}",
        "!" => "",
        "{" => "{",
        "}" => "}",
        "%" => "%",
        "$" => "$",
        "_" => "_",
        "&" => "&",
        "#" => "#",
        "|" => "‖",
        _ => return None,
    })
}

/// Las letras son operandos: pueden ser el argumento de una función o de una sumatoria.
pub(super) fn es_letra(orden: &str) -> bool {
    simbolo(orden).is_some_and(|s| !s.is_empty() && s.chars().all(char::is_alphabetic))
}

/// Funciones que se escriben derechas, con su argumento detrás.
pub(super) fn es_funcion(orden: &str) -> bool {
    matches!(
        orden,
        "min" | "max" | "sin" | "cos" | "tan" | "arctan" | "log" | "ln" | "exp" | "lim"
    )
}

/// Operadores grandes y si sus límites van encima y debajo.
pub(super) fn operador(orden: &str) -> Option<(char, bool)> {
    match orden {
        "sum" => Some(('∑', true)),
        "prod" => Some(('∏', true)),
        "int" => Some(('∫', false)),
        _ => None,
    }
}

/// Carácter de un delimitador de `\left` o `\right`; vacío si es un punto.
pub(super) fn delimitador(orden: &str) -> Option<&'static str> {
    Some(match orden {
        "{" => "{",
        "}" => "}",
        "|" => "‖",
        "langle" => "⟨",
        "rangle" => "⟩",
        "lfloor" => "⌊",
        "rfloor" => "⌋",
        "lceil" => "⌈",
        "rceil" => "⌉",
        _ => return None,
    })
}
