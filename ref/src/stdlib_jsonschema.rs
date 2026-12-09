//! jsonschema (ALS-D10, C-488): JSON Schema draft 2020-12 over the dynamic
//! `Value`. Written from the section and the draft: `errors` answers every
//! place an instance does not meet a schema, each a `SchemaError` with a JSON
//! Pointer into the instance and a sentence, in the order the schema's
//! keywords and the instance's members are written; `check` answers ok for a
//! schema the module can use and otherwise an err naming the first keyword it
//! cannot. Numbers compare by value, an integer is any number with no
//! fraction, `format` is an annotation, and nothing outside the document is
//! fetched. A schema that refers to itself without reading deeper into the
//! instance stops with an err after 1000 nested schemas.
//!
//! Strings are measured, sliced and searched in code points, as the String
//! functions of the ALS are; `pattern` is the ALS regex (ALS-D4) through this
//! evaluator's own engine; a value is shown as its JSON text (ALS-D2).
use std::rc::Rc;

use crate::eval::{Flow, Interp};
use crate::value::{dyn_eq, dyn_text, Dyn, Value, F64};

pub const JSONSCHEMA_FNS: &[&str] = &["jsonschema.check", "jsonschema.errors"];

const DEPTH: i64 = 1000;

pub fn call_jsonschema(
    it: &mut Interp,
    name: &str,
    args: Vec<Value>,
) -> Option<Result<Value, Flow>> {
    if !JSONSCHEMA_FNS.contains(&name) {
        return None;
    }
    let want = if name == "jsonschema.check" { 1 } else { 2 };
    if args.len() != want {
        return Some(Err(Flow::Fatal(format!(
            "{name}: expected {want} argument(s), got {}",
            args.len()
        ))));
    }
    let mut dyns = Vec::new();
    for a in &args {
        match a {
            Value::Dyn(d) => dyns.push(d.clone()),
            other => {
                return Some(Err(Flow::Abstain {
                    class: "semantics:type-mismatch".into(),
                    reason: format!("{name}: expected Value, got {}", other.type_name()),
                }))
            }
        }
    }
    let mut js = Js { it };
    let schema = &dyns[0];
    let ctx = js.ctx(schema);
    let checked = js.check(&ctx, schema, "", 0);
    Some(Ok(match (name, checked) {
        (_, Err(e)) => err_value(&e),
        ("jsonschema.check", Ok(())) => Value::Ok(Rc::new(Value::Unit)),
        (_, Ok(())) => match js.eval(&ctx, schema, &dyns[1], "") {
            Ok(r) => Value::Ok(Rc::new(Value::List(Rc::new(
                r.errs
                    .into_iter()
                    .map(|(path, message)| Value::Record {
                        type_name: Some(Rc::from("SchemaError")),
                        fields: Rc::new(vec![
                            (Rc::from("path"), Value::str(&path)),
                            (Rc::from("message"), Value::str(&message)),
                        ]),
                    })
                    .collect(),
            )))),
            Err(e) => err_value(&e),
        },
    }))
}

fn err_value(e: &str) -> Value {
    Value::Err(Rc::new(Value::str(e)))
}

// ── values ──

fn kind(v: &Dyn) -> &'static str {
    match v {
        Dyn::O(_) => "object",
        Dyn::A(_) => "array",
        Dyn::S(_) => "string",
        Dyn::B(_) => "boolean",
        Dyn::I(_) => "integer",
        Dyn::F(_) => "number",
        Dyn::Null => "null",
    }
}

fn is_number(v: &Dyn) -> bool {
    matches!(v, Dyn::I(_) | Dyn::F(_))
}

fn num(v: &Dyn) -> f64 {
    match v {
        Dyn::I(n) => *n as f64,
        Dyn::F(f) => *f,
        _ => 0.0,
    }
}

fn int_of(v: &Dyn) -> Option<i64> {
    match v {
        Dyn::I(n) => Some(*n),
        _ => None,
    }
}

fn has_type(v: &Dyn, t: &str) -> bool {
    let k = kind(v);
    if t == k {
        true
    } else if t == "number" {
        k == "integer"
    } else if t == "integer" && k == "number" {
        let f = num(v);
        f.is_finite() && f.floor() == f
    } else {
        false
    }
}

/// JSON equality: numbers by value, objects whatever their order
fn eq(a: &Dyn, b: &Dyn) -> bool {
    if is_number(a) && is_number(b) {
        return match (a, b) {
            (Dyn::I(x), Dyn::I(y)) => x == y,
            _ => num(a) == num(b),
        };
    }
    match (a, b) {
        (Dyn::A(xs), Dyn::A(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys.iter()).all(|(x, y)| eq(x, y))
        }
        (Dyn::O(xs), Dyn::O(ys)) => {
            xs.len() == ys.len()
                && xs.iter().all(|(k, x)| match get(b, k) {
                    Some(y) => eq(x, y),
                    None => false,
                })
        }
        _ if kind(a) != kind(b) => false,
        _ => dyn_eq(a, b),
    }
}

fn get<'a>(v: &'a Dyn, key: &str) -> Option<&'a Dyn> {
    match v {
        Dyn::O(pairs) => pairs
            .iter()
            .find(|(k, _)| k.as_ref() == key)
            .map(|(_, x)| x),
        _ => None,
    }
}

fn get_str(v: &Dyn, key: &str) -> Option<String> {
    match get(v, key) {
        Some(Dyn::S(s)) => Some(s.to_string()),
        _ => None,
    }
}

fn get_arr<'a>(v: &'a Dyn, key: &str) -> Option<&'a [Dyn]> {
    match get(v, key) {
        Some(Dyn::A(xs)) => Some(xs),
        _ => None,
    }
}

fn get_obj<'a>(v: &'a Dyn, key: &str) -> Option<&'a [(Rc<str>, Dyn)]> {
    match get(v, key) {
        Some(Dyn::O(xs)) => Some(xs),
        _ => None,
    }
}

fn show(v: &Dyn) -> String {
    dyn_text(v)
}

fn quote(s: &str) -> String {
    dyn_text(&Dyn::S(Rc::from(s)))
}

fn at(path: &str, key: &str) -> String {
    format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"))
}

// ── code-point string functions ──

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

fn index_of(s: &str, sub: &str) -> Option<usize> {
    let (h, n) = (chars(s), chars(sub));
    if n.len() > h.len() {
        return None;
    }
    (0..=h.len() - n.len()).find(|&i| h[i..i + n.len()] == n[..])
}

fn last_index_of(s: &str, sub: &str) -> Option<usize> {
    let (h, n) = (chars(s), chars(sub));
    if n.len() > h.len() {
        return None;
    }
    (0..=h.len() - n.len())
        .rev()
        .find(|&i| h[i..i + n.len()] == n[..])
}

fn slice(s: &str, from: usize, to: usize) -> String {
    let c = chars(s);
    c[from.min(c.len())..to.min(c.len())].iter().collect()
}

fn split_slash(s: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for c in s.chars() {
        if c == '/' {
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    out
}

fn no_fragment(uri: &str) -> String {
    match index_of(uri, "#") {
        Some(i) => slice(uri, 0, i),
        None => uri.to_owned(),
    }
}

/// `base` with `r` resolved against it, as far as a schema needs: an
/// absolute URI stands, a fragment keeps the base's document, a path
/// replaces the base's last segment
fn resolve(base: &str, r: &str) -> String {
    let doc = no_fragment(base);
    let doc_len = doc.chars().count();
    if r.contains(':') {
        r.to_owned()
    } else if r.starts_with('#') {
        format!("{doc}{r}")
    } else if r.starts_with('/') {
        match index_of(&doc, "://") {
            Some(i) => {
                let rest = slice(&doc, i + 3, doc_len);
                match index_of(&rest, "/") {
                    Some(j) => format!("{}{r}", slice(&doc, 0, i + 3 + j)),
                    None => format!("{doc}{r}"),
                }
            }
            None => r.to_owned(),
        }
    } else {
        match last_index_of(&doc, "/") {
            Some(i) => format!("{}{r}", slice(&doc, 0, i + 1)),
            None => r.to_owned(),
        }
    }
}

fn hex(c: u8) -> i32 {
    match c {
        b'0'..=b'9' => (c - b'0') as i32,
        b'A'..=b'F' => (c - b'A' + 10) as i32,
        b'a'..=b'f' => (c - b'a' + 10) as i32,
        _ => -1,
    }
}

/// `%XX` as the byte it stands for; text that does not decode as UTF-8 is
/// kept as written
fn unpercent(raw: &str) -> String {
    if !raw.contains('%') {
        return raw.to_owned();
    }
    let b = raw.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let hi = b.get(i + 1).map(|&c| hex(c)).unwrap_or(-1);
        let lo = b.get(i + 2).map(|&c| hex(c)).unwrap_or(-1);
        if b[i] == b'%' && hi >= 0 && lo >= 0 {
            out.push((hi * 16 + lo) as u8);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| raw.to_owned())
}

// ── the walk ──

#[derive(Clone)]
struct Scope {
    ids: Rc<Vec<(String, Dyn)>>,
    anchors: Rc<Vec<(String, Dyn)>>,
    base: String,
    resource: Dyn,
    depth: i64,
}

#[derive(Default)]
struct Eval {
    errs: Vec<(String, String)>,
    props: Vec<String>,
    items: Vec<i64>,
    all_items: bool,
}

impl Eval {
    fn fail(path: &str, message: String) -> Eval {
        Eval {
            errs: vec![(path.to_owned(), message)],
            ..Eval::default()
        }
    }

    fn join(&mut self, b: Eval) {
        self.errs.extend(b.errs);
        self.props.extend(b.props);
        self.items.extend(b.items);
        self.all_items = self.all_items || b.all_items;
    }

    /// annotations count only from a result that holds no error
    fn keep(self) -> Eval {
        if self.errs.is_empty() {
            self
        } else {
            Eval {
                errs: self.errs,
                ..Eval::default()
            }
        }
    }

    fn errors_only(self) -> Eval {
        Eval {
            errs: self.errs,
            ..Eval::default()
        }
    }
}

struct Js<'a> {
    it: &'a mut Interp,
}

const TYPES: [&str; 7] = [
    "null", "boolean", "object", "array", "number", "integer", "string",
];

fn plural(m: i64) -> &'static str {
    if m == 1 {
        ""
    } else {
        "s"
    }
}

fn listed(names: &[String]) -> String {
    names
        .iter()
        .map(|n| format!("'{n}'"))
        .collect::<Vec<_>>()
        .join(", ")
}

impl<'a> Js<'a> {
    /// every `$id` and `$anchor` in the document, under the URI it makes;
    /// a breadth-first walk over a growing list, each subschema once
    fn ctx(&mut self, schema: &Dyn) -> Scope {
        let root_id = no_fragment(&get_str(schema, "$id").unwrap_or_default());
        let mut ids = vec![(root_id.clone(), schema.clone())];
        let mut anchors = Vec::new();
        let mut pending = vec![(schema.clone(), root_id.clone())];
        let mut next = 0;
        while next < pending.len() {
            let (s, base0) = pending[next].clone();
            next += 1;
            let base = match get_str(&s, "$id") {
                Some(id) => {
                    let here = no_fragment(&resolve(&base0, &id));
                    ids.push((here.clone(), s.clone()));
                    here
                }
                None => base0,
            };
            for key in ["$anchor", "$dynamicAnchor"] {
                if let Some(name) = get_str(&s, key) {
                    anchors.push((format!("{base}#{name}"), s.clone()));
                }
            }
            if let Dyn::O(pairs) = &s {
                for (k, child) in pairs.iter() {
                    if matches!(k.as_ref(), "enum" | "const" | "examples" | "default") {
                        continue;
                    }
                    match child {
                        Dyn::O(_) => pending.push((child.clone(), base.clone())),
                        Dyn::A(items) => {
                            for item in items.iter() {
                                if let Dyn::O(_) = item {
                                    pending.push((item.clone(), base.clone()));
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        Scope {
            ids: Rc::new(ids),
            anchors: Rc::new(anchors),
            base: root_id,
            resource: schema.clone(),
            depth: 0,
        }
    }

    fn int_parse(&mut self, t: &str) -> Option<i64> {
        match crate::stdlib::call(self.it, "int.parse", vec![Value::str(t)]) {
            Ok(Value::Ok(v)) => match v.as_ref() {
                Value::Int(n) => Some(*n),
                _ => None,
            },
            _ => None,
        }
    }

    fn saturating(&mut self, f: f64) -> i64 {
        match crate::stdlib::call(self.it, "int.from_saturating", vec![Value::Float(F64(f))]) {
            Ok(Value::Int(n)) => n,
            _ => 0,
        }
    }

    /// a JSON Pointer (after `#`) into `doc`, its tokens percent-decoded and
    /// unescaped
    fn pointer(&mut self, doc: &Dyn, pointer: &str) -> Option<Dyn> {
        if pointer.is_empty() {
            return Some(doc.clone());
        }
        let mut here = doc.clone();
        for raw in split_slash(pointer).into_iter().skip(1) {
            let t = unpercent(&raw).replace("~1", "/").replace("~0", "~");
            here = match &here {
                Dyn::A(xs) => {
                    let i = self.int_parse(&t)?;
                    if i < 0 {
                        return None;
                    }
                    xs.get(i as usize)?.clone()
                }
                other => get(other, &t)?.clone(),
            };
        }
        Some(here)
    }

    /// the schema `r` names from where `ctx` is, and the base URI it is under
    fn target(&mut self, ctx: &Scope, r: &str) -> Option<(Dyn, String)> {
        let uri = resolve(&ctx.base, r);
        let doc_uri = no_fragment(&uri);
        let fragment = match index_of(&uri, "#") {
            Some(i) => slice(&uri, i + 1, uri.chars().count()),
            None => String::new(),
        };
        let doc = match ctx.ids.iter().find(|(id, _)| *id == doc_uri) {
            Some((_, s)) => s.clone(),
            None if doc_uri.is_empty() || doc_uri == no_fragment(&ctx.base) => ctx.resource.clone(),
            None => return None,
        };
        if fragment.is_empty() || fragment.starts_with('/') {
            self.pointer(&doc, &fragment).map(|s| (s, doc_uri))
        } else {
            let want = format!("{doc_uri}#{fragment}");
            ctx.anchors
                .iter()
                .find(|(n, _)| *n == want)
                .map(|(_, s)| (s.clone(), doc_uri))
        }
    }

    // ── checking a schema ──

    fn check(&mut self, ctx: &Scope, s: &Dyn, place: &str, depth: i64) -> Result<(), String> {
        if depth >= DEPTH {
            return Err("jsonschema: the schema nests deeper than 1000".into());
        }
        match s {
            Dyn::B(_) => Ok(()),
            Dyn::O(pairs) => {
                let inner = match get_str(s, "$id") {
                    Some(id) => Scope {
                        base: no_fragment(&resolve(&ctx.base, &id)),
                        resource: s.clone(),
                        ..ctx.clone()
                    },
                    None => ctx.clone(),
                };
                for (k, v) in pairs.iter() {
                    self.check_keyword(&inner, k, v, place, depth)?;
                }
                Ok(())
            }
            _ => Err(format!(
                "jsonschema: the schema at '{place}' is neither an object nor a boolean"
            )),
        }
    }

    fn check_keyword(
        &mut self,
        ctx: &Scope,
        k: &str,
        v: &Dyn,
        place: &str,
        depth: i64,
    ) -> Result<(), String> {
        let here = at(place, k);
        let bad = |what: &str| Err(format!("jsonschema: '{here}' {what}"));
        let nonneg = matches!(v, Dyn::I(n) if *n >= 0);
        match k {
            "type" => {
                let names: Vec<String> = match v {
                    Dyn::S(t) => vec![t.to_string()],
                    Dyn::A(xs) => xs
                        .iter()
                        .map(|x| match x {
                            Dyn::S(t) => t.to_string(),
                            _ => String::new(),
                        })
                        .collect(),
                    _ => vec![String::new()],
                };
                if names.is_empty() || !names.iter().all(|t| TYPES.contains(&t.as_str())) {
                    bad("must name types among null, boolean, object, array, number, integer and string")
                } else {
                    Ok(())
                }
            }
            "properties" | "patternProperties" | "$defs" | "dependentSchemas" => match v {
                Dyn::O(pairs) => {
                    if k == "patternProperties" {
                        if let Some((name, _)) = pairs.iter().find(|(name, _)| crate::stdlib_regex::rx_check(name).is_some()) {
                            return bad(&format!("holds a pattern that is not a regular expression: {}", quote(name)));
                        }
                    }
                    for (name, sub) in pairs.iter() {
                        self.check(ctx, sub, &at(&here, name), depth + 1)?;
                    }
                    Ok(())
                }
                _ => bad("must be an object of schemas"),
            },
            "allOf" | "anyOf" | "oneOf" | "prefixItems" => match v {
                Dyn::A(subs) => {
                    if subs.is_empty() && k != "prefixItems" {
                        bad("must hold at least one schema")
                    } else {
                        for (i, sub) in subs.iter().enumerate() {
                            self.check(ctx, sub, &format!("{here}/{i}"), depth + 1)?;
                        }
                        Ok(())
                    }
                }
                _ => bad("must be an array of schemas"),
            },
            "not" | "if" | "then" | "else" | "items" | "contains" | "additionalProperties" | "propertyNames" | "unevaluatedProperties"
            | "unevaluatedItems" => self.check(ctx, v, &here, depth + 1),
            "required" => match v {
                Dyn::A(xs) if xs.iter().all(|x| matches!(x, Dyn::S(_))) => Ok(()),
                _ => bad("must be an array of strings"),
            },
            "dependentRequired" => match v {
                Dyn::O(pairs)
                    if pairs.iter().all(|(_, xs)| match xs {
                        Dyn::A(xs) => xs.iter().all(|x| matches!(x, Dyn::S(_))),
                        _ => false,
                    }) =>
                {
                    Ok(())
                }
                _ => bad("must map names to arrays of strings"),
            },
            "enum" => match v {
                Dyn::A(_) => Ok(()),
                _ => bad("must be an array"),
            },
            "minLength" | "maxLength" | "minItems" | "maxItems" | "minProperties" | "maxProperties" | "minContains" | "maxContains" => {
                // an integer written as a float (2.0) counts as one
                let f = num(v);
                if nonneg || (matches!(v, Dyn::F(_)) && f >= 0.0 && f.floor() == f) {
                    Ok(())
                } else {
                    bad("must be a non-negative integer")
                }
            }
            "minimum" | "maximum" | "exclusiveMinimum" | "exclusiveMaximum" => {
                if is_number(v) {
                    Ok(())
                } else {
                    bad("must be a number")
                }
            }
            "multipleOf" => {
                if is_number(v) && num(v) > 0.0 {
                    Ok(())
                } else {
                    bad("must be a number greater than 0")
                }
            }
            "pattern" => match v {
                Dyn::S(p) => match crate::stdlib_regex::rx_check(p) {
                    None => Ok(()),
                    Some(e) => bad(&format!("is not a regular expression: {e}")),
                },
                _ => bad("must be a string"),
            },
            "uniqueItems" => match v {
                Dyn::B(_) => Ok(()),
                _ => bad("must be a boolean"),
            },
            "$ref" | "$dynamicRef" => match v {
                Dyn::S(r) => match self.target(ctx, r) {
                    Some(_) => Ok(()),
                    None => bad(&format!(
                        "refers to {}, which is not in this document; nothing outside it is fetched",
                        quote(r)
                    )),
                },
                _ => bad("must be a string"),
            },
            _ => Ok(()),
        }
    }

    // ── evaluating ──

    fn eval(&mut self, ctx: &Scope, s: &Dyn, inst: &Dyn, path: &str) -> Result<Eval, String> {
        if ctx.depth >= DEPTH {
            return Err("jsonschema: evaluation went deeper than 1000 schemas; the schema refers to itself without end".into());
        }
        match s {
            Dyn::B(true) => return Ok(Eval::default()),
            Dyn::B(false) => {
                return Ok(Eval::fail(
                    path,
                    format!("False schema does not allow {}", show(inst)),
                ))
            }
            _ => {}
        }
        let inner = match get_str(s, "$id") {
            Some(id) => Scope {
                base: no_fragment(&resolve(&ctx.base, &id)),
                resource: s.clone(),
                depth: ctx.depth + 1,
                ..ctx.clone()
            },
            None => Scope {
                depth: ctx.depth + 1,
                ..ctx.clone()
            },
        };
        let mut r = Eval::default();
        for key in ["$ref", "$dynamicRef"] {
            if let Some(reference) = get_str(s, key) {
                match self.target(&inner, &reference) {
                    Some((target, base)) => {
                        let doc = match inner.ids.iter().find(|(id, _)| *id == base) {
                            Some((_, d)) => d.clone(),
                            None => inner.resource.clone(),
                        };
                        let sub_ctx = Scope {
                            base,
                            resource: doc,
                            ..inner.clone()
                        };
                        let sub = self.eval(&sub_ctx, &target, inst, path)?;
                        r.join(sub);
                    }
                    None => r.join(Eval::fail(
                        path,
                        format!("the reference {} names nothing", quote(&reference)),
                    )),
                }
            }
        }
        r.join(generic(s, inst, path));
        let logic = self.logic(&inner, s, inst, path)?;
        r.join(logic);
        match inst {
            Dyn::O(_) => {
                let o = self.object(&inner, s, inst, path, &r)?;
                r.join(o);
            }
            Dyn::A(_) => {
                let a = self.array(&inner, s, inst, path, &r)?;
                r.join(a);
            }
            Dyn::S(_) => r.join(self.string(s, inst, path)),
            Dyn::I(_) | Dyn::F(_) => r.join(self.number(s, inst, path)),
            _ => {}
        }
        Ok(r)
    }

    fn logic(&mut self, ctx: &Scope, s: &Dyn, inst: &Dyn, path: &str) -> Result<Eval, String> {
        let mut r = Eval::default();
        if let Some(subs) = get_arr(s, "allOf") {
            for sub in subs {
                let one = self.eval(ctx, sub, inst, path)?;
                r.join(one);
            }
        }
        if let Some(subs) = get_arr(s, "anyOf") {
            let mut passed = Eval::default();
            let mut any = false;
            for sub in subs {
                let one = self.eval(ctx, sub, inst, path)?;
                if one.errs.is_empty() {
                    any = true;
                    passed.join(one);
                }
            }
            r.join(if any {
                passed
            } else {
                Eval::fail(
                    path,
                    format!(
                        "{} is not valid under any of the schemas listed in the 'anyOf' keyword",
                        show(inst)
                    ),
                )
            });
        }
        if let Some(subs) = get_arr(s, "oneOf") {
            let mut passed = Vec::new();
            for sub in subs {
                let one = self.eval(ctx, sub, inst, path)?;
                if one.errs.is_empty() {
                    passed.push(one);
                }
            }
            let n = passed.len();
            r.join(if n == 1 {
                passed.pop().unwrap_or_default()
            } else if n == 0 {
                Eval::fail(
                    path,
                    format!("{} is not valid under any of the schemas listed in the 'oneOf' keyword", show(inst)),
                )
            } else {
                Eval::fail(
                    path,
                    format!("{} is valid under more than one of the schemas listed in the 'oneOf' keyword", show(inst)),
                )
            });
        }
        if let Some(sub) = get(s, "not") {
            let one = self.eval(ctx, sub, inst, path)?;
            if one.errs.is_empty() {
                r.join(Eval::fail(
                    path,
                    format!("{} should not be valid under {}", show(inst), show(sub)),
                ));
            }
        }
        if let Some(cond) = get(s, "if") {
            let tested = self.eval(ctx, cond, inst, path)?;
            if tested.errs.is_empty() {
                r.join(tested);
                if let Some(t) = get(s, "then") {
                    let one = self.eval(ctx, t, inst, path)?;
                    r.join(one);
                }
            } else if let Some(e) = get(s, "else") {
                let one = self.eval(ctx, e, inst, path)?;
                r.join(one);
            }
        }
        Ok(r.keep())
    }

    fn count(&mut self, s: &Dyn, key: &str) -> Option<i64> {
        let v = get(s, key)?;
        Some(match int_of(v) {
            Some(n) => n,
            None => self.saturating(num(v)),
        })
    }

    fn object(
        &mut self,
        ctx: &Scope,
        s: &Dyn,
        inst: &Dyn,
        path: &str,
        before: &Eval,
    ) -> Result<Eval, String> {
        let pairs: Vec<(Rc<str>, Dyn)> = match inst {
            Dyn::O(p) => p.as_ref().clone(),
            _ => Vec::new(),
        };
        let names: Vec<String> = pairs.iter().map(|(k, _)| k.to_string()).collect();
        let has = |n: &str| names.iter().any(|x| x == n);
        let mut r = Eval::default();
        let mut evaluated: Vec<String> = Vec::new();
        if let Some(req) = get_arr(s, "required") {
            for x in req {
                let name = match x {
                    Dyn::S(t) => t.to_string(),
                    _ => String::new(),
                };
                if !has(&name) {
                    r.join(Eval::fail(
                        path,
                        format!("{} is a required property", quote(&name)),
                    ));
                }
            }
        }
        let len = pairs.len() as i64;
        if let Some(m) = self.count(s, "minProperties") {
            if len < m {
                r.join(Eval::fail(
                    path,
                    format!("{} has less than {m} properties", show(inst)),
                ));
            }
        }
        if let Some(m) = self.count(s, "maxProperties") {
            if len > m {
                r.join(Eval::fail(
                    path,
                    format!("{} has more than {m} properties", show(inst)),
                ));
            }
        }
        if let Some(deps) = get_obj(s, "dependentRequired") {
            for (name, needs) in deps {
                if has(name) {
                    if let Dyn::A(xs) = needs {
                        for x in xs.iter() {
                            let need = match x {
                                Dyn::S(t) => t.to_string(),
                                _ => String::new(),
                            };
                            if !has(&need) {
                                r.join(Eval::fail(
                                    path,
                                    format!(
                                        "{} is a required property when {} is present",
                                        quote(&need),
                                        quote(name)
                                    ),
                                ));
                            }
                        }
                    }
                }
            }
        }
        let props: Vec<(Rc<str>, Dyn)> = get_obj(s, "properties")
            .map(|p| p.to_vec())
            .unwrap_or_default();
        let patterns: Vec<(Rc<str>, Dyn)> = get_obj(s, "patternProperties")
            .map(|p| p.to_vec())
            .unwrap_or_default();
        let mut unexpected: Vec<String> = Vec::new();
        for (name, v) in &pairs {
            let mut matched = false;
            if let Some((_, sub)) = props.iter().find(|(p, _)| p == name) {
                matched = true;
                let one = self.eval(ctx, sub, v, &at(path, name))?;
                r.join(one);
            }
            for (pattern, sub) in &patterns {
                if crate::stdlib_regex::almide_regex_is_match(pattern, name) {
                    matched = true;
                    let one = self.eval(ctx, sub, v, &at(path, name))?;
                    r.join(one);
                }
            }
            if matched {
                evaluated.push(name.to_string());
            } else if let Some(extra) = get(s, "additionalProperties") {
                evaluated.push(name.to_string());
                if matches!(extra, Dyn::B(false)) {
                    unexpected.push(name.to_string());
                } else {
                    let one = self.eval(ctx, extra, v, &at(path, name))?;
                    r.join(one);
                }
            }
        }
        if !unexpected.is_empty() {
            let verb = if unexpected.len() == 1 { "was" } else { "were" };
            r.join(Eval::fail(
                path,
                format!(
                    "Additional properties are not allowed ({} {verb} unexpected)",
                    listed(&unexpected)
                ),
            ));
        }
        if let Some(sub) = get(s, "propertyNames") {
            for name in &names {
                let one = self.eval(ctx, sub, &Dyn::S(Rc::from(name.as_str())), path)?;
                r.join(one.errors_only());
            }
        }
        if let Some(deps) = get_obj(s, "dependentSchemas") {
            for (name, sub) in deps {
                if has(name) {
                    let one = self.eval(ctx, sub, inst, path)?;
                    r.join(one);
                }
            }
        }
        r.props.extend(evaluated);
        if let Some(sub) = get(s, "unevaluatedProperties") {
            let seen: Vec<String> = before.props.iter().chain(r.props.iter()).cloned().collect();
            let mut left: Vec<String> = Vec::new();
            for (name, v) in &pairs {
                if !seen.iter().any(|x| x.as_str() == name.as_ref()) {
                    if matches!(sub, Dyn::B(false)) {
                        left.push(name.to_string());
                    } else {
                        let one = self.eval(ctx, sub, v, &at(path, name))?;
                        r.join(one);
                    }
                    r.props.push(name.to_string());
                }
            }
            if !left.is_empty() {
                let verb = if left.len() == 1 { "was" } else { "were" };
                r.join(Eval::fail(
                    path,
                    format!(
                        "Unevaluated properties are not allowed ({} {verb} unexpected)",
                        listed(&left)
                    ),
                ));
            }
        }
        Ok(r.keep())
    }

    fn array(
        &mut self,
        ctx: &Scope,
        s: &Dyn,
        inst: &Dyn,
        path: &str,
        before: &Eval,
    ) -> Result<Eval, String> {
        let items: Vec<Dyn> = match inst {
            Dyn::A(xs) => xs.as_ref().clone(),
            _ => Vec::new(),
        };
        let n = items.len() as i64;
        let mut r = Eval::default();
        if let Some(m) = self.count(s, "minItems") {
            if n < m {
                r.join(Eval::fail(
                    path,
                    format!("{} has less than {m} item{}", show(inst), plural(m)),
                ));
            }
        }
        if let Some(m) = self.count(s, "maxItems") {
            if n > m {
                r.join(Eval::fail(
                    path,
                    format!("{} has more than {m} item{}", show(inst), plural(m)),
                ));
            }
        }
        if matches!(get(s, "uniqueItems"), Some(Dyn::B(true))) {
            let mut dup = false;
            for i in 0..items.len() {
                for j in i + 1..items.len() {
                    if eq(&items[i], &items[j]) {
                        dup = true;
                    }
                }
            }
            if dup {
                r.join(Eval::fail(
                    path,
                    format!("{} has non-unique elements", show(inst)),
                ));
            }
        }
        let prefix: Vec<Dyn> = get_arr(s, "prefixItems")
            .map(|p| p.to_vec())
            .unwrap_or_default();
        let mut done: Vec<i64> = Vec::new();
        for (i, sub) in prefix.iter().enumerate() {
            if let Some(v) = items.get(i) {
                let one = self.eval(ctx, sub, v, &format!("{path}/{i}"))?;
                r.join(one);
                done.push(i as i64);
            }
        }
        let mut all = false;
        if let Some(sub) = get(s, "items") {
            for (i, v) in items.iter().enumerate() {
                if i >= prefix.len() {
                    let one = self.eval(ctx, sub, v, &format!("{path}/{i}"))?;
                    r.join(one);
                }
            }
            all = true;
        }
        if let Some(sub) = get(s, "contains") {
            let mut hits: Vec<i64> = Vec::new();
            for (i, v) in items.iter().enumerate() {
                let one = self.eval(ctx, sub, v, &format!("{path}/{i}"))?;
                if one.errs.is_empty() {
                    hits.push(i as i64);
                }
            }
            let least = self.count(s, "minContains").unwrap_or(1);
            let most = self.count(s, "maxContains");
            let found = hits.len() as i64;
            if found < least {
                r.join(Eval::fail(
                    path,
                    if least == 1 {
                        format!("None of {} are valid under the given schema", show(inst))
                    } else {
                        format!(
                            "{} has less than {least} items valid under the given schema",
                            show(inst)
                        )
                    },
                ));
            }
            if let Some(m) = most {
                if found > m {
                    r.join(Eval::fail(
                        path,
                        format!(
                            "{} has more than {m} items valid under the given schema",
                            show(inst)
                        ),
                    ));
                }
            }
            done.extend(hits);
        }
        r.items.extend(done);
        r.all_items = r.all_items || all;
        if let Some(sub) = get(s, "unevaluatedItems") {
            if !(before.all_items || r.all_items) {
                let seen: Vec<i64> = before.items.iter().chain(r.items.iter()).copied().collect();
                let mut left = false;
                for (i, v) in items.iter().enumerate() {
                    if !seen.contains(&(i as i64)) {
                        if matches!(sub, Dyn::B(false)) {
                            left = true;
                        } else {
                            let one = self.eval(ctx, sub, v, &format!("{path}/{i}"))?;
                            r.join(one);
                        }
                    }
                }
                if left {
                    r.join(Eval::fail(path, "Unevaluated items are not allowed".into()));
                }
                r.all_items = true;
            }
        }
        Ok(r.keep())
    }

    fn string(&mut self, s: &Dyn, inst: &Dyn, path: &str) -> Eval {
        let text = match inst {
            Dyn::S(t) => t.to_string(),
            _ => String::new(),
        };
        let len = text.chars().count() as i64;
        let mut r = Eval::default();
        if let Some(m) = self.count(s, "minLength") {
            if len < m {
                r.join(Eval::fail(
                    path,
                    format!("{} is shorter than {m} character{}", show(inst), plural(m)),
                ));
            }
        }
        if let Some(m) = self.count(s, "maxLength") {
            if len > m {
                r.join(Eval::fail(
                    path,
                    format!("{} is longer than {m} character{}", show(inst), plural(m)),
                ));
            }
        }
        if let Some(p) = get_str(s, "pattern") {
            if !crate::stdlib_regex::almide_regex_is_match(&p, &text) {
                r.join(Eval::fail(
                    path,
                    format!("{} does not match {}", show(inst), quote(&p)),
                ));
            }
        }
        r.errors_only()
    }

    fn number(&mut self, s: &Dyn, inst: &Dyn, path: &str) -> Eval {
        let shown = show(inst);
        let mut r = Eval::default();
        if let Some(m) = get(s, "minimum") {
            if less(inst, m) {
                r.join(Eval::fail(
                    path,
                    format!("{shown} is less than the minimum of {}", show(m)),
                ));
            }
        }
        if let Some(m) = get(s, "maximum") {
            if less(m, inst) {
                r.join(Eval::fail(
                    path,
                    format!("{shown} is greater than the maximum of {}", show(m)),
                ));
            }
        }
        if let Some(m) = get(s, "exclusiveMinimum") {
            if !less(m, inst) {
                r.join(Eval::fail(
                    path,
                    format!(
                        "{shown} is less than or equal to the minimum of {}",
                        show(m)
                    ),
                ));
            }
        }
        if let Some(m) = get(s, "exclusiveMaximum") {
            if !less(inst, m) {
                r.join(Eval::fail(
                    path,
                    format!(
                        "{shown} is greater than or equal to the maximum of {}",
                        show(m)
                    ),
                ));
            }
        }
        if let Some(m) = get(s, "multipleOf") {
            if !multiple(inst, m) {
                r.join(Eval::fail(
                    path,
                    format!("{shown} is not a multiple of {}", show(m)),
                ));
            }
        }
        r.errors_only()
    }
}

/// a < b, exactly when both are integers
fn less(a: &Dyn, b: &Dyn) -> bool {
    match (a, b) {
        (Dyn::I(x), Dyn::I(y)) => x < y,
        _ => num(a) < num(b),
    }
}

/// x a whole number of m: exactly for integers; for floats the quotient is
/// whole, or within a rounding of the nearest whole number
fn multiple(x: &Dyn, m: &Dyn) -> bool {
    match (x, m) {
        (Dyn::I(a), Dyn::I(d)) => *d != 0 && a.wrapping_rem(*d) == 0,
        _ => {
            let q = num(x) / num(m);
            q.is_finite() && (q - q.round()).abs() <= 0.000000001 * q.abs()
        }
    }
}

fn generic(s: &Dyn, inst: &Dyn, path: &str) -> Eval {
    let mut r = Eval::default();
    if let Some(t) = get(s, "type") {
        let names: Vec<String> = match t {
            Dyn::S(one) => vec![one.to_string()],
            Dyn::A(xs) => xs
                .iter()
                .map(|x| match x {
                    Dyn::S(t) => t.to_string(),
                    _ => String::new(),
                })
                .collect(),
            _ => Vec::new(),
        };
        if !names.iter().any(|n| has_type(inst, n)) {
            let shown = names
                .iter()
                .map(|n| quote(n))
                .collect::<Vec<_>>()
                .join(", ");
            let word = if names.len() == 1 { "type" } else { "types" };
            r.join(Eval::fail(
                path,
                format!("{} is not of {word} {shown}", show(inst)),
            ));
        }
    }
    if let Some(e) = get(s, "enum") {
        let options: &[Dyn] = match e {
            Dyn::A(xs) => xs,
            _ => &[],
        };
        if !options.iter().any(|o| eq(o, inst)) {
            r.join(Eval::fail(
                path,
                format!("{} is not one of {}", show(inst), show(e)),
            ));
        }
    }
    if let Some(c) = get(s, "const") {
        if !eq(c, inst) {
            r.join(Eval::fail(path, format!("{} was expected", show(c))));
        }
    }
    r
}
