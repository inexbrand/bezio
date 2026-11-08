//! Live co-editing: the messages between the app and a server's rooms (one per cloud file, over a
//! WebSocket), and the JSON patches a room's document is kept in step with.
//!
//! The server orders the edits: each `Patch` an editor sends is applied to the room's document
//! and handed to everyone with the next sequence number. An app keeps the room's document as of
//! the last number it saw (its base) and its own patches not yet handed back; a patch from someone
//! else applies to the base, then the app's own patches go on top again. So everyone ends with
//! the same document, and edits to different objects never undo each other: arrays of objects
//! with ids (layers and their contents) are merged object by object.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// Where a room is: `ws://host:port/live/<file id>`.
pub const LIVE_PATH: &str = "/live/";
/// The longest name shown with a cursor (characters).
pub const MAX_NAME: usize = 32;
/// The longest cursor chat message (characters).
pub const MAX_CHAT: usize = 240;
/// The largest message a room takes (a document with its images).
pub const MAX_MESSAGE: usize = 256 << 20;

/// An image a document uses, sent once (documents refer to images by key).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImageData {
    pub mime: String,
    /// Base64.
    pub data: String,
}

/// Images by key.
pub type Images = BTreeMap<String, ImageData>;

/// Someone in a room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Peer {
    pub id: u32,
    pub name: String,
    pub color: [u8; 3],
    /// Can edit (else only watches).
    pub edit: bool,
    /// The pointer, in document coordinates, while it is over the canvas.
    #[serde(default)]
    pub cursor: Option<[f64; 2]>,
    /// The cursor chat message being typed (empty: none).
    #[serde(default)]
    pub chat: String,
}

/// From the app to the room.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum ToServer {
    /// The first message: which file, with which token (its access decides editing), and who.
    Hello {
        file: String,
        token: String,
        name: String,
    },
    /// The document, for a room that has none yet (`Welcome` without `state`).
    Init {
        state: Value,
        images: Images,
    },
    /// An edit: `patch` turns the document as the app last had it into its new state.
    Patch {
        id: u64,
        patch: Value,
        #[serde(default)]
        images: Images,
    },
    /// The pointer moved (`None`: it left the canvas).
    Cursor {
        at: Option<[f64; 2]>,
    },
    /// The cursor chat message as typed so far (empty: closed).
    Chat {
        text: String,
    },
    Name {
        name: String,
    },
    /// Send the whole document again (the app's copy went out of step).
    Resync,
}

/// From the room to the app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum ToClient {
    /// Answers `Hello`. Without `state` the room is new: send `Init`.
    Welcome {
        you: u32,
        color: [u8; 3],
        edit: bool,
        seq: u64,
        state: Option<Value>,
        images: Images,
        peers: Vec<Peer>,
    },
    /// The whole document (answers `Resync`, or an `Init` that came second).
    State {
        seq: u64,
        state: Value,
        images: Images,
    },
    /// An edit, numbered `seq`, by `from` (whose own number for it is `id`). `hash` is the
    /// document's [`hash`] after it.
    Patch {
        seq: u64,
        from: u32,
        id: u64,
        patch: Value,
        #[serde(default)]
        images: Images,
        hash: u64,
    },
    Joined {
        peer: Peer,
    },
    Left {
        id: u32,
    },
    Cursor {
        id: u32,
        at: Option<[f64; 2]>,
    },
    Chat {
        id: u32,
        text: String,
    },
    Renamed {
        id: u32,
        name: String,
    },
    Error {
        message: String,
    },
}

/// A name as shown: trimmed, one line, at most [`MAX_NAME`] characters.
pub fn clean_name(name: &str) -> String {
    name.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_NAME).collect()
}

/// A chat message as shown: one line, at most [`MAX_CHAT`] characters.
pub fn clean_chat(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).take(MAX_CHAT).collect()
}

/// The patch turning `a` into `b`, `None` when they are equal.
///
/// A patch is `{"=": value}` (replace), `{"o": {key: patch}, "d": [keys]}` (an object's changed
/// and removed keys) or `{"a": {"p": {id: patch}, "d": [ids], "o": [ids]}}` (an array of objects
/// with ids: the changed and new objects, the removed ones, and the new order when it changed).
pub fn diff(a: &Value, b: &Value) -> Option<Value> {
    if a == b {
        return None;
    }
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            let mut changed = Map::new();
            for (k, v) in y {
                match x.get(k) {
                    Some(old) => {
                        if let Some(p) = diff(old, v) {
                            changed.insert(k.clone(), p);
                        }
                    }
                    None => {
                        changed.insert(k.clone(), replace(v));
                    }
                }
            }
            let removed: Vec<Value> = x.keys().filter(|k| !y.contains_key(*k)).map(|k| Value::String(k.clone())).collect();
            let mut p = Map::new();
            if !changed.is_empty() {
                p.insert("o".into(), Value::Object(changed));
            }
            if !removed.is_empty() {
                p.insert("d".into(), Value::Array(removed));
            }
            Some(Value::Object(p))
        }
        (Value::Array(x), Value::Array(y)) => match (ids(x), ids(y)) {
            (Some(xi), Some(yi)) => Some(array_diff(x, &xi, y, &yi)),
            _ => Some(replace(b)),
        },
        _ => Some(replace(b)),
    }
}

fn replace(v: &Value) -> Value {
    let mut m = Map::new();
    m.insert("=".into(), v.clone());
    Value::Object(m)
}

/// The ids of an array of objects that all have a distinct numeric `id` (an empty array too).
fn ids(a: &[Value]) -> Option<Vec<u64>> {
    let mut seen = HashSet::new();
    a.iter().map(|v| v.get("id").and_then(Value::as_u64).filter(|id| seen.insert(*id))).collect()
}

fn array_diff(x: &[Value], xi: &[u64], y: &[Value], yi: &[u64]) -> Value {
    let old: HashMap<u64, &Value> = xi.iter().copied().zip(x).collect();
    let mut changed = Map::new();
    for (id, v) in yi.iter().zip(y) {
        let p = match old.get(id) {
            Some(o) => diff(o, v),
            None => Some(replace(v)),
        };
        if let Some(p) = p {
            changed.insert(id.to_string(), p);
        }
    }
    let kept: HashSet<u64> = yi.iter().copied().collect();
    let removed: Vec<Value> = xi.iter().filter(|id| !kept.contains(id)).map(|id| Value::from(*id)).collect();
    let mut p = Map::new();
    if !changed.is_empty() {
        p.insert("p".into(), Value::Object(changed));
    }
    if !removed.is_empty() {
        p.insert("d".into(), Value::Array(removed));
    }
    if xi != yi {
        p.insert("o".into(), Value::Array(yi.iter().map(|id| Value::from(*id)).collect()));
    }
    let mut m = Map::new();
    m.insert("a".into(), Value::Object(p));
    Value::Object(m)
}

/// Apply `patch` (from [`diff`]) to `target`. A patch made against another version still applies
/// where it can: changes to objects that are gone are dropped, objects others added stay.
pub fn apply(target: &mut Value, patch: &Value) {
    if let Some(v) = patch.get("=") {
        *target = v.clone();
    } else if let Some(a) = patch.get("a") {
        apply_array(target, a);
    } else if let Value::Object(t) = target {
        if let Some(Value::Object(changed)) = patch.get("o") {
            for (k, p) in changed {
                match (t.get_mut(k), p.get("=")) {
                    (_, Some(v)) => {
                        t.insert(k.clone(), v.clone());
                    }
                    (Some(old), None) => apply(old, p),
                    // A change inside what is gone.
                    (None, None) => {}
                }
            }
        }
        if let Some(Value::Array(removed)) = patch.get("d") {
            for k in removed.iter().filter_map(Value::as_str) {
                t.remove(k);
            }
        }
    }
}

fn apply_array(target: &mut Value, p: &Value) {
    let Value::Array(items) = target else { return };
    let Some(order) = ids(items) else {
        // Not an array of objects with ids here (anymore): take the patch's new objects in order.
        if let Some(Value::Object(changed)) = p.get("p")
            && let Some(Value::Array(o)) = p.get("o")
        {
            *items = o.iter().filter_map(|id| changed.get(&id.to_string())?.get("=").cloned()).collect();
        }
        return;
    };
    let removed: HashSet<u64> = p.get("d").and_then(Value::as_array).map(|d| d.iter().filter_map(Value::as_u64).collect()).unwrap_or_default();
    let mut by_id: HashMap<u64, Value> = order.iter().copied().zip(std::mem::take(items)).collect();
    if let Some(Value::Object(changed)) = p.get("p") {
        for (k, sub) in changed {
            let Ok(id) = k.parse::<u64>() else { continue };
            match (by_id.get_mut(&id), sub.get("=")) {
                (_, Some(v)) => {
                    by_id.insert(id, v.clone());
                }
                (Some(old), None) => apply(old, sub),
                (None, None) => {}
            }
        }
    }
    let mut new_order: Vec<u64> = match p.get("o").and_then(Value::as_array) {
        Some(o) => {
            let wanted: Vec<u64> = o.iter().filter_map(Value::as_u64).filter(|id| by_id.contains_key(id)).collect();
            // Objects others added since the patch was made keep their place: after the object
            // before them.
            let listed: HashSet<u64> = wanted.iter().copied().collect();
            let mut out = wanted;
            let mut prev: Option<u64> = None;
            for id in &order {
                if !listed.contains(id) && !removed.contains(id) {
                    let at = prev.and_then(|p| out.iter().position(|x| *x == p)).map(|i| i + 1).unwrap_or(0);
                    out.insert(at, *id);
                }
                prev = Some(*id);
            }
            out
        }
        None => {
            let mut out = order.clone();
            let mut added: Vec<u64> = by_id.keys().copied().filter(|id| !order.contains(id)).collect();
            added.sort_unstable();
            out.extend(added);
            out
        }
    };
    new_order.retain(|id| !removed.contains(id));
    let mut seen = HashSet::new();
    new_order.retain(|id| seen.insert(*id));
    *items = new_order.iter().filter_map(|id| by_id.remove(id)).collect();
}

/// A fingerprint of a document, the same whatever order its keys are in: apps compare it with
/// the room's to notice their copy went out of step.
pub fn hash(v: &Value) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    feed(&mut h, v);
    h
}

fn feed(h: &mut u64, v: &Value) {
    let mut put = |bytes: &[u8]| {
        for b in bytes {
            *h ^= u64::from(*b);
            *h = h.wrapping_mul(0x0100_0000_01b3);
        }
    };
    match v {
        Value::Null => put(b"n"),
        Value::Bool(b) => put(if *b { b"t" } else { b"f" }),
        Value::Number(n) => {
            put(b"#");
            put(n.to_string().as_bytes());
        }
        Value::String(s) => {
            put(b"\"");
            put(s.as_bytes());
            put(b"\"");
        }
        Value::Array(a) => {
            put(b"[");
            for x in a {
                feed(h, x);
                *h ^= 0x2c;
            }
            *h ^= 0x5d;
        }
        Value::Object(m) => {
            put(b"{");
            let mut keys: Vec<&String> = m.keys().collect();
            keys.sort();
            for k in keys {
                let mut put = |bytes: &[u8]| {
                    for b in bytes {
                        *h ^= u64::from(*b);
                        *h = h.wrapping_mul(0x0100_0000_01b3);
                    }
                };
                put(k.as_bytes());
                put(b":");
                if let Some(x) = m.get(k) {
                    feed(h, x);
                }
            }
            *h ^= 0x7d;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn doc(children: Value) -> Value {
        json!({"title": "t", "layers": [{"id": 1, "name": "L", "children": children}]})
    }

    #[test]
    fn a_diff_applied_gives_the_new_document() {
        let a = doc(json!([{"id": 2, "x": 1}, {"id": 3, "x": 2}]));
        let b = json!({"title": "u", "layers": [{"id": 1, "name": "L", "children": [{"id": 3, "x": 5}, {"id": 4, "x": 0}]}], "extra": [1, 2]});
        let p = diff(&a, &b).unwrap();
        let mut c = a.clone();
        apply(&mut c, &p);
        assert_eq!(c, b);
        assert_eq!(hash(&c), hash(&b));
        assert!(diff(&b, &b).is_none());
    }

    #[test]
    fn edits_to_different_objects_both_stay() {
        let base = doc(json!([{"id": 2, "x": 1}, {"id": 3, "x": 2}]));
        // One person moves object 2, another adds object 9 and recolours object 3.
        let mine = doc(json!([{"id": 2, "x": 10}, {"id": 3, "x": 2}]));
        let theirs = doc(json!([{"id": 2, "x": 1}, {"id": 9, "x": 7}, {"id": 3, "x": 2, "fill": "red"}]));
        let (pm, pt) = (diff(&base, &mine).unwrap(), diff(&base, &theirs).unwrap());
        // The server applies theirs, then mine (made against the old base).
        let mut server = base.clone();
        apply(&mut server, &pt);
        apply(&mut server, &pm);
        assert_eq!(server, doc(json!([{"id": 2, "x": 10}, {"id": 9, "x": 7}, {"id": 3, "x": 2, "fill": "red"}])));
        // And the other way round gives the same.
        let mut other = base.clone();
        apply(&mut other, &pm);
        apply(&mut other, &pt);
        assert_eq!(other, server);
    }

    #[test]
    fn a_deleted_object_stays_deleted_and_changes_to_it_drop() {
        let base = doc(json!([{"id": 2, "x": 1}, {"id": 3, "x": 2}]));
        let deleted = doc(json!([{"id": 3, "x": 2}]));
        let moved = doc(json!([{"id": 2, "x": 5}, {"id": 3, "x": 2}]));
        let mut s = base.clone();
        apply(&mut s, &diff(&base, &deleted).unwrap());
        apply(&mut s, &diff(&base, &moved).unwrap());
        assert_eq!(s, deleted);
    }

    #[test]
    fn hash_ignores_key_order() {
        assert_eq!(hash(&json!({"a": 1, "b": [true, null]})), hash(&json!({"b": [true, null], "a": 1})));
        assert_ne!(hash(&json!({"a": 1})), hash(&json!({"a": 2})));
    }

    #[test]
    fn messages_round_trip() {
        let m = ToClient::Patch { seq: 3, from: 1, id: 7, patch: json!({"=": 1}), images: Images::new(), hash: 9 };
        let s = serde_json::to_string(&m).unwrap();
        assert!(s.contains("\"t\":\"patch\""));
        assert_eq!(serde_json::from_str::<ToClient>(&s).unwrap(), m);
        assert_eq!(clean_name("  Ann \n  Lee "), "Ann Lee");
    }
}
