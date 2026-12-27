//! Round-2 stdlib modules: the dynamic `Value` (ALS-D2/D6), `json` (ALS-T3,
//! D1, D3), `bytes` (ALS-D5/D7), and the effectful `fs` / `env` / `io` /
//! `process` surfaces. Same doctrine as stdlib.rs: written from the chapters
//! and the fixtures those chapters cite; unknown edges abstain with a class.

use std::cmp::Ordering;
use std::rc::Rc;

use crate::eval::{Flow, Interp};
use crate::value::{dyn_text, json_quote, values_eq, Callable, Dyn, PathSeg, Value, F64};

pub const EXT_FNS: &[&str] = &[
    // value
    "value.get",
    "value.get_string",
    "value.get_int",
    "value.get_float",
    "value.get_bool",
    "value.get_array",
    "value.as_object",
    "value.root",
    "value.key",
    "value.index",
    "value.get_path",
    "value.set_path",
    "value.remove_path",
    "value.as_string",
    "value.as_int",
    "value.as_float",
    "value.as_bool",
    "value.as_array",
    "value.str",
    "value.string",
    "value.int",
    "value.float",
    "value.bool",
    "value.object",
    "value.array",
    "value.null",
    "value.pick",
    "value.omit",
    "value.merge",
    // json
    "json.parse",
    "json.stringify",
    "json.stringify_pretty",
    "json.null",
    "json.object",
    "json.array",
    "json.keys",
    "json.from_string",
    "json.from_int",
    "json.from_bool",
    "json.from_float",
    "json.get",
    // bytes
    "bytes.new",
    "bytes.zeros",
    "bytes.from_list",
    "bytes.from_string",
    "bytes.to_list",
    "bytes.len",
    "bytes.is_empty",
    "bytes.is_valid_utf8",
    "bytes.starts_with",
    "bytes.ends_with",
    "bytes.insert",
    "bytes.remove_at",
    "bytes.reverse",
    "bytes.skip",
    "bytes.split",
    "bytes.xor",
    "bytes.get",
    "bytes.slice",
    "bytes.repeat",
    "bytes.set",
    "bytes.push",
    "bytes.clear",
    "bytes.append",
    "bytes.append_bytes",
    "bytes.compare",
    "bytes.is_eof",
    "bytes.map",
    "bytes.next_bytes",
    "bytes.to_string_lossy",
    "bytes.contains",
    "bytes.index_of",
    "ffi.region",
    "ffi.alloc",
    "ffi.len",
    "ffi.is_writable",
    "ffi.read",
    "ffi.write",
    "ffi.to_bytes",
    "ffi.slice",
    "deque.from_list",
    "deque.len",
    "deque.to_list",
    "bytes.to_string",
    "bytes.append_i16_le",
    "bytes.fill",
    "bytes.copy_from",
    // the width decoders/encoders stdlib/bytes.almd's typed IO sits on
    "bytes.__read_u16_le",
    "bytes.__read_u16_be",
    "bytes.__read_i16_le",
    "bytes.__read_i16_be",
    "bytes.__read_u32_le",
    "bytes.__read_u32_be",
    "bytes.__read_i32_le",
    "bytes.__read_i32_be",
    "bytes.__read_i64_le",
    "bytes.__read_i64_be",
    "bytes.__read_f32_le",
    "bytes.__read_f32_be",
    "bytes.__read_f64_le",
    "bytes.__read_f64_be",
    "bytes.__set_u16_le",
    "bytes.__set_u16_be",
    "bytes.__set_i16_le",
    "bytes.__set_i16_be",
    "bytes.__set_u32_le",
    "bytes.__set_u32_be",
    "bytes.__set_i32_le",
    "bytes.__set_i32_be",
    "bytes.__set_i64_le",
    "bytes.__set_i64_be",
    "bytes.__set_f32_le",
    "bytes.__set_f32_be",
    "bytes.__set_f64_le",
    "bytes.__set_f64_be",
    "bytes.__set_u8",
    // typed IO (R-bytes-01): get_ (none unless the window fits), next_
    // (cursor), put_ (in place; a window outside 0..len is a panic)
    "bytes.get_u8",
    "bytes.get_u16_le",
    "bytes.get_f16_le",
    "bytes.get_u16_be",
    "bytes.get_i16_le",
    "bytes.get_i16_be",
    "bytes.get_u32_le",
    "bytes.get_u32_be",
    "bytes.get_i32_le",
    "bytes.get_i32_be",
    "bytes.get_i64_le",
    "bytes.get_i64_be",
    "bytes.get_f32_le",
    "bytes.get_f32_be",
    "bytes.get_f64_le",
    "bytes.get_f64_be",
    "bytes.next_u8",
    "bytes.get_bool",
    "bytes.next_bool",
    "bytes.put_bool",
    "bytes.next_u16_le",
    "bytes.next_u16_be",
    "bytes.next_i16_le",
    "bytes.next_i16_be",
    "bytes.next_u32_le",
    "bytes.next_u32_be",
    "bytes.next_i32_le",
    "bytes.next_i32_be",
    "bytes.next_i64_le",
    "bytes.next_i64_be",
    "bytes.next_f32_le",
    "bytes.next_f32_be",
    "bytes.next_f64_le",
    "bytes.next_f64_be",
    "bytes.put_u8",
    "bytes.put_u16_le",
    "bytes.put_u16_be",
    "bytes.put_i16_le",
    "bytes.put_i16_be",
    "bytes.put_u32_le",
    "bytes.put_u32_be",
    "bytes.put_i32_le",
    "bytes.put_i32_be",
    "bytes.put_i64_le",
    "bytes.put_i64_be",
    "bytes.put_f32_le",
    "bytes.put_f32_be",
    "bytes.put_f64_le",
    "bytes.put_f64_be",
    // the f16 typed IO and the counted runs (get_<t>_array, R-bytes-01)
    "bytes.get_u16_le_array",
    "bytes.__read_u16_le_array",
    "bytes.get_u16_be_array",
    "bytes.__read_u16_be_array",
    "bytes.get_i16_le_array",
    "bytes.__read_i16_le_array",
    "bytes.get_i16_be_array",
    "bytes.__read_i16_be_array",
    "bytes.get_u32_le_array",
    "bytes.__read_u32_le_array",
    "bytes.get_u32_be_array",
    "bytes.__read_u32_be_array",
    "bytes.get_i32_le_array",
    "bytes.__read_i32_le_array",
    "bytes.get_i32_be_array",
    "bytes.__read_i32_be_array",
    "bytes.get_i64_le_array",
    "bytes.__read_i64_le_array",
    "bytes.get_i64_be_array",
    "bytes.__read_i64_be_array",
    "bytes.get_f32_le_array",
    "bytes.__read_f32_le_array",
    "bytes.get_f32_be_array",
    "bytes.__read_f32_be_array",
    "bytes.get_f64_le_array",
    "bytes.__read_f64_le_array",
    "bytes.get_f64_be_array",
    "bytes.__read_f64_be_array",
    "bytes.get_f16_le",
    "bytes.get_f16_be",
    "bytes.next_f16_le",
    "bytes.next_f16_be",
    "bytes.get_f16_le_array",
    "bytes.__read_f16_le_array",
    "bytes.read_u16_le",
    "bytes.read_u32_le",
    "bytes.read_i32_le",
    "bytes.read_i64_le",
    "bytes.read_f16_le",
    "bytes.read_f32_le",
    "bytes.read_f64_le",
    "bytes.read_u16_be",
    "bytes.read_u32_be",
    "bytes.read_i32_be",
    "bytes.read_i64_be",
    "bytes.read_f32_be",
    "bytes.read_f64_be",
    "bytes.set_u8",
    "bytes.set_u16_le",
    "bytes.set_u32_le",
    "bytes.set_i32_le",
    "bytes.set_i64_le",
    "bytes.set_f32_le",
    "bytes.set_f64_le",
    "bytes.set_u16_be",
    "bytes.set_u32_be",
    "bytes.set_i32_be",
    "bytes.set_i64_be",
    "bytes.set_f32_be",
    "bytes.set_f64_be",
    "bytes.append_u8",
    "bytes.append_u16_le",
    "bytes.append_u32_le",
    "bytes.append_i32_le",
    "bytes.append_i64_le",
    "bytes.append_f32_le",
    "bytes.append_f64_le",
    "bytes.append_u16_be",
    "bytes.append_u32_be",
    "bytes.append_i32_be",
    "bytes.append_i64_be",
    "bytes.append_f32_be",
    "bytes.append_f64_be",
    // fs / env / io / process
    "fs.read_text",
    "fs.read_bytes",
    "fs.write",
    "fs.write_text",
    "fs.write_bytes",
    "fs.append",
    "fs.append_text",
    "fs.append_bytes",
    "fs.mkdir_p",
    "fs.exists",
    "fs.read_lines",
    "fs.remove",
    "fs.list_dir",
    "fs.is_dir",
    "fs.is_file",
    "fs.is_symlink",
    "fs.copy",
    "fs.rename",
    "fs.remove_all",
    "fs.temp_dir",
    "fs.create_temp_file",
    "fs.create_temp_dir",
    "fs.read_text_if_exists",
    "fs.fold_lines",
    "fs.for_each_line",
    "fs.fold_lines_range",
    "fs.fold_lines_chunked",
    "fs.open_root",
    "fs.root_read_text",
    "fs.root_write_text",
    "fs.root_list_dir",
    "fs.root_exists",
    "fs.root_remove",
    "env.args",
    "env.get",
    "env.secret",
    "env.set",
    "env.remove",
    "env.vars",
    "env.sleep_ms",
    "env.cwd",
    "env.os",
    "io.print",
    "process.exit",
    // late arrivals for the core modules
    "string.push",
    "string.clear",
    "list.group_by",
];

fn arity(name: &str, args: &[Value], n: usize) -> Result<(), Flow> {
    if args.len() != n {
        // The implementation type-checked this call, so a count the
        // evaluator does not model is an OVERLOAD it has not implemented
        // (bytes.set_int32's 4-argument endian form, C-213) — an abstain
        // under the stdlib class, never a fault (totality-or-abstain).
        return Err(Flow::Abstain {
            class: format!("stdlib:{name}"),
            reason: format!(
                "{name}: expected {n} argument(s), got {} — unmodelled overload",
                args.len()
            ),
        });
    }
    Ok(())
}

fn mismatch<T>(name: &str, want: &str, got: &Value) -> Result<T, Flow> {
    Err(Flow::Abstain {
        class: "semantics:type-mismatch".into(),
        reason: format!("{name}: expected {want}, got {}", got.type_name()),
    })
}

fn want_str<'a>(name: &str, v: &'a Value) -> Result<&'a Rc<str>, Flow> {
    match v {
        Value::Str(s) => Ok(s),
        other => mismatch(name, "String", other),
    }
}

fn want_int(name: &str, v: &Value) -> Result<i64, Flow> {
    match v {
        Value::Int(n) => Ok(*n),
        other => mismatch(name, "Int", other),
    }
}

fn want_float(name: &str, v: &Value) -> Result<f64, Flow> {
    match v {
        Value::Float(f) => Ok(f.0),
        other => mismatch(name, "Float", other),
    }
}

/// C-210: every bytes float writer is a NaN-observation boundary — a NaN of
/// any sign or payload writes the one canonical f64 pattern. The whole writer
/// family (append, set, write) reads its bits from here.
pub(crate) fn obs_bits_f64(x: f64) -> u64 {
    if x.is_nan() {
        0x7FF8_0000_0000_0000
    } else {
        x.to_bits()
    }
}

/// C-210: the binary32 twin of [`obs_bits_f64`] — canonical f32 0x7FC00000.
pub(crate) fn obs_bits_f32(x: f32) -> u32 {
    if x.is_nan() {
        0x7FC0_0000
    } else {
        x.to_bits()
    }
}

fn want_bool(name: &str, v: &Value) -> Result<bool, Flow> {
    match v {
        Value::Bool(b) => Ok(*b),
        other => mismatch(name, "Bool", other),
    }
}

fn want_list<'a>(name: &str, v: &'a Value) -> Result<&'a Rc<Vec<Value>>, Flow> {
    match v {
        Value::List(xs) => Ok(xs),
        other => mismatch(name, "List", other),
    }
}

fn want_dyn<'a>(name: &str, v: &'a Value) -> Result<&'a Dyn, Flow> {
    match v {
        Value::Dyn(d) => Ok(d),
        other => mismatch(name, "Value", other),
    }
}

fn want_bytes(name: &str, v: &Value) -> Result<Rc<std::cell::RefCell<Vec<u8>>>, Flow> {
    match v {
        Value::Bytes(b) => Ok(b.clone()),
        other => mismatch(name, "Bytes", other),
    }
}

/// a Region's shared buffer
type RegionBuf = Rc<std::cell::RefCell<Vec<u8>>>;

/// a Region's buffer, its writable flag, and the view's offset and length
/// in the buffer (ADR-0031, C-062)
fn want_region(name: &str, v: &Value) -> Result<(RegionBuf, bool, usize, usize), Flow> {
    match v {
        Value::Region(b, w, o, l) => Ok((b.clone(), *w, *o, *l)),
        other => mismatch(name, "Region", other),
    }
}

fn bytes_val(v: Vec<u8>) -> Value {
    Value::Bytes(Rc::new(std::cell::RefCell::new(v)))
}

fn want_path<'a>(name: &str, v: &'a Value) -> Result<&'a Rc<Vec<PathSeg>>, Flow> {
    match v {
        Value::Path(p) => Ok(p),
        other => mismatch(name, "JsonPath", other),
    }
}

fn ok(v: Value) -> Value {
    Value::Ok(Rc::new(v))
}

/// `rel` under `dir` (C-392), or None when it leaves the root.
fn root_resolve(dir: &str, rel: &str) -> Option<String> {
    if rel.starts_with('/') {
        return None;
    }
    // The segments between `/`s, written over chars (ADR-0015 clause 5).
    let mut raw: Vec<String> = vec![String::new()];
    for c in rel.chars() {
        if c == '/' {
            raw.push(String::new());
        } else if let Some(last) = raw.last_mut() {
            last.push(c);
        }
    }
    let mut segs: Vec<String> = Vec::new();
    for seg in raw {
        match seg.as_str() {
            "" | "." => {}
            ".." => {
                segs.pop()?;
            }
            _ => segs.push(seg),
        }
    }
    let mut at = dir.to_string();
    for seg in &segs {
        at = format!("{at}/{seg}");
        if std::path::Path::new(&at)
            .symlink_metadata()
            .is_ok_and(|m| m.file_type().is_symlink())
        {
            return None;
        }
    }
    Some(at)
}

fn err_str(s: &str) -> Value {
    Value::Err(Rc::new(Value::str(s)))
}

/// C-421 / C-439: the names no environment holds, checked in this order by
/// both env.set and env.remove. The text names no user data (C-418).
fn env_name_refusal(k: &str) -> Option<&'static str> {
    if k.is_empty() {
        Some("empty name")
    } else if k.contains('=') {
        Some("name contains '='")
    } else if k.contains('\0') {
        Some("name contains NUL")
    } else {
        None
    }
}

fn some(v: Value) -> Value {
    Value::Some(Rc::new(v))
}

fn io_err(e: std::io::Error) -> Value {
    err_str(&e.to_string())
}

/// C-215: an fs failure inside a walker names the call and its quoted path
fn fs_call_err(call: &str, path: &str, e: std::io::Error) -> Value {
    err_str(&format!("{call}({}): {e}", err_operand(path)))
}

/// `read_line` over bytes from `at`: the line through its `\n` (or the end),
/// and how many bytes it took
fn read_line_at(data: &[u8], at: usize) -> (&[u8], usize) {
    if at >= data.len() {
        return (&[], 0);
    }
    let rest = &data[at..];
    match rest.iter().position(|b| *b == b'\n') {
        Some(k) => (&rest[..=k], k + 1),
        None => (rest, rest.len()),
    }
}

/// The range walk of `fs.fold_lines_range`; the inner Err is a read error's
/// text (a line that is not UTF-8)
fn fold_byte_range(
    it: &mut Interp,
    c: &Rc<Callable>,
    data: &[u8],
    start: i64,
    end: i64,
    init: Value,
) -> Result<Result<Value, String>, Flow> {
    let mut pos: usize = if start > 0 { (start - 1) as usize } else { 0 };
    if start > 0 {
        let (_, n) = read_line_at(data, pos);
        if n == 0 {
            return Ok(Ok(init));
        }
        pos += n;
    }
    let mut acc = init;
    while (pos as i64) < end {
        let (line, n) = read_line_at(data, pos);
        if n == 0 {
            break;
        }
        pos += n;
        let mut line = line;
        if line.last() == Some(&b'\n') {
            line = &line[..line.len() - 1];
            if line.last() == Some(&b'\r') {
                line = &line[..line.len() - 1];
            }
        }
        let text = match std::str::from_utf8(line) {
            Ok(t) => t,
            Err(_) => return Ok(Err("stream did not contain valid UTF-8".into())),
        };
        acc = it.call_value(c, vec![acc, Value::str(text)])?;
    }
    Ok(Ok(acc))
}

/// C-418: `"s"` with every character of C-418's set (`ERR_ESCAPED`) written
/// `\\n` `\\r` `\\t` `\\0` or `\\u{hex}`; every other character, quote and
/// backslash included, kept as is.
pub(crate) fn err_operand(s: &str) -> String {
    format!("\"{}\"", err_escape(s))
}

/// C-418's set as ALS-R5 states it (#4126, #4265): C0, DEL and C1, every
/// character of General Category Cf, Zl or Zp (Unicode 16.0), and the Tags
/// block U+E0000..=U+E007F, as sorted inclusive ranges.
const ERR_ESCAPED: &[(u32, u32)] = &[
    (0x0000, 0x001f),
    (0x007f, 0x009f),
    (0x00ad, 0x00ad),
    (0x0600, 0x0605),
    (0x061c, 0x061c),
    (0x06dd, 0x06dd),
    (0x070f, 0x070f),
    (0x0890, 0x0891),
    (0x08e2, 0x08e2),
    (0x180e, 0x180e),
    (0x200b, 0x200f),
    (0x2028, 0x202e),
    (0x2060, 0x2064),
    (0x2066, 0x206f),
    (0xfeff, 0xfeff),
    (0xfff9, 0xfffb),
    (0x110bd, 0x110bd),
    (0x110cd, 0x110cd),
    (0x13430, 0x1343f),
    (0x1bca0, 0x1bca3),
    (0x1d173, 0x1d17a),
    (0xe0000, 0xe007f),
];

/// C-418's escape without the quotes: the form an error text uses for an
/// operand it does not quote (datetime.parse_iso's offset, json.parse's
/// unexpected character; #4126).
pub fn err_escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let n = c as u32;
        let escaped = ERR_ESCAPED.iter().any(|&(lo, hi)| lo <= n && n <= hi);
        match c {
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            _ if escaped => out.push_str(&format!("\\u{{{n:x}}}")),
            _ => out.push(c),
        }
    }
    out
}

/// dispatch; None = not an ext function (caller abstains)
pub fn call_ext(it: &mut Interp, name: &str, args: Vec<Value>) -> Option<Result<Value, Flow>> {
    // ALS-R5 / C-418: a failed fs path call names the call and its path
    // operands, quoted, their control and bidi characters escaped — every
    // whole-file reader and writer, the directory calls, copy and rename.
    let operands: Option<Vec<String>> = match name {
        "fs.read_text"
        | "fs.read_bytes"
        | "fs.read_lines"
        | "fs.read_text_if_exists"
        | "fs.read_bytes_if_exists"
        | "fs.read_lines_if_exists"
        | "fs.write"
        | "fs.write_text"
        | "fs.write_bytes"
        | "fs.append"
        | "fs.append_text"
        | "fs.append_bytes"
        | "fs.mkdir_p"
        | "fs.list_dir"
        | "fs.remove"
        | "fs.remove_all"
        | "fs.stat"
        | "fs.copy"
        | "fs.walk"
        | "fs.rename" => args
            .iter()
            .take(if name == "fs.copy" || name == "fs.rename" {
                2
            } else {
                1
            })
            .map(|a| match a {
                Value::Str(s) => Some(err_operand(s)),
                _ => None,
            })
            .collect(),
        _ => None,
    };
    let Some(ops) = operands else {
        return match dispatch(it, name, args) {
            Ok(r) => Some(r),
            Err(Flow::Fatal(m)) if &*m == "__not_ext__" => None,
            Err(f) => Some(Err(f)),
        };
    };
    // the fs calls stdlib_ext2 owns (the `_if_exists` twins, stat) are
    // reached from here so they carry the same prefix
    let r = match dispatch(it, name, args.clone()) {
        Ok(r) => r,
        Err(Flow::Fatal(m)) if &*m == "__not_ext__" => {
            crate::stdlib_ext2::call_ext2(it, name, args)?
        }
        Err(f) => Err(f),
    };
    match r {
        Ok(Value::Err(e)) => {
            let reason = match &*e {
                Value::Str(m) => m.to_string(),
                _ => return Some(Ok(Value::Err(e))),
            };
            // the earlier spellings answer under the call they now are
            let call = match name {
                "fs.write" => "fs.write_text",
                "fs.append" => "fs.append_text",
                other => other,
            };
            Some(Ok(err_str(&format!(
                "{call}({}): {reason}",
                ops.join(", ")
            ))))
        }
        other => Some(other),
    }
}

fn dispatch(it: &mut Interp, name: &str, args: Vec<Value>) -> Result<Result<Value, Flow>, Flow> {
    // ALS-DT5: past the deadline, an operation on the outside does not start
    if ["fs.", "process.", "http.", "net.", "unix.", "io.read"]
        .iter()
        .any(|m| name.starts_with(m))
    {
        it.wait_boundary()?;
    }
    // the inner Result is the actual outcome; the outer lets `?` flow argument errors
    Ok(match name {
        // ═══ value ═════════════════════════════════════════════════════
        "value.null" | "json.null" => {
            arity(name, &args, 0)?;
            Ok(Value::Dyn(Dyn::Null))
        }
        "value.int" | "json.from_int" => {
            arity(name, &args, 1)?;
            Ok(Value::Dyn(Dyn::I(want_int(name, &args[0])?)))
        }
        "value.float" | "json.from_float" => {
            arity(name, &args, 1)?;
            Ok(Value::Dyn(Dyn::F(want_float(name, &args[0])?)))
        }
        "value.bool" | "json.from_bool" => {
            arity(name, &args, 1)?;
            Ok(Value::Dyn(Dyn::B(want_bool(name, &args[0])?)))
        }
        "value.str" | "value.string" | "json.from_string" => {
            arity(name, &args, 1)?;
            Ok(Value::Dyn(Dyn::S(want_str(name, &args[0])?.clone())))
        }
        "value.array" | "json.array" => {
            arity(name, &args, 1)?;
            let xs = want_list(name, &args[0])?.clone();
            let mut out = Vec::with_capacity(xs.len());
            for x in xs.iter() {
                out.push(want_dyn(name, x)?.clone());
            }
            Ok(Value::Dyn(Dyn::A(Rc::new(out))))
        }
        "value.object" | "json.object" => {
            arity(name, &args, 1)?;
            let xs = want_list(name, &args[0])?.clone();
            let mut out: Vec<(Rc<str>, Dyn)> = Vec::with_capacity(xs.len());
            for x in xs.iter() {
                let (k, v) = match x {
                    Value::Tuple(p) if p.len() == 2 => (
                        want_str(name, &p[0])?.clone(),
                        want_dyn(name, &p[1])?.clone(),
                    ),
                    other => return mismatch(name, "List[(String, Value)]", other),
                };
                match out.iter_mut().find(|(k2, _)| *k2 == k) {
                    Some(slot) => slot.1 = v,
                    None => out.push((k, v)),
                }
            }
            Ok(Value::Dyn(Dyn::O(Rc::new(out))))
        }
        "json.keys" => {
            arity(name, &args, 1)?;
            match want_dyn(name, &args[0])? {
                Dyn::O(fields) => Ok(Value::List(Rc::new(
                    fields.iter().map(|(k, _)| Value::Str(k.clone())).collect(),
                ))),
                _ => Ok(Value::List(Rc::new(Vec::new()))),
            }
        }
        // value.as_object (almide_rt_value_as_object): the pairs in order, or
        // the kind-naming err
        "value.as_object" => {
            arity(name, &args, 1)?;
            Ok(match want_dyn(name, &args[0])? {
                Dyn::O(fields) => ok(Value::List(Rc::new(
                    fields
                        .iter()
                        .map(|(k, v)| {
                            Value::Tuple(Rc::new(vec![
                                Value::Str(k.clone()),
                                Value::Dyn(v.clone()),
                            ]))
                        })
                        .collect(),
                ))),
                other => err_str(&format!("expected Object, received {}", dyn_kind(other))),
            })
        }
        // value.get (stdlib/value.almd): `__field` as an Option — none when
        // v is not an Object or the key is absent
        "json.get" | "value.get" => {
            arity(name, &args, 2)?;
            let key = want_str(name, &args[1])?.clone();
            match want_dyn(name, &args[0])? {
                Dyn::O(fields) => Ok(fields
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| some(Value::Dyn(v.clone())))
                    .unwrap_or(Value::None)),
                _ => Ok(Value::None),
            }
        }
        "value.as_string" => {
            arity(name, &args, 1)?;
            Ok(match want_dyn(name, &args[0])? {
                Dyn::S(s) => ok(Value::Str(s.clone())),
                other => err_str(&format!("expected Str, received {}", dyn_kind(other))),
            })
        }
        "value.as_int" => {
            arity(name, &args, 1)?;
            Ok(match want_dyn(name, &args[0])? {
                Dyn::I(n) => ok(Value::Int(*n)),
                other => err_str(&format!("expected Int, received {}", dyn_kind(other))),
            })
        }
        "value.as_float" => {
            arity(name, &args, 1)?;
            Ok(match want_dyn(name, &args[0])? {
                Dyn::F(f) => ok(Value::Float(F64(*f))),
                Dyn::I(n) => ok(Value::Float(F64(*n as f64))), // D6: integer-formed numbers widen
                other => err_str(&format!("expected Float, received {}", dyn_kind(other))),
            })
        }
        "value.as_bool" => {
            arity(name, &args, 1)?;
            Ok(match want_dyn(name, &args[0])? {
                Dyn::B(b) => ok(Value::Bool(*b)),
                other => err_str(&format!("expected Bool, received {}", dyn_kind(other))),
            })
        }
        "value.as_array" => {
            arity(name, &args, 1)?;
            Ok(match want_dyn(name, &args[0])? {
                Dyn::A(items) => ok(Value::List(Rc::new(
                    items.iter().map(|d| Value::Dyn(d.clone())).collect(),
                ))),
                other => err_str(&format!("expected Array, received {}", dyn_kind(other))),
            })
        }
        "value.pick" | "value.omit" => {
            arity(name, &args, 2)?;
            let keys = want_list(name, &args[1])?.clone();
            let mut names: Vec<Rc<str>> = Vec::new();
            for k in keys.iter() {
                names.push(want_str(name, k)?.clone());
            }
            match want_dyn(name, &args[0])? {
                Dyn::O(fields) => {
                    let keep = |k: &Rc<str>| {
                        let hit = names.iter().any(|n| n == k);
                        if name == "value.pick" {
                            hit
                        } else {
                            !hit
                        }
                    };
                    Ok(Value::Dyn(Dyn::O(Rc::new(
                        fields.iter().filter(|(k, _)| keep(k)).cloned().collect(),
                    ))))
                }
                // C-401: a non-object has none of the keys, so pick answers
                // the empty object; omit has nothing to remove.
                _ if name == "value.pick" => Ok(Value::Dyn(Dyn::O(Rc::new(Vec::new())))),
                other => Ok(Value::Dyn(other.clone())),
            }
        }
        "value.merge" => {
            arity(name, &args, 2)?;
            match (want_dyn(name, &args[0])?, want_dyn(name, &args[1])?) {
                (Dyn::O(a), Dyn::O(b)) => {
                    let mut out: Vec<(Rc<str>, Dyn)> = (**a).clone();
                    for (k, v) in b.iter() {
                        match out.iter_mut().find(|(k2, _)| k2 == k) {
                            Some(slot) => slot.1 = v.clone(),
                            None => out.push((k.clone(), v.clone())),
                        }
                    }
                    Ok(Value::Dyn(Dyn::O(Rc::new(out))))
                }
                (_, b) => Ok(Value::Dyn(b.clone())),
            }
        }
        "json.stringify" => {
            arity(name, &args, 1)?;
            Ok(Value::str(&dyn_text(want_dyn(name, &args[0])?)))
        }
        "json.stringify_pretty" => {
            arity(name, &args, 1)?;
            Ok(Value::str(&pretty(want_dyn(name, &args[0])?, 0)))
        }
        "json.parse" => {
            arity(name, &args, 1)?;
            Ok(json_parse(want_str(name, &args[0])?))
        }
        // value.get_<kind> (stdlib/value.almd): value.get then as_<kind> as an
        // Option — an Int is never truncated, get_float widens an Int
        "value.get_string" | "value.get_int" | "value.get_float" | "value.get_bool"
        | "value.get_array" => {
            arity(name, &args, 2)?;
            let key = want_str(name, &args[1])?.clone();
            let field = match want_dyn(name, &args[0])? {
                Dyn::O(fields) => fields
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| v.clone()),
                _ => None,
            };
            Ok(match (name, field) {
                (_, None) => Value::None,
                ("value.get_string", Some(Dyn::S(s))) => some(Value::Str(s)),
                ("value.get_int", Some(Dyn::I(n))) => some(Value::Int(n)),
                ("value.get_float", Some(Dyn::F(f))) => some(Value::Float(F64(f))),
                ("value.get_float", Some(Dyn::I(n))) => some(Value::Float(F64(n as f64))),
                ("value.get_bool", Some(Dyn::B(b))) => some(Value::Bool(b)),
                ("value.get_array", Some(Dyn::A(items))) => some(Value::List(Rc::new(
                    items.iter().map(|d| Value::Dyn(d.clone())).collect(),
                ))),
                _ => Value::None,
            })
        }
        // ── value.Path (stdlib/value.almd, R-value-03): key and index steps
        // from the root; a NEGATIVE index is out of range, it never counts
        // from the end ──
        "value.root" => {
            arity(name, &args, 0)?;
            Ok(Value::Path(Rc::new(Vec::new())))
        }
        "value.key" => {
            arity(name, &args, 2)?;
            let mut p = (**want_path(name, &args[0])?).clone();
            p.push(PathSeg::Field(want_str(name, &args[1])?.clone()));
            Ok(Value::Path(Rc::new(p)))
        }
        "value.index" => {
            arity(name, &args, 2)?;
            let mut p = (**want_path(name, &args[0])?).clone();
            p.push(PathSeg::Index(want_int(name, &args[1])?));
            Ok(Value::Path(Rc::new(p)))
        }
        "value.get_path" => {
            arity(name, &args, 2)?;
            let mut cur = want_dyn(name, &args[0])?.clone();
            for seg in want_path(name, &args[1])?.iter() {
                let next = match (seg, &cur) {
                    (PathSeg::Field(k), Dyn::O(fields)) => fields
                        .iter()
                        .find(|(k2, _)| k2 == k)
                        .map(|(_, v)| v.clone()),
                    (PathSeg::Index(i), Dyn::A(items)) => {
                        path_slot(*i, items.len()).map(|ix| items[ix].clone())
                    }
                    _ => None, // a step over the other kind misses
                };
                match next {
                    Some(v) => cur = v,
                    None => return Ok(Ok(Value::None)),
                }
            }
            Ok(some(Value::Dyn(cur)))
        }
        "value.set_path" => {
            arity(name, &args, 3)?;
            let root = want_dyn(name, &args[0])?.clone();
            let segs = want_path(name, &args[1])?;
            let v = want_dyn(name, &args[2])?.clone();
            // C-433: the value built nests the path's steps plus the new
            // value's own nesting; past ALS-T3's bound it is parse's err.
            if segs.len() > JSON_MAX_DEPTH || dyn_nests_past(&v, JSON_MAX_DEPTH - segs.len()) {
                return Ok(Ok(err_str(&json_depth_error())));
            }
            Ok(ok(Value::Dyn(json_set_at(&root, segs, &v))))
        }
        "value.remove_path" => {
            arity(name, &args, 2)?;
            let root = want_dyn(name, &args[0])?.clone();
            let segs = want_path(name, &args[1])?;
            // the root path removes the whole value: null
            Ok(Value::Dyn(if segs.is_empty() {
                Dyn::Null
            } else {
                json_remove_at(&root, segs)
            }))
        }

        // ═══ bytes (ALS-D5/D7) — REFERENCE semantics, total reads ═══════
        // `bytes.new()` is the empty buffer and `bytes.zeros(n)` n zero
        // bytes (wave 4); the one-argument `bytes.new(n)` is kept as zeros.
        "bytes.new" if args.is_empty() => Ok(bytes_val(Vec::new())),
        "bytes.new" | "bytes.zeros" => {
            arity(name, &args, 1)?;
            let n = want_int(name, &args[0])?.max(0) as usize;
            // C-197: an unsatisfiable allocation is the DEFINED abort
            let mut v: Vec<u8> = Vec::new();
            if v.try_reserve_exact(n).is_err() {
                return Ok(Err(Flow::Abort("out of memory".into())));
            }
            v.resize(n, 0);
            Ok(bytes_val(v))
        }
        "bytes.from_list" => {
            arity(name, &args, 1)?;
            let xs = want_list(name, &args[0])?.clone();
            let mut out = Vec::with_capacity(xs.len());
            for x in xs.iter() {
                out.push(want_int(name, x)? as u8); // D7: values carried as-is (low byte)
            }
            Ok(bytes_val(out))
        }
        "bytes.from_string" => {
            arity(name, &args, 1)?;
            Ok(bytes_val(want_str(name, &args[0])?.as_bytes().to_vec()))
        }
        "bytes.to_string" => {
            arity(name, &args, 1)?;
            let b = want_bytes(name, &args[0])?;
            // the carrier: ok(s) on valid UTF-8, err with the validator's
            // message otherwise (b2s_probe against 0.59.1) — never lossy
            let v = b.borrow().clone();
            Ok(match String::from_utf8(v) {
                Ok(s) => ok(Value::str(&s)),
                Err(e) => err_str(&format!("invalid UTF-8: {}", e.utf8_error())),
            })
        }
        "bytes.append_i16_le" => {
            arity(name, &args, 2)?;
            let b = want_bytes(name, &args[0])?;
            let n = want_int(name, &args[1])?;
            b.borrow_mut().extend_from_slice(&(n as i16).to_le_bytes());
            Ok(Value::Unit)
        }
        "bytes.to_list" => {
            arity(name, &args, 1)?;
            let b = want_bytes(name, &args[0])?;
            let out: Vec<Value> = b.borrow().iter().map(|x| Value::Int(*x as i64)).collect();
            Ok(Value::List(Rc::new(out)))
        }
        "bytes.len" => {
            arity(name, &args, 1)?;
            let b = want_bytes(name, &args[0])?;
            let n = b.borrow().len() as i64;
            Ok(Value::Int(n))
        }
        "bytes.is_empty" => {
            arity(name, &args, 1)?;
            let b = want_bytes(name, &args[0])?;
            let e = b.borrow().is_empty();
            Ok(Value::Bool(e))
        }
        // stdlib/bytes.almd's search / edit rows, as the native intrinsics
        // answer them (runtime/rs/src/bytes.rs)
        "bytes.starts_with" | "bytes.ends_with" => {
            arity(name, &args, 2)?;
            let (b, x) = (want_bytes(name, &args[0])?, want_bytes(name, &args[1])?);
            let (b, x) = (b.borrow(), x.borrow());
            Ok(Value::Bool(if name == "bytes.starts_with" {
                b.starts_with(&x)
            } else {
                b.ends_with(&x)
            }))
        }
        // a copy with x's low byte at i, i clamped to 0..len
        "bytes.insert" => {
            arity(name, &args, 3)?;
            let mut out = want_bytes(name, &args[0])?.borrow().clone();
            let (i, x) = (want_int(name, &args[1])?, want_int(name, &args[2])?);
            let p = (i.max(0) as usize).min(out.len());
            out.insert(p, x as u8);
            Ok(Value::Bytes(Rc::new(std::cell::RefCell::new(out))))
        }
        // a copy without the byte at i; as it is when i is outside 0..len
        "bytes.remove_at" => {
            arity(name, &args, 2)?;
            let mut out = want_bytes(name, &args[0])?.borrow().clone();
            let i = want_int(name, &args[1])?;
            if i >= 0 && (i as usize) < out.len() {
                out.remove(i as usize);
            }
            Ok(Value::Bytes(Rc::new(std::cell::RefCell::new(out))))
        }
        "bytes.reverse" => {
            arity(name, &args, 1)?;
            let mut out = want_bytes(name, &args[0])?.borrow().clone();
            out.reverse();
            Ok(Value::Bytes(Rc::new(std::cell::RefCell::new(out))))
        }
        // pos + n, capped at len
        "bytes.skip" => {
            arity(name, &args, 3)?;
            let len = want_bytes(name, &args[0])?.borrow().len() as i64;
            let np = want_int(name, &args[1])?.wrapping_add(want_int(name, &args[2])?);
            Ok(Value::Int(np.min(len)))
        }
        // the pieces between non-overlapping sep matches, left to right;
        // [b] for an empty sep
        "bytes.split" => {
            arity(name, &args, 2)?;
            let b = want_bytes(name, &args[0])?.borrow().clone();
            let sep = want_bytes(name, &args[1])?.borrow().clone();
            let piece = |v: &[u8]| Value::Bytes(Rc::new(std::cell::RefCell::new(v.to_vec())));
            let mut out = Vec::new();
            if sep.is_empty() {
                out.push(piece(&b));
            } else {
                let (mut start, mut i) = (0usize, 0usize);
                while i + sep.len() <= b.len() {
                    if b[i..i + sep.len()] == sep[..] {
                        out.push(piece(&b[start..i]));
                        i += sep.len();
                        start = i;
                    } else {
                        i += 1;
                    }
                }
                out.push(piece(&b[start..]));
            }
            Ok(Value::List(Rc::new(out)))
        }
        // bytewise XOR, as long as the shorter input
        "bytes.xor" => {
            arity(name, &args, 2)?;
            let (a, b) = (want_bytes(name, &args[0])?, want_bytes(name, &args[1])?);
            let out: Vec<u8> = a
                .borrow()
                .iter()
                .zip(b.borrow().iter())
                .map(|(x, y)| x ^ y)
                .collect();
            Ok(Value::Bytes(Rc::new(std::cell::RefCell::new(out))))
        }
        // the validator `bytes.to_string` reads its verdict from; true when empty
        "bytes.is_valid_utf8" => {
            arity(name, &args, 1)?;
            let b = want_bytes(name, &args[0])?;
            let valid = std::str::from_utf8(&b.borrow()).is_ok();
            Ok(Value::Bool(valid))
        }
        "bytes.get" | "bytes.get_u8" => {
            arity(name, &args, 2)?;
            let b = want_bytes(name, &args[0])?;
            let i = want_int(name, &args[1])?;
            let hit = if i < 0 {
                None
            } else {
                b.borrow().get(i as usize).copied()
            };
            Ok(match hit {
                Some(v) => some(Value::Int(v as i64)),
                None => Value::None,
            })
        }
        "bytes.slice" => {
            arity(name, &args, 3)?;
            let b = want_bytes(name, &args[0])?;
            let b = b.borrow();
            // a negative bound is 0, then clamp to len (#4147)
            let a = (want_int(name, &args[1])?.max(0) as u64).min(b.len() as u64) as usize;
            let e = (want_int(name, &args[2])?.max(0) as u64).min(b.len() as u64) as usize;
            Ok(bytes_val(if a >= e {
                Vec::new()
            } else {
                b[a..e].to_vec()
            }))
        }
        "bytes.repeat" => {
            arity(name, &args, 2)?;
            let b = want_bytes(name, &args[0])?;
            let b = b.borrow();
            let n0 = want_int(name, &args[1])?;
            // An EMPTY base is empty at ANY count (almide#2690): the extend
            // loop below would otherwise run `n` times for nothing, so
            // `repeat(empty, i64::MAX)` never returned.
            if b.is_empty() {
                return Ok(Ok(bytes_val(Vec::new())));
            }
            if n0 > 0 && (b.len() as i128) * (n0 as i128) > (1i128 << 31) {
                return Ok(Err(Flow::Abort("repeat result too large".into())));
            }
            let n = n0.max(0) as usize;
            let mut v = Vec::with_capacity(b.len() * n);
            for _ in 0..n {
                v.extend_from_slice(&b);
            }
            Ok(bytes_val(v))
        }
        "bytes.set" => {
            // the FUNCTIONAL single-byte replace: returns a new buffer
            arity(name, &args, 3)?;
            let b = want_bytes(name, &args[0])?;
            let i = want_int(name, &args[1])?;
            let mut v = b.borrow().clone();
            if i >= 0 && (i as usize) < v.len() {
                v[i as usize] = want_int(name, &args[2])? as u8;
            }
            Ok(bytes_val(v))
        }
        "bytes.push" | "bytes.append_u8" => {
            arity(name, &args, 2)?;
            let b = want_bytes(name, &args[0])?;
            let x = want_int(name, &args[1])? as u8;
            b.borrow_mut().push(x);
            Ok(Value::Unit)
        }
        // append_bytes (stdlib/bytes.almd): src's bytes onto b, in place
        "bytes.append" | "bytes.append_bytes" => {
            arity(name, &args, 2)?;
            let dst = want_bytes(name, &args[0])?;
            let src = want_bytes(name, &args[1])?;
            let add = src.borrow().clone(); // aliasing-safe
            dst.borrow_mut().extend_from_slice(&add);
            Ok(Value::Unit)
        }
        "bytes.clear" => {
            arity(name, &args, 1)?;
            want_bytes(name, &args[0])?.borrow_mut().clear();
            Ok(Value::Unit)
        }
        "bytes.fill" => {
            arity(name, &args, 2)?;
            let b = want_bytes(name, &args[0])?;
            let x = want_int(name, &args[1])? as u8;
            for slot in b.borrow_mut().iter_mut() {
                *slot = x;
            }
            Ok(Value::Unit)
        }
        "bytes.copy_from" => {
            // clamps to what fits (bytes_writer_family copy_from_clamped)
            arity(name, &args, 5)?;
            let dst = want_bytes(name, &args[0])?;
            let src = want_bytes(name, &args[1])?;
            let (d, s0, n) = (
                want_int(name, &args[2])?,
                want_int(name, &args[3])?,
                want_int(name, &args[4])?,
            );
            if d >= 0 && s0 >= 0 && n > 0 {
                let srcv = src.borrow().clone(); // aliasing-safe
                let mut v = dst.borrow_mut();
                let (d, s0, n) = (d as usize, s0 as usize, n as usize);
                let n = n
                    .min(srcv.len().saturating_sub(s0))
                    .min(v.len().saturating_sub(d));
                v[d..d + n].copy_from_slice(&srcv[s0..s0 + n]);
            }
            Ok(Value::Unit)
        }
        // compare (almide_rt_bytes_cmp): lexicographic over the bytes, a
        // proper prefix first — -1, 0 or 1
        "bytes.compare" => {
            arity(name, &args, 2)?;
            let a = want_bytes(name, &args[0])?.borrow().clone();
            let b = want_bytes(name, &args[1])?.borrow().clone();
            let mut ord = Ordering::Equal;
            for (x, y) in a.iter().zip(b.iter()) {
                if x != y {
                    ord = if x < y {
                        Ordering::Less
                    } else {
                        Ordering::Greater
                    };
                    break;
                }
            }
            if ord == Ordering::Equal {
                ord = a.len().cmp(&b.len());
            }
            Ok(Value::Int(match ord {
                Ordering::Less => -1,
                Ordering::Equal => 0,
                Ordering::Greater => 1,
            }))
        }
        // to_string_lossy (almide_rt_bytes_to_string_lossy): each invalid
        // UTF-8 sequence becomes U+FFFD
        "bytes.to_string_lossy" => {
            arity(name, &args, 1)?;
            let b = want_bytes(name, &args[0])?.borrow().clone();
            Ok(Value::str(&String::from_utf8_lossy(&b)))
        }
        // contains / index_of (almide_rt_bytes_index_of): the first window
        // equal to the needle; an empty needle is at 0
        "bytes.contains" | "bytes.index_of" => {
            arity(name, &args, 2)?;
            let b = want_bytes(name, &args[0])?.borrow().clone();
            let pat = want_bytes(name, &args[1])?.borrow().clone();
            let at = if pat.is_empty() {
                Some(0)
            } else if pat.len() > b.len() {
                None
            } else {
                (0..=b.len() - pat.len()).find(|&i| b[i..i + pat.len()] == pat[..])
            };
            Ok(if name == "bytes.contains" {
                Value::Bool(at.is_some())
            } else {
                match at {
                    Some(i) => some(Value::Int(i as i64)),
                    None => Value::None,
                }
            })
        }
        // ── ffi (stdlib/ffi.almd, ADR-0031, C-062 / C-376): a Region is a
        // buffer, its length and a writable flag. `ffi.region(b)` is a
        // read-only view that keeps b's bytes as they were when it was made
        // (rebinding or growing the var later leaves it alone); `ffi.alloc(n)`
        // is fresh zeroed writable memory shared by every copy of the Region.
        // Every read / write is checked against the length on the full i64
        // values before it touches the buffer; outside it is an err. The
        // base address is never observable. ──
        "ffi.region" => {
            arity(name, &args, 1)?;
            let b = want_bytes(name, &args[0])?;
            let copy = b.borrow().clone();
            let n = copy.len();
            Ok(Value::Region(
                Rc::new(std::cell::RefCell::new(copy)),
                false,
                0,
                n,
            ))
        }
        "ffi.alloc" => {
            arity(name, &args, 1)?;
            let n = want_int(name, &args[0])?;
            if n < 0 {
                return Ok(Ok(err_str(&format!("ffi.alloc: negative length {n}"))));
            }
            // C-197: an unsatisfiable allocation is the DEFINED abort
            let n = n as usize;
            let mut v: Vec<u8> = Vec::new();
            if v.try_reserve_exact(n).is_err() {
                return Ok(Err(Flow::Abort("out of memory".into())));
            }
            v.resize(n, 0);
            Ok(ok(Value::Region(
                Rc::new(std::cell::RefCell::new(v)),
                true,
                0,
                n,
            )))
        }
        "ffi.len" => {
            arity(name, &args, 1)?;
            let (_, _, _, len) = want_region(name, &args[0])?;
            Ok(Value::Int(len as i64))
        }
        "ffi.is_writable" => {
            arity(name, &args, 1)?;
            let (_, w, _, _) = want_region(name, &args[0])?;
            Ok(Value::Bool(w))
        }
        "ffi.read" => {
            arity(name, &args, 3)?;
            let (b, _, base, len) = want_region(name, &args[0])?;
            let off = want_int(name, &args[1])?;
            let n = want_int(name, &args[2])?;
            let s = b.borrow();
            let s = &s[base..base + len];
            let len = len as i64;
            Ok(if n < 0 {
                err_str(&format!("ffi.read: negative count {n}"))
            } else if off < 0 || off > len - n {
                err_str(&format!(
                    "ffi.read: {n} bytes at offset {off} are outside a region of {len} bytes"
                ))
            } else {
                ok(bytes_val(s[off as usize..(off + n) as usize].to_vec()))
            })
        }
        "ffi.write" => {
            arity(name, &args, 3)?;
            let (b, writable, base, len) = want_region(name, &args[0])?;
            let off = want_int(name, &args[1])?;
            let src = want_bytes(name, &args[2])?.borrow().clone();
            let m = src.len() as i64;
            let mut d = b.borrow_mut();
            let d = &mut d[base..base + len];
            let len = len as i64;
            Ok(if !writable {
                err_str("ffi.write: the region is read-only (ffi.region views a Bytes value)")
            } else if off < 0 || off > len - m {
                err_str(&format!(
                    "ffi.write: {m} bytes at offset {off} are outside a region of {len} bytes"
                ))
            } else {
                d[off as usize..(off + m) as usize].copy_from_slice(&src);
                ok(Value::Unit)
            })
        }
        "ffi.to_bytes" => {
            arity(name, &args, 1)?;
            let (b, _, base, len) = want_region(name, &args[0])?;
            let copy = b.borrow()[base..base + len].to_vec();
            Ok(ok(bytes_val(copy)))
        }
        // `ffi.slice(r, off, n)`: a read-only window of r's buffer inside r's
        // bounds, sharing the buffer (a later write to a writable parent is
        // read through it); out of range or a negative count is an err
        "ffi.slice" => {
            arity(name, &args, 3)?;
            let (b, _, base, len) = want_region(name, &args[0])?;
            let off = want_int(name, &args[1])?;
            let n = want_int(name, &args[2])?;
            let l = len as i64;
            Ok(if n < 0 {
                err_str(&format!("ffi.slice: negative count {n}"))
            } else if off < 0 || off > l - n {
                err_str(&format!(
                    "ffi.slice: {n} bytes at offset {off} are outside a region of {l} bytes"
                ))
            } else {
                ok(Value::Region(b, false, base + off as usize, n as usize))
            })
        }
        // ── deque (stdlib/deque.almd): the record { front, back }, the front
        // stored reversed ──
        "deque.from_list" => {
            arity(name, &args, 1)?;
            let xs = want_list(name, &args[0])?.clone();
            Ok(Value::Record {
                type_name: Some(Rc::from("Deque")),
                fields: Rc::new(vec![
                    (Rc::from("front"), Value::List(Rc::new(Vec::new()))),
                    (Rc::from("back"), Value::List(xs)),
                ]),
            })
        }
        "deque.len" | "deque.to_list" => {
            arity(name, &args, 1)?;
            let (front, back) = match &args[0] {
                Value::Record { fields, .. } => {
                    let get = |k: &str| match fields.iter().find(|(n, _)| &**n == k) {
                        Some((_, Value::List(xs))) => Some(xs.clone()),
                        _ => None,
                    };
                    match (get("front"), get("back")) {
                        (Some(f), Some(b)) => (f, b),
                        _ => return mismatch(name, "Deque", &args[0]),
                    }
                }
                other => return mismatch(name, "Deque", other),
            };
            Ok(if name == "deque.len" {
                Value::Int((front.len() + back.len()) as i64)
            } else {
                let mut out: Vec<Value> = front.iter().rev().cloned().collect();
                out.extend(back.iter().cloned());
                Value::List(Rc::new(out))
            })
        }
        // is_eof (almide_rt_bytes_eof): `pos as usize >= len`, so a negative
        // position is past the end too
        "bytes.is_eof" => {
            arity(name, &args, 2)?;
            let n = want_bytes(name, &args[0])?.borrow().len();
            let pos = want_int(name, &args[1])?;
            Ok(Value::Bool(pos < 0 || pos as u64 >= n as u64))
        }
        // map (almide_rt_bytes_map_each): f over every byte, the low 8 bits kept
        "bytes.map" => {
            arity(name, &args, 2)?;
            let src = want_bytes(name, &args[0])?.borrow().clone();
            let c = match &args[1] {
                Value::Fn(c) => c.clone(),
                other => return mismatch(name, "(Int) -> Int", other),
            };
            let mut out = Vec::with_capacity(src.len());
            for x in src.iter() {
                let y = it.call_value(&c, vec![Value::Int(*x as i64)])?;
                out.push(want_int(name, &y)? as u8);
            }
            Ok(bytes_val(out))
        }
        // next_bytes (stdlib/bytes.almd over almide_rt_bytes_take_at): the n
        // bytes at pos and pos + n, or (none, pos) when n < 0 or the window
        // leaves 0..len
        "bytes.next_bytes" => {
            arity(name, &args, 3)?;
            let b = want_bytes(name, &args[0])?.borrow().clone();
            let (pos, n) = (want_int(name, &args[1])?, want_int(name, &args[2])?);
            let fits =
                n >= 0 && pos >= 0 && (pos as u64).saturating_add(n as u64) <= b.len() as u64;
            Ok(Value::Tuple(Rc::new(if fits {
                let p = pos as usize;
                vec![
                    some(bytes_val(b[p..p + n as usize].to_vec())),
                    Value::Int(pos + n),
                ]
            } else {
                vec![Value::None, Value::Int(pos)]
            })))
        }
        // the width decoders/encoders under the typed IO: the same total
        // read (0 outside the buffer) and no-op write as the read_/set_ rows
        n2 if n2.starts_with("bytes.__read_") => {
            read_bytes_fn(it, &n2.replacen("bytes.__read_", "bytes.read_", 1), &args)?
        }
        n2 if n2.starts_with("bytes.__set_") => {
            write_bytes_fn(it, &n2.replacen("bytes.__set_", "bytes.set_", 1), &args)?
        }
        n2 if n2.starts_with("bytes.get_")
            || n2.starts_with("bytes.next_")
            || n2.starts_with("bytes.put_") =>
        {
            typed_io(it, n2, &args)?
        }
        n2 if n2.starts_with("bytes.read_") => read_bytes_fn(it, n2, &args)?,
        n2 if n2.starts_with("bytes.set_") || n2.starts_with("bytes.append_") => {
            write_bytes_fn(it, n2, &args)?
        }

        // ═══ fs / env / io / process ═══════════════════════════════════
        // ═══ fs rooted family (C-392, almide/almide#4022) ══════════════
        // ALS-R6: a path relative to the root; `.`/empty dropped, `..` pops;
        // absolute, past-the-root `..`, or a symlink at any segment under
        // the root is refused before anything is touched.
        "fs.open_root" => {
            arity(name, &args, 1)?;
            let d = want_str(name, &args[0])?.to_string();
            Ok(if std::path::Path::new(&d).is_dir() {
                let mut t = d.as_str();
                while t.len() > 1 && t.ends_with('/') {
                    t = &t[..t.len() - 1];
                }
                ok(Value::str(t))
            } else {
                err_str(&format!("fs.open_root(\"{d}\"): not a directory"))
            })
        }
        "fs.root_read_text" | "fs.root_write_text" | "fs.root_list_dir" | "fs.root_exists"
        | "fs.root_remove" => {
            arity(
                name,
                &args,
                if name == "fs.root_write_text" { 3 } else { 2 },
            )?;
            let dir = want_str(name, &args[0])?.to_string();
            let rel = want_str(name, &args[1])?.to_string();
            let Some(p) = root_resolve(&dir, &rel) else {
                return Ok(Ok(err_str(&format!("fs: path escapes root: {rel}"))));
            };
            let plain = match name {
                "fs.root_read_text" => "fs.read_text",
                "fs.root_write_text" => "fs.write_text",
                "fs.root_list_dir" => "fs.list_dir",
                "fs.root_exists" => "fs.exists",
                _ => "fs.remove",
            };
            let mut rest = vec![Value::str(&p)];
            rest.extend(args.into_iter().skip(2));
            let r = dispatch(it, plain, rest)?;
            if name == "fs.root_exists" {
                r.map(ok)
            } else {
                r
            }
        }
        "fs.read_text" => {
            arity(name, &args, 1)?;
            Ok(
                match crate::fsread::read_to_string(want_str(name, &args[0])?) {
                    Ok(s) => ok(Value::str(&s)),
                    Err(e) => io_err(e),
                },
            )
        }
        "fs.read_text_if_exists" => {
            arity(name, &args, 1)?;
            let p = want_str(name, &args[0])?;
            Ok(if std::path::Path::new(&**p).exists() {
                match crate::fsread::read_to_string(p) {
                    Ok(s) => ok(some(Value::str(&s))),
                    Err(e) => io_err(e),
                }
            } else {
                ok(Value::None)
            })
        }
        // wave 4: the bytes readers answer `Bytes`
        "fs.read_bytes" => {
            arity(name, &args, 1)?;
            Ok(match crate::fsread::read(want_str(name, &args[0])?) {
                Ok(b) => ok(bytes_val(b)),
                Err(e) => io_err(e),
            })
        }
        // wave 4 spells the text writers `write_text` / `append_text` and adds
        // `append_bytes`; `fs.write` / `fs.append` stay as their earlier
        // spelling so a fixture written against it still evaluates.
        "fs.write" | "fs.append" | "fs.write_text" | "fs.append_text" | "fs.append_bytes" => {
            arity(name, &args, 2)?;
            let p = want_str(name, &args[0])?.to_string();
            let c: Vec<u8> = if name == "fs.append_bytes" {
                want_bytes(name, &args[1])?.borrow().clone()
            } else {
                want_str(name, &args[1])?.as_bytes().to_vec()
            };
            let r = if name == "fs.write" || name == "fs.write_text" {
                std::fs::write(&p, &c)
            } else {
                use std::io::Write;
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&p)
                    .and_then(|mut f| f.write_all(&c))
            };
            Ok(match r {
                Ok(()) => ok(Value::Unit),
                Err(e) => io_err(e),
            })
        }
        // wave 4: `data: Bytes`; a `List[Int]` (the earlier shape) is still
        // read as its low bytes
        "fs.write_bytes" => {
            arity(name, &args, 2)?;
            let p = want_str(name, &args[0])?.to_string();
            let b: Vec<u8> = if let Value::Bytes(raw) = &args[1] {
                raw.borrow().clone()
            } else {
                let xs = want_list(name, &args[1])?.clone();
                let mut b = Vec::with_capacity(xs.len());
                for x in xs.iter() {
                    b.push(want_int(name, x)? as u8);
                }
                b
            };
            Ok(match std::fs::write(&p, b) {
                Ok(()) => ok(Value::Unit),
                Err(e) => io_err(e),
            })
        }
        "fs.mkdir_p" => {
            arity(name, &args, 1)?;
            Ok(
                match std::fs::create_dir_all(&**want_str(name, &args[0])?) {
                    Ok(()) => ok(Value::Unit),
                    Err(e) => io_err(e),
                },
            )
        }
        "fs.exists" | "fs.is_dir" | "fs.is_file" => {
            arity(name, &args, 1)?;
            let p = std::path::Path::new(&**want_str(name, &args[0])?).to_path_buf();
            Ok(Value::Bool(match name {
                "fs.exists" => p.exists(),
                "fs.is_dir" => p.is_dir(),
                _ => p.is_file(),
            }))
        }
        "fs.read_lines" => {
            arity(name, &args, 1)?;
            Ok(
                match crate::fsread::read_to_string(want_str(name, &args[0])?) {
                    Ok(s) => ok(Value::List(Rc::new(
                        split_lines(&s)
                            .into_iter()
                            .map(|l| Value::str(&l))
                            .collect(),
                    ))),
                    Err(e) => io_err(e),
                },
            )
        }
        "fs.fold_lines" | "fs.for_each_line" => {
            // ALS-R7: fallible callbacks first-err at the line; observable is
            // the callback call sequence
            let cb_at = if name == "fs.fold_lines" { 2 } else { 1 };
            arity(name, &args, cb_at + 1)?;
            let path = want_str(name, &args[0])?;
            // C-215: the read's failure names the walker the writer called
            let text = match std::fs::read_to_string(&**path) {
                Ok(s) => s,
                Err(e) => return Ok(Ok(fs_call_err(name, path, e))),
            };
            let c = match &args[cb_at] {
                Value::Fn(c) => c.clone(),
                other => return mismatch(name, "a function", other),
            };
            let fal = it.cb_fallible(&c);
            let mut acc = if name == "fs.fold_lines" {
                args[1].clone()
            } else {
                Value::Unit
            };
            for line in split_lines(&text) {
                let cb_args = if name == "fs.fold_lines" {
                    vec![acc.clone(), Value::str(&line)]
                } else {
                    vec![Value::str(&line)]
                };
                let v = it.call_value(&c, cb_args)?;
                let v = if fal {
                    match v {
                        Value::Ok(x) => (*x).clone(),
                        Value::Err(e) => return Ok(Ok(Value::Err(e))),
                        other => other,
                    }
                } else {
                    v
                };
                if name == "fs.fold_lines" {
                    acc = v;
                }
            }
            Ok(ok(if name == "fs.fold_lines" {
                acc
            } else {
                Value::Unit
            }))
        }
        // stdlib/fs.almd `fold_lines_range`: fold the lines whose first byte
        // follows a byte in [start, end) — line 0 belongs to the range
        // holding byte 0 — so a partition of [0, size) folds every line
        // once; the last line may read past `end` to finish
        "fs.fold_lines_range" => {
            arity(name, &args, 5)?;
            let path = want_str(name, &args[0])?;
            let (start, end) = (want_int(name, &args[1])?, want_int(name, &args[2])?);
            let c = match &args[4] {
                Value::Fn(c) => c.clone(),
                other => return mismatch(name, "a function", other),
            };
            let data = match std::fs::read(&**path) {
                Ok(d) => d,
                Err(e) => return Ok(Ok(fs_call_err(name, path, e))),
            };
            match fold_byte_range(it, &c, &data, start, end, args[3].clone())? {
                Ok(v) => Ok(ok(v)),
                Err(msg) => Ok(err_str(&format!("{name}({}): {msg}", err_operand(path)))),
            }
        }
        // `fold_lines_chunked(path, workers, init, f)`: `workers` (at least 1)
        // equal byte chunks of [0, size), empty tail chunks dropped, each
        // folded from `init` by the range rule; the partials in chunk order
        "fs.fold_lines_chunked" => {
            arity(name, &args, 4)?;
            let path = want_str(name, &args[0])?;
            let workers = want_int(name, &args[1])?;
            let c = match &args[3] {
                Value::Fn(c) => c.clone(),
                other => return mismatch(name, "a function", other),
            };
            let size = match std::fs::metadata(&**path) {
                Ok(m) => m.len() as i64,
                Err(e) => return Ok(Ok(fs_call_err(name, path, e))),
            };
            let data = match std::fs::read(&**path) {
                Ok(d) => d,
                Err(e) => return Ok(Ok(fs_call_err("fs.fold_lines_range", path, e))),
            };
            let w = workers.max(1);
            let chunk = size / w + 1;
            let count = (size + chunk - 1) / chunk;
            let mut parts = Vec::new();
            for i in 0..count {
                let s0 = i * chunk;
                let e0 = (s0 + chunk).min(size);
                match fold_byte_range(it, &c, &data, s0, e0, args[2].clone())? {
                    Ok(v) => parts.push(v),
                    Err(msg) => {
                        return Ok(Ok(err_str(&format!(
                            "fs.fold_lines_range({}): {msg}",
                            err_operand(path)
                        ))))
                    }
                }
            }
            Ok(ok(Value::List(Rc::new(parts))))
        }
        "fs.remove" | "fs.remove_all" => {
            arity(name, &args, 1)?;
            let p = std::path::Path::new(&**want_str(name, &args[0])?).to_path_buf();
            let r = if name == "fs.remove_all" {
                if p.is_dir() {
                    std::fs::remove_dir_all(&p)
                } else {
                    std::fs::remove_file(&p)
                }
            } else if p.is_dir() {
                // C-228: single-entry semantics — an empty dir removes, a
                // non-empty dir errs like remove_dir, never recursive
                std::fs::remove_dir(&p)
            } else {
                std::fs::remove_file(&p)
            };
            Ok(match r {
                Ok(()) => ok(Value::Unit),
                Err(e) => io_err(e),
            })
        }
        "fs.is_symlink" => {
            arity(name, &args, 1)?;
            // C-228 family: true only for a symlink itself; a plain file,
            // dir, or missing path answers false
            let is = std::path::Path::new(&**want_str(name, &args[0])?)
                .symlink_metadata()
                .map(|m| m.file_type().is_symlink())
                .unwrap_or(false);
            Ok(Value::Bool(is))
        }
        "fs.list_dir" => {
            arity(name, &args, 1)?;
            // ALS-R6: all entries, `.`/`..` excluded, BYTE-lexicographic order
            Ok(match std::fs::read_dir(&**want_str(name, &args[0])?) {
                Ok(rd) => {
                    let mut names: Vec<String> = Vec::new();
                    for e in rd.flatten() {
                        names.push(e.file_name().to_string_lossy().to_string());
                    }
                    // insertion sort by byte order (host sort is forbidden)
                    let mut sorted: Vec<String> = Vec::with_capacity(names.len());
                    for n in names {
                        let pos = sorted
                            .iter()
                            .position(|m| m.as_bytes() > n.as_bytes())
                            .unwrap_or(sorted.len());
                        sorted.insert(pos, n);
                    }
                    ok(Value::List(Rc::new(
                        sorted.into_iter().map(|n| Value::str(&n)).collect(),
                    )))
                }
                Err(e) => io_err(e),
            })
        }
        "fs.copy" | "fs.rename" => {
            arity(name, &args, 2)?;
            let a = want_str(name, &args[0])?.to_string();
            let b = want_str(name, &args[1])?.to_string();
            let r = if name == "fs.copy" {
                // a directory source fails as reading it does (EISDIR), the
                // read half before the write half
                match std::fs::metadata(&a) {
                    Ok(m) if m.is_dir() => std::fs::read(&a).map(|_| ()),
                    _ => std::fs::copy(&a, &b).map(|_| ()),
                }
            } else {
                std::fs::rename(&a, &b)
            };
            Ok(match r {
                Ok(()) => ok(Value::Unit),
                Err(e) => io_err(e),
            })
        }
        "fs.temp_dir" => {
            arity(name, &args, 0)?;
            Ok(Value::str(&std::env::temp_dir().to_string_lossy()))
        }
        "fs.create_temp_file" | "fs.create_temp_dir" => {
            arity(name, &args, 1)?;
            let prefix = want_str(name, &args[0])?.to_string();
            let base = std::env::temp_dir();
            let mut i: u32 = 0;
            Ok(loop {
                let cand = base.join(format!("{prefix}{}-{i}", std::process::id()));
                let r = if name == "fs.create_temp_dir" {
                    std::fs::create_dir(&cand).map(|_| cand.clone())
                } else {
                    std::fs::OpenOptions::new()
                        .write(true)
                        .create_new(true)
                        .open(&cand)
                        .map(|_| cand.clone())
                };
                match r {
                    Ok(p) => break ok(Value::str(&p.to_string_lossy())),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && i < 10_000 => i += 1,
                    Err(e) => break io_err(e),
                }
            })
        }
        "env.args" => {
            arity(name, &args, 0)?;
            // ALS-R5: argv without the program name; the ref protocol runs
            // the program with no arguments
            Ok(Value::List(Rc::new(Vec::new())))
        }
        // C-438: env.secret is env.get with the value born a Secret[String].
        // It is an effect fn written in Almide, so it answers its Option
        // inside the Result its callers' `!` reads.
        "env.get" | "env.secret" => {
            arity(name, &args, 1)?;
            let k = want_str(name, &args[0])?.to_string();
            let secret = name == "env.secret";
            let wrap = |v: Value| {
                if secret {
                    crate::value::secret_of(v)
                } else {
                    v
                }
            };
            let found = match it.env_overlay.iter().rev().find(|(n, _)| *n == k) {
                // C-439: env.remove's mark is the value NUL, which no
                // env.set can store, so it reads as unset
                Some((_, v)) if v == "\0" => Value::None,
                Some((_, v)) => some(wrap(Value::str(v))),
                None => match std::env::var(&k) {
                    Ok(v) => some(wrap(Value::str(&v))),
                    Err(_) => Value::None,
                },
            };
            Ok(if secret { ok(found) } else { found })
        }
        "env.set" => {
            arity(name, &args, 2)?;
            let k = want_str(name, &args[0])?.to_string();
            let v = want_str(name, &args[1])?.to_string();
            // C-421: the four pairs no environment holds are an err, and
            // nothing is stored; the text names no user data (C-418)
            let refusal = match env_name_refusal(&k) {
                Some(why) => Some(why),
                None if v.contains('\0') => Some("value contains NUL"),
                None => None,
            };
            Ok(match refusal {
                Some(why) => err_str(&format!("env.set: {why}")),
                None => {
                    it.env_overlay.push((k, v));
                    ok(Value::Unit)
                }
            })
        }
        "env.remove" => {
            arity(name, &args, 1)?;
            let k = want_str(name, &args[0])?.to_string();
            // C-439: refused for exactly the names env.set refuses (C-421),
            // in the same order, under its own name; an unset name is ok
            Ok(match env_name_refusal(&k) {
                Some(why) => err_str(&format!("env.remove: {why}")),
                None => {
                    it.env_overlay.push((k, "\0".to_string()));
                    ok(Value::Unit)
                }
            })
        }
        "env.vars" => {
            arity(name, &args, 0)?;
            // C-439: every variable whose name and value are UTF-8, with the
            // program's own set / remove applied, ordered by name
            let mut vars: Vec<(String, String)> = Vec::new();
            for (n, v) in std::env::vars_os() {
                if let (Some(n), Some(v)) = (n.to_str(), v.to_str()) {
                    vars.push((n.to_string(), v.to_string()));
                }
            }
            for (n, v) in it.env_overlay.iter() {
                vars.retain(|(m, _)| m != n);
                if v != "\0" {
                    vars.push((n.clone(), v.clone()));
                }
            }
            // ascending name order: UTF-8 byte order is code point order
            let mut sorted: Vec<(String, String)> = Vec::with_capacity(vars.len());
            for (n, v) in vars {
                let at = sorted
                    .iter()
                    .position(|(m, _)| n.as_bytes() < m.as_bytes())
                    .unwrap_or(sorted.len());
                sorted.insert(at, (n, v));
            }
            // ALS-M15: env.vars is an effect fn with an Almide body and a
            // plain declared return, so its call is the carrier
            // Result[Map[String, String], String] its callers' `!` reads
            Ok(ok(Value::Map(Rc::new(
                sorted
                    .into_iter()
                    .map(|(n, v)| (Value::str(&n), Value::str(&v)))
                    .collect(),
            ))))
        }
        "env.sleep_ms" => {
            // a wall pause with no observation of its own: the reference
            // sleeps for real so a fixture's ordering argument (a sleeping
            // reader, a writer) reads the same here as on the targets
            arity(name, &args, 1)?;
            let ms = want_int(name, &args[0])?;
            it.sleep_in_region(ms.max(0) as u64)?;
            Ok(Value::Unit)
        }
        "env.cwd" => {
            arity(name, &args, 0)?;
            Ok(match std::env::current_dir() {
                Ok(p) => ok(Value::str(&p.to_string_lossy())),
                Err(e) => io_err(e),
            })
        }
        "env.os" => {
            arity(name, &args, 0)?;
            // ALS-R5: the one sanctioned host observation — the closed set
            Ok(Value::str(if cfg!(target_os = "macos") {
                "macos"
            } else if cfg!(target_os = "windows") {
                "windows"
            } else {
                "linux"
            }))
        }
        "io.print" => {
            arity(name, &args, 1)?;
            let s = want_str(name, &args[0])?.to_string();
            it.stdout.extend_from_slice(s.as_bytes());
            Ok(Value::Unit)
        }
        "process.exit" => {
            arity(name, &args, 1)?;
            // C-350: a POSIX exit status is 0..=255; outside it the program
            // aborts naming the band instead of passing a wrapped code on
            let code = want_int(name, &args[0])?;
            if !(0..=255).contains(&code) {
                return Err(Flow::Abort("exit code must be in 0..=255".into()));
            }
            return Err(Flow::Exit(code as i32));
        }

        // ═══ late arrivals ═════════════════════════════════════════════
        "string.push" => {
            arity(name, &args, 2)?;
            let mut s = want_str(name, &args[0])?.to_string();
            s.push_str(want_str(name, &args[1])?);
            Ok(Value::str(&s))
        }
        // in place through Interp::call_in_place: the var is written back
        // with a fresh empty String; an alias bound before keeps its text
        "string.clear" => {
            arity(name, &args, 1)?;
            let _ = want_str(name, &args[0])?;
            Ok(Value::str(""))
        }
        "list.group_by" => {
            arity(name, &args, 2)?;
            let xs = want_list(name, &args[0])?.clone();
            let c = match &args[1] {
                Value::Fn(c) => c.clone(),
                other => return mismatch(name, "a function", other),
            };
            let fal = it.cb_fallible(&c);
            let mut groups: Vec<(Value, Vec<Value>)> = Vec::new();
            for x in xs.iter() {
                let k = it.call_value(&c, vec![x.clone()])?;
                let k = if fal {
                    match k {
                        Value::Ok(v) => (*v).clone(),
                        Value::Err(e) => return Ok(Ok(Value::Err(e))),
                        other => other,
                    }
                } else {
                    k
                };
                match groups
                    .iter_mut()
                    .find(|(k2, _)| values_eq(k2, &k) == Some(true))
                {
                    Some((_, v)) => v.push(x.clone()),
                    None => groups.push((k, vec![x.clone()])),
                }
            }
            let out = Value::Map(Rc::new(
                groups
                    .into_iter()
                    .map(|(k, v)| (k, Value::List(Rc::new(v))))
                    .collect(),
            ));
            Ok(if fal { ok(out) } else { out })
        }

        _ => return Err(Flow::Fatal("__not_ext__".into())),
    })
}

/// split into lines like fs.read_lines / fold_lines observe them
pub fn split_lines(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        if c == '\n' {
            if cur.ends_with('\r') {
                cur.pop();
            }
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    // The final UNTERMINATED line keeps a trailing '\r': the '\r' goes only with
    // the '\n' it precedes (native pops a '\n', and only then a '\r').
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn read_bytes_fn(it: &Interp, name: &str, args: &[Value]) -> Result<Result<Value, Flow>, Flow> {
    let _ = it;
    if name.ends_with("_array") {
        arity(name, args, 3)?;
    } else {
        arity(name, args, 2)?;
    }
    let b = want_bytes(name, &args[0])?;
    let b = b.borrow();
    let pos = want_int(name, &args[1])?;
    let (width, be): (usize, bool) = match name.trim_start_matches("bytes.read_") {
        "u8" => (1, false),
        n if n.starts_with("u16") || n.starts_with("i16") || n.starts_with("f16") => {
            (2, n.ends_with("be"))
        }
        n if n.starts_with("u32") || n.starts_with("i32") || n.starts_with("f32") => {
            (4, n.ends_with("be"))
        }
        n if n.starts_with("u64") || n.starts_with("i64") || n.starts_with("f64") => {
            (8, n.ends_with("be"))
        }
        _ => return Err(Flow::Fatal("__not_ext__".into())),
    };
    let count = if name.ends_with("_array") {
        want_int(name, &args[2])?.max(0)
    } else {
        1
    };
    if count > (1i64 << 31) {
        return Ok(Err(Flow::Abort("out of memory".into())));
    }
    let count = count as usize;
    let mut vals: Vec<Value> = Vec::with_capacity(count);
    // TOTAL reads, per VALUE: a window fully in range reads its bytes; any
    // window that is not — negative offset, past the end, or PARTIAL
    // overlap — reads as a whole 0 (bytes_negative_offset_family,
    // bytes_f16_offset_overflow: the partial f16 is 0.0, not a hybrid)
    for k in 0..count {
        let off = pos as i128 + (k * width) as i128;
        let in_range = off >= 0 && off + width as i128 <= b.len() as i128;
        let raw: u64 = if !in_range {
            0
        } else {
            let mut r: u64 = 0;
            for j in 0..width {
                let x = b[off as usize + j] as u64;
                if be {
                    r = (r << 8) | x;
                } else {
                    r |= x << (8 * j);
                }
            }
            r
        };
        let base = name.trim_start_matches("bytes.read_");
        vals.push(if base.starts_with("f16") {
            Value::Float(F64(f16_to_f64(raw as u16)))
        } else if base.starts_with("f32") {
            Value::Float(F64(f32::from_bits(raw as u32) as f64))
        } else if base.starts_with("f64") {
            Value::Float(F64(f64::from_bits(raw)))
        } else if base.starts_with("i16") {
            Value::Int(raw as u16 as i16 as i64)
        } else if base.starts_with("i32") {
            Value::Int(raw as u32 as i32 as i64)
        } else {
            // i64 sign-carries through the u64 bits; u8/u16/u32 zero-extend
            Value::Int(raw as i64)
        });
    }
    Ok(Ok(if name.ends_with("_array") {
        Value::List(Rc::new(vals))
    } else {
        vals.pop().unwrap_or(Value::Int(0))
    }))
}

fn write_bytes_fn(it: &Interp, name: &str, args: &[Value]) -> Result<Result<Value, Flow>, Flow> {
    let _ = it;
    let is_set = name.starts_with("bytes.set_");
    arity(name, args, if is_set { 3 } else { 2 })?;
    let b = want_bytes(name, &args[0])?;
    let base = if is_set {
        name.trim_start_matches("bytes.set_")
    } else {
        name.trim_start_matches("bytes.append_")
    };
    let (width, be): (usize, bool) = match base {
        "u8" => (1, false),
        n if n.starts_with("u16") || n.starts_with("i16") => (2, n.ends_with("be")),
        n if n.starts_with("u32") || n.starts_with("i32") || n.starts_with("f32") => {
            (4, n.ends_with("be"))
        }
        n if n.starts_with("u64") || n.starts_with("i64") || n.starts_with("f64") => {
            (8, n.ends_with("be"))
        }
        _ => return Err(Flow::Fatal("__not_ext__".into())),
    };
    let val_at = if is_set { 2 } else { 1 };
    let raw: u64 = if base.starts_with("f32") {
        obs_bits_f32(want_float(name, &args[val_at])? as f32) as u64
    } else if base.starts_with("f64") {
        obs_bits_f64(want_float(name, &args[val_at])?)
    } else {
        want_int(name, &args[val_at])? as u64
    };
    let mut chunk = vec![0u8; width];
    for (j, slot) in chunk.iter_mut().enumerate() {
        let shift = if be { 8 * (width - 1 - j) } else { 8 * j };
        *slot = (raw >> shift) as u8;
    }
    let mut v = b.borrow_mut();
    if is_set {
        // OOB set_* is a silent NO-OP (bytes_writer_family set_past_end,
        // bytes_negative_offset_family)
        let pos = want_int(name, &args[1])?;
        if pos >= 0 && (pos as u64).saturating_add(width as u64) <= v.len() as u64 {
            let p = pos as usize;
            v[p..p + width].copy_from_slice(&chunk);
        }
    } else {
        v.extend_from_slice(&chunk);
    }
    Ok(Ok(Value::Unit))
}

/// The typed IO rows of stdlib/bytes.almd (R-bytes-01): `get_<t>` reads the
/// width decoder when the window fits (`pos >= 0 and pos <= len - w`) and is
/// none otherwise; `next_<t>` is `(get_<t>, pos + w)`, the position kept when
/// nothing is read; `put_<t>` writes in place when the window fits and is a
/// `panic` otherwise — C-219's `PANIC:` form, which this evaluator does not
/// render yet, so that edge abstains as `stdlib:panic` (as bigint's does).
fn typed_io(it: &Interp, name: &str, args: &[Value]) -> Result<Result<Value, Flow>, Flow> {
    let (verb, ty) = match name.trim_start_matches("bytes.").split_once('_') {
        Some((v, t)) => (v, t),
        None => return Err(Flow::Fatal("__not_ext__".into())),
    };
    // `get_<t>_array(b, pos, count)`: every value of the run when all of
    // it fits (count >= 0, pos in 0..=len, count <= (len - pos) / w), none
    // otherwise — stdlib/bytes.almd's `array_fits`
    if let Some(base) = ty.strip_suffix("_array") {
        if verb != "get" {
            return Err(Flow::Fatal("__not_ext__".into()));
        }
        let w: i64 = match base {
            "u16_le" | "u16_be" | "i16_le" | "i16_be" | "f16_le" => 2,
            "u32_le" | "u32_be" | "i32_le" | "i32_be" | "f32_le" | "f32_be" => 4,
            "u64_le" | "u64_be" | "i64_le" | "i64_be" | "f64_le" | "f64_be" => 8,
            _ => return Err(Flow::Fatal("__not_ext__".into())),
        };
        arity(name, args, 3)?;
        let len = want_bytes(name, &args[0])?.borrow().len() as i64;
        let (pos, count) = (want_int(name, &args[1])?, want_int(name, &args[2])?);
        let fits = count >= 0 && pos >= 0 && pos <= len && count <= (len - pos) / w;
        if !fits {
            return Ok(Ok(Value::None));
        }
        return Ok(
            match read_bytes_fn(it, &format!("bytes.read_{base}_array"), args)? {
                Ok(v) => Ok(some(v)),
                Err(f) => Err(f),
            },
        );
    }
    let width: i64 = match ty {
        "u8" | "bool" => 1,
        "u16_le" | "u16_be" | "i16_le" | "i16_be" | "f16_le" | "f16_be" => 2,
        "u32_le" | "u32_be" | "i32_le" | "i32_be" | "f32_le" | "f32_be" => 4,
        "i64_le" | "i64_be" | "f64_le" | "f64_be" => 8,
        _ => return Err(Flow::Fatal("__not_ext__".into())),
    };
    arity(name, args, if verb == "put" { 3 } else { 2 })?;
    let len = want_bytes(name, &args[0])?.borrow().len() as i64;
    let pos = want_int(name, &args[1])?;
    let fits = pos >= 0 && pos <= len - width;
    let rd = format!("bytes.read_{ty}");
    match verb {
        "get" | "next" => {
            let got = if fits && ty == "bool" {
                // `get_bool`: the byte at pos != 0
                some(Value::Bool(
                    want_bytes(name, &args[0])?.borrow()[pos as usize] != 0,
                ))
            } else if fits {
                match read_bytes_fn(it, &rd, &args[..2])? {
                    Ok(v) => some(v),
                    Err(f) => return Ok(Err(f)),
                }
            } else {
                Value::None
            };
            Ok(Ok(if verb == "get" {
                got
            } else {
                let next = if fits { pos + width } else { pos };
                Value::Tuple(Rc::new(vec![got, Value::Int(next)]))
            }))
        }
        "put" => {
            if !fits {
                // stdlib/bytes.almd `put_out_of_range`: C-219's panic
                return Ok(Err(Flow::Panic(format!(
                    "{name}: {width}-byte write at {pos} is out of range for length {len}"
                ))));
            }
            if ty == "bool" {
                // `put_bool`: 1 for true, 0 for false
                let x = match &args[2] {
                    Value::Bool(x) => *x,
                    other => return mismatch(name, "Bool", other),
                };
                want_bytes(name, &args[0])?.borrow_mut()[pos as usize] = u8::from(x);
                return Ok(Ok(Value::Unit));
            }
            write_bytes_fn(it, &format!("bytes.set_{ty}"), args)
        }
        _ => Err(Flow::Fatal("__not_ext__".into())),
    }
}

/// IEEE-754 binary16 → binary64, exact (ALS-D5: subnormals, ±inf, NaN, ±0)
pub(crate) fn f16_to_f64(h: u16) -> f64 {
    let sign = (h >> 15) as u64;
    let exp = ((h >> 10) & 0x1F) as i64;
    let frac = (h & 0x3FF) as u64;
    let bits: u64 = if exp == 0x1F {
        // inf / nan
        (sign << 63) | (0x7FFu64 << 52) | if frac != 0 { 1u64 << 51 } else { 0 }
    } else if exp == 0 {
        if frac == 0 {
            sign << 63
        } else {
            // subnormal: value = frac * 2^-24
            let mut f = frac;
            let mut e: i64 = -24;
            while f & 0x400 == 0 {
                f <<= 1;
                e -= 1;
            }
            f &= 0x3FF;
            let biased = (e + 10 + 1023) as u64;
            (sign << 63) | (biased << 52) | (f << 42)
        }
    } else {
        let biased = (exp - 15 + 1023) as u64;
        (sign << 63) | (biased << 52) | (frac << 42)
    };
    f64::from_bits(bits)
}

/// serde_json-style pretty text (D6): two-space indent, space after colon
fn pretty(d: &Dyn, level: usize) -> String {
    let pad = "  ".repeat(level + 1);
    let close = "  ".repeat(level);
    match d {
        Dyn::A(items) if !items.is_empty() => {
            let mut out = String::from("[\n");
            for (i, x) in items.iter().enumerate() {
                out.push_str(&pad);
                out.push_str(&pretty(x, level + 1));
                if i + 1 < items.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&close);
            out.push(']');
            out
        }
        Dyn::O(fields) if !fields.is_empty() => {
            let mut out = String::from("{\n");
            for (i, (k, v)) in fields.iter().enumerate() {
                out.push_str(&pad);
                out.push_str(&json_quote(k));
                out.push_str(": ");
                out.push_str(&pretty(v, level + 1));
                if i + 1 < fields.len() {
                    out.push(',');
                }
                out.push('\n');
            }
            out.push_str(&close);
            out.push('}');
            out
        }
        other => dyn_text(other),
    }
}

// ── json.parse — read from ALS-T3: RFC 8259 plus I-JSON (RFC 7493), strict.
// The whole text is one value between JSON whitespace (space, tab, LF, CR);
// every departure is an err with one text per case, positions are CHAR
// indices (C-087, C-400, C-401). Written from the chapter, not from either
// implementation's parser. ──

pub(crate) fn json_parse(text: &str) -> Value {
    let b = text.as_bytes();
    let r = jp_value(b, 0, 0).and_then(|(v, p)| {
        let q = jp_ws(b, p);
        if q < b.len() {
            Err(jp_at("json: trailing data", b, q))
        } else {
            Ok(v)
        }
    });
    match r {
        Ok(v) => Value::Ok(Rc::new(Value::Dyn(v))),
        Err(m) => err_str(&m),
    }
}

/// "<what> at pos N", N the char index of byte offset `p`.
fn jp_at(what: &str, b: &[u8], p: usize) -> String {
    format!("{what} at pos {}", jp_charpos(b, p))
}

/// decode the UTF-8 codepoint at p → (codepoint, byte length)
fn jp_cp(b: &[u8], p: usize) -> (u32, usize) {
    let b0 = b[p] as u32;
    let at = |i: usize| -> u32 { b.get(p + i).copied().unwrap_or(0) as u32 };
    if b0 < 128 {
        (b0, 1)
    } else if b0 < 224 {
        ((b0 - 192) * 64 + (at(1) - 128), 2)
    } else if b0 < 240 {
        ((b0 - 224) * 4096 + (at(1) - 128) * 64 + (at(2) - 128), 3)
    } else {
        (
            (b0 - 240) * 262144 + (at(1) - 128) * 4096 + (at(2) - 128) * 64 + (at(3) - 128),
            4,
        )
    }
}

fn jp_charpos(b: &[u8], p: usize) -> usize {
    b[..p.min(b.len())]
        .iter()
        .filter(|&&x| !(128..192).contains(&x))
        .count()
}

/// JSON whitespace only: %x20 / %x09 / %x0A / %x0D (RFC 8259 §2).
fn jp_ws(b: &[u8], mut p: usize) -> usize {
    while p < b.len() && matches!(b[p], 32 | 9 | 10 | 13) {
        p += 1;
    }
    p
}

/// I-JSON §2.1: U+FDD0..U+FDEF and every U+xFFFE / U+xFFFF.
fn jp_nonchar(cp: u32) -> bool {
    (0xFDD0..=0xFDEF).contains(&cp) || (cp & 0xFFFE) == 0xFFFE
}

fn jp_value(b: &[u8], p: usize, depth: usize) -> Result<(Dyn, usize), String> {
    let q = jp_ws(b, p);
    if q >= b.len() {
        return Err("unexpected end of input".into());
    }
    match b[q] {
        34 => {
            let (s, np) = jp_string(b, q)?;
            Ok((Dyn::S(Rc::from(s.as_str())), np))
        }
        // ALS-T3 / C-391: an array or object opened inside 1000 others.
        123 | 91 if depth >= JSON_MAX_DEPTH => Err(json_depth_error()),
        123 => jp_object(b, q, depth + 1),
        91 => jp_array(b, q, depth + 1),
        116 => jp_literal(b, q, b"true", Dyn::B(true), "expected bool"),
        102 => jp_literal(b, q, b"false", Dyn::B(false), "expected bool"),
        110 => jp_literal(b, q, b"null", Dyn::Null, "expected null"),
        45 | 48..=57 => jp_number(b, q),
        _ => {
            let (cp, _l) = jp_cp(b, q);
            let shown = char::from_u32(cp)
                .map(|c| c.to_string())
                .unwrap_or_default();
            Err(format!(
                "unexpected char '{}' at pos {}",
                err_escape(&shown),
                jp_charpos(b, q)
            ))
        }
    }
}

fn jp_literal(b: &[u8], p: usize, word: &[u8], v: Dyn, msg: &str) -> Result<(Dyn, usize), String> {
    if b.len() >= p + word.len() && &b[p..p + word.len()] == word {
        Ok((v, p + word.len()))
    } else {
        Err(msg.into())
    }
}

/// A string at its opening quote → (decoded, position after the closing
/// quote). Refused: end of input before the closing quote, a raw U+0000..
/// U+001F, an escape outside `"\/bfnrt` and `u`, `\u` without four hex
/// digits, a surrogate that is not a high+low pair, a noncharacter.
fn jp_string(b: &[u8], open: usize) -> Result<(String, usize), String> {
    let mut out: Vec<u8> = Vec::new();
    let mut p = open + 1;
    loop {
        if p >= b.len() {
            return Err(jp_at("json: unterminated string", b, open));
        }
        let x = b[p];
        if x == 34 {
            return Ok((String::from_utf8_lossy(&out).to_string(), p + 1));
        }
        if x < 32 {
            return Err(jp_at("json: control character in string", b, p));
        }
        if x != 92 {
            if x >= 128 {
                let (cp, l) = jp_cp(b, p);
                if jp_nonchar(cp) {
                    return Err(jp_at("json: noncharacter", b, p));
                }
                out.extend_from_slice(&b[p..p + l]);
                p += l;
            } else {
                out.push(x);
                p += 1;
            }
            continue;
        }
        if p + 1 >= b.len() {
            return Err(jp_at("json: unterminated string", b, open));
        }
        let simple = match b[p + 1] {
            34 => Some(34u8),
            92 => Some(92),
            47 => Some(47),
            98 => Some(8),
            102 => Some(12),
            110 => Some(10),
            114 => Some(13),
            116 => Some(9),
            _ => None,
        };
        if let Some(c) = simple {
            out.push(c);
            p += 2;
            continue;
        }
        if b[p + 1] != 117 {
            return Err(jp_at("json: unknown escape", b, p));
        }
        let unit = jp_hex4(b, p + 2);
        if unit < 0 {
            return Err(jp_at("json: invalid unicode escape", b, p));
        }
        let unit = unit as u32;
        let cp = if (0xD800..=0xDBFF).contains(&unit) {
            let lo = if b.get(p + 6) == Some(&92) && b.get(p + 7) == Some(&117) {
                jp_hex4(b, p + 8)
            } else {
                -1
            };
            if !(0xDC00..=0xDFFF).contains(&lo) {
                return Err(jp_at("json: lone surrogate", b, p));
            }
            0x10000 + ((unit - 0xD800) << 10) + (lo as u32 - 0xDC00)
        } else if (0xDC00..=0xDFFF).contains(&unit) {
            return Err(jp_at("json: lone surrogate", b, p));
        } else {
            unit
        };
        if jp_nonchar(cp) {
            return Err(jp_at("json: noncharacter", b, p));
        }
        jp_utf8_push(&mut out, cp);
        p += if cp >= 0x10000 { 12 } else { 6 };
    }
}

fn jp_utf8_push(out: &mut Vec<u8>, cp: u32) {
    if cp < 128 {
        out.push(cp as u8);
    } else if cp < 2048 {
        out.push(192 + (cp / 64) as u8);
        out.push(128 + (cp % 64) as u8);
    } else if cp < 65536 {
        out.push(224 + (cp / 4096) as u8);
        out.push(128 + ((cp / 64) % 64) as u8);
        out.push(128 + (cp % 64) as u8);
    } else {
        out.push(240 + (cp / 262144) as u8);
        out.push(128 + ((cp / 4096) % 64) as u8);
        out.push(128 + ((cp / 64) % 64) as u8);
        out.push(128 + (cp % 64) as u8);
    }
}

fn jp_hex4(b: &[u8], p: usize) -> i64 {
    if p + 4 > b.len() {
        return -1;
    }
    let mut v: i64 = 0;
    for i in 0..4 {
        let d = match b[p + i] {
            x @ 48..=57 => (x - 48) as i64,
            x @ 97..=102 => (x - 87) as i64,
            x @ 65..=70 => (x - 55) as i64,
            _ => return -1,
        };
        v = v * 16 + d;
    }
    v
}

fn jp_digits(b: &[u8], mut p: usize) -> usize {
    while p < b.len() && b[p].is_ascii_digit() {
        p += 1;
    }
    p
}

/// The number token is the run of `0-9 + - . e E` from p; it must be
/// `-? (0 | [1-9][0-9]*) (. [0-9]+)? ([eE] [+-]? [0-9]+)?` whole.
fn jp_number(b: &[u8], p: usize) -> Result<(Dyn, usize), String> {
    let mut end = p;
    while end < b.len() && matches!(b[end], 48..=57 | 43 | 45 | 46 | 101 | 69) {
        end += 1;
    }
    let bad = || Err(jp_at("json: invalid number", b, p));
    let mut q = if b[p] == 45 { p + 1 } else { p };
    let int_end = jp_digits(b, q);
    if int_end == q || (b[q] == 48 && int_end > q + 1) {
        return bad();
    }
    q = int_end;
    let has_frac = q < end && b[q] == 46;
    if has_frac {
        let f = jp_digits(b, q + 1);
        if f == q + 1 {
            return bad();
        }
        q = f;
    }
    let has_exp = q < end && (b[q] == 101 || b[q] == 69);
    if has_exp {
        let s = if q + 1 < end && (b[q + 1] == 43 || b[q + 1] == 45) {
            q + 2
        } else {
            q + 1
        };
        let e = jp_digits(b, s);
        if e == s {
            return bad();
        }
        q = e;
    }
    if q != end {
        return bad();
    }
    let s = String::from_utf8_lossy(&b[p..end]).to_string();
    if has_frac || has_exp {
        // ALS-T2: the token is read as float.parse reads it
        match crate::stdlib::float_parse_t2(&s) {
            Ok(f) => Ok((Dyn::F(f), end)),
            Err(m) => Err(m),
        }
    } else {
        match crate::stdlib::int_parse_t8(&s) {
            Ok(n) => Ok((Dyn::I(n), end)),
            Err(m) => Err(m),
        }
    }
}

/// `[` at p.
fn jp_array(b: &[u8], open: usize, depth: usize) -> Result<(Dyn, usize), String> {
    let mut acc: Vec<Dyn> = Vec::new();
    let first = jp_ws(b, open + 1);
    if first < b.len() && b[first] == 93 {
        return Ok((Dyn::A(Rc::new(acc)), first + 1));
    }
    let mut p = first;
    loop {
        let (v, np) = jp_value(b, p, depth)?;
        acc.push(v);
        let q = jp_ws(b, np);
        if q >= b.len() {
            return Err("unexpected end of input".into());
        }
        match b[q] {
            93 => return Ok((Dyn::A(Rc::new(acc)), q + 1)),
            44 => {
                let n = jp_ws(b, q + 1);
                if n < b.len() && b[n] == 93 {
                    return Err(jp_at("json: trailing comma", b, q));
                }
                p = n;
            }
            _ => return Err(jp_at("json: expected ',' or ']'", b, q)),
        }
    }
}

/// `{` at p. A key is a string; a key the object already holds is refused
/// where the repeat starts (I-JSON §2.3).
fn jp_object(b: &[u8], open: usize, depth: usize) -> Result<(Dyn, usize), String> {
    let mut acc: Vec<(Rc<str>, Dyn)> = Vec::new();
    let first = jp_ws(b, open + 1);
    if first < b.len() && b[first] == 125 {
        return Ok((Dyn::O(Rc::new(acc)), first + 1));
    }
    let mut k = first;
    loop {
        if k >= b.len() {
            return Err("unexpected end of input".into());
        }
        if b[k] != 34 {
            return Err(jp_at("json: unquoted key", b, k));
        }
        let (key, kp) = jp_string(b, k)?;
        let kr: Rc<str> = Rc::from(key.as_str());
        if acc.iter().any(|(k2, _)| *k2 == kr) {
            return Err(jp_at("json: duplicate key", b, k));
        }
        let c = jp_ws(b, kp);
        if c >= b.len() {
            return Err("unexpected end of input".into());
        }
        if b[c] != 58 {
            return Err(jp_at("json: expected ':'", b, c));
        }
        let (v, np) = jp_value(b, c + 1, depth)?;
        acc.push((kr, v));
        let q = jp_ws(b, np);
        if q >= b.len() {
            return Err("unexpected end of input".into());
        }
        match b[q] {
            125 => return Ok((Dyn::O(Rc::new(acc)), q + 1)),
            44 => {
                let n = jp_ws(b, q + 1);
                if n < b.len() && b[n] == 125 {
                    return Err(jp_at("json: trailing comma", b, q));
                }
                k = n;
            }
            _ => return Err(jp_at("json: expected ',' or '}'", b, q)),
        }
    }
}

// keep the unused-import lint quiet if Ordering falls out of use later
#[allow(dead_code)]
fn _o(_: Ordering) {}

/// The JSON value domain's nesting bound (ALS-T3 / C-391 for parse, ALS-D1 /
/// C-433 for set_path): the deepest container nesting a value may have.
const JSON_MAX_DEPTH: usize = 1000;

fn json_depth_error() -> String {
    format!("json: nesting deeper than {}", JSON_MAX_DEPTH)
}

/// `v` holds containers nested more than `budget` deep; recurses at most
/// `budget + 1` frames whatever `v` holds.
fn dyn_nests_past(v: &Dyn, budget: usize) -> bool {
    match v {
        Dyn::A(items) => budget == 0 || items.iter().any(|x| dyn_nests_past(x, budget - 1)),
        Dyn::O(fields) => budget == 0 || fields.iter().any(|(_, x)| dyn_nests_past(x, budget - 1)),
        _ => false,
    }
}

/// The slot an index step names in an array of `len` items: a negative
/// index is out of range (value.Path never counts from the end).
fn path_slot(i: i64, len: usize) -> Option<usize> {
    if i < 0 || i as u64 >= len as u64 {
        None
    } else {
        Some(i as usize)
    }
}

/// The kind a value's `as_*` err names (almide_rt_value_kind).
pub(crate) fn dyn_kind(d: &Dyn) -> &'static str {
    match d {
        Dyn::Null => "Null",
        Dyn::B(_) => "Bool",
        Dyn::I(_) => "Int",
        Dyn::F(_) => "Float",
        Dyn::S(_) => "Str",
        Dyn::A(_) => "Array",
        Dyn::O(_) => "Object",
    }
}

/// value.set_path (stdlib/value.almd `__set_steps`): total below the nesting
/// bound (C-433) — Field over a non-object AUTOVIVIFIES (the node is replaced
/// by a fresh single-key object, absent descents seed `{}`), Index over a
/// non-array, out of range or negative leaves the node as it is.
fn json_set_at(node: &Dyn, segs: &[PathSeg], v: &Dyn) -> Dyn {
    let Some((seg, rest)) = segs.split_first() else {
        return v.clone();
    };
    match (seg, node) {
        (PathSeg::Field(k), Dyn::O(fields)) => {
            let mut out: Vec<(Rc<str>, Dyn)> = (**fields).clone();
            match out.iter_mut().find(|(k2, _)| k2 == k) {
                Some(slot) => slot.1 = json_set_at(&slot.1.clone(), rest, v),
                None => out.push((
                    k.clone(),
                    json_set_at(&Dyn::O(Rc::new(Vec::new())), rest, v),
                )),
            }
            Dyn::O(Rc::new(out))
        }
        (PathSeg::Field(k), _) => Dyn::O(Rc::new(vec![(
            k.clone(),
            json_set_at(&Dyn::O(Rc::new(Vec::new())), rest, v),
        )])),
        (PathSeg::Index(i), Dyn::A(items)) => {
            let Some(idx) = path_slot(*i, items.len()) else {
                return node.clone();
            };
            let mut out = (**items).clone();
            out[idx] = json_set_at(&out[idx].clone(), rest, v);
            Dyn::A(Rc::new(out))
        }
        (PathSeg::Index(_), _) => node.clone(),
    }
}

/// value.remove_path below the root (stdlib/value.almd `__remove_steps`):
/// infallible; missing keys, non-containers and out-of-range or negative
/// indexes leave the node as it is.
fn json_remove_at(node: &Dyn, segs: &[PathSeg]) -> Dyn {
    let Some((seg, rest)) = segs.split_first() else {
        return node.clone();
    };
    match (seg, node) {
        (PathSeg::Field(k), Dyn::O(fields)) => {
            let mut out: Vec<(Rc<str>, Dyn)> = Vec::with_capacity(fields.len());
            for (k2, child) in fields.iter() {
                if k2 == k {
                    if rest.is_empty() {
                        continue; // removed
                    }
                    out.push((k2.clone(), json_remove_at(child, rest)));
                } else {
                    out.push((k2.clone(), child.clone()));
                }
            }
            Dyn::O(Rc::new(out))
        }
        (PathSeg::Index(i), Dyn::A(items)) => {
            let Some(idx) = path_slot(*i, items.len()) else {
                return node.clone();
            };
            let mut out = (**items).clone();
            if rest.is_empty() {
                out.remove(idx);
            } else {
                out[idx] = json_remove_at(&out[idx].clone(), rest);
            }
            Dyn::A(Rc::new(out))
        }
        _ => node.clone(),
    }
}
