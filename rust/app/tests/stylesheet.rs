//! The bundled stylesheet must parse as written. An unclosed block (a lost
//! `}` in a merge) silently scopes every later rule inside it: critique 8
//! found most of critique 7's CSS living inside a reduced-motion @media.

#[test]
fn style_css_braces_balance() {
    let css = include_str!("../assets/style.css");
    let mut depth: i64 = 0;
    let mut line = 1;
    let mut opened_at = Vec::new();
    let mut chars = css.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' => line += 1,
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = ' ';
                for c in chars.by_ref() {
                    if c == '\n' {
                        line += 1;
                    }
                    if prev == '*' && c == '/' {
                        break;
                    }
                    prev = c;
                }
            }
            '"' | '\'' => {
                for s in chars.by_ref() {
                    if s == c {
                        break;
                    }
                }
            }
            '{' => {
                depth += 1;
                opened_at.push(line);
            }
            '}' => {
                depth -= 1;
                assert!(depth >= 0, "style.css: extra `}}` at line {line}");
                opened_at.pop();
            }
            _ => {}
        }
    }
    assert_eq!(depth, 0, "style.css: `{{` never closed, opened at line(s) {opened_at:?}");
}
