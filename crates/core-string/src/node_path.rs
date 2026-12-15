//! Godot `NodePath` (node/property path) @ `f2547cf`.
//!
//! Upstream holds a refcounted `Data` with copy-on-write mutation;
//! the port uses `Arc<NodePathData>` and `Rc::make_mut` for the one
//! mutating operation (`simplify` / `prepend_period`), which is
//! observably identical for value semantics.
//!
//! `hash()` follows the upstream shape (hash of the concatenated
//! names + subnames, complemented for relative paths) but the pair
//! combination is port-local djb2 rather than
//! `HashMapHasherDefault::hash(Pair<...>)`; no upstream test
//! asserts hash values, only equality consistency.

use std::sync::{Arc, OnceLock};

use crate::string::GString;
use crate::string_name::StringName;

/// Shared payload (upstream `NodePath::Data`); immutable except for
/// the lazy concatenation / hash caches.
#[derive(Clone)]
struct NodePathData {
    path: Vec<StringName>,
    subpath: Vec<StringName>,
    concatenated_path: OnceLock<StringName>,
    concatenated_subpath: OnceLock<StringName>,
    absolute: bool,
    hash_cache: OnceLock<u32>,
}

/// Represents a path to a node or property in a hierarchy of nodes
/// (upstream `NodePath`). Value type: clones share `Data` until a
/// mutation copies it (CoW), matching upstream.
#[derive(Clone)]
pub struct NodePath {
    data: Option<Arc<NodePathData>>,
}

fn clamp_i64(v: i64, lo: i64, hi: i64) -> i64 {
    v.max(lo).min(hi)
}

impl NodePath {
    /// The shared empty path (upstream default constructor).
    pub const EMPTY: NodePath = NodePath { data: None };

    /// Builds a path from names, optionally absolute (upstream
    /// `NodePath(const Vector<StringName> &, bool)`).
    pub fn from_names(p_path: Vec<StringName>, p_absolute: bool) -> Self {
        if p_path.is_empty() && !p_absolute {
            return NodePath::EMPTY;
        }
        NodePath {
            data: Some(Arc::new(NodePathData {
                path: p_path,
                subpath: Vec::new(),
                concatenated_path: OnceLock::new(),
                concatenated_subpath: OnceLock::new(),
                absolute: p_absolute,
                hash_cache: OnceLock::new(),
            })),
        }
    }

    /// Builds a path from names and subnames, optionally absolute
    /// (upstream two-vector constructor).
    pub fn from_parts(
        p_path: Vec<StringName>,
        p_subpath: Vec<StringName>,
        p_absolute: bool,
    ) -> Self {
        if p_path.is_empty() && p_subpath.is_empty() && !p_absolute {
            return NodePath::EMPTY;
        }
        NodePath {
            data: Some(Arc::new(NodePathData {
                path: p_path,
                subpath: p_subpath,
                concatenated_path: OnceLock::new(),
                concatenated_subpath: OnceLock::new(),
                absolute: p_absolute,
                hash_cache: OnceLock::new(),
            })),
        }
    }

    /// Parses a textual path (upstream `NodePath(const String &)`):
    /// leading `/` marks absolute, everything after the first `:`
    /// becomes subnames, `/` separates names. An empty segment
    /// before the end-of-path sentinel aborts the parse (upstream
    /// `ERR_FAIL_MSG`), yielding the empty path.
    // Not `FromStr`: that trait returns `Result`; this mirrors
    // Godot's infallible `NodePath(String)` constructor.
    #[allow(clippy::should_implement_trait)]
    pub fn from_gstring(p_path: &GString) -> Self {
        if p_path.length() == 0 {
            return NodePath::EMPTY;
        }
        let mut path = p_path.clone();
        let mut subpath: Vec<StringName> = Vec::new();

        let absolute = path.get(0) == Some(b'/' as u32);
        let subpath_pos = path.find_char(b':' as u32, 0);

        if subpath_pos != -1 {
            let mut from = subpath_pos + 1;
            let len = path.length();
            let mut i = from;
            while i <= len {
                let c = if i < len { path.get(i).unwrap_or(0) } else { 0 };
                if c == b':' as u32 || c == 0 {
                    let str = path.substr(from, i - from);
                    if str.is_empty() {
                        if c == 0 {
                            // Allow end-of-path ':' (upstream
                            // `continue` runs past the loop bound).
                            break;
                        }
                        // Upstream ERR_FAIL_MSG: abort parse, empty path.
                        return NodePath::EMPTY;
                    }
                    subpath.push(StringName::from_gstring(&str, false));
                    from = i + 1;
                }
                i += 1;
            }
            path = path.substr(0, subpath_pos);
        }

        // Count name slices (upstream counts non-slash runs).
        let mut slices: i64 = 0;
        let mut last_is_slash = true;
        let start = if absolute { 1 } else { 0 };
        let path_len = path.length();
        let mut i = start;
        while i < path_len {
            if path.get(i) == Some(b'/' as u32) {
                last_is_slash = true;
            } else {
                if last_is_slash {
                    slices += 1;
                }
                last_is_slash = false;
            }
            i += 1;
        }

        if slices == 0 && !absolute && subpath.is_empty() {
            return NodePath::EMPTY;
        }

        let mut data = NodePathData {
            path: Vec::new(),
            subpath,
            concatenated_path: OnceLock::new(),
            concatenated_subpath: OnceLock::new(),
            absolute,
            hash_cache: OnceLock::new(),
        };
        if slices == 0 {
            return NodePath {
                data: Some(Arc::new(data)),
            };
        }
        data.path.reserve(slices as usize);
        last_is_slash = true;
        let mut from = start;
        let mut i = start;
        // Loop runs to path_len inclusive; index == path_len reads
        // the upstream NUL sentinel.
        while i <= path_len {
            let c = if i < path_len {
                path.get(i).unwrap_or(0)
            } else {
                0
            };
            if c == b'/' as u32 || c == 0 {
                if !last_is_slash {
                    let name = path.substr(from, i - from);
                    data.path.push(StringName::from_gstring(&name, false));
                }
                from = i + 1;
                last_is_slash = true;
            } else {
                last_is_slash = false;
            }
            i += 1;
        }
        NodePath {
            data: Some(Arc::new(data)),
        }
    }

    /// Convenience constructor from Rust `&str`.
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(p_path: &str) -> Self {
        NodePath::from_gstring(&GString::from_str(p_path))
    }

    /// Upstream `is_absolute()`.
    pub fn is_absolute(&self) -> bool {
        self.data.as_ref().is_some_and(|d| d.absolute)
    }

    /// Upstream `is_empty()`.
    pub fn is_empty(&self) -> bool {
        self.data.is_none()
    }

    /// Upstream `get_name_count()`.
    pub fn get_name_count(&self) -> i64 {
        match &self.data {
            Some(d) => d.path.len() as i64,
            None => 0,
        }
    }

    /// Upstream `get_name(idx)`; invalid indices (including
    /// negative) yield the empty `StringName` (silent `ERR_FAIL`).
    pub fn get_name(&self, p_idx: i64) -> StringName {
        match &self.data {
            Some(d) => {
                if p_idx < 0 || p_idx as usize >= d.path.len() {
                    StringName::EMPTY
                } else {
                    d.path[p_idx as usize].clone()
                }
            }
            None => StringName::EMPTY,
        }
    }

    /// Upstream `get_subname_count()`.
    pub fn get_subname_count(&self) -> i64 {
        match &self.data {
            Some(d) => d.subpath.len() as i64,
            None => 0,
        }
    }

    /// Upstream `get_subname(idx)`; invalid indices yield the
    /// empty `StringName`.
    pub fn get_subname(&self, p_idx: i64) -> StringName {
        match &self.data {
            Some(d) => {
                if p_idx < 0 || p_idx as usize >= d.subpath.len() {
                    StringName::EMPTY
                } else {
                    d.subpath[p_idx as usize].clone()
                }
            }
            None => StringName::EMPTY,
        }
    }

    /// Upstream `get_total_name_count()`.
    pub fn get_total_name_count(&self) -> i64 {
        self.get_name_count() + self.get_subname_count()
    }

    /// Upstream `get_names()`.
    pub fn get_names(&self) -> Vec<StringName> {
        match &self.data {
            Some(d) => d.path.clone(),
            None => Vec::new(),
        }
    }

    /// Upstream `get_subnames()`.
    pub fn get_subnames(&self) -> Vec<StringName> {
        match &self.data {
            Some(d) => d.subpath.clone(),
            None => Vec::new(),
        }
    }

    /// Upstream `get_concatenated_names()`: `/`-joined names
    /// (cached); the empty path yields the empty `StringName`.
    pub fn get_concatenated_names(&self) -> StringName {
        let Some(d) = &self.data else {
            return StringName::EMPTY;
        };
        d.concatenated_path
            .get_or_init(|| {
                let mut concatenated = GString::default();
                for (i, name) in d.path.iter().enumerate() {
                    if i > 0 {
                        concatenated = concatenated + &GString::from_str("/");
                    }
                    concatenated = concatenated + name.string();
                }
                StringName::from_gstring(&concatenated, false)
            })
            .clone()
    }

    /// Upstream `get_concatenated_subnames()`: `:`-joined
    /// subnames (cached).
    pub fn get_concatenated_subnames(&self) -> StringName {
        let Some(d) = &self.data else {
            return StringName::EMPTY;
        };
        d.concatenated_subpath
            .get_or_init(|| {
                let mut concatenated = GString::default();
                for (i, name) in d.subpath.iter().enumerate() {
                    if i > 0 {
                        concatenated = concatenated + &GString::from_str(":");
                    }
                    concatenated = concatenated + name.string();
                }
                StringName::from_gstring(&concatenated, false)
            })
            .clone()
    }

    /// Upstream `slice(begin, end)`: name/subname window with
    /// clamping and negative indexing; absolute only when the
    /// window starts at the beginning.
    pub fn slice(&self, p_begin: i64, p_end: i64) -> NodePath {
        let name_count = self.get_name_count();
        let total_count = self.get_total_name_count();

        let mut begin = clamp_i64(p_begin, -total_count, total_count);
        if begin < 0 {
            begin += total_count;
        }
        let mut end = clamp_i64(p_end, -total_count, total_count);
        if end < 0 {
            end += total_count;
        }
        let sub_begin = (begin - name_count).max(0);
        let sub_end = (end - name_count).max(0);

        let names = self.get_names();
        let sub_names = self.get_subnames();
        let sliced_names: Vec<StringName> = if begin > end {
            Vec::new()
        } else {
            names[(begin as usize).min(names.len())..(end as usize).min(names.len())].to_vec()
        };
        let sliced_sub: Vec<StringName> = if sub_begin > sub_end {
            Vec::new()
        } else {
            sub_names
                [(sub_begin as usize).min(sub_names.len())..(sub_end as usize).min(sub_names.len())]
                .to_vec()
        };
        let absolute = self.is_absolute() && begin == 0;
        NodePath::from_parts(sliced_names, sliced_sub, absolute)
    }

    /// Upstream `rel_path_to(np)`: relative path from this
    /// absolute path to `p_np` (both must be absolute, else the
    /// empty path).
    pub fn rel_path_to(&self, p_np: &NodePath) -> NodePath {
        if !self.is_absolute() || !p_np.is_absolute() {
            return NodePath::EMPTY;
        }
        let src_dirs = self.get_names();
        let dst_dirs = p_np.get_names();

        // Find common parent.
        let mut common_parent: i64 = 0;
        loop {
            if src_dirs.len() as i64 == common_parent {
                break;
            }
            if dst_dirs.len() as i64 == common_parent {
                break;
            }
            if src_dirs[common_parent as usize] != dst_dirs[common_parent as usize] {
                break;
            }
            common_parent += 1;
        }
        common_parent -= 1;

        let mut relpath: Vec<StringName> = Vec::new();
        let back_str = StringName::from_str("..");
        let mut i = common_parent + 1;
        while i < src_dirs.len() as i64 {
            relpath.push(back_str.clone());
            i += 1;
        }
        let mut i = common_parent + 1;
        while i < dst_dirs.len() as i64 {
            relpath.push(dst_dirs[i as usize].clone());
            i += 1;
        }
        if relpath.is_empty() {
            relpath.push(StringName::from_str("."));
        }
        NodePath::from_parts(relpath, p_np.get_subnames(), false)
    }

    /// Upstream `get_as_property_path()`: rewrites the names into
    /// a single leading subname (`:Name/Sub:sub` form).
    pub fn get_as_property_path(&self) -> NodePath {
        let Some(d) = &self.data else {
            return NodePath::EMPTY;
        };
        if d.path.is_empty() {
            return self.clone();
        }
        let mut new_path = d.subpath.clone();
        let mut initial_subname = d.path[0].string().clone();
        for name in d.path.iter().skip(1) {
            initial_subname = initial_subname + &GString::from_str("/");
            initial_subname = initial_subname + name.string();
        }
        new_path.insert(0, StringName::from_gstring(&initial_subname, false));
        NodePath::from_parts(Vec::new(), new_path, false)
    }

    /// Upstream `hash()`: cached; relative paths complement the
    /// hash of (concatenated names, concatenated subnames).
    pub fn hash(&self) -> u32 {
        let Some(d) = &self.data else {
            return 0;
        };
        *d.hash_cache.get_or_init(|| {
            let path = self.get_concatenated_names();
            let subpath = self.get_concatenated_subnames();
            // Port-local pair combination (see module docs).
            let mut h = path.hash();
            h = h.wrapping_mul(33) ^ subpath.hash();
            if d.absolute {
                h
            } else {
                !h
            }
        })
    }

    /// Upstream `simplify()`: drops `.` segments and collapses
    /// `X/..` pairs in place (CoW).
    pub fn simplify(&mut self) {
        let Some(d) = &self.data else {
            return;
        };
        if Arc::strong_count(d) > 1 {
            // Copy-on-write (upstream `_copy_on_write`).
            let fresh = (**d).clone();
            self.data = Some(Arc::new(fresh));
        }
        let Some(d) = &self.data else {
            return;
        };
        // Safe interior mutation through `Arc` only when uniquely
        // owned; `Rc::get_mut` cannot be used with the caches held
        // by shared refs, so rebuild the path vector instead.
        let mut path = d.path.clone();
        let mut i: i64 = 0;
        while (i as usize) < path.len() {
            if path.len() == 1 {
                break;
            }
            if path[i as usize].string() == &GString::from_str(".") {
                path.remove(i as usize);
                i -= 1;
            } else if i > 0
                && path[i as usize].string() == &GString::from_str("..")
                && path[(i - 1) as usize].string() != &GString::from_str(".")
                && path[(i - 1) as usize].string() != &GString::from_str("..")
            {
                // Remove both.
                path.remove((i - 1) as usize);
                path.remove((i - 1) as usize);
                i -= 2;
                if path.is_empty() {
                    path.push(StringName::from_str("."));
                    break;
                }
            }
            i += 1;
        }
        let absolute = d.absolute;
        self.data = Some(Arc::new(NodePathData {
            path,
            subpath: self.get_subnames(),
            concatenated_path: OnceLock::new(),
            concatenated_subpath: OnceLock::new(),
            absolute,
            hash_cache: OnceLock::new(),
        }));
    }

    /// Upstream `simplified()`: non-mutating variant.
    pub fn simplified(&self) -> NodePath {
        let mut np = self.clone();
        np.simplify();
        np
    }

    /// Upstream `prepend_period()`: ensures the path starts with
    /// a `.` segment (CoW).
    pub fn prepend_period(&mut self) {
        let Some(d) = &self.data else {
            return;
        };
        if d.path.is_empty() || d.path[0].string() == &GString::from_str(".") {
            return;
        }
        if Arc::strong_count(d) > 1 {
            let fresh = (**d).clone();
            self.data = Some(Arc::new(fresh));
        }
        let Some(d) = &self.data else {
            return;
        };
        let mut path = d.path.clone();
        path.insert(0, StringName::from_str("."));
        let absolute = d.absolute;
        let subpath = d.subpath.clone();
        self.data = Some(Arc::new(NodePathData {
            path,
            subpath,
            concatenated_path: OnceLock::new(),
            concatenated_subpath: OnceLock::new(),
            absolute,
            hash_cache: OnceLock::new(),
        }));
    }

    /// Upstream `operator String()`: textual rendering
    /// (`/`-prefix for absolute, `:sub` suffix).
    pub fn to_gstring(&self) -> GString {
        let Some(d) = &self.data else {
            return GString::default();
        };
        let mut ret = GString::default();
        if d.absolute {
            ret = ret + &GString::from_str("/");
        }
        ret = ret + self.get_concatenated_names().string();
        let subpath = self.get_concatenated_subnames();
        if !subpath.is_empty() {
            ret = ret + &GString::from_str(":");
            ret = ret + subpath.string();
        }
        ret
    }
}

impl PartialEq for NodePath {
    fn eq(&self, other: &Self) -> bool {
        match (&self.data, &other.data) {
            (None, None) => true,
            (Some(l), Some(r)) => {
                if Arc::ptr_eq(l, r) {
                    return true;
                }
                if l.absolute != r.absolute {
                    return false;
                }
                if l.path.len() != r.path.len() || l.subpath.len() != r.subpath.len() {
                    return false;
                }
                // Fast reject on cached hashes (upstream behavior).
                if let (Some(lh), Some(rh)) = (l.hash_cache.get(), r.hash_cache.get()) {
                    if lh != rh {
                        return false;
                    }
                }
                l.path == r.path && l.subpath == r.subpath
            }
            _ => false,
        }
    }
}

impl Eq for NodePath {}

impl std::fmt::Debug for NodePath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self}")
    }
}

impl std::fmt::Display for NodePath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_gstring())
    }
}
