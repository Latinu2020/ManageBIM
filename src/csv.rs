//! The one CSV reader of the application (RFC 4180): fields in double quotes may hold the separator, line
//! breaks and `""` (a literal quote); the text is read as UTF-8 characters, never byte by byte (that broke the
//! diacritics); CR LF and LF line ends; a UTF-8 BOM at the start is skipped. Empty lines are dropped.

/// All the rows of a CSV text, split by `sep`.
pub fn parse(text: &str, sep: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut it = text.trim_start_matches('\u{feff}').chars().peekable();
    let end_row = |row: &mut Vec<String>, cur: &mut String, rows: &mut Vec<Vec<String>>| {
        row.push(std::mem::take(cur));
        if row.iter().any(|c| !c.trim().is_empty()) {
            rows.push(std::mem::take(row));
        } else {
            row.clear();
        }
    };
    while let Some(c) = it.next() {
        match c {
            '"' if quoted && it.peek() == Some(&'"') => {
                cur.push('"');
                it.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => row.push(std::mem::take(&mut cur)),
            '\r' if !quoted && it.peek() == Some(&'\n') => {}
            '\n' | '\r' if !quoted => end_row(&mut row, &mut cur, &mut rows),
            c => cur.push(c),
        }
    }
    if !cur.is_empty() || !row.is_empty() {
        end_row(&mut row, &mut cur, &mut rows);
    }
    rows
}

/// One CSV line (no line breaks inside), split by `sep`; an empty line gives one empty field.
pub fn parse_line(line: &str, sep: char) -> Vec<String> {
    let mut rows = parse(line, sep);
    if rows.is_empty() {
        vec![String::new()]
    } else {
        rows.swap_remove(0)
    }
}

/// The rows of a CSV whose separator is detected from the first line that has one (`;`, tab or `,`): Excel saves with `;` in
/// European locales, `,` in US; XLSX exports use tab. A column header without a separator falls back to `;`.
pub fn parse_auto(text: &str) -> Vec<Vec<String>> {
    let first = text
        .trim_start_matches('\u{feff}')
        .lines()
        .find(|l| l.contains([';', '\t', ',']))
        .unwrap_or("");
    // on a tie the last one wins
    let sep = [',', '\t', ';']
        .into_iter()
        .max_by_key(|c| first.matches(*c).count())
        .unwrap_or(';');
    parse(text, sep)
}

/// `;` when the line has semicolons, at least as many as commas (European Excel, where `,` is the decimal mark),
/// otherwise `,`. Quoted text is not counted.
pub fn guess_sep(line: &str) -> char {
    let (mut semi, mut comma, mut quoted) = (0, 0, false);
    for c in line.chars() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => semi += 1,
            ',' if !quoted => comma += 1,
            _ => {}
        }
    }
    if semi > 0 && semi >= comma {
        ';'
    } else {
        ','
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_without_separator_does_not_hide_it() {
        assert_eq!(
            parse_auto("Matrix\na;b"),
            vec![vec!["Matrix"], vec!["a", "b"]]
        );
        assert_eq!(parse_auto("a,b"), vec![vec!["a", "b"]]);
    }

    #[test]
    fn diacritics_and_quotes_survive() {
        let rows = parse(
            "\u{feff}Nume;Tip\r\n\"Perete ăîșțâ\";\"Ușă \"\"dublă\"\"; vitrată\"\r\n",
            ';',
        );
        assert_eq!(
            rows,
            vec![
                vec!["Nume", "Tip"],
                vec!["Perete ăîșțâ", "Ușă \"dublă\"; vitrată"]
            ]
        );
    }

    #[test]
    fn a_quoted_field_may_span_lines_and_empty_lines_are_dropped() {
        let rows = parse("a,\"line 1\nline 2\"\n\n,\nb,c", ',');
        assert_eq!(rows, vec![vec!["a", "line 1\nline 2"], vec!["b", "c"]]);
    }

    #[test]
    fn empty_fields_are_kept() {
        assert_eq!(parse("a,,c,\n", ','), vec![vec!["a", "", "c", ""]]);
        assert_eq!(parse_line("", ';'), vec![""]);
        assert_eq!(parse_line("x;\"y;z\"", ';'), vec!["x", "y;z"]);
    }

    #[test]
    fn the_separator_is_guessed_outside_quotes() {
        assert_eq!(guess_sep("a;b;c"), ';');
        assert_eq!(guess_sep("a,b,c"), ',');
        assert_eq!(guess_sep("\"x;y;z\",1"), ',');
        assert_eq!(guess_sep("Wall;3,5;2,0"), ';');
    }
}
