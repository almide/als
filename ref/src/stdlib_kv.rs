//! `kv` as ALS-R10, ALS-R11 and ALS-R14 read it: named maps from String keys
//! to String values that live as long as the run, every write held to the
//! limits of the handle it came through, and a second kind of store whose
//! values are Secrets.
//!
//! The evaluator runs one program on one thread, so an update's function is
//! applied at once and no writer ever waits (ALS-R10's atomicity has nothing
//! to interleave with here). A program is one package, so a store's identity
//! is its kind and its name.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::eval::{Flow, Interp};
use crate::value::{secret_of, Value, SECRET_TYPE};

pub const KV_FNS: &[&str] = &[
    "kv.limits",
    "kv.store",
    "kv.store_with_limits",
    "kv.secrets",
    "kv.secrets_with_limits",
    "kv.get",
    "kv.set",
    "kv.delete",
    "kv.take",
    "kv.update",
    "kv.incr",
    "kv.get_secret",
    "kv.set_secret",
    "kv.delete_secret",
    "kv.take_secret",
    "kv.update_secret",
];

const LIMITS_TYPE: &str = "kv.KvLimits";
const STORE_TYPE: &str = "kv.KvStore";
const SECRETS_TYPE: &str = "kv.KvSecrets";

/// The fields of `KvLimits`, in declaration order, with `kv.limits()`'s
/// values (ALS-R11).
const LIMIT_FIELDS: [(&str, i64); 6] = [
    ("max_keys", 65536),
    ("max_key_bytes", 1024),
    ("max_value_bytes", 1_048_576),
    ("max_bytes", 67_108_864),
    ("ttl_ms", 0),
    ("max_update_ms", 30000),
];

const ERR_KEY: &str = "kv: the key is longer than the store's max_key_bytes";
const ERR_VALUE: &str = "kv: the value is longer than the store's max_value_bytes";
const ERR_KEYS: &str = "kv: the store is full (max_keys)";
const ERR_BYTES: &str = "kv: the store is full (max_bytes)";
const ERR_NOT_INT: &str = "kv.incr: the stored value is not an Int";
const ERR_SUM: &str = "kv.incr: the sum does not fit in an Int";

struct Entry {
    value: String,
    /// When the entry stops being there; none = until it is removed.
    expires: Option<Instant>,
}

/// Every store of the run: (kind, name) to its keys.
#[derive(Default)]
pub struct KvStores {
    stores: BTreeMap<(bool, String), BTreeMap<String, Entry>>,
}

/// A handle, read back from the opaque record a constructor built.
struct Handle {
    secret: bool,
    name: String,
    max_keys: usize,
    max_key_bytes: usize,
    max_value_bytes: usize,
    max_bytes: usize,
    ttl: Option<Duration>,
}

pub fn call_kv(it: &mut Interp, name: &str, args: Vec<Value>) -> Option<Result<Value, Flow>> {
    if !KV_FNS.contains(&name) {
        return None;
    }
    Some(dispatch(it, name, args))
}

fn fatal<T>(msg: String) -> Result<T, Flow> {
    Err(Flow::Fatal(msg))
}

fn arity(name: &str, args: &[Value], n: usize) -> Result<(), Flow> {
    if args.len() == n {
        Ok(())
    } else {
        fatal(format!(
            "{name}: expected {n} argument(s), got {}",
            args.len()
        ))
    }
}

fn want_str<'a>(name: &str, v: &'a Value) -> Result<&'a str, Flow> {
    match v {
        Value::Str(s) => Ok(s),
        other => fatal(format!(
            "{name}: expected String, got {}",
            other.type_name()
        )),
    }
}

fn want_int(name: &str, v: &Value) -> Result<i64, Flow> {
    match v {
        Value::Int(n) => Ok(*n),
        other => fatal(format!("{name}: expected Int, got {}", other.type_name())),
    }
}

fn ok(v: Value) -> Value {
    Value::Ok(Rc::new(v))
}

fn err_str(s: &str) -> Value {
    Value::Err(Rc::new(Value::str(s)))
}

fn option(v: Option<Value>) -> Value {
    match v {
        Some(x) => Value::Some(Rc::new(x)),
        None => Value::None,
    }
}

fn limits_record(values: &[i64]) -> Value {
    let fields = LIMIT_FIELDS
        .iter()
        .zip(values)
        .map(|((f, _), v)| (Rc::from(*f), Value::Int(*v)))
        .collect();
    Value::Record {
        type_name: Some(Rc::from(LIMITS_TYPE)),
        fields: Rc::new(fields),
    }
}

/// The six limits of a `KvLimits` record, by field name: a record built by a
/// spread keeps the fields, whatever order they are held in.
fn limits_of(name: &str, v: &Value) -> Result<Vec<i64>, Flow> {
    let Value::Record { fields, .. } = v else {
        return fatal(format!("{name}: expected KvLimits, got {}", v.type_name()));
    };
    LIMIT_FIELDS
        .iter()
        .map(|(f, _)| match fields.iter().find(|(n, _)| &**n == *f) {
            Some((_, x)) => want_int(name, x),
            None => fatal(format!("{name}: the limits have no field {f}")),
        })
        .collect()
}

fn handle_record(secret: bool, store: &str, limits: &[i64]) -> Value {
    let mut fields: Vec<(Rc<str>, Value)> = vec![(Rc::from("name"), Value::str(store))];
    fields.extend(
        LIMIT_FIELDS
            .iter()
            .zip(limits)
            .map(|((f, _), v)| (Rc::from(*f), Value::Int(*v))),
    );
    let type_name = if secret { SECRETS_TYPE } else { STORE_TYPE };
    Value::Record {
        type_name: Some(Rc::from(type_name)),
        fields: Rc::new(fields),
    }
}

/// A negative limit is zero: nothing fits (ALS-R11).
fn bound(n: i64) -> usize {
    usize::try_from(n.max(0)).unwrap_or(usize::MAX)
}

fn handle_of(name: &str, v: &Value, secret: bool) -> Result<Handle, Flow> {
    let want = if secret { SECRETS_TYPE } else { STORE_TYPE };
    let Value::Record {
        type_name: Some(t),
        fields,
    } = v
    else {
        return fatal(format!(
            "{name}: expected a store handle, got {}",
            v.type_name()
        ));
    };
    if &**t != want {
        return fatal(format!("{name}: expected {want}, got {t}"));
    }
    let store = want_str(name, &fields[0].1)?.to_string();
    let l = limits_of(name, v)?;
    Ok(Handle {
        secret,
        name: store,
        max_keys: bound(l[0]),
        max_key_bytes: bound(l[1]),
        max_value_bytes: bound(l[2]),
        max_bytes: bound(l[3]),
        ttl: (l[4] > 0).then(|| Duration::from_millis(l[4] as u64)),
    })
}

impl KvStores {
    /// The value at `key` that a reader sees now: none once its time is over.
    fn live(&self, h: &Handle, key: &str, now: Instant) -> Option<String> {
        let e = self.stores.get(&(h.secret, h.name.clone()))?.get(key)?;
        e.expires.is_none_or(|t| t > now).then(|| e.value.clone())
    }

    fn remove(&mut self, h: &Handle, key: &str) {
        if let Some(keys) = self.stores.get_mut(&(h.secret, h.name.clone())) {
            keys.remove(key);
        }
    }

    /// Store `value` at `key`, or say which limit refuses it (ALS-R11): the
    /// key's length, the value's length, then the count of keys and the
    /// bytes of all keys and values the store would hold, counted after what
    /// has expired is dropped. A refused write changes nothing.
    fn write(
        &mut self,
        h: &Handle,
        key: &str,
        value: &str,
        now: Instant,
    ) -> Result<(), &'static str> {
        if key.len() > h.max_key_bytes {
            return Err(ERR_KEY);
        }
        if value.len() > h.max_value_bytes {
            return Err(ERR_VALUE);
        }
        let keys = self.stores.entry((h.secret, h.name.clone())).or_default();
        keys.retain(|_, e| e.expires.is_none_or(|t| t > now));
        let others = keys.iter().filter(|(k, _)| k.as_str() != key);
        let (count, bytes) = others.fold((1usize, key.len() + value.len()), |(n, b), (k, e)| {
            (n + 1, b + k.len() + e.value.len())
        });
        if count > h.max_keys {
            return Err(ERR_KEYS);
        }
        if bytes > h.max_bytes {
            return Err(ERR_BYTES);
        }
        let expires = h.ttl.and_then(|ttl| now.checked_add(ttl));
        keys.insert(
            key.to_string(),
            Entry {
                value: value.to_string(),
                expires,
            },
        );
        Ok(())
    }
}

/// A stored text as the caller's kind of value: a Secret for a secret store.
fn out(h: &Handle, text: String) -> Value {
    let v = Value::str(&text);
    if h.secret {
        secret_of(v)
    } else {
        v
    }
}

/// A value the caller hands a store, as the text it holds.
fn text_in(name: &str, h: &Handle, v: &Value) -> Result<String, Flow> {
    match (h.secret, v) {
        (false, Value::Str(s)) => Ok(s.to_string()),
        (
            true,
            Value::Record {
                type_name: Some(t),
                fields,
            },
        ) if &**t == SECRET_TYPE => Ok(want_str(name, &fields[0].1)?.to_string()),
        (false, other) => fatal(format!(
            "{name}: expected String, got {}",
            other.type_name()
        )),
        (true, other) => fatal(format!(
            "{name}: expected Secret[String], got {}",
            other.type_name()
        )),
    }
}

fn dispatch(it: &mut Interp, name: &str, args: Vec<Value>) -> Result<Value, Flow> {
    let defaults: Vec<i64> = LIMIT_FIELDS.iter().map(|(_, v)| *v).collect();
    let secret = name.ends_with("_secret") || name.starts_with("kv.secrets");
    match name {
        "kv.limits" => {
            arity(name, &args, 0)?;
            Ok(limits_record(&defaults))
        }
        "kv.store" | "kv.secrets" => {
            arity(name, &args, 1)?;
            Ok(handle_record(secret, want_str(name, &args[0])?, &defaults))
        }
        "kv.store_with_limits" | "kv.secrets_with_limits" => {
            arity(name, &args, 2)?;
            Ok(handle_record(
                secret,
                want_str(name, &args[0])?,
                &limits_of(name, &args[1])?,
            ))
        }
        "kv.get" | "kv.get_secret" => {
            arity(name, &args, 2)?;
            let h = handle_of(name, &args[0], secret)?;
            let found = it.kv.live(&h, want_str(name, &args[1])?, Instant::now());
            Ok(ok(option(found.map(|t| out(&h, t)))))
        }
        "kv.set" | "kv.set_secret" => {
            arity(name, &args, 3)?;
            let h = handle_of(name, &args[0], secret)?;
            let key = want_str(name, &args[1])?;
            let value = text_in(name, &h, &args[2])?;
            Ok(match it.kv.write(&h, key, &value, Instant::now()) {
                Ok(()) => ok(Value::Unit),
                Err(why) => err_str(why),
            })
        }
        "kv.delete" | "kv.delete_secret" => {
            arity(name, &args, 2)?;
            let h = handle_of(name, &args[0], secret)?;
            it.kv.remove(&h, want_str(name, &args[1])?);
            Ok(ok(Value::Unit))
        }
        "kv.take" | "kv.take_secret" => {
            arity(name, &args, 2)?;
            let h = handle_of(name, &args[0], secret)?;
            let key = want_str(name, &args[1])?;
            // An update, an incr and a take refuse a key no write of the
            // handle admits before they read it (ALS-R11).
            if key.len() > h.max_key_bytes {
                return Ok(err_str(ERR_KEY));
            }
            let found = it.kv.live(&h, key, Instant::now());
            it.kv.remove(&h, key);
            Ok(ok(option(found.map(|t| out(&h, t)))))
        }
        "kv.update" | "kv.update_secret" => {
            arity(name, &args, 3)?;
            let h = handle_of(name, &args[0], secret)?;
            let key = want_str(name, &args[1])?.to_string();
            let f = crate::stdlib::want_fn(name, &args[2])?.clone();
            if key.len() > h.max_key_bytes {
                return Ok(err_str(ERR_KEY));
            }
            let cur = it.kv.live(&h, &key, Instant::now());
            // The function is applied exactly once, to the value now.
            let next = it.call_value(&f, vec![option(cur.map(|t| out(&h, t)))])?;
            match &next {
                Value::None => {
                    it.kv.remove(&h, &key);
                    Ok(ok(next))
                }
                Value::Some(v) => {
                    let text = text_in(name, &h, v)?;
                    Ok(match it.kv.write(&h, &key, &text, Instant::now()) {
                        Ok(()) => ok(next),
                        Err(why) => err_str(why),
                    })
                }
                other => fatal(format!(
                    "{name}: the function answered {}, not an Option",
                    other.type_name()
                )),
            }
        }
        "kv.incr" => {
            arity(name, &args, 3)?;
            let h = handle_of(name, &args[0], false)?;
            let key = want_str(name, &args[1])?.to_string();
            let delta = want_int(name, &args[2])?;
            if key.len() > h.max_key_bytes {
                return Ok(err_str(ERR_KEY));
            }
            let sum = match it.kv.live(&h, &key, Instant::now()) {
                None => delta,
                // The stored text is an Int exactly when `int.parse` reads
                // it as one.
                Some(text) => {
                    match crate::stdlib::call(it, "int.parse", vec![Value::str(&text)])? {
                        Value::Ok(n) => match want_int(name, &n)?.checked_add(delta) {
                            Some(sum) => sum,
                            None => return Ok(err_str(ERR_SUM)),
                        },
                        _ => return Ok(err_str(ERR_NOT_INT)),
                    }
                }
            };
            Ok(
                match it.kv.write(&h, &key, &sum.to_string(), Instant::now()) {
                    Ok(()) => ok(Value::Int(sum)),
                    Err(why) => err_str(why),
                },
            )
        }
        _ => fatal(format!("{name}: not a kv function")),
    }
}
