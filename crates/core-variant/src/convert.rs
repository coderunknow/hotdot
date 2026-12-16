//! Type conversions — `Variant::can_convert` /
//! `Variant::can_convert_strict` tables and the conversion
//! operators (`variant.cpp` @ `f2547cf`).
//!
//! `can_convert` is the implicit-conversion matrix GDScript uses
//! (identity, anything→`Nil`, `Nil`→`Object`, then a per-target
//! whitelist — `String` is the lone blacklist, everything except
//! `Object`). `can_convert_strict` is the same table minus the
//! string-parsing conveniences: `Bool`/`Int`/`Float` no longer
//! accept `String`, and `String` becomes a whitelist of
//! `{NodePath, StringName}`.
//!
//! [`Variant::convert`] performs the cast for a `can_convert`
//! pair, following the upstream conversion operators
//! (`operator int64_t`, `operator Vector2`, `_convert_array_*`,
//! …): numeric parsing via `String::to_int`/`to_float`, vector
//! int↔float truncation, `Color::hex` for `Int`→`Color`, and
//! elementwise `Array`↔packed conversions. Unconvertible pairs
//! return `None` (upstream returns a default value after an
//! `ERR_FAIL` print — the port's silent-error convention turns
//! that into `None`).
//!
//! `String` targets and `PackedStringArray`←`Array` go through
//! [`stringify`](Variant::stringify) (the `stringify` slice).
//! Documented deferrals (conversion matrix stays truthful, the
//! value path returns `None`): **`Rid`←`Object`** needs
//! `Object::get_rid`, and **`Color`←`String`** needs
//! `Color::from_string` (hex/name parse).

use core_math::{
    Basis, Color, Projection, Quaternion, Rect2, Rect2i, Transform2D, Transform3D, Vector2,
    Vector2i, Vector3, Vector3i, Vector4, Vector4i,
};
use core_string::{GString, NodePath, StringName};

use crate::array::Array;
use crate::variant::{
    PackedByteArray, PackedColorArray, PackedFloat32Array, PackedFloat64Array, PackedInt32Array,
    PackedInt64Array, PackedStringArray, PackedVector2Array, PackedVector3Array,
    PackedVector4Array, Type, Variant,
};

impl Variant {
    /// Upstream `Variant::can_convert(from, to)` — the implicit
    /// conversion matrix (see the module docs for the rule
    /// structure).
    #[must_use]
    pub fn can_convert(from: Type, to: Type) -> bool {
        if from == to {
            return true;
        }
        if to == Type::Nil {
            // Anything converts to nil.
            return true;
        }
        if from == Type::Nil {
            return to == Type::Object;
        }
        // Per-target whitelists; upstream's `NIL` list entries are
        // sentinels (the `from == Nil` case is handled above), so
        // they are omitted here. `String` upstream uses a
        // blacklist (`OBJECT`, `NIL`) — equivalent here to
        // "everything except Object".
        if to == Type::String {
            return from != Type::Object;
        }
        let valid: &[Type] = match to {
            Type::Bool => &[Type::Int, Type::Float, Type::String],
            Type::Int => &[Type::Bool, Type::Float, Type::String],
            Type::Float => &[Type::Bool, Type::Int, Type::String],
            Type::Vector2 => &[Type::Vector2i],
            Type::Vector2i => &[Type::Vector2],
            Type::Rect2 => &[Type::Rect2i],
            Type::Rect2i => &[Type::Rect2],
            Type::Transform2D => &[Type::Transform3D],
            Type::Vector3 => &[Type::Vector3i],
            Type::Vector3i => &[Type::Vector3],
            Type::Vector4 => &[Type::Vector4i],
            Type::Vector4i => &[Type::Vector4],
            Type::Quaternion => &[Type::Basis],
            Type::Basis => &[Type::Quaternion],
            Type::Transform3D => &[
                Type::Transform2D,
                Type::Quaternion,
                Type::Basis,
                Type::Projection,
            ],
            Type::Projection => &[Type::Transform3D],
            Type::Color => &[Type::String, Type::Int],
            Type::Rid => &[Type::Object],
            Type::Object => &[],
            Type::StringName => &[Type::String],
            Type::NodePath => &[Type::String],
            Type::Array => &[
                Type::PackedByteArray,
                Type::PackedInt32Array,
                Type::PackedInt64Array,
                Type::PackedFloat32Array,
                Type::PackedFloat64Array,
                Type::PackedStringArray,
                Type::PackedColorArray,
                Type::PackedVector2Array,
                Type::PackedVector3Array,
                Type::PackedVector4Array,
            ],
            Type::PackedByteArray
            | Type::PackedInt32Array
            | Type::PackedInt64Array
            | Type::PackedFloat32Array
            | Type::PackedFloat64Array
            | Type::PackedStringArray
            | Type::PackedColorArray
            | Type::PackedVector2Array
            | Type::PackedVector3Array
            | Type::PackedVector4Array => &[Type::Array],
            // Plane, Dictionary, Callable, Signal and the rest have
            // no conversion entries (identity/`Nil` handled above).
            _ => &[],
        };
        valid.contains(&from)
    }

    /// Upstream `Variant::can_convert_strict(from, to)`: like
    /// [`can_convert`](Self::can_convert) but without the
    /// string-parsing conveniences (`Bool`/`Int`/`Float` refuse
    /// `String`; `String` accepts only `NodePath`/`StringName`).
    #[must_use]
    pub fn can_convert_strict(from: Type, to: Type) -> bool {
        if from == to {
            return true;
        }
        if to == Type::Nil {
            return true;
        }
        if from == Type::Nil {
            return to == Type::Object;
        }
        if to == Type::String {
            return matches!(from, Type::NodePath | Type::StringName);
        }
        let valid: &[Type] = match to {
            Type::Bool => &[Type::Int, Type::Float],
            Type::Int => &[Type::Bool, Type::Float],
            Type::Float => &[Type::Bool, Type::Int],
            Type::Vector2 => &[Type::Vector2i],
            Type::Vector2i => &[Type::Vector2],
            Type::Rect2 => &[Type::Rect2i],
            Type::Rect2i => &[Type::Rect2],
            Type::Transform2D => &[Type::Transform3D],
            Type::Vector3 => &[Type::Vector3i],
            Type::Vector3i => &[Type::Vector3],
            Type::Vector4 => &[Type::Vector4i],
            Type::Vector4i => &[Type::Vector4],
            Type::Quaternion => &[Type::Basis],
            Type::Basis => &[Type::Quaternion],
            Type::Transform3D => &[
                Type::Transform2D,
                Type::Quaternion,
                Type::Basis,
                Type::Projection,
            ],
            Type::Projection => &[Type::Transform3D],
            Type::Color => &[Type::String, Type::Int],
            Type::Rid => &[Type::Object],
            Type::Object => &[],
            Type::StringName => &[Type::String],
            Type::NodePath => &[Type::String],
            Type::Array => &[
                Type::PackedByteArray,
                Type::PackedInt32Array,
                Type::PackedInt64Array,
                Type::PackedFloat32Array,
                Type::PackedFloat64Array,
                Type::PackedStringArray,
                Type::PackedColorArray,
                Type::PackedVector2Array,
                Type::PackedVector3Array,
                Type::PackedVector4Array,
            ],
            Type::PackedByteArray
            | Type::PackedInt32Array
            | Type::PackedInt64Array
            | Type::PackedFloat32Array
            | Type::PackedFloat64Array
            | Type::PackedStringArray
            | Type::PackedColorArray
            | Type::PackedVector2Array
            | Type::PackedVector3Array
            | Type::PackedVector4Array => &[Type::Array],
            _ => &[],
        };
        valid.contains(&from)
    }

    /// Converts this value to `to` following the upstream
    /// conversion operators, gated by
    /// [`can_convert`](Self::can_convert). Returns `None` for
    /// unconvertible pairs and for the documented deferrals
    /// (module docs): `String` targets, `PackedStringArray` from
    /// `Array`, `Rid` from `Object`, `Color` from `String`.
    #[must_use]
    pub fn convert(&self, to: Type) -> Option<Variant> {
        let from = self.get_type();
        if from == to {
            return Some(self.clone());
        }
        match (from, to) {
            // Deferrals (see module docs): these pairs pass
            // `can_convert` but need slices that have not landed.
            (Type::Object, Type::Rid) => return None,
            (Type::String, Type::Color) => return None,
            _ => {}
        }
        if !Self::can_convert(from, to) {
            return None;
        }
        Some(match to {
            Type::Nil => Variant::Nil,
            // `operator String()` = `stringify(0)` (stringify
            // slice); identity was handled above.
            Type::String => {
                let text = self.stringify();
                Variant::String(GString::from(text.as_str()))
            }
            Type::Object => match self {
                // The only non-identity path is `Nil` → null object
                // id (upstream `operator Object *` → nullptr).
                Variant::Object(_) => self.clone(),
                _ => Variant::Object(0),
            },
            // `operator bool` = `booleanize` = `!is_zero()`.
            Type::Bool => Variant::Bool(!self.is_zero()),
            Type::Int => Variant::Int(self.to_int()),
            Type::Float => Variant::Float(self.to_float()),
            // Under the `can_convert` gate the only non-identity
            // sources are the ones upstream registers; anything else
            // (e.g. `Nil`, which the table routes to `Object`
            // only) is unreachable and returns `None`.
            Type::StringName => match self {
                Variant::StringName(_) => self.clone(),
                Variant::String(s) => Variant::StringName(StringName::from_gstring(s, false)),
                _ => return None,
            },
            Type::NodePath => match self {
                Variant::NodePath(_) => self.clone(),
                Variant::String(s) => Variant::NodePath(NodePath::from_str(&s.to_string())),
                _ => return None,
            },
            Type::Color => match self {
                Variant::Color(_) => self.clone(),
                // `Color::hex(operator int())`.
                Variant::Int(i) => Variant::Color(Color::hex(*i as u32)),
                _ => return None,
            },
            Type::Vector2 => Variant::Vector2(self.to_vector2()),
            Type::Vector2i => Variant::Vector2i(self.to_vector2i()),
            Type::Vector3 => Variant::Vector3(self.to_vector3()),
            Type::Vector3i => Variant::Vector3i(self.to_vector3i()),
            Type::Vector4 => Variant::Vector4(self.to_vector4()),
            Type::Vector4i => Variant::Vector4i(self.to_vector4i()),
            Type::Rect2 => Variant::Rect2(self.to_rect2()),
            Type::Rect2i => Variant::Rect2i(self.to_rect2i()),
            Type::Transform2D => Variant::Transform2D(self.to_transform2d()),
            Type::Transform3D => Variant::Transform3D(self.to_transform3d()),
            Type::Projection => Variant::Projection(self.to_projection()),
            Type::Basis => Variant::Basis(self.to_basis()),
            Type::Quaternion => Variant::Quaternion(self.to_quaternion()),
            Type::Array => Variant::Array(self.to_array()),
            Type::PackedByteArray => Variant::PackedByteArray(PackedByteArray(
                self.to_array()
                    .iter_owned()
                    .into_iter()
                    .map(|v| v.to_int() as u8)
                    .collect(),
            )),
            Type::PackedInt32Array => Variant::PackedInt32Array(PackedInt32Array(
                self.to_array()
                    .iter_owned()
                    .into_iter()
                    .map(|v| v.to_int() as i32)
                    .collect(),
            )),
            Type::PackedInt64Array => Variant::PackedInt64Array(PackedInt64Array(
                self.to_array()
                    .iter_owned()
                    .into_iter()
                    .map(|v| v.to_int())
                    .collect(),
            )),
            Type::PackedFloat32Array => Variant::PackedFloat32Array(PackedFloat32Array(
                self.to_array()
                    .iter_owned()
                    .into_iter()
                    .map(|v| v.to_float() as f32)
                    .collect(),
            )),
            Type::PackedFloat64Array => Variant::PackedFloat64Array(PackedFloat64Array(
                self.to_array()
                    .iter_owned()
                    .into_iter()
                    .map(|v| v.to_float())
                    .collect(),
            )),
            Type::PackedColorArray => {
                // Per-element `operator Color`; `String` elements
                // need the deferred Color parse.
                let mut out = Vec::new();
                for v in self.to_array().iter_owned() {
                    match v.convert(Type::Color) {
                        Some(Variant::Color(c)) => out.push(c),
                        _ => return None,
                    }
                }
                Variant::PackedColorArray(PackedColorArray(out))
            }
            Type::PackedVector2Array => Variant::PackedVector2Array(PackedVector2Array(
                self.to_array()
                    .iter_owned()
                    .into_iter()
                    .map(|v| v.to_vector2())
                    .collect(),
            )),
            Type::PackedVector3Array => Variant::PackedVector3Array(PackedVector3Array(
                self.to_array()
                    .iter_owned()
                    .into_iter()
                    .map(|v| v.to_vector3())
                    .collect(),
            )),
            // Upstream `operator PackedStringArray` maps each
            // element through `operator String` (stringify).
            Type::PackedStringArray => Variant::PackedStringArray(PackedStringArray(
                self.to_array()
                    .iter_owned()
                    .into_iter()
                    .map(|v| {
                        let text = v.stringify();
                        GString::from(text.as_str())
                    })
                    .collect(),
            )),
            Type::PackedVector4Array => Variant::PackedVector4Array(PackedVector4Array(
                self.to_array()
                    .iter_owned()
                    .into_iter()
                    .map(|v| v.to_vector4())
                    .collect(),
            )),
            // Unreachable under `can_convert` (identity and the
            // deferrals above cover the rest).
            _ => return None,
        })
    }

    /// Upstream `_to_int<int64_t>`: `Nil`→0, `Bool`→1/0, `Int`
    /// identity, `Float` truncates toward zero (Rust `as` —
    /// saturating where C++ is UB, same documented deviation as
    /// `pow`), `String`→`String::to_int()`, everything else →0.
    fn to_int(&self) -> i64 {
        match self {
            Variant::Nil => 0,
            Variant::Bool(b) => i64::from(*b),
            Variant::Int(i) => *i,
            Variant::Float(f) => *f as i64,
            Variant::String(s) => s.to_int(),
            _ => 0,
        }
    }

    /// Upstream `_to_float<double>` (same domains as
    /// [`to_int`](Self::to_int), `String`→`String::to_float()`).
    fn to_float(&self) -> f64 {
        match self {
            Variant::Nil => 0.0,
            Variant::Bool(b) => f64::from(u8::from(*b)),
            Variant::Int(i) => *i as f64,
            Variant::Float(f) => *f,
            Variant::String(s) => s.to_float(),
            _ => 0.0,
        }
    }

    /// Upstream `operator Vector2` (int↔float families and
    /// higher-dimension truncation to `xy`).
    fn to_vector2(&self) -> Vector2 {
        match self {
            Variant::Vector2(v) => *v,
            Variant::Vector2i(v) => Vector2::new(v.x as f32, v.y as f32),
            Variant::Vector3(v) => Vector2::new(v.x, v.y),
            Variant::Vector3i(v) => Vector2::new(v.x as f32, v.y as f32),
            Variant::Vector4(v) => Vector2::new(v.x, v.y),
            Variant::Vector4i(v) => Vector2::new(v.x as f32, v.y as f32),
            _ => Vector2::ZERO,
        }
    }

    /// Upstream `operator Vector2i`.
    fn to_vector2i(&self) -> Vector2i {
        match self {
            Variant::Vector2i(v) => *v,
            Variant::Vector2(v) => Vector2i::new(v.x as i32, v.y as i32),
            Variant::Vector3(v) => Vector2i::new(v.x as i32, v.y as i32),
            Variant::Vector3i(v) => Vector2i::new(v.x, v.y),
            Variant::Vector4(v) => Vector2i::new(v.x as i32, v.y as i32),
            Variant::Vector4i(v) => Vector2i::new(v.x, v.y),
            _ => Vector2i::ZERO,
        }
    }

    /// Upstream `operator Vector3` (pads missing components with
    /// 0).
    fn to_vector3(&self) -> Vector3 {
        match self {
            Variant::Vector3(v) => *v,
            Variant::Vector3i(v) => Vector3::new(v.x as f32, v.y as f32, v.z as f32),
            Variant::Vector2(v) => Vector3::new(v.x, v.y, 0.0),
            Variant::Vector2i(v) => Vector3::new(v.x as f32, v.y as f32, 0.0),
            Variant::Vector4(v) => Vector3::new(v.x, v.y, v.z),
            Variant::Vector4i(v) => Vector3::new(v.x as f32, v.y as f32, v.z as f32),
            _ => Vector3::ZERO,
        }
    }

    /// Upstream `operator Vector3i`.
    fn to_vector3i(&self) -> Vector3i {
        match self {
            Variant::Vector3i(v) => *v,
            Variant::Vector3(v) => Vector3i::new(v.x as i32, v.y as i32, v.z as i32),
            Variant::Vector2(v) => Vector3i::new(v.x as i32, v.y as i32, 0),
            Variant::Vector2i(v) => Vector3i::new(v.x, v.y, 0),
            Variant::Vector4(v) => Vector3i::new(v.x as i32, v.y as i32, v.z as i32),
            Variant::Vector4i(v) => Vector3i::new(v.x, v.y, v.z),
            _ => Vector3i::ZERO,
        }
    }

    /// Upstream `operator Vector4`.
    fn to_vector4(&self) -> Vector4 {
        match self {
            Variant::Vector4(v) => *v,
            Variant::Vector4i(v) => Vector4::new(v.x as f32, v.y as f32, v.z as f32, v.w as f32),
            Variant::Vector3(v) => Vector4::new(v.x, v.y, v.z, 0.0),
            Variant::Vector3i(v) => Vector4::new(v.x as f32, v.y as f32, v.z as f32, 0.0),
            Variant::Vector2(v) => Vector4::new(v.x, v.y, 0.0, 0.0),
            Variant::Vector2i(v) => Vector4::new(v.x as f32, v.y as f32, 0.0, 0.0),
            _ => Vector4::ZERO,
        }
    }

    /// Upstream `operator Vector4i`.
    fn to_vector4i(&self) -> Vector4i {
        match self {
            Variant::Vector4i(v) => *v,
            Variant::Vector4(v) => Vector4i::new(v.x as i32, v.y as i32, v.z as i32, v.w as i32),
            Variant::Vector3(v) => Vector4i::new(v.x as i32, v.y as i32, v.z as i32, 0),
            Variant::Vector3i(v) => Vector4i::new(v.x, v.y, v.z, 0),
            Variant::Vector2(v) => Vector4i::new(v.x as i32, v.y as i32, 0, 0),
            Variant::Vector2i(v) => Vector4i::new(v.x, v.y, 0, 0),
            _ => Vector4i::ZERO,
        }
    }

    /// Upstream `operator Rect2`.
    fn to_rect2(&self) -> Rect2 {
        match self {
            Variant::Rect2(r) => *r,
            Variant::Rect2i(r) => Rect2::from(*r),
            _ => Rect2::new(Vector2::ZERO, Vector2::ZERO),
        }
    }

    /// Upstream `operator Rect2i`.
    fn to_rect2i(&self) -> Rect2i {
        match self {
            Variant::Rect2i(r) => *r,
            Variant::Rect2(r) => Rect2i::from(*r),
            _ => Rect2i::new(Vector2i::ZERO, Vector2i::ZERO),
        }
    }

    /// Upstream `operator Transform2D` (from `Transform3D`: the
    /// first two basis columns become the 2D axes, origin drops
    /// `z`).
    fn to_transform2d(&self) -> Transform2D {
        match self {
            Variant::Transform2D(t) => *t,
            Variant::Transform3D(t) => Transform2D {
                columns: [
                    Vector2::new(t.basis.rows[0].x, t.basis.rows[1].x),
                    Vector2::new(t.basis.rows[0].y, t.basis.rows[1].y),
                    Vector2::new(t.origin.x, t.origin.y),
                ],
            },
            _ => Transform2D::default(),
        }
    }

    /// Upstream `operator Transform3D` (from `Basis`/`Quaternion`
    /// with zero origin, from `Transform2D` with an embedded-`z`
    /// basis, from `Projection` via the `Transform3D` conversion).
    fn to_transform3d(&self) -> Transform3D {
        match self {
            Variant::Transform3D(t) => *t,
            Variant::Basis(b) => Transform3D {
                basis: *b,
                origin: Vector3::ZERO,
            },
            Variant::Quaternion(q) => Transform3D {
                basis: Basis::from_quaternion(*q),
                origin: Vector3::ZERO,
            },
            Variant::Projection(p) => Transform3D::from(*p),
            Variant::Transform2D(t) => {
                let c = t.columns;
                Transform3D {
                    basis: Basis {
                        rows: [
                            Vector3::new(c[0].x, c[1].x, 0.0),
                            Vector3::new(c[0].y, c[1].y, 0.0),
                            Vector3::new(0.0, 0.0, 1.0),
                        ],
                    },
                    origin: Vector3::new(c[2].x, c[2].y, 0.0),
                }
            }
            _ => Transform3D::default(),
        }
    }

    /// Upstream `operator Projection` (`Transform3D` via the
    /// `Projection(Transform3D)` constructor).
    fn to_projection(&self) -> Projection {
        match self {
            Variant::Projection(p) => *p,
            Variant::Transform3D(t) => Projection::from(*t),
            _ => Projection::default(),
        }
    }

    /// Upstream `operator Basis` (quaternion rotation; the
    /// `Transform3D` path exists upstream but is unexposed in
    /// `can_convert`, so it is unreachable through [`convert`]).
    fn to_basis(&self) -> Basis {
        match self {
            Variant::Basis(b) => *b,
            Variant::Quaternion(q) => Basis::from_quaternion(*q),
            _ => Basis::default(),
        }
    }

    /// Upstream `operator Quaternion`.
    fn to_quaternion(&self) -> Quaternion {
        match self {
            Variant::Quaternion(q) => *q,
            Variant::Basis(b) => Quaternion::from(*b),
            _ => Quaternion::default(),
        }
    }

    /// Upstream `operator Array` from any packed array
    /// (`_convert_array_from_variant`): each raw element is
    /// wrapped in a `Variant` with its natural type.
    fn to_array(&self) -> Array {
        match self {
            Variant::Array(a) => a.clone(),
            Variant::PackedByteArray(PackedByteArray(v)) => {
                v.iter().map(|&x| Variant::Int(i64::from(x))).collect()
            }
            Variant::PackedInt32Array(PackedInt32Array(v)) => {
                v.iter().map(|&x| Variant::Int(i64::from(x))).collect()
            }
            Variant::PackedInt64Array(PackedInt64Array(v)) => {
                v.iter().map(|&x| Variant::Int(x)).collect()
            }
            Variant::PackedFloat32Array(PackedFloat32Array(v)) => {
                v.iter().map(|&x| Variant::Float(f64::from(x))).collect()
            }
            Variant::PackedFloat64Array(PackedFloat64Array(v)) => {
                v.iter().map(|&x| Variant::Float(x)).collect()
            }
            Variant::PackedStringArray(PackedStringArray(v)) => {
                v.iter().map(|s| Variant::String(s.clone())).collect()
            }
            Variant::PackedColorArray(PackedColorArray(v)) => {
                v.iter().map(|c| Variant::Color(*c)).collect()
            }
            Variant::PackedVector2Array(PackedVector2Array(v)) => {
                v.iter().map(|x| Variant::Vector2(*x)).collect()
            }
            Variant::PackedVector3Array(PackedVector3Array(v)) => {
                v.iter().map(|x| Variant::Vector3(*x)).collect()
            }
            Variant::PackedVector4Array(PackedVector4Array(v)) => {
                v.iter().map(|x| Variant::Vector4(*x)).collect()
            }
            _ => Array::new(),
        }
    }
}

/// Internal helper: consumes an [`Array`] by iterating its
/// elements without re-borrowing the source (used by the packed
/// targets above).
trait ArrayIntoIter {
    /// Owned element iterator.
    fn iter_owned(self) -> Vec<Variant>;
}

impl ArrayIntoIter for Array {
    fn iter_owned(self) -> Vec<Variant> {
        (0..self.size())
            .map(|i| self.get(i).unwrap_or(Variant::Nil))
            .collect()
    }
}
