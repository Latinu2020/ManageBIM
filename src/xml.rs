//! Escape partajat pentru text XML / HTML (0b.4).
//!
//! Inlocuieste copiile din check.rs, markup.rs, web.rs, app/clash_logic.rs si
//! materialx.rs. Toate scriau aceleasi 4 inlocuiri (`& < > "`); materialx mai
//! adauga `'` -> `&apos;` peste rezultat (vezi materialx.rs).

/// Escapa un sir pentru text / atribute XML / HTML: `&`, `<`, `>`, `"`.
///
/// Apostroful ramane neschimbat: scriitorii HTML (markup.rs, web.rs,
/// clash_logic.rs) nu-l escapau, iar `&apos;` nu e o entitate HTML4. Unde chiar
/// e nevoie de el (MaterialX), apelantul adauga `.replace('\'', "&apos;")`.
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_the_four_characters() {
        assert_eq!(
            escape("a & b < c > d \" e"),
            "a &amp; b &lt; c &gt; d &quot; e"
        );
    }

    #[test]
    fn leaves_plain_text_and_apostrophes_untouched() {
        assert_eq!(escape("plain text"), "plain text");
        // apostroful e lasat intentionat neatins (varianta HTML-safe)
        assert_eq!(escape("it's a test"), "it's a test");
    }

    #[test]
    fn ampersand_is_escaped_first_so_entities_are_not_doubled() {
        assert_eq!(escape("<&>"), "&lt;&amp;&gt;");
    }

    #[test]
    fn materialx_variant_adds_apostrophe() {
        // reproduce exact ce face materialx.rs peste escape()
        let mtlx = |s: &str| escape(s).replace('\'', "&apos;");
        assert_eq!(mtlx("a&'<"), "a&amp;&apos;&lt;");
    }
}
