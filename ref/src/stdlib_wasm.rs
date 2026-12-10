//! wasm (ALS-D9, C-487): `wasm.surface` reads what a WebAssembly binary is
//! without compiling it. Written from the section and the WebAssembly core
//! and component binary formats: `kind` is "module" (version 1) or
//! "component" (version 13, layer 1); `imports` and `exports` are the names
//! of the outermost layer (a core import as `module.name`); `memories` lists
//! every memory defined at every depth; `customs` lists the outermost
//! layer's custom sections in order, each its name and contents. A section id below 128 that is not
//! known is passed over; anything malformed is the err
//! `wasm: <what> at byte N`, never a partial surface. Nesting is walked with
//! a stack of section ends, not by recursion.
use std::rc::Rc;

use crate::eval::{Flow, Interp};
use crate::value::Value;

pub const WASM_FNS: &[&str] = &["wasm.surface"];

pub fn call_wasm(_it: &mut Interp, name: &str, args: Vec<Value>) -> Option<Result<Value, Flow>> {
    if !WASM_FNS.contains(&name) {
        return None;
    }
    if args.len() != 1 {
        return Some(Err(Flow::Fatal(format!(
            "{name}: expected 1 argument(s), got {}",
            args.len()
        ))));
    }
    let bytes = match &args[0] {
        Value::Bytes(b) => b.borrow().clone(),
        other => {
            return Some(Err(Flow::Abstain {
                class: "semantics:type-mismatch".into(),
                reason: format!("{name}: expected Bytes, got {}", other.type_name()),
            }))
        }
    };
    Some(Ok(match surface(&bytes) {
        Ok(s) => Value::Ok(Rc::new(s.value())),
        Err(e) => Value::Err(Rc::new(Value::str(&e))),
    }))
}

struct Memory {
    memory64: bool,
    shared: bool,
    min: i64,
    max: Option<i64>,
}

#[derive(Default)]
struct Found {
    imports: Vec<String>,
    exports: Vec<String>,
    memories: Vec<Memory>,
    customs: Vec<(String, Vec<u8>)>,
}

struct Surface {
    component: bool,
    found: Found,
}

fn record(name: &str, fields: Vec<(&str, Value)>) -> Value {
    Value::Record {
        type_name: Some(Rc::from(name)),
        fields: Rc::new(fields.into_iter().map(|(k, v)| (Rc::from(k), v)).collect()),
    }
}

fn strings(v: &[String]) -> Value {
    Value::List(Rc::new(v.iter().map(|s| Value::str(s)).collect()))
}

impl Surface {
    fn value(&self) -> Value {
        let memories = self
            .found
            .memories
            .iter()
            .map(|m| {
                record(
                    "WasmMemory",
                    vec![
                        ("memory64", Value::Bool(m.memory64)),
                        ("shared", Value::Bool(m.shared)),
                        ("min", Value::Int(m.min)),
                        (
                            "max",
                            match m.max {
                                Some(x) => Value::Some(Rc::new(Value::Int(x))),
                                None => Value::None,
                            },
                        ),
                    ],
                )
            })
            .collect();
        let customs = self
            .found
            .customs
            .iter()
            .map(|(name, contents)| {
                Value::Tuple(Rc::new(vec![
                    Value::str(name),
                    Value::Bytes(Rc::new(std::cell::RefCell::new(contents.clone()))),
                ]))
            })
            .collect();
        record(
            "WasmSurface",
            vec![
                (
                    "kind",
                    Value::str(if self.component {
                        "component"
                    } else {
                        "module"
                    }),
                ),
                ("imports", strings(&self.found.imports)),
                ("exports", strings(&self.found.exports)),
                ("memories", Value::List(Rc::new(memories))),
                ("customs", Value::List(Rc::new(customs))),
            ],
        )
    }
}

fn err(p: usize, what: &str) -> String {
    format!("wasm: {what} at byte {p}")
}

struct B<'a> {
    b: &'a [u8],
}

/// Where a section goes in a core module: the known sections once each, in
/// this order (tag after memory, data count before code); custom (0)
/// anywhere. In a component every order is allowed. -1 for an unknown id.
fn rank(id: i32, component: bool) -> i32 {
    if component {
        return if (0..=12).contains(&id) { id } else { -1 };
    }
    match id {
        0..=5 => id,
        13 => 6,
        6 => 7,
        7 => 8,
        8 => 9,
        9 => 10,
        12 => 11,
        10 => 12,
        11 => 13,
        _ => -1,
    }
}

impl<'a> B<'a> {
    fn at(&self, p: usize) -> i32 {
        self.b.get(p).map(|&c| c as i32).unwrap_or(-1)
    }

    /// the 8-byte header at p: true for a component
    fn header(&self, p: usize) -> Result<bool, String> {
        if self.at(p) != 0 || self.at(p + 1) != 97 || self.at(p + 2) != 115 || self.at(p + 3) != 109
        {
            return Err(err(p, "not WebAssembly: missing the \\0asm header"));
        }
        let (v0, v1, l0, l1) = (
            self.at(p + 4),
            self.at(p + 5),
            self.at(p + 6),
            self.at(p + 7),
        );
        let version = v0 + v1 * 256;
        let layer = l0 + l1 * 256;
        if layer == 0 && version == 1 {
            Ok(false)
        } else if layer == 1 && version == 13 {
            Ok(true)
        } else if layer < 0 || version < 0 {
            Err(err(p, "a header cut short"))
        } else {
            Err(err(
                p + 4,
                &format!("an unknown version {version} of layer {layer}"),
            ))
        }
    }

    /// an unsigned LEB128 number at p, up to 63 bits; a tenth byte may only
    /// end the number
    fn uleb(&self, p: usize, end: usize) -> Result<(i64, usize), String> {
        let mut value: i64 = 0;
        let mut shift: i64 = 1;
        let mut q = p;
        loop {
            if q >= end {
                return Err(err(q, "a number cut short"));
            }
            let byte = self.at(q) as i64;
            if q - p == 9 {
                if byte != 0 {
                    return Err(err(p, "a number too large"));
                }
                return Ok((value, q + 1));
            }
            value = value.wrapping_add((byte % 128).wrapping_mul(shift));
            q += 1;
            if byte < 128 {
                return Ok((value, q));
            }
            shift = shift.wrapping_mul(128);
        }
    }

    /// the section at p: its id, where its contents start, where it ends
    fn section(&self, p: usize, end: usize) -> Result<(i32, usize, usize), String> {
        let id = self.at(p);
        let (size, body) = self.uleb(p + 1, end)?;
        let size = size.max(0) as usize;
        if body.saturating_add(size) > end {
            return Err(err(p, &format!("section {id} runs past the end")));
        }
        Ok((id, body, body + size))
    }

    /// a name: a length, then that many bytes of UTF-8
    fn name(&self, p: usize, end: usize) -> Result<(String, usize), String> {
        let (len, q) = self.uleb(p, end)?;
        let len = len.max(0) as usize;
        if q.saturating_add(len) > end {
            return Err(err(p, "a name runs past the end of its section"));
        }
        match std::str::from_utf8(&self.b[q..q + len]) {
            Ok(s) => Ok((s.to_owned(), q + len)),
            Err(_) => Err(err(p, "a name that is not UTF-8")),
        }
    }

    /// a reference or value type: one byte, or 0x63 / 0x64 and a heap type
    fn skip_type(&self, p: usize, end: usize) -> Result<usize, String> {
        let t = self.at(p);
        if t == 99 || t == 100 {
            let q = if self.at(p + 1) == 101 { p + 2 } else { p + 1 };
            Ok(self.uleb(q, end)?.1)
        } else if t < 0 {
            Err(err(p, "a type cut short"))
        } else {
            Ok(p + 1)
        }
    }

    /// limits at p: flags, the least size, the greatest when flagged, and a
    /// custom page size's log2 when flag 8 is set
    fn limits(&self, p: usize, end: usize, flag_bits: i32) -> Result<(Memory, usize), String> {
        let flags = self.at(p);
        if flags < 0 || flags >= flag_bits {
            return Err(err(p, "limits with unknown flags"));
        }
        let (min, q) = self.uleb(p + 1, end)?;
        let (max, r) = if flags % 2 == 1 {
            let (m, r2) = self.uleb(q, end)?;
            (Some(m), r2)
        } else {
            (None, q)
        };
        let s = if flags / 8 % 2 == 1 {
            self.uleb(r, end)?.1
        } else {
            r
        };
        Ok((
            Memory {
                memory64: flags / 4 % 2 == 1,
                shared: flags / 2 % 2 == 1,
                min,
                max,
            },
            s,
        ))
    }

    /// a custom section: its name, then its contents to the section's end
    fn custom(&self, p: usize, end: usize) -> Result<Found, String> {
        let (name, q) = self.name(p, end)?;
        Ok(Found {
            customs: vec![(name, self.b[q..end].to_vec())],
            ..Found::default()
        })
    }

    fn count(&self, p: usize, end: usize) -> Result<(i64, usize), String> {
        self.uleb(p, end)
    }

    fn memories(&self, p0: usize, end: usize) -> Result<Found, String> {
        let (count, mut p) = self.count(p0, end)?;
        let mut found = Found::default();
        for _ in 0..count {
            let (m, q) = self.limits(p, end, 16)?;
            found.memories.push(m);
            p = q;
        }
        if p != end {
            return Err(err(p, "the memory section has bytes after its last memory"));
        }
        Ok(found)
    }

    /// what a core import describes, skipped
    fn skip_core_desc(&self, p: usize, end: usize) -> Result<usize, String> {
        match self.at(p) {
            0 | 32 => Ok(self.uleb(p + 1, end)?.1),
            1 => {
                let q = self.skip_type(p + 1, end)?;
                Ok(self.limits(q, end, 8)?.1)
            }
            2 => Ok(self.limits(p + 1, end, 16)?.1),
            3 => {
                let q = self.skip_type(p + 1, end)?;
                if self.at(q) == 0 || self.at(q) == 1 {
                    Ok(q + 1)
                } else {
                    Err(err(q, "a global's mutability is 0 or 1"))
                }
            }
            4 => {
                if self.at(p + 1) != 0 {
                    Err(err(p + 1, "a tag's attribute is 0"))
                } else {
                    Ok(self.uleb(p + 2, end)?.1)
                }
            }
            _ => Err(err(p, "an unknown kind of import")),
        }
    }

    fn core_imports(&self, p0: usize, end: usize) -> Result<Found, String> {
        let (count, mut p) = self.count(p0, end)?;
        let mut found = Found::default();
        for _ in 0..count {
            let (owner, q) = self.name(p, end)?;
            let (field, r) = self.name(q, end)?;
            let d = self.at(r);
            if field.is_empty() && (d == 127 || d == 126) {
                return Err(err(r, "the compact import encoding is not supported"));
            }
            p = self.skip_core_desc(r, end)?;
            found.imports.push(format!("{owner}.{field}"));
        }
        if p != end {
            return Err(err(p, "the import section has bytes after its last import"));
        }
        Ok(found)
    }

    fn core_exports(&self, p0: usize, end: usize) -> Result<Found, String> {
        let (count, mut p) = self.count(p0, end)?;
        let mut found = Found::default();
        for _ in 0..count {
            let (name, q) = self.name(p, end)?;
            let kind = self.at(q);
            if kind < 0 || (kind > 4 && kind != 32) {
                return Err(err(q, "an unknown kind of export"));
            }
            p = self.uleb(q + 1, end)?.1;
            found.exports.push(name);
        }
        if p != end {
            return Err(err(p, "the export section has bytes after its last export"));
        }
        Ok(found)
    }

    /// a component's import or export name: 0x00 or 0x01, then the name
    fn component_name(&self, p: usize, end: usize) -> Result<(String, usize), String> {
        match self.at(p) {
            0 | 1 => self.name(p + 1, end),
            2 => Err(err(p, "a component name with options is not supported")),
            _ => Err(err(p, "an unknown kind of component name")),
        }
    }

    /// a component's external kind (0x00 0x11 for a core module, 1 to 5)
    fn component_kind(&self, p: usize) -> Result<(i32, usize), String> {
        let k = self.at(p);
        if k == 0 {
            if self.at(p + 1) == 17 {
                Ok((0, p + 2))
            } else {
                Err(err(p, "an unknown kind of core item"))
            }
        } else if (1..=5).contains(&k) {
            Ok((k, p + 1))
        } else {
            Err(err(p, "an unknown kind of component item"))
        }
    }

    /// a component's type reference, skipped
    fn skip_type_ref(&self, p: usize, end: usize) -> Result<usize, String> {
        let (kind, q) = self.component_kind(p)?;
        if kind == 2 {
            let t = self.at(q);
            if (64..=127).contains(&t) {
                Ok(q + 1)
            } else {
                Ok(self.uleb(q, end)?.1)
            }
        } else if kind == 3 {
            match self.at(q) {
                1 => Ok(q + 1),
                0 => Ok(self.uleb(q + 1, end)?.1),
                _ => Err(err(q, "an unknown type bound")),
            }
        } else {
            Ok(self.uleb(q, end)?.1)
        }
    }

    fn component_imports(&self, p0: usize, end: usize) -> Result<Found, String> {
        let (count, mut p) = self.count(p0, end)?;
        let mut found = Found::default();
        for _ in 0..count {
            let (name, q) = self.component_name(p, end)?;
            p = self.skip_type_ref(q, end)?;
            found.imports.push(name);
        }
        if p != end {
            return Err(err(p, "the import section has bytes after its last import"));
        }
        Ok(found)
    }

    fn component_exports(&self, p0: usize, end: usize) -> Result<Found, String> {
        let (count, mut p) = self.count(p0, end)?;
        let mut found = Found::default();
        for _ in 0..count {
            let (name, q) = self.component_name(p, end)?;
            let (_, r) = self.component_kind(q)?;
            let (_, s) = self.uleb(r, end)?;
            p = match self.at(s) {
                0 => s + 1,
                1 => self.skip_type_ref(s + 1, end)?,
                _ => return Err(err(s, "an export's type is 0, or 1 and a type")),
            };
            found.exports.push(name);
        }
        if p != end {
            return Err(err(p, "the export section has bytes after its last export"));
        }
        Ok(found)
    }
}

fn surface(bytes: &[u8]) -> Result<Surface, String> {
    let r = B { b: bytes };
    let n = bytes.len();
    let top = r.header(0)?;
    let mut all = Found::default();
    // the open layers: where each ends, whether it is a component, and the
    // rank of the last section its core module read
    let mut layers: Vec<(usize, bool, i32)> = vec![(n, top, 0)];
    let mut p = 8;
    while let Some(&(end, component, last)) = layers.last() {
        let outer = layers.len() == 1;
        if p == end {
            layers.pop();
            continue;
        }
        if p > end {
            return Err(err(p, "a section runs past the end of its layer"));
        }
        let (id, body, next) = r.section(p, end)?;
        let rk = rank(id, component);
        if id >= 128 {
            return Err(err(p, &format!("a malformed section id {id}")));
        }
        if rk < 0 {
            p = next;
            continue;
        }
        if !component && id != 0 && rk <= last {
            return Err(err(p, &format!("section {id} out of order")));
        }
        if component && (id == 1 || id == 4) {
            let inner = r.header(body)?;
            if inner != (id == 4) {
                return Err(err(
                    body,
                    if id == 4 {
                        "a component section that holds a core module"
                    } else {
                        "a core module section that holds a component"
                    },
                ));
            }
            layers.push((next, inner, 0));
            p = body + 8;
            continue;
        }
        let found = if outer && id == 0 {
            r.custom(body, next)?
        } else if !component && id == 5 {
            r.memories(body, next)?
        } else if outer && !component && id == 2 {
            r.core_imports(body, next)?
        } else if outer && !component && id == 7 {
            r.core_exports(body, next)?
        } else if outer && component && id == 10 {
            r.component_imports(body, next)?
        } else if outer && component && id == 11 {
            r.component_exports(body, next)?
        } else {
            Found::default()
        };
        if !component && id != 0 {
            if let Some(top) = layers.last_mut() {
                top.2 = rk;
            }
        }
        all.imports.extend(found.imports);
        all.exports.extend(found.exports);
        all.memories.extend(found.memories);
        all.customs.extend(found.customs);
        p = next;
    }
    Ok(Surface {
        component: top,
        found: all,
    })
}
