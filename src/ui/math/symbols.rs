//! Unicode symbols, scripts and mathematical letter faces.

use super::{Class, Node};

/// A relation struck through.
pub(super) fn negate(text: &str) -> String {
    match text {
        "=" => "≠",
        "∈" => "∉",
        "<" => "≮",
        ">" => "≯",
        "≤" => "≰",
        "≥" => "≱",
        "⊂" => "⊄",
        "⊆" => "⊈",
        "≡" => "≢",
        "∼" => "≁",
        "≈" => "≉",
        "∃" => "∄",
        _ => return format!("{text}\u{338}"),
    }
    .to_owned()
}

/// A letter in mathematical italic, where Unicode has it.
pub(super) fn italic(c: char) -> char {
    face("mathit", c)
}

/// A letter taken back out of the mathematical faces, for the faces and
/// scripts that start from the plain letter.
pub(super) fn upright(c: char) -> char {
    let code = u32::from(c);
    if c == 'ℎ' {
        return 'h';
    }
    // The Latin faces, 52 letters each from 𝐀 to 𝚣.
    if (0x1D400..0x1D6A4).contains(&code) {
        let at = (code - 0x1D400) % 52;
        let base = if at < 26 { 'A' } else { 'a' };
        return char::from_u32(u32::from(base) + at % 26).unwrap_or(c);
    }
    // The Greek faces, 58 letters each from 𝚨 to 𝟋.
    if (0x1D6A8..0x1D7CA).contains(&code) {
        let at = (code - 0x1D6A8) % 58;
        return match at {
            17 => Some('ϴ'),
            0..=24 => char::from_u32(0x391 + at),
            25 => Some('∇'),
            26..=50 => char::from_u32(0x3B1 + at - 26),
            _ => ['∂', 'ϵ', 'ϑ', 'ϰ', 'ϕ', 'ϱ', 'ϖ']
                .get(at as usize - 51)
                .copied(),
        }
        .unwrap_or(c);
    }
    // Digits, ten in each face from 𝟎 to 𝟿.
    if (0x1D7CE..=0x1D7FF).contains(&code) {
        return char::from_u32(u32::from('0') + (code - 0x1D7CE) % 10).unwrap_or(c);
    }
    c
}

/// Where a face starts its Latin letters, its digits and its Greek, and
/// the letters it keeps elsewhere.
type Face = (
    Option<u32>,
    Option<u32>,
    Option<u32>,
    &'static [(char, char)],
);

/// `c` in one of TeX's letter faces, where Unicode has it; otherwise as it
/// is. Unicode leaves holes in some faces for letters it had already, such
/// as ℝ and ℋ; those are filled from where they were.
fn face(name: &str, c: char) -> char {
    let c = upright(c);
    // Where each face starts its capitals, small letters and digits, and
    // the letters it takes from elsewhere.
    let (latin, digits, greek, holes): Face = match name {
        "mathbf" => (Some(0x1D400), Some(0x1D7CE), Some(0x1D6A8), &[]),
        "mathit" | "mathnormal" => (Some(0x1D434), None, Some(0x1D6E2), &[('h', 'ℎ')]),
        "boldsymbol" | "bm" => (Some(0x1D468), Some(0x1D7CE), Some(0x1D71C), &[]),
        "mathcal" | "mathscr" => (
            Some(0x1D49C),
            None,
            None,
            &[
                ('B', 'ℬ'),
                ('E', 'ℰ'),
                ('F', 'ℱ'),
                ('H', 'ℋ'),
                ('I', 'ℐ'),
                ('L', 'ℒ'),
                ('M', 'ℳ'),
                ('R', 'ℛ'),
                ('e', 'ℯ'),
                ('g', 'ℊ'),
                ('o', 'ℴ'),
            ],
        ),
        "mathfrak" => (
            Some(0x1D504),
            None,
            None,
            &[('C', 'ℭ'), ('H', 'ℌ'), ('I', 'ℑ'), ('R', 'ℜ'), ('Z', 'ℨ')],
        ),
        "mathbb" => (
            Some(0x1D538),
            Some(0x1D7D8),
            None,
            &[
                ('C', 'ℂ'),
                ('H', 'ℍ'),
                ('N', 'ℕ'),
                ('P', 'ℙ'),
                ('Q', 'ℚ'),
                ('R', 'ℝ'),
                ('Z', 'ℤ'),
            ],
        ),
        "mathsf" => (Some(0x1D5A0), Some(0x1D7E2), None, &[]),
        "mathtt" => (Some(0x1D670), Some(0x1D7F6), None, &[]),
        _ => (None, None, None, &[]),
    };
    if let Some(&(_, to)) = holes.iter().find(|(from, _)| *from == c) {
        return to;
    }
    let code = u32::from(c);
    let set = match c {
        'A'..='Z' => latin.map(|at| at + code - u32::from('A')),
        'a'..='z' => latin.map(|at| at + 26 + code - u32::from('a')),
        '0'..='9' => digits.map(|at| at + code - u32::from('0')),
        'Α'..='Ω' => greek.map(|at| at + code - 0x391),
        'α'..='ω' => greek.map(|at| at + 26 + code - 0x3B1),
        'ϵ' | 'ϑ' | 'ϰ' | 'ϕ' | 'ϱ' | 'ϖ' => greek.map(|at| {
            let after = ['ϵ', 'ϑ', 'ϰ', 'ϕ', 'ϱ', 'ϖ']
                .iter()
                .position(|&v| v == c)
                .unwrap_or(0) as u32;
            at + 52 + after
        }),
        _ => None,
    };
    set.and_then(char::from_u32).unwrap_or(c)
}

/// Letters set in the face `name` names: `\mathbb`, `\mathbf` and the rest.
pub(super) fn restyle(name: &str, nodes: Vec<Node>) -> Vec<Node> {
    nodes
        .into_iter()
        .map(|node| match node {
            Node::Atom(text, class) => {
                Node::Atom(text.chars().map(|c| face(name, c)).collect(), class)
            }
            Node::Group(inner) => Node::Group(restyle(name, inner)),
            Node::Scripts(base, sub, sup) => {
                let base = restyle(name, vec![*base]).pop().expect("one in, one out");
                Node::Scripts(Box::new(base), sub, sup)
            }
            other => other,
        })
        .collect()
}

pub(super) fn symbol(name: &str) -> Option<(&'static str, Class)> {
    use Class::*;
    Some(match name {
        // Greek.
        "alpha" => ("α", Ord),
        "beta" => ("β", Ord),
        "gamma" => ("γ", Ord),
        "delta" => ("δ", Ord),
        "epsilon" => ("ϵ", Ord),
        "varepsilon" => ("ε", Ord),
        "zeta" => ("ζ", Ord),
        "eta" => ("η", Ord),
        "theta" => ("θ", Ord),
        "vartheta" => ("ϑ", Ord),
        "iota" => ("ι", Ord),
        "kappa" => ("κ", Ord),
        "lambda" => ("λ", Ord),
        "mu" => ("μ", Ord),
        "nu" => ("ν", Ord),
        "xi" => ("ξ", Ord),
        "omicron" => ("ο", Ord),
        "pi" => ("π", Ord),
        "varpi" => ("ϖ", Ord),
        "rho" => ("ρ", Ord),
        "varrho" => ("ϱ", Ord),
        "sigma" => ("σ", Ord),
        "varsigma" => ("ς", Ord),
        "tau" => ("τ", Ord),
        "upsilon" => ("υ", Ord),
        "phi" => ("ϕ", Ord),
        "varphi" => ("φ", Ord),
        "chi" => ("χ", Ord),
        "psi" => ("ψ", Ord),
        "omega" => ("ω", Ord),
        "Gamma" => ("Γ", Ord),
        "Delta" => ("Δ", Ord),
        "Theta" => ("Θ", Ord),
        "Lambda" => ("Λ", Ord),
        "Xi" => ("Ξ", Ord),
        "Pi" => ("Π", Ord),
        "Sigma" => ("Σ", Ord),
        "Upsilon" => ("Υ", Ord),
        "Phi" => ("Φ", Ord),
        "Psi" => ("Ψ", Ord),
        "Omega" => ("Ω", Ord),
        // Large operators.
        "sum" => ("∑", Op),
        "prod" => ("∏", Op),
        "coprod" => ("∐", Op),
        "bigcup" => ("⋃", Op),
        "bigcap" => ("⋂", Op),
        "bigoplus" => ("⨁", Op),
        "bigotimes" => ("⨂", Op),
        "bigvee" => ("⋁", Op),
        "bigwedge" => ("⋀", Op),
        "bigsqcup" => ("⨆", Op),
        "int" => ("∫", Int),
        "iint" => ("∬", Int),
        "iiint" => ("∭", Int),
        "oint" => ("∮", Int),
        // Functions.
        "sin" => ("sin", Fn),
        "cos" => ("cos", Fn),
        "tan" => ("tan", Fn),
        "cot" => ("cot", Fn),
        "sec" => ("sec", Fn),
        "csc" => ("csc", Fn),
        "arcsin" => ("arcsin", Fn),
        "arccos" => ("arccos", Fn),
        "arctan" => ("arctan", Fn),
        "sinh" => ("sinh", Fn),
        "cosh" => ("cosh", Fn),
        "tanh" => ("tanh", Fn),
        "coth" => ("coth", Fn),
        "log" => ("log", Fn),
        "ln" => ("ln", Fn),
        "lg" => ("lg", Fn),
        "exp" => ("exp", Fn),
        "det" => ("det", Fn),
        "dim" => ("dim", Fn),
        "ker" => ("ker", Fn),
        "hom" => ("hom", Fn),
        "arg" => ("arg", Fn),
        "deg" => ("deg", Fn),
        "gcd" => ("gcd", Fn),
        "Pr" => ("Pr", Fn),
        "lim" => ("lim", Lim),
        "limsup" => ("lim sup", Lim),
        "liminf" => ("lim inf", Lim),
        "max" => ("max", Lim),
        "min" => ("min", Lim),
        "sup" => ("sup", Lim),
        "inf" => ("inf", Lim),
        "argmax" => ("argmax", Lim),
        "argmin" => ("argmin", Lim),
        "mod" | "bmod" => ("mod", Bin),
        // Relations.
        "leq" | "le" => ("≤", Rel),
        "geq" | "ge" => ("≥", Rel),
        "leqq" => ("≦", Rel),
        "geqq" => ("≧", Rel),
        "neq" | "ne" => ("≠", Rel),
        "approx" => ("≈", Rel),
        "equiv" => ("≡", Rel),
        "sim" => ("∼", Rel),
        "simeq" => ("≃", Rel),
        "cong" => ("≅", Rel),
        "propto" => ("∝", Rel),
        "ll" => ("≪", Rel),
        "gg" => ("≫", Rel),
        "in" => ("∈", Rel),
        "notin" => ("∉", Rel),
        "ni" => ("∋", Rel),
        "subset" => ("⊂", Rel),
        "subseteq" => ("⊆", Rel),
        "supset" => ("⊃", Rel),
        "supseteq" => ("⊇", Rel),
        "sqsubseteq" => ("⊑", Rel),
        "to" | "rightarrow" => ("→", Rel),
        "leftarrow" | "gets" => ("←", Rel),
        "Rightarrow" => ("⇒", Rel),
        "Leftarrow" => ("⇐", Rel),
        "leftrightarrow" => ("↔", Rel),
        "Leftrightarrow" => ("⇔", Rel),
        "iff" | "Longleftrightarrow" => ("⟺", Rel),
        "implies" | "Longrightarrow" => ("⟹", Rel),
        "impliedby" | "Longleftarrow" => ("⟸", Rel),
        "longrightarrow" => ("⟶", Rel),
        "longleftarrow" => ("⟵", Rel),
        "mapsto" => ("↦", Rel),
        "hookrightarrow" => ("↪", Rel),
        "uparrow" => ("↑", Rel),
        "downarrow" => ("↓", Rel),
        "nearrow" => ("↗", Rel),
        "searrow" => ("↘", Rel),
        "rightleftharpoons" => ("⇌", Rel),
        "perp" => ("⊥", Rel),
        "parallel" => ("∥", Rel),
        "mid" => ("∣", Rel),
        "models" => ("⊨", Rel),
        "vdash" => ("⊢", Rel),
        "coloneqq" => ("≔", Rel),
        "doteq" => ("≐", Rel),
        "triangleq" => ("≜", Rel),
        "asymp" => ("≍", Rel),
        "prec" => ("≺", Rel),
        "succ" => ("≻", Rel),
        "preceq" => ("⪯", Rel),
        "succeq" => ("⪰", Rel),
        // Binary operators.
        "pm" => ("±", Bin),
        "mp" => ("∓", Bin),
        "times" => ("×", Bin),
        "div" => ("÷", Bin),
        "cdot" => ("·", Bin),
        "ast" => ("∗", Bin),
        "star" => ("⋆", Bin),
        "circ" => ("∘", Bin),
        "bullet" => ("•", Bin),
        "cap" => ("∩", Bin),
        "cup" => ("∪", Bin),
        "setminus" => ("∖", Bin),
        "wedge" | "land" => ("∧", Bin),
        "vee" | "lor" => ("∨", Bin),
        "oplus" => ("⊕", Bin),
        "ominus" => ("⊖", Bin),
        "otimes" => ("⊗", Bin),
        "odot" => ("⊙", Bin),
        "sqcup" => ("⊔", Bin),
        "sqcap" => ("⊓", Bin),
        "uplus" => ("⊎", Bin),
        "diamond" => ("⋄", Bin),
        "triangleleft" => ("◁", Bin),
        "triangleright" => ("▷", Bin),
        // Delimiters.
        "langle" => ("⟨", Open),
        "rangle" => ("⟩", Close),
        "lceil" => ("⌈", Open),
        "rceil" => ("⌉", Close),
        "lfloor" => ("⌊", Open),
        "rfloor" => ("⌋", Close),
        "lvert" => ("|", Open),
        "rvert" => ("|", Close),
        "lVert" => ("‖", Open),
        "rVert" => ("‖", Close),
        "vert" => ("|", Ord),
        "Vert" => ("‖", Ord),
        "lbrack" => ("[", Open),
        "rbrack" => ("]", Close),
        "colon" => (":", Punct),
        // Everything else.
        "infty" => ("∞", Ord),
        "partial" => ("∂", Ord),
        "nabla" => ("∇", Ord),
        "forall" => ("∀", Ord),
        "exists" => ("∃", Ord),
        "nexists" => ("∄", Ord),
        "emptyset" | "varnothing" => ("∅", Ord),
        "neg" | "lnot" => ("¬", Ord),
        "hbar" => ("ℏ", Ord),
        "ell" => ("ℓ", Ord),
        "Re" => ("ℜ", Ord),
        "Im" => ("ℑ", Ord),
        "aleph" => ("ℵ", Ord),
        "wp" => ("℘", Ord),
        "prime" => ("′", Ord),
        "angle" => ("∠", Ord),
        "triangle" => ("△", Ord),
        "square" | "Box" => ("□", Ord),
        "therefore" => ("∴", Ord),
        "because" => ("∵", Ord),
        "ldots" | "dots" | "dotsc" | "dotsb" => ("…", Ord),
        "cdots" => ("⋯", Ord),
        "vdots" => ("⋮", Ord),
        "ddots" => ("⋱", Ord),
        "top" => ("⊤", Ord),
        "bot" => ("⊥", Ord),
        "degree" => ("°", Ord),
        "dagger" => ("†", Ord),
        "ddagger" => ("‡", Ord),
        "checkmark" => ("✓", Ord),
        "imath" => ("ı", Ord),
        "jmath" => ("ȷ", Ord),
        "surd" => ("√", Ord),
        "backslash" => ("\\", Ord),
        "S" => ("§", Ord),
        "clubsuit" => ("♣", Ord),
        "diamondsuit" => ("♢", Ord),
        "heartsuit" => ("♡", Ord),
        "spadesuit" => ("♠", Ord),
        _ => return None,
    })
}

pub(super) fn superscript(c: char) -> Option<char> {
    Some(match upright(c) {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '−' | '-' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'a' => 'ᵃ',
        'b' => 'ᵇ',
        'c' => 'ᶜ',
        'd' => 'ᵈ',
        'e' => 'ᵉ',
        'f' => 'ᶠ',
        'g' => 'ᵍ',
        'h' => 'ʰ',
        'i' => 'ⁱ',
        'j' => 'ʲ',
        'k' => 'ᵏ',
        'l' => 'ˡ',
        'm' => 'ᵐ',
        'n' => 'ⁿ',
        'o' => 'ᵒ',
        'p' => 'ᵖ',
        'r' => 'ʳ',
        's' => 'ˢ',
        't' => 'ᵗ',
        'u' => 'ᵘ',
        'v' => 'ᵛ',
        'w' => 'ʷ',
        'x' => 'ˣ',
        'y' => 'ʸ',
        'z' => 'ᶻ',
        'A' => 'ᴬ',
        'B' => 'ᴮ',
        'D' => 'ᴰ',
        'E' => 'ᴱ',
        'G' => 'ᴳ',
        'H' => 'ᴴ',
        'I' => 'ᴵ',
        'J' => 'ᴶ',
        'K' => 'ᴷ',
        'L' => 'ᴸ',
        'M' => 'ᴹ',
        'N' => 'ᴺ',
        'O' => 'ᴼ',
        'P' => 'ᴾ',
        'R' => 'ᴿ',
        'T' => 'ᵀ',
        'U' => 'ᵁ',
        'V' => 'ⱽ',
        'W' => 'ᵂ',
        'α' => 'ᵅ',
        'β' => 'ᵝ',
        'γ' => 'ᵞ',
        'δ' => 'ᵟ',
        'ε' | 'ϵ' => 'ᵋ',
        'θ' => 'ᶿ',
        'φ' | 'ϕ' => 'ᵠ',
        'χ' => 'ᵡ',
        '′' => '′',
        '∗' => '*',
        ',' => ',',
        _ => return None,
    })
}

pub(super) fn subscript(c: char) -> Option<char> {
    Some(match upright(c) {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '−' | '-' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        'a' => 'ₐ',
        'e' => 'ₑ',
        'h' => 'ₕ',
        'i' => 'ᵢ',
        'j' => 'ⱼ',
        'k' => 'ₖ',
        'l' => 'ₗ',
        'm' => 'ₘ',
        'n' => 'ₙ',
        'o' => 'ₒ',
        'p' => 'ₚ',
        'r' => 'ᵣ',
        's' => 'ₛ',
        't' => 'ₜ',
        'u' => 'ᵤ',
        'v' => 'ᵥ',
        'x' => 'ₓ',
        'β' => 'ᵦ',
        'γ' => 'ᵧ',
        'ρ' => 'ᵨ',
        'φ' | 'ϕ' => 'ᵩ',
        'χ' => 'ᵪ',
        ',' => ',',
        _ => return None,
    })
}
