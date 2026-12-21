use super::*;

#[test]
fn math_in_a_line_is_set_in_unicode() {
    let cases = [
        ("E = mc^2", "𝐸 = 𝑚𝑐²"),
        ("a^2+b^2=c^2", "𝑎² + 𝑏² = 𝑐²"),
        ("x_i", "𝑥ᵢ"),
        ("x_{n+1}", "𝑥ₙ₊₁"),
        ("\\alpha+\\beta\\leq\\gamma", "𝛼 + 𝛽 ≤ 𝛾"),
        ("\\frac{1}{2}", "½"),
        ("\\frac{a+b}{c}", "(𝑎 + 𝑏)/𝑐"),
        ("\\sqrt{2}", "√2"),
        ("\\sqrt{x+1}", "√(𝑥 + 1)"),
        ("e^{i\\pi}", "𝑒^(𝑖𝜋)"),
        ("-x", "−𝑥"),
        ("f(x) = -1", "𝑓(𝑥) = −1"),
        ("\\sum_{i=1}^{n} i", "∑ᵢ₌₁ⁿ 𝑖"),
        ("\\mathbb{R}^n", "ℝⁿ"),
        ("\\sin x", "sin 𝑥"),
        ("x \\in A", "𝑥 ∈ 𝐴"),
        ("\\text{if } x > 0", "if 𝑥 > 0"),
        ("\\vec{v}", "𝑣\u{20D7}"),
        ("A^T", "𝐴ᵀ"),
        ("\\binom{n}{k}", "ₙCₖ"),
        ("\\lim_{x \\to 0}", "lim_(𝑥→0)"),
        ("\\unknown", "\\unknown"),
        ("a \\not= b", "𝑎 ≠ 𝑏"),
    ];
    for (tex, set) in cases {
        assert_eq!(inline(tex), set, "{tex}");
    }
}

#[test]
fn letters_take_the_faces_tex_gives_them() {
    let cases = [
        // Quantities in italic; Planck's h where Unicode keeps it.
        ("h\\nu", "ℎ𝜈"),
        // Greek capitals, numbers, names and text stand upright.
        ("\\Gamma(2)", "Γ(2)"),
        ("\\mathrm{d}x", "d𝑥"),
        ("\\log y", "log 𝑦"),
        ("\\text{area}", "area"),
        // The faces, every letter of them.
        ("\\mathbf{v} \\cdot \\mathbf{F}", "𝐯 · 𝐅"),
        ("\\mathbb{E}[X] + \\mathbb{R} + \\mathbb{1}", "𝔼[𝑋] + ℝ + 𝟙"),
        ("\\mathcal{L} + \\mathcal{O}", "ℒ + 𝒪"),
        ("\\mathfrak{g} + \\mathfrak{R}", "𝔤 + ℜ"),
        ("\\boldsymbol{\\mu} + \\mathit{\\Gamma}", "𝝁 + 𝛤"),
        ("\\mathsf{T} + \\mathtt{x}", "𝖳 + 𝚡"),
        ("\\mathbf{x_1}", "𝐱₁"),
        // Scripts read the letter, whatever its face.
        ("x^a + y_j", "𝑥ᵃ + 𝑦ⱼ"),
    ];
    for (tex, set) in cases {
        assert_eq!(inline(tex), set, "{tex}");
    }
}

#[test]
fn display_math_stacks_fractions_and_limits() {
    assert_eq!(display("\\frac{a+b}{2}"), [" 𝑎 + 𝑏", "───────", "   2"]);
    assert_eq!(display("x = \\frac{1}{2}"), ["     1", "𝑥 = ───", "     2"]);
    assert_eq!(
        display("\\sum_{i=1}^{n} i"),
        [" 𝑛", " ∑  𝑖", "𝑖=1"].map(str::trim_end)
    );
    assert_eq!(display("e^{i\\pi}"), [" 𝑖𝜋", "𝑒"]);
    // Tall brackets grow round tall contents.
    assert_eq!(
        display("\\left(\\frac{a}{b}\\right)"),
        ["⎛ 𝑎 ⎞", "⎜───⎟", "⎝ 𝑏 ⎠"]
    );
}

#[test]
fn roots_are_drawn_under_a_bar() {
    // One character needs no bar.
    assert_eq!(display("\\sqrt{x}"), ["√𝑥"]);
    // The radical rises from its hook to a bar over the whole.
    assert_eq!(display("\\sqrt{x+1}"), ["  ______", "╲╱ 𝑥 + 1"]);
    assert_eq!(display("\\sqrt[3]{x}"), ["3 __", "╲╱ 𝑥"]);
    // Taller contents make it climb a column a row.
    assert_eq!(
        display("\\sqrt{\\frac{a}{b}}"),
        ["    ____", "   ╱  𝑎", "  ╱  ───", "╲╱    𝑏"]
    );
}

#[test]
fn integral_signs_grow_to_their_integrand() {
    assert_eq!(display("\\int_0^1 f(x)\\,dx"), ["⌠1", "⎮  𝑓(𝑥) 𝑑𝑥", "⌡0"]);
    assert_eq!(
        display("\\int \\frac{1}{x} dx"),
        ["⌠  1", "⎮ ───𝑑𝑥", "⌡  𝑥"]
    );
    // Up to the relation: what stands after it does not count.
    assert_eq!(
        display("\\iint f = \\frac{a}{b}"),
        ["⌠⌠      𝑎", "⎮⎮ 𝑓 = ───", "⌡⌡      𝑏"]
    );
    // A sign that has no pieces stays one sign, its limits beside it.
    assert_eq!(display("\\oint_C f"), ["∮  𝑓", " 𝐶"]);
}

#[test]
fn environments_set_their_cells_in_columns() {
    assert_eq!(
        display("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}"),
        ["⎛ 𝑎  𝑏 ⎞", "⎝ 𝑐  𝑑 ⎠"]
    );
    assert_eq!(
        display("\\begin{aligned} x &= 1 \\\\ yy &= 22 \\end{aligned}"),
        [" 𝑥 = 1", "𝑦𝑦 = 22"]
    );
    assert_eq!(
        display("|x| = \\begin{cases} x & x \\ge 0 \\\\ -x & x < 0 \\end{cases}"),
        ["|𝑥| = ⎧ 𝑥   𝑥 ≥ 0", "      ⎩ −𝑥  𝑥 < 0"]
    );
    // Rows at the top level line up like `aligned`.
    assert_eq!(display("a &= b \\\\ cc &= d"), [" 𝑎 = 𝑏", "𝑐𝑐 = 𝑑"]);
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
        "\\sqrt[n+1]{\\frac{a}{b}}",
        "\\int_{\\frac{1}{2}}^{\\frac{3}{4}}",
        "{{{",
    ] {
        let _ = inline(tex);
        let _ = display(tex);
    }
}
