use super::*;

#[test]
fn math_in_a_line_is_set_in_unicode() {
    let cases = [
        ("E = mc^2", "E = mc²"),
        ("a^2+b^2=c^2", "a² + b² = c²"),
        ("x_i", "xᵢ"),
        ("x_{n+1}", "xₙ₊₁"),
        ("\\alpha+\\beta\\leq\\gamma", "α + β ≤ γ"),
        ("\\frac{1}{2}", "½"),
        ("\\frac{a+b}{c}", "(a + b)/c"),
        ("\\sqrt{2}", "√2"),
        ("\\sqrt{x+1}", "√(x + 1)"),
        ("e^{i\\pi}", "e^(iπ)"),
        ("-x", "−x"),
        ("f(x) = -1", "f(x) = −1"),
        ("\\sum_{i=1}^{n} i", "∑ᵢ₌₁ⁿ i"),
        ("\\mathbb{R}^n", "ℝⁿ"),
        ("\\sin x", "sin x"),
        ("x \\in A", "x ∈ A"),
        ("\\text{if } x > 0", "if x > 0"),
        ("\\vec{v}", "v\u{20D7}"),
        ("A^T", "Aᵀ"),
        ("\\binom{n}{k}", "ₙCₖ"),
        ("\\lim_{x \\to 0}", "lim_(x→0)"),
        ("\\unknown", "\\unknown"),
        ("a \\not= b", "a ≠ b"),
    ];
    for (tex, set) in cases {
        assert_eq!(inline(tex), set, "{tex}");
    }
}

#[test]
fn display_math_stacks_fractions_and_limits() {
    assert_eq!(display("\\frac{a+b}{2}"), [" a + b", "───────", "   2"]);
    assert_eq!(display("x = \\frac{1}{2}"), ["     1", "x = ───", "     2"]);
    assert_eq!(
        display("\\sum_{i=1}^{n} i"),
        [" n", " ∑  i", "i=1"].map(str::trim_end)
    );
    assert_eq!(display("\\sqrt{x}"), [" _", "√x"]);
    assert_eq!(display("e^{i\\pi}"), [" iπ", "e"]);
    // Tall brackets grow round tall contents.
    assert_eq!(
        display("\\left(\\frac{a}{b}\\right)"),
        ["⎛ a ⎞", "⎜───⎟", "⎝ b ⎠"]
    );
}

#[test]
fn environments_set_their_cells_in_columns() {
    assert_eq!(
        display("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}"),
        ["⎛ a  b ⎞", "⎝ c  d ⎠"]
    );
    assert_eq!(
        display("\\begin{aligned} x &= 1 \\\\ yy &= 22 \\end{aligned}"),
        [" x = 1", "yy = 22"]
    );
    assert_eq!(
        display("|x| = \\begin{cases} x & x \\ge 0 \\\\ -x & x < 0 \\end{cases}"),
        ["|x| = ⎧ x   x ≥ 0", "      ⎩ −x  x < 0"]
    );
    // Rows at the top level line up like `aligned`.
    assert_eq!(display("a &= b \\\\ cc &= d"), [" a = b", "cc = d"]);
}

#[test]
fn broken_input_still_sets_something() {
    for tex in [
        "",
        "}",
        "\\frac{",
        "x^",
        "\\left(",
        "\\begin{matrix} a &",
        "\\sqrt[",
        "{{{",
    ] {
        let _ = inline(tex);
        let _ = display(tex);
    }
}
