//! toml (ALS-D8, C-486): `toml.parse` reads a TOML 1.0.0 document into a
//! `Value`. Written from the chapter and TOML 1.0.0: tables are objects in
//! document order, the four kinds of string are strings, integers in any
//! base are Int, floats (`inf`, `nan` too) are Float, booleans are Bool, and
//! the four kinds of date and time are strings as RFC 3339 writes them (`T`
//! between date and time, `Z` in capitals, the rest as written). A document
//! TOML 1.0.0 does not allow is the err `toml: <what> at line L, column C`,
//! the column counted in characters, and never a partial Value.
//!
//! A table is added to only the way it was made. The kinds of a place:
//!   1 named only as the parent of a header, 2 made by dotted keys,
//!   3 defined by a header, 4 an inline table, 5 an array of tables,
//!   6 a value, 7 an inline array.
//! Places are named by their keys, each length-prefixed, and an element of an
//! array of tables by its index; the keys are listed as they are read and the
//! tree is made at the end, each table in the order its keys were written.
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::eval::{Flow, Interp};
use crate::value::{Dyn, Value};

pub const TOML_FNS: &[&str] = &["toml.parse"];

/// The deepest an array or an inline table may nest, as for JSON.
const MAX_DEPTH: usize = 1000;

pub fn call_toml(_it: &mut Interp, name: &str, args: Vec<Value>) -> Option<Result<Value, Flow>> {
    if !TOML_FNS.contains(&name) {
        return None;
    }
    if args.len() != 1 {
        return Some(Err(Flow::Fatal(format!(
            "{name}: expected 1 argument(s), got {}",
            args.len()
        ))));
    }
    let text = match &args[0] {
        Value::Str(s) => s.clone(),
        other => {
            return Some(Err(Flow::Abstain {
                class: "semantics:type-mismatch".into(),
                reason: format!("{name}: expected String, got {}", other.type_name()),
            }))
        }
    };
    Some(Ok(match parse(text.as_bytes()) {
        Ok(d) => Value::Ok(Rc::new(Value::Dyn(d))),
        Err(e) => Value::Err(Rc::new(Value::str(&e))),
    }))
}

type Place = Vec<(Vec<u8>, i64)>;

/// the tables a dotted key or a header makes on the way: (where, key, kind)
type Made = Vec<(Place, Vec<u8>, u8)>;

struct Entry {
    depth: usize,
    parent: Vec<u8>,
    seq: usize,
    key: Vec<u8>,
    name: Vec<u8>,
    kind: u8,
    v: Dyn,
}

#[derive(Default)]
struct Doc {
    kinds: BTreeMap<Vec<u8>, u8>,
    counts: BTreeMap<Vec<u8>, i64>,
    entries: Vec<Entry>,
}

struct R<'a> {
    b: &'a [u8],
}

fn digit(c: i32) -> bool {
    (48..=57).contains(&c)
}

fn bare(c: i32) -> bool {
    (65..=90).contains(&c) || (97..=122).contains(&c) || digit(c) || c == 95 || c == 45
}

/// every control character but the tab, and DEL
fn control(c: i32) -> bool {
    ((0..32).contains(&c) && c != 9) || c == 127
}

fn hex(c: i32) -> i32 {
    if digit(c) {
        c - 48
    } else if (65..=70).contains(&c) {
        c - 55
    } else if (97..=102).contains(&c) {
        c - 87
    } else {
        -1
    }
}

fn name_of(place: &[(Vec<u8>, i64)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (k, i) in place {
        if *i < 0 {
            out.push(b'k');
            out.extend_from_slice(dec(k.len() as i64).as_bytes());
            out.push(b':');
            out.extend_from_slice(k);
        } else {
            out.push(b'i');
            out.extend_from_slice(dec(*i).as_bytes());
            out.push(b';');
        }
    }
    out
}

fn dec(n: i64) -> String {
    if n == 0 {
        return "0".into();
    }
    let mut v = n.unsigned_abs();
    let mut digits = Vec::new();
    while v > 0 {
        digits.push(b'0' + (v % 10) as u8);
        v /= 10;
    }
    if n < 0 {
        digits.push(b'-');
    }
    digits.reverse();
    String::from_utf8(digits).unwrap_or_default()
}

fn dotted(keys: &[Vec<u8>]) -> String {
    let mut out = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        if i > 0 {
            out.push(b'.');
        }
        out.extend_from_slice(k);
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn kind_name(kind: u8) -> &'static str {
    match kind {
        6 => "value",
        5 | 7 => "array",
        _ => "table",
    }
}

fn text(b: &[u8], from: usize, to: usize) -> Vec<u8> {
    b[from.min(b.len())..to.min(b.len())].to_vec()
}

fn utf8(v: Vec<u8>) -> Rc<str> {
    Rc::from(String::from_utf8_lossy(&v).as_ref())
}

impl<'a> R<'a> {
    fn n(&self) -> usize {
        self.b.len()
    }

    fn at(&self, p: usize) -> i32 {
        self.b.get(p).map(|&c| c as i32).unwrap_or(-1)
    }

    /// "toml: <what> at line L, column C", the column counted in characters
    fn err(&self, p: usize, what: &str) -> String {
        let mut line = 1;
        let mut col = 1;
        for i in 0..p.min(self.n()) {
            let c = self.b[i];
            if c == 10 {
                line += 1;
                col = 1;
            } else if !(128..192).contains(&c) {
                col += 1;
            }
        }
        format!("toml: {what} at line {}, column {}", dec(line), dec(col))
    }

    fn ws(&self, mut p: usize) -> usize {
        while p < self.n() && (self.at(p) == 32 || self.at(p) == 9) {
            p += 1;
        }
        p
    }

    /// spaces, an optional comment, and the end of the line or document
    fn eol(&self, p0: usize) -> Result<usize, String> {
        let mut p = self.ws(p0);
        if self.at(p) == 35 {
            p += 1;
            while p < self.n() && self.at(p) != 10 && self.at(p) != 13 {
                if control(self.at(p)) {
                    return Err(self.err(p, "a control character in a comment"));
                }
                p += 1;
            }
        }
        let c = self.at(p);
        if c < 0 {
            Ok(self.n())
        } else if c == 10 {
            Ok(p + 1)
        } else if c == 13 && self.at(p + 1) == 10 {
            Ok(p + 2)
        } else if c == 13 {
            Err(self.err(p, "a carriage return not followed by a line feed"))
        } else {
            Err(self.err(p, "expected the end of the line"))
        }
    }

    /// spaces, tabs, newlines and comments, as an array holds between values
    fn blank(&self, mut p: usize) -> Result<usize, String> {
        loop {
            p = self.ws(p);
            let c = self.at(p);
            if c == 10 || c == 13 || c == 35 {
                p = self.eol(p)?;
            } else {
                return Ok(p);
            }
        }
    }

    fn key(&self, p0: usize) -> Result<(Vec<Vec<u8>>, usize), String> {
        let mut keys = Vec::new();
        let mut p = self.ws(p0);
        loop {
            let (k, q) = self.simple_key(p)?;
            keys.push(k);
            let r = self.ws(q);
            if self.at(r) == 46 {
                p = self.ws(r + 1);
            } else {
                return Ok((keys, r));
            }
        }
    }

    fn simple_key(&self, p: usize) -> Result<(Vec<u8>, usize), String> {
        let c = self.at(p);
        if c == 34 {
            if self.at(p + 1) == 34 && self.at(p + 2) == 34 {
                Err(self.err(p, "a key cannot be a multi-line string"))
            } else {
                self.basic(p)
            }
        } else if c == 39 {
            if self.at(p + 1) == 39 && self.at(p + 2) == 39 {
                Err(self.err(p, "a key cannot be a multi-line string"))
            } else {
                self.literal(p)
            }
        } else {
            let mut q = p;
            while q < self.n() && bare(self.at(q)) {
                q += 1;
            }
            if q == p {
                Err(self.err(p, "expected a key"))
            } else {
                Ok((text(self.b, p, q), q))
            }
        }
    }

    fn keyval(&self, p: usize, depth: usize) -> Result<(Vec<Vec<u8>>, Dyn, usize), String> {
        let (keys, q) = self.key(p)?;
        if self.at(q) != 61 {
            return Err(self.err(q, "expected = after the key"));
        }
        let (v, r) = self.value(self.ws(q + 1), depth)?;
        Ok((keys, v, r))
    }

    /// from `start` through `keys`, the tables to make on the way; Err names
    /// what is wrong
    fn descend(
        &self,
        doc: &Doc,
        start: &[(Vec<u8>, i64)],
        keys: &[Vec<u8>],
        dotted_key: bool,
        at: usize,
    ) -> Result<(Place, Made), String> {
        let mut place: Place = start.to_vec();
        let mut made = Vec::new();
        let mut walked: Vec<Vec<u8>> = Vec::new();
        for k in keys {
            walked.push(k.clone());
            let mut child = place.clone();
            child.push((k.clone(), -1));
            let name = name_of(&child);
            let kind = doc.kinds.get(&name).copied().unwrap_or(0);
            if kind == 0 {
                made.push((place.clone(), k.clone(), if dotted_key { 2 } else { 1 }));
                place = child;
            } else if kind == 5 && dotted_key {
                return Err(self.err(
                    at,
                    &format!(
                        "`{}` is an array of tables; dotted keys cannot add to it",
                        dotted(&walked)
                    ),
                ));
            } else if kind == 5 {
                let count = doc.counts.get(&name).copied().unwrap_or(0);
                child.push((Vec::new(), count - 1));
                place = child;
            } else if kind == 4 {
                return Err(self.err(
                    at,
                    &format!(
                        "`{}` is an inline table, complete as written",
                        dotted(&walked)
                    ),
                ));
            } else if kind >= 6 {
                return Err(self.err(
                    at,
                    &format!(
                        "`{}` is a {}, not a table",
                        dotted(&walked),
                        kind_name(kind)
                    ),
                ));
            } else if dotted_key && kind == 3 {
                return Err(self.err(
                    at,
                    &format!(
                        "`{}` is defined by a header; dotted keys cannot add to it",
                        dotted(&walked)
                    ),
                ));
            } else {
                place = child;
            }
        }
        Ok((place, made))
    }

    fn apply(doc: &mut Doc, made: Made) {
        for (at, k, kind) in made {
            let mut child = at.clone();
            child.push((k.clone(), -1));
            doc.kinds.insert(name_of(&child), kind);
            add(doc, &at, k, kind, Dyn::Null);
        }
    }

    /// `[a.b]` or `[[a.b]]` at p: the table the lines below go into, and
    /// where the next line starts
    fn header(&self, doc: &mut Doc, p: usize) -> Result<(Place, usize), String> {
        let many = self.at(p + 1) == 91;
        let (keys, q) = self.key(if many { p + 2 } else { p + 1 })?;
        if self.at(q) != 93 {
            return Err(self.err(q, "expected ] to end the table header"));
        }
        if many && self.at(q + 1) != 93 {
            return Err(self.err(q + 1, "expected ]] to end the header of an array of tables"));
        }
        let next = self.eol(if many { q + 2 } else { q + 1 })?;
        let count = keys.len();
        let (parent, made) = self.descend(doc, &[], &keys[..count - 1], false, p)?;
        Self::apply(doc, made);
        let last = keys[count - 1].clone();
        let mut place = parent.clone();
        place.push((last.clone(), -1));
        let name = name_of(&place);
        let shown = dotted(&keys);
        let kind = doc.kinds.get(&name).copied().unwrap_or(0);
        if many {
            if kind == 0 {
                add(doc, &parent, last, 5, Dyn::Null);
                doc.kinds.insert(name.clone(), 5);
                doc.counts.insert(name, 1);
                place.push((Vec::new(), 0));
                doc.kinds.insert(name_of(&place), 3);
                Ok((place, next))
            } else if kind == 5 {
                let count2 = doc.counts.get(&name).copied().unwrap_or(0);
                doc.counts.insert(name, count2 + 1);
                place.push((Vec::new(), count2));
                doc.kinds.insert(name_of(&place), 3);
                Ok((place, next))
            } else {
                Err(self.err(
                    p,
                    &format!("`{shown}` is a {}, not an array of tables", kind_name(kind)),
                ))
            }
        } else if kind == 0 {
            add(doc, &parent, last, 3, Dyn::Null);
            doc.kinds.insert(name, 3);
            Ok((place, next))
        } else if kind == 1 {
            doc.kinds.insert(name, 3);
            Ok((place, next))
        } else if kind == 5 {
            Err(self.err(
                p,
                &format!("`{shown}` is an array of tables; [[{shown}]] adds to it"),
            ))
        } else if kind == 2 {
            Err(self.err(
                p,
                &format!("`{shown}` is defined by dotted keys; a header cannot define it again"),
            ))
        } else if kind == 3 {
            Err(self.err(p, &format!("the table `{shown}` is defined twice")))
        } else {
            Err(self.err(
                p,
                &format!("`{shown}` is a {}, not a table", kind_name(kind)),
            ))
        }
    }

    /// `keys = v` into the table at `here`
    fn put(
        &self,
        doc: &mut Doc,
        here: &[(Vec<u8>, i64)],
        keys: &[Vec<u8>],
        v: Dyn,
        at: usize,
    ) -> Result<(), String> {
        let count = keys.len();
        let (parent, made) = self.descend(doc, here, &keys[..count - 1], true, at)?;
        Self::apply(doc, made);
        let last = keys[count - 1].clone();
        let mut place = parent.clone();
        place.push((last.clone(), -1));
        let name = name_of(&place);
        if doc.kinds.get(&name).copied().unwrap_or(0) != 0 {
            return Err(self.err(at, &format!("the key `{}` is defined twice", dotted(keys))));
        }
        let kind = match &v {
            Dyn::O(_) => 4,
            Dyn::A(_) => 7,
            _ => 6,
        };
        add(doc, &parent, last, kind, v);
        doc.kinds.insert(name, kind);
        Ok(())
    }

    fn value(&self, p: usize, depth: usize) -> Result<(Dyn, usize), String> {
        let c = self.at(p);
        let string = |r: Result<(Vec<u8>, usize), String>| r.map(|(s, q)| (Dyn::S(utf8(s)), q));
        if c == 34 {
            if self.at(p + 1) == 34 && self.at(p + 2) == 34 {
                string(self.ml(p, 34))
            } else {
                string(self.basic(p))
            }
        } else if c == 39 {
            if self.at(p + 1) == 39 && self.at(p + 2) == 39 {
                string(self.ml(p, 39))
            } else {
                string(self.literal(p))
            }
        } else if c == 91 || c == 123 {
            if depth >= MAX_DEPTH {
                Err(self.err(p, "nesting deeper than 1000"))
            } else if c == 91 {
                self.array(p, depth + 1)
            } else {
                self.inline(p, depth + 1)
            }
        } else if self.word(p, b"true") {
            Ok((Dyn::B(true), p + 4))
        } else if self.word(p, b"false") {
            Ok((Dyn::B(false), p + 5))
        } else if digit(c) || c == 43 || c == 45 || c == 105 || c == 110 {
            self.scalar(p)
        } else {
            Err(self.err(p, "expected a value"))
        }
    }

    /// `word` at p, not followed by a character a bare key may hold
    fn word(&self, p: usize, word: &[u8]) -> bool {
        word.iter()
            .enumerate()
            .all(|(i, &w)| self.at(p + i) == w as i32)
            && !bare(self.at(p + word.len()))
    }

    fn array(&self, p0: usize, depth: usize) -> Result<(Dyn, usize), String> {
        let mut items = Vec::new();
        let mut p = self.blank(p0 + 1)?;
        loop {
            if self.at(p) == 93 {
                return Ok((Dyn::A(Rc::new(items)), p + 1));
            }
            let (v, q) = self.value(p, depth)?;
            items.push(v);
            let r = self.blank(q)?;
            let c = self.at(r);
            if c == 44 {
                p = self.blank(r + 1)?;
            } else if c == 93 {
                return Ok((Dyn::A(Rc::new(items)), r + 1));
            } else {
                return Err(self.err(r, "expected , or ] in an array"));
            }
        }
    }

    /// `{ k = v, … }` on one line, no comma after the last pair (TOML 1.0)
    fn inline(&self, p0: usize, depth: usize) -> Result<(Dyn, usize), String> {
        let mut doc = Doc::default();
        let mut p = self.ws(p0 + 1);
        if self.at(p) == 125 {
            return Ok((build(&doc), p + 1));
        }
        loop {
            let (keys, v, q) = self.keyval(p, depth)?;
            self.put(&mut doc, &[], &keys, v, p)?;
            let r = self.ws(q);
            let c = self.at(r);
            if c == 44 {
                p = self.ws(r + 1);
                if self.at(p) == 125 {
                    return Err(self.err(p, "a comma after the last pair of an inline table"));
                }
            } else if c == 125 {
                return Ok((build(&doc), r + 1));
            } else {
                return Err(self.err(r, "expected , or } in an inline table"));
            }
        }
    }

    /// a one-line basic string at its `"`
    fn basic(&self, p0: usize) -> Result<(Vec<u8>, usize), String> {
        let mut out = Vec::new();
        let mut p = p0 + 1;
        loop {
            let c = self.at(p);
            if c < 0 || c == 10 || c == 13 {
                return Err(self.err(p0, "a string not closed on its line"));
            } else if c == 34 {
                return Ok((out, p + 1));
            } else if c == 92 {
                p = self.escape(p, &mut out)?;
            } else if control(c) {
                return Err(self.err(p, "a control character in a string"));
            } else {
                out.push(c as u8);
                p += 1;
            }
        }
    }

    /// the escape at p (at its `\`), written to `out`; the position after it
    fn escape(&self, p: usize, out: &mut Vec<u8>) -> Result<usize, String> {
        let e = self.at(p + 1);
        let simple = match e {
            98 => Some(8u8),
            116 => Some(9),
            110 => Some(10),
            102 => Some(12),
            114 => Some(13),
            34 => Some(34),
            92 => Some(92),
            _ => None,
        };
        if let Some(byte) = simple {
            out.push(byte);
            return Ok(p + 2);
        }
        if e == 117 || e == 85 {
            let digits = if e == 117 { 4 } else { 8 };
            let mut cp: i64 = 0;
            for i in 0..digits {
                let h = hex(self.at(p + 2 + i));
                if h < 0 {
                    return Err(self.err(p, "\\u needs 4 hex digits and \\U 8"));
                }
                cp = cp * 16 + h as i64;
            }
            if (55296..=57343).contains(&cp) || cp > 1114111 {
                return Err(self.err(p, "an escape that is not a Unicode scalar value"));
            }
            put_cp(out, cp);
            return Ok(p + 2 + digits);
        }
        Err(self.err(p, "an unknown escape"))
    }

    /// a one-line literal string at its `'`
    fn literal(&self, p0: usize) -> Result<(Vec<u8>, usize), String> {
        let mut p = p0 + 1;
        loop {
            let c = self.at(p);
            if c < 0 || c == 10 || c == 13 {
                return Err(self.err(p0, "a string not closed on its line"));
            } else if c == 39 {
                return Ok((text(self.b, p0 + 1, p), p + 1));
            } else if control(c) {
                return Err(self.err(p, "a control character in a string"));
            }
            p += 1;
        }
    }

    /// a multi-line string at its first quote; `q` is `"` or `'`
    fn ml(&self, p0: usize, q: i32) -> Result<(Vec<u8>, usize), String> {
        let mut out = Vec::new();
        let mut p = p0 + 3;
        if self.at(p) == 10 {
            p += 1;
        } else if self.at(p) == 13 && self.at(p + 1) == 10 {
            p += 2;
        }
        loop {
            let c = self.at(p);
            if c < 0 {
                return Err(self.err(p0, "a multi-line string not closed"));
            } else if c == q {
                let mut run = 0;
                while self.at(p + run) == q {
                    run += 1;
                }
                if run >= 3 {
                    if run > 5 {
                        return Err(
                            self.err(p, "too many quotes at the end of a multi-line string")
                        );
                    }
                    for _ in 0..run - 3 {
                        out.push(q as u8);
                    }
                    return Ok((out, p + run));
                }
                for _ in 0..run {
                    out.push(q as u8);
                }
                p += run;
            } else if c == 10 {
                out.push(10);
                p += 1;
            } else if c == 13 {
                if self.at(p + 1) == 10 {
                    out.push(10);
                    p += 2;
                } else {
                    return Err(self.err(p, "a carriage return not followed by a line feed"));
                }
            } else if c == 92 && q == 34 {
                let s = self.ws(p + 1);
                let d = self.at(s);
                if d == 10 || d == 13 {
                    // a backslash that ends a line: the line ending and every
                    // space, tab and newline after it are left out
                    let mut r = s;
                    while self.at(r) == 32
                        || self.at(r) == 9
                        || self.at(r) == 10
                        || (self.at(r) == 13 && self.at(r + 1) == 10)
                    {
                        r += 1;
                    }
                    p = r;
                } else {
                    p = self.escape(p, &mut out)?;
                }
            } else if control(c) {
                return Err(self.err(p, "a control character in a string"));
            } else {
                out.push(c as u8);
                p += 1;
            }
        }
    }

    /// the token of a number, a date or a time at p; a space joins a date
    /// to a time
    fn token_end(&self, p0: usize) -> usize {
        let mut p = p0;
        while p < self.n() {
            let c = self.at(p);
            let joins_date_to_time =
                c == 32 && p - p0 == 10 && self.date_at(p0) && digit(self.at(p + 1));
            if bare(c) || c == 43 || c == 46 || c == 58 || joins_date_to_time {
                p += 1;
            } else {
                break;
            }
        }
        p
    }

    /// `YYYY-MM-DD` at p
    fn date_at(&self, p: usize) -> bool {
        digit(self.at(p))
            && digit(self.at(p + 1))
            && digit(self.at(p + 2))
            && digit(self.at(p + 3))
            && self.at(p + 4) == 45
            && digit(self.at(p + 5))
            && digit(self.at(p + 6))
            && self.at(p + 7) == 45
            && digit(self.at(p + 8))
            && digit(self.at(p + 9))
    }

    /// `HH:MM` at p
    fn time_at(&self, p: usize) -> bool {
        digit(self.at(p))
            && digit(self.at(p + 1))
            && self.at(p + 2) == 58
            && digit(self.at(p + 3))
            && digit(self.at(p + 4))
    }

    fn two(&self, p: usize) -> i32 {
        (self.at(p) - 48) * 10 + self.at(p + 1) - 48
    }

    fn scalar(&self, p: usize) -> Result<(Dyn, usize), String> {
        let end = self.token_end(p);
        if self.date_at(p) {
            self.datetime(p, end)
        } else if self.time_at(p) {
            let q = self.time(p, end)?;
            if q == end {
                Ok((Dyn::S(utf8(text(self.b, p, end))), end))
            } else {
                Err(self.err(p, "not a time"))
            }
        } else {
            self.number(p, end)
        }
    }

    /// `HH:MM:SS[.frac]` at p; the position after it
    fn time(&self, p: usize, end: usize) -> Result<usize, String> {
        if !(self.time_at(p)
            && self.at(p + 5) == 58
            && digit(self.at(p + 6))
            && digit(self.at(p + 7)))
        {
            return Err(self.err(p, "a time is HH:MM:SS"));
        }
        if self.two(p) > 23 || self.two(p + 3) > 59 || self.two(p + 6) > 60 {
            return Err(self.err(p, "a time out of range"));
        }
        if self.at(p + 8) == 46 {
            let mut q = p + 9;
            while q < end && digit(self.at(q)) {
                q += 1;
            }
            if q == p + 9 {
                return Err(self.err(p, "a fraction of a second needs a digit"));
            }
            return Ok(q);
        }
        Ok(p + 8)
    }

    /// a date, a local date-time or an offset date-time in [p, end)
    fn datetime(&self, p: usize, end: usize) -> Result<(Dyn, usize), String> {
        let year = self.two(p) * 100 + self.two(p + 2);
        let month = self.two(p + 5);
        let day = self.two(p + 8);
        if !(1..=12).contains(&month) || day < 1 || day > days(year, month) {
            return Err(self.err(p, "a date out of range"));
        }
        if end == p + 10 {
            return Ok((Dyn::S(utf8(text(self.b, p, end))), end));
        }
        let t = self.at(p + 10);
        if t != 84 && t != 116 && t != 32 {
            return Err(self.err(p, "not a date"));
        }
        let q = self.time(p + 11, end)?;
        let z = self.at(q);
        let mut date = text(self.b, p, p + 10);
        date.push(b'T');
        date.extend_from_slice(&text(self.b, p + 11, q));
        if q == end {
            Ok((Dyn::S(utf8(date)), end))
        } else if (z == 90 || z == 122) && q + 1 == end {
            date.push(b'Z');
            Ok((Dyn::S(utf8(date)), end))
        } else if (z == 43 || z == 45) && q + 6 == end && self.time_at(q + 1) {
            if self.two(q + 1) > 23 || self.two(q + 4) > 59 {
                Err(self.err(q, "an offset out of range"))
            } else {
                date.extend_from_slice(&text(self.b, q, end));
                Ok((Dyn::S(utf8(date)), end))
            }
        } else {
            Err(self.err(q, "not a date-time"))
        }
    }

    /// [from, to) is digits of `radix`, each `_` between two digits
    fn digits(&self, from: usize, to: usize, radix: i32) -> bool {
        if to <= from {
            return false;
        }
        let mut last_digit = false;
        for i in from..to {
            let c = self.at(i);
            if c == 95 {
                if !last_digit || i + 1 >= to {
                    return false;
                }
                last_digit = false;
            } else {
                let h = hex(c);
                if h < 0 || h >= radix {
                    return false;
                }
                last_digit = true;
            }
        }
        true
    }

    /// the bytes of [from, to) without `_`
    fn plain(&self, from: usize, to: usize) -> Vec<u8> {
        self.b[from..to]
            .iter()
            .copied()
            .filter(|&c| c != 95)
            .collect()
    }

    fn number(&self, p: usize, end: usize) -> Result<(Dyn, usize), String> {
        let c = self.at(p);
        let signed = c == 43 || c == 45;
        let s = if signed { p + 1 } else { p };
        let minus = c == 45;
        let rest = text(self.b, s, end);
        if rest == b"inf" {
            return Ok((
                Dyn::F(if minus {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                }),
                end,
            ));
        }
        if rest == b"nan" {
            return Ok((Dyn::F(f64::NAN), end));
        }
        let x = self.at(s + 1);
        if self.at(s) == 48 && (x == 120 || x == 111 || x == 98) {
            let radix: i32 = if x == 120 {
                16
            } else if x == 111 {
                8
            } else {
                2
            };
            if signed {
                return Err(self.err(p, "a hexadecimal, octal or binary integer takes no sign"));
            }
            if !self.digits(s + 2, end, radix) {
                return Err(self.err(p, "not an integer"));
            }
            return match radix_value(&self.plain(s + 2, end), radix as u64, false) {
                Some(v) => Ok((Dyn::I(v), end)),
                None => Err(self.err(p, "an integer out of range")),
            };
        }
        // the integer part, then an optional fraction and exponent
        let mut i = s;
        while i < end && (digit(self.at(i)) || self.at(i) == 95) {
            i += 1;
        }
        let int_end = i;
        let mut bad = !self.digits(s, int_end, 10) || (self.at(s) == 48 && int_end > s + 1);
        let mut is_float = false;
        let mut frac = (i, i);
        let mut exp = (i, i);
        let mut exp_minus = false;
        if !bad && self.at(i) == 46 {
            is_float = true;
            let f = i + 1;
            i = f;
            while i < end && (digit(self.at(i)) || self.at(i) == 95) {
                i += 1;
            }
            if !self.digits(f, i, 10) {
                bad = true;
            }
            frac = (f, i);
        }
        if !bad && (self.at(i) == 101 || self.at(i) == 69) {
            is_float = true;
            i += 1;
            if self.at(i) == 43 || self.at(i) == 45 {
                exp_minus = self.at(i) == 45;
                i += 1;
            }
            let e = i;
            while i < end && (digit(self.at(i)) || self.at(i) == 95) {
                i += 1;
            }
            if !self.digits(e, i, 10) {
                bad = true;
            }
            exp = (e, i);
        }
        if bad || i != end {
            return Err(self.err(p, "not a number"));
        }
        if is_float {
            let mut digits = self.plain(s, int_end);
            let f = self.plain(frac.0, frac.1);
            digits.extend_from_slice(&f);
            let mut e: i64 = 0;
            for d in self.plain(exp.0, exp.1) {
                e = (e * 10 + (d - b'0') as i64).min(1_000_000);
            }
            if exp_minus {
                e = -e;
            }
            let ds = String::from_utf8_lossy(&digits).into_owned();
            let m = crate::fmtfloat::parse_decimal(&ds, e - f.len() as i64);
            return Ok((Dyn::F(if minus { -m } else { m }), end));
        }
        match radix_value(&self.plain(s, end), 10, minus) {
            Some(v) => Ok((Dyn::I(v), end)),
            None => Err(self.err(p, "an integer out of range")),
        }
    }
}

/// digits of `radix` as an Int, negated when `minus`; None past 64 bits
fn radix_value(digits: &[u8], radix: u64, minus: bool) -> Option<i64> {
    let mut v: u64 = 0;
    for &c in digits {
        let h = hex(c as i32) as u64;
        v = v.checked_mul(radix)?.checked_add(h)?;
    }
    if minus {
        if v <= 9_223_372_036_854_775_808 {
            Some((v as i64).wrapping_neg())
        } else {
            None
        }
    } else if v <= i64::MAX as u64 {
        Some(v as i64)
    } else {
        None
    }
}

fn days(year: i32, month: i32) -> i32 {
    if month == 2 {
        if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
            29
        } else {
            28
        }
    } else if matches!(month, 4 | 6 | 9 | 11) {
        30
    } else {
        31
    }
}

fn put_cp(out: &mut Vec<u8>, cp: i64) {
    if cp < 128 {
        out.push(cp as u8);
    } else if cp < 2048 {
        out.push((192 + cp / 64) as u8);
        out.push((128 + cp % 64) as u8);
    } else if cp < 65536 {
        out.push((224 + cp / 4096) as u8);
        out.push((128 + cp / 64 % 64) as u8);
        out.push((128 + cp % 64) as u8);
    } else {
        out.push((240 + cp / 262144) as u8);
        out.push((128 + cp / 4096 % 64) as u8);
        out.push((128 + cp / 64 % 64) as u8);
        out.push((128 + cp % 64) as u8);
    }
}

fn add(doc: &mut Doc, parent: &[(Vec<u8>, i64)], key: Vec<u8>, kind: u8, v: Dyn) {
    let mut own: Place = parent.to_vec();
    own.push((key.clone(), -1));
    let seq = doc.entries.len();
    doc.entries.push(Entry {
        depth: parent.len(),
        parent: name_of(parent),
        seq,
        key,
        name: name_of(&own),
        kind,
        v,
    });
}

/// the tree the entries describe: grouped by their table, deeper tables
/// first, each table's keys in the order written
fn build(doc: &Doc) -> Dyn {
    // tables keyed by (depth descending, name) through a BTreeMap, each
    // holding its entries in the order they were read
    let mut tables: BTreeMap<(usize, Vec<u8>), Vec<usize>> = BTreeMap::new();
    for (i, e) in doc.entries.iter().enumerate() {
        tables
            .entry((usize::MAX - e.depth, e.parent.clone()))
            .or_default()
            .push(i);
    }
    let mut built: BTreeMap<Vec<u8>, Dyn> = BTreeMap::new();
    let empty = || Dyn::O(Rc::new(Vec::new()));
    for ((_, parent), members) in tables {
        let mut pairs: Vec<(Rc<str>, Dyn)> = Vec::new();
        for i in members {
            let e = &doc.entries[i];
            debug_assert_eq!(e.seq, i);
            let v = if e.kind == 5 {
                let n = doc.counts.get(&e.name).copied().unwrap_or(0);
                let mut items = Vec::new();
                for j in 0..n {
                    let mut name = e.name.clone();
                    name.push(b'i');
                    name.extend_from_slice(dec(j).as_bytes());
                    name.push(b';');
                    items.push(built.get(&name).cloned().unwrap_or_else(empty));
                }
                Dyn::A(Rc::new(items))
            } else if e.kind <= 3 {
                built.get(&e.name).cloned().unwrap_or_else(empty)
            } else {
                e.v.clone()
            };
            pairs.push((utf8(e.key.clone()), v));
        }
        built.insert(parent, Dyn::O(Rc::new(pairs)));
    }
    built.get(&Vec::new()).cloned().unwrap_or_else(empty)
}

fn parse(b: &[u8]) -> Result<Dyn, String> {
    let r = R { b };
    let mut doc = Doc::default();
    let mut here: Place = Vec::new();
    let n = b.len();
    let mut p = if n >= 3 && b[0] == 239 && b[1] == 187 && b[2] == 191 {
        3
    } else {
        0
    };
    while p < n {
        p = r.ws(p);
        let c = r.at(p);
        if c == 10 || c == 13 || c == 35 || c < 0 {
            p = r.eol(p)?;
        } else if c == 91 {
            let (target, q) = r.header(&mut doc, p)?;
            here = target;
            p = q;
        } else {
            let (keys, v, q) = r.keyval(p, 0)?;
            r.put(&mut doc, &here, &keys, v, p)?;
            p = r.eol(q)?;
        }
    }
    Ok(build(&doc))
}
