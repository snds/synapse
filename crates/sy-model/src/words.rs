//! Word forms for integrations (skill order spec, section 2): the normal form that a name, a
//! phrase or a "not for" phrase is compared in. "Generative UIs" and "generative-UI" are one
//! phrase; "generic UI" is another.
//!
//! The workspace's own triggers keep exact rules, in `sy_route::matching`.

/// British spelling, American spelling: both as the normal form writes them.
const SPELLINGS: [(&str, &str); 11] = [
    ("colour", "color"),
    ("behaviour", "behavior"),
    ("favourit", "favorit"),
    ("centr", "center"),
    ("grey", "gray"),
    ("licenc", "licens"),
    ("catalogu", "catalog"),
    ("organis", "organiz"),
    ("customis", "customiz"),
    ("optimis", "optimiz"),
    ("visualis", "visualiz"),
];

/// Two word forms count as nearly the same when one starts the other and the shorter has this many
/// letters.
const LOOSE: usize = 6;

/// One word of a text: its normal form, and where it is, in bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub form: String,
    pub start: usize,
    pub end: usize,
}

/// A text's words in normal form.
pub fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let splits =
        |c: char| c.is_whitespace() || matches!(c, '-' | '_' | '/' | '\u{2013}' | '\u{2014}');
    let mut from = 0;
    let ends = text.char_indices().filter(|(_, c)| splits(*c));
    let ends = ends.map(|(i, c)| (i, i + c.len_utf8()));
    for (end, next) in ends.chain([(text.len(), text.len())]) {
        let (start, bare) = strip(text, from, end);
        if !bare.is_empty() {
            out.push(Word {
                form: form(bare),
                start,
                end: start + bare.len(),
            });
        }
        from = next;
    }
    out
}

/// The normal form of a text, as its words.
pub fn forms(text: &str) -> Vec<String> {
    words(text).into_iter().map(|w| w.form).collect()
}

/// A word without the punctuation at its ends. `+` and `#` stay, and so does a dot that starts it:
/// "C++", "C#" and ".NET" aren't "c" and "net".
fn strip(text: &str, start: usize, end: usize) -> (usize, &str) {
    let keep = |c: char| c.is_alphanumeric() || c == '+' || c == '#';
    let raw = &text[start..end];
    let tail = raw.trim_end_matches(|c| !keep(c));
    let bare = tail.trim_start_matches(|c| !keep(c));
    let mut at = tail.len() - bare.len();
    if tail[..at].ends_with('.') && bare.starts_with(char::is_alphanumeric) {
        at -= 1;
    }
    (start + at, &tail[at..])
}

fn form(word: &str) -> String {
    let mut w = word.replace(['\u{2019}', '\u{2018}'], "'");
    // "UIs" is the plural of an acronym.
    if let Some(short) = w.strip_suffix('s') {
        let caps = short.chars().rev().take_while(|c| c.is_uppercase()).count();
        if caps >= 2 {
            w = short.to_owned();
        }
    }
    let w = stem(singular(&w.to_lowercase()));
    let american = SPELLINGS.iter().find(|(b, _)| *b == w);
    american.map_or(w, |(_, a)| (*a).to_owned())
}

fn len(w: &str) -> usize {
    w.chars().count()
}

fn singular(w: &str) -> &str {
    if len(w) <= 3 {
        return w;
    }
    if let Some(s) = w.strip_suffix("es")
        && ["s", "x", "z", "ch", "sh"].iter().any(|e| s.ends_with(e))
    {
        return s;
    }
    let stays = ["ss", "us", "is", "as", "os"]
        .iter()
        .any(|e| w.ends_with(e));
    match w.strip_suffix('s') {
        Some(s) if !stays => s,
        _ => w,
    }
}

fn stem(w: &str) -> String {
    let cut = ["ing", "ed"].iter().find_map(|e| w.strip_suffix(e));
    let mut out = match cut.filter(|s| len(s) >= 4) {
        Some(s) => undouble(s).to_owned(),
        None => match (w.strip_suffix("ie"), w.strip_suffix('e')) {
            (Some(s), _) => format!("{s}i"),
            (None, Some(s)) if len(s) >= 4 => s.to_owned(),
            _ => w.to_owned(),
        },
    };
    if len(&out) >= 4 && out.ends_with('y') {
        out.pop();
        out.push('i');
    }
    out
}

fn undouble(w: &str) -> &str {
    let mut last = w.chars().rev();
    match (last.next(), last.next()) {
        (Some(a), Some(b)) if a == b && !matches!(a, 'l' | 's' | 'z') && len(w) > 4 => {
            &w[..w.len() - a.len_utf8()]
        }
        _ => w,
    }
}

/// Where a phrase's words appear in a request's, next to each other and in order: the first word
/// and the one after the last.
pub fn find(phrase: &[String], request: &[Word]) -> Vec<(usize, usize)> {
    find_by(phrase, request, |a, b| a == b)
}

/// Where a phrase nearly appears: every word in order, at least one of them only by its start.
/// It is never a match. It can only lead to a question.
pub fn find_loose(phrase: &[String], request: &[Word]) -> Vec<(usize, usize)> {
    let near = |a: &str, b: &str| {
        a == b || (len(a).min(len(b)) >= LOOSE && (a.starts_with(b) || b.starts_with(a)))
    };
    let exact = find(phrase, request);
    let mut all = find_by(phrase, request, near);
    all.retain(|at| !exact.contains(at));
    all
}

fn find_by(
    phrase: &[String],
    request: &[Word],
    same: impl Fn(&str, &str) -> bool,
) -> Vec<(usize, usize)> {
    if phrase.is_empty() {
        return Vec::new();
    }
    let runs = request.windows(phrase.len()).enumerate();
    runs.filter(|(_, run)| run.iter().zip(phrase).all(|(w, p)| same(&w.form, p)))
        .map(|(i, _)| (i, i + phrase.len()))
        .collect()
}
