/// One place in R code that names a package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageUse {
    pub package: String,
    pub line: usize,
}

/// The packages R code names, in the order they appear: `pkg::name`,
/// `pkg:::name`, and the packages in `box::use(...)`. Comments and strings
/// are skipped.
///
/// A `box::use` item that starts with a dot, or has a `/` before any `[`,
/// is a module path rather than a package, and is skipped.
pub fn packages_in(text: &str) -> Vec<PackageUse> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    let mut line = 1;

    while at < chars.len() {
        let ch = chars[at];
        if ch == '\n' {
            line += 1;
            at += 1;
        } else if ch == '#' {
            at = skip_comment(&chars, at);
        } else if is_quote(ch) {
            let end = skip_quoted(&chars, at);
            line += newlines(&chars[at..end]);
            at = end;
        } else if starts_identifier(ch) {
            let start = at;
            at = end_of_identifier(&chars, at);
            let word: String = chars[start..at].iter().collect();

            let raw_prefix = word == "r" || word == "R";
            if raw_prefix && chars.get(at).is_some_and(|next| matches!(next, '"' | '\'')) {
                if let Some(end) = skip_raw_string(&chars, at) {
                    line += newlines(&chars[at..end]);
                    at = end;
                }
                continue;
            }

            let colons = if chars[at..].starts_with(&[':', ':', ':']) {
                3
            } else if chars[at..].starts_with(&[':', ':']) {
                2
            } else {
                continue;
            };
            let element = start > 0 && matches!(chars[start - 1], '$' | '@');
            at += colons;
            if element {
                continue;
            }

            if word == "box" {
                let name_end = end_of_identifier(&chars, at);
                let open = skip_blanks(&chars, name_end);
                let is_use = chars[at..name_end].iter().collect::<String>() == "use";
                if is_use && chars.get(open) == Some(&'(') {
                    let (imports, end) = box_imports(&chars, open, line);
                    found.extend(imports);
                    line += newlines(&chars[open..end]);
                    at = end;
                }
                continue;
            }
            found.push(PackageUse { package: word, line });
        } else {
            at += 1;
        }
    }
    found
}

/// The packages in one `box::use(...)` call, where `open` is the index of
/// its `(`. Returns them and the index just past the closing `)`.
fn box_imports(chars: &[char], open: usize, first_line: usize) -> (Vec<PackageUse>, usize) {
    let mut imports = Vec::new();
    let mut item = String::new();
    let mut item_line = first_line;
    let mut line = first_line;
    let mut depth = 0usize;
    let mut at = open + 1;

    while at < chars.len() {
        let ch = chars[at];
        match ch {
            '#' => {
                at = skip_comment(chars, at);
                continue;
            }
            '"' | '\'' | '`' => {
                let end = skip_quoted(chars, at);
                item.extend(&chars[at..end]);
                line += newlines(&chars[at..end]);
                at = end;
                continue;
            }
            '(' | '[' => depth += 1,
            ']' => depth = depth.saturating_sub(1),
            ')' if depth == 0 => {
                push_import(&mut item, item_line, &mut imports);
                return (imports, at + 1);
            }
            ')' => depth -= 1,
            ',' if depth == 0 => {
                push_import(&mut item, item_line, &mut imports);
                at += 1;
                continue;
            }
            '\n' => line += 1,
            _ => {}
        }
        if item.trim().is_empty() && !ch.is_whitespace() {
            item_line = line;
        }
        item.push(ch);
        at += 1;
    }
    push_import(&mut item, item_line, &mut imports);
    (imports, chars.len())
}

fn push_import(item: &mut String, line: usize, imports: &mut Vec<PackageUse>) {
    if let Some(package) = import_package(item) {
        imports.push(PackageUse { package, line });
    }
    item.clear();
}

/// The package a `box::use` item names, or `None` for a module path.
/// `alias = pkg[a, b]` and `pkg` both give `pkg`.
fn import_package(item: &str) -> Option<String> {
    let mut path = item.trim();
    let bracket = path.find('[');
    let alias = path.find('=').filter(|&equals| bracket.is_none_or(|open| equals < open));
    if let Some(equals) = alias {
        path = path[equals + 1..].trim();
    }
    let head = path.split('[').next().unwrap_or("").trim();
    if head.is_empty() || head.starts_with('.') || head.contains('/') {
        return None;
    }
    let end = head
        .find(|ch: char| !(ch.is_alphanumeric() || ch == '.' || ch == '_'))
        .unwrap_or(head.len());
    (end > 0).then(|| head[..end].to_owned())
}

fn is_quote(ch: char) -> bool {
    matches!(ch, '"' | '\'' | '`')
}

fn starts_identifier(ch: char) -> bool {
    ch.is_alphabetic() || ch == '.'
}

fn end_of_identifier(chars: &[char], from: usize) -> usize {
    let mut at = from;
    while at < chars.len() && (chars[at].is_alphanumeric() || matches!(chars[at], '.' | '_')) {
        at += 1;
    }
    at
}

fn skip_blanks(chars: &[char], from: usize) -> usize {
    let mut at = from;
    while at < chars.len() && matches!(chars[at], ' ' | '\t') {
        at += 1;
    }
    at
}

fn newlines(chars: &[char]) -> usize {
    chars.iter().filter(|&&ch| ch == '\n').count()
}

/// The index of the newline that ends the comment, or the end of the text.
fn skip_comment(chars: &[char], from: usize) -> usize {
    let mut at = from;
    while at < chars.len() && chars[at] != '\n' {
        at += 1;
    }
    at
}

/// The index just past the closing quote of the string at `from`.
fn skip_quoted(chars: &[char], from: usize) -> usize {
    let quote = chars[from];
    let mut at = from + 1;
    while at < chars.len() {
        if chars[at] == '\\' {
            at += 2;
        } else if chars[at] == quote {
            return at + 1;
        } else {
            at += 1;
        }
    }
    chars.len()
}

/// The index just past a raw string such as `r"(text)"` or `R'--[text]--'`,
/// where `quote_at` is the index of its opening quote. `None` when the
/// opening is not a raw string's.
fn skip_raw_string(chars: &[char], quote_at: usize) -> Option<usize> {
    let quote = chars[quote_at];
    let mut at = quote_at + 1;
    let mut dashes = 0;
    while chars.get(at) == Some(&'-') {
        dashes += 1;
        at += 1;
    }
    let close = match chars.get(at)? {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        _ => return None,
    };
    at += 1;
    while at < chars.len() {
        if chars[at] == close {
            let mut end = at + 1;
            let mut seen = 0;
            while seen < dashes && chars.get(end) == Some(&'-') {
                end += 1;
                seen += 1;
            }
            if seen == dashes && chars.get(end) == Some(&quote) {
                return Some(end + 1);
            }
        }
        at += 1;
    }
    Some(chars.len())
}
