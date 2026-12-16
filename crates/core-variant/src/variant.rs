//! The tagged value union (`core/variant/variant.h` @ `f2547cf`).
//!
//! The [`Type`] discriminants follow the upstream enum order exactly
//! (0..=38, `VariantMax` = 39), so ids stay wire-compatible with
//! `.res`/`.tscn` encodings. Payloads reuse the ported value types
//! from `core-math`/`core-string`/`core-templates`.

use core_math::{
    is_same, Basis, Color, Plane, Projection, Quaternion, Rect2, Rect2i, Transform2D, Transform3D,
    Vector2, Vector2i, Vector3, Vector3i, Vector4, Vector4i, AABB,
};
use core_string::{GString, NodePath, StringName};
use core_templates::RID;

use crate::array::Array;
use crate::dictionary::Dictionary;

/// Upstream `Variant::VARIANT_MAX` — one past the last valid type id
/// (also the "unknown type" sentinel returned by
/// [`Type::from_type_name`]).
pub const VARIANT_MAX: usize = 39;

/// Upstream `Variant::Type` — order is load-bearing (discriminants
/// mirror the C++ enum for encoding compatibility).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(missing_docs)]
pub enum Type {
    Nil,
    // Atomic types.
    Bool,
    Int,
    Float,
    String,
    // Math types.
    Vector2,
    Vector2i,
    Rect2,
    Rect2i,
    Vector3,
    Vector3i,
    Transform2D,
    Vector4,
    Vector4i,
    Plane,
    Quaternion,
    Aabb,
    Basis,
    Transform3D,
    Projection,
    // Misc types.
    Color,
    StringName,
    NodePath,
    Rid,
    Object,
    Callable,
    Signal,
    Dictionary,
    Array,
    // Packed arrays.
    PackedByteArray,
    PackedInt32Array,
    PackedInt64Array,
    PackedFloat32Array,
    PackedFloat64Array,
    PackedStringArray,
    PackedVector2Array,
    PackedVector3Array,
    PackedColorArray,
    PackedVector4Array,
    /// Upstream `VARIANT_MAX` sentinel (39).
    VariantMax,
}

impl Type {
    /// Upstream `Variant::get_type_name` — the exact display names
    /// (`"Nil"`, `"bool"`, `"Vector2i"`, …).
    #[must_use]
    pub fn type_name(self) -> &'static str {
        match self {
            Type::Nil => "Nil",
            Type::Bool => "bool",
            Type::Int => "int",
            Type::Float => "float",
            Type::String => "String",
            Type::Vector2 => "Vector2",
            Type::Vector2i => "Vector2i",
            Type::Rect2 => "Rect2",
            Type::Rect2i => "Rect2i",
            Type::Vector3 => "Vector3",
            Type::Vector3i => "Vector3i",
            Type::Transform2D => "Transform2D",
            Type::Vector4 => "Vector4",
            Type::Vector4i => "Vector4i",
            Type::Plane => "Plane",
            Type::Quaternion => "Quaternion",
            Type::Aabb => "AABB",
            Type::Basis => "Basis",
            Type::Transform3D => "Transform3D",
            Type::Projection => "Projection",
            Type::Color => "Color",
            Type::StringName => "StringName",
            Type::NodePath => "NodePath",
            Type::Rid => "RID",
            Type::Object => "Object",
            Type::Callable => "Callable",
            Type::Signal => "Signal",
            Type::Dictionary => "Dictionary",
            Type::Array => "Array",
            Type::PackedByteArray => "PackedByteArray",
            Type::PackedInt32Array => "PackedInt32Array",
            Type::PackedInt64Array => "PackedInt64Array",
            Type::PackedFloat32Array => "PackedFloat32Array",
            Type::PackedFloat64Array => "PackedFloat64Array",
            Type::PackedStringArray => "PackedStringArray",
            Type::PackedVector2Array => "PackedVector2Array",
            Type::PackedVector3Array => "PackedVector3Array",
            Type::PackedColorArray => "PackedColorArray",
            Type::PackedVector4Array => "PackedVector4Array",
            Type::VariantMax => "VariantMax",
        }
    }

    /// Upstream `Variant::get_type_by_name` — unknown names return
    /// [`Type::VariantMax`] (upstream returns `VARIANT_MAX`).
    #[must_use]
    pub fn from_type_name(name: &str) -> Type {
        match name {
            "Nil" => Type::Nil,
            "bool" => Type::Bool,
            "int" => Type::Int,
            "float" => Type::Float,
            "String" => Type::String,
            "Vector2" => Type::Vector2,
            "Vector2i" => Type::Vector2i,
            "Rect2" => Type::Rect2,
            "Rect2i" => Type::Rect2i,
            "Vector3" => Type::Vector3,
            "Vector3i" => Type::Vector3i,
            "Transform2D" => Type::Transform2D,
            "Vector4" => Type::Vector4,
            "Vector4i" => Type::Vector4i,
            "Plane" => Type::Plane,
            "Quaternion" => Type::Quaternion,
            "AABB" => Type::Aabb,
            "Basis" => Type::Basis,
            "Transform3D" => Type::Transform3D,
            "Projection" => Type::Projection,
            "Color" => Type::Color,
            "StringName" => Type::StringName,
            "NodePath" => Type::NodePath,
            "RID" => Type::Rid,
            "Object" => Type::Object,
            "Callable" => Type::Callable,
            "Signal" => Type::Signal,
            "Dictionary" => Type::Dictionary,
            "Array" => Type::Array,
            "PackedByteArray" => Type::PackedByteArray,
            "PackedInt32Array" => Type::PackedInt32Array,
            "PackedInt64Array" => Type::PackedInt64Array,
            "PackedFloat32Array" => Type::PackedFloat32Array,
            "PackedFloat64Array" => Type::PackedFloat64Array,
            "PackedStringArray" => Type::PackedStringArray,
            "PackedVector2Array" => Type::PackedVector2Array,
            "PackedVector3Array" => Type::PackedVector3Array,
            "PackedColorArray" => Type::PackedColorArray,
            "PackedVector4Array" => Type::PackedVector4Array,
            _ => Type::VariantMax,
        }
    }
}

/// Packed byte array (`Vector<uint8_t>` payload).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackedByteArray(pub Vec<u8>);
/// Packed int32 array.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackedInt32Array(pub Vec<i32>);
/// Packed int64 array.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackedInt64Array(pub Vec<i64>);
/// Packed float32 array.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PackedFloat32Array(pub Vec<f32>);
/// Packed float64 array.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PackedFloat64Array(pub Vec<f64>);
/// Packed string array.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PackedStringArray(pub Vec<GString>);
/// Packed Vector2 array.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PackedVector2Array(pub Vec<Vector2>);
/// Packed Vector3 array.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PackedVector3Array(pub Vec<Vector3>);
/// Packed Color array.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PackedColorArray(pub Vec<Color>);
/// Packed Vector4 array.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PackedVector4Array(pub Vec<Vector4>);

/// Callable payload — **id-only stub**: no Object/Callable
/// infrastructure exists yet (roadmap Phase 2 tail / Callable
/// phase). Never treat callability as implemented.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct CallableStub {
    /// Opaque identity (upstream object + method id pair collapses
    /// to a single counter until the Callable phase).
    pub id: u64,
}

/// Signal payload — **id-only stub** until the Signal phase.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct SignalStub {
    /// Opaque identity (upstream object + name pair collapses to a
    /// single counter until the Signal phase).
    pub id: u64,
}

/// The Variant value union (upstream `Variant`). All upstream type
/// ids are representable; `Object`/`Callable`/`Signal` carry stub
/// payloads until their infrastructure lands (documented in the
/// crate docs — never assume behavior beyond storage/equality).
#[derive(Debug, Clone)]
pub enum Variant {
    /// Upstream `NIL`.
    Nil,
    /// Upstream `BOOL`.
    Bool(bool),
    /// Upstream `INT` (int64).
    Int(i64),
    /// Upstream `FLOAT` (double).
    Float(f64),
    /// Upstream `STRING`.
    String(GString),
    /// Upstream `VECTOR2`.
    Vector2(Vector2),
    /// Upstream `VECTOR2I`.
    Vector2i(Vector2i),
    /// Upstream `RECT2`.
    Rect2(Rect2),
    /// Upstream `RECT2I`.
    Rect2i(Rect2i),
    /// Upstream `VECTOR3`.
    Vector3(Vector3),
    /// Upstream `VECTOR3I`.
    Vector3i(Vector3i),
    /// Upstream `TRANSFORM2D`.
    Transform2D(Transform2D),
    /// Upstream `VECTOR4`.
    Vector4(Vector4),
    /// Upstream `VECTOR4I`.
    Vector4i(Vector4i),
    /// Upstream `PLANE`.
    Plane(Plane),
    /// Upstream `QUATERNION`.
    Quaternion(Quaternion),
    /// Upstream `AABB`.
    Aabb(AABB),
    /// Upstream `BASIS`.
    Basis(Basis),
    /// Upstream `TRANSFORM3D`.
    Transform3D(Transform3D),
    /// Upstream `PROJECTION`.
    Projection(Projection),
    /// Upstream `COLOR`.
    Color(Color),
    /// Upstream `STRING_NAME`.
    StringName(StringName),
    /// Upstream `NODE_PATH`.
    NodePath(NodePath),
    /// Upstream `RID`.
    Rid(RID),
    /// Upstream `OBJECT` — id-only until the Object phase (no
    /// refcounting, no method dispatch).
    Object(u64),
    /// Upstream `CALLABLE` — stub payload, see [`CallableStub`].
    Callable(CallableStub),
    /// Upstream `SIGNAL` — stub payload, see [`SignalStub`].
    Signal(SignalStub),
    /// Upstream `DICTIONARY` (reference semantics via `Rc`).
    Dictionary(Dictionary),
    /// Upstream `ARRAY` (reference semantics via `Rc`).
    Array(Array),
    /// Upstream `PACKED_BYTE_ARRAY`.
    PackedByteArray(PackedByteArray),
    /// Upstream `PACKED_INT32_ARRAY`.
    PackedInt32Array(PackedInt32Array),
    /// Upstream `PACKED_INT64_ARRAY`.
    PackedInt64Array(PackedInt64Array),
    /// Upstream `PACKED_FLOAT32_ARRAY`.
    PackedFloat32Array(PackedFloat32Array),
    /// Upstream `PACKED_FLOAT64_ARRAY`.
    PackedFloat64Array(PackedFloat64Array),
    /// Upstream `PACKED_STRING_ARRAY`.
    PackedStringArray(PackedStringArray),
    /// Upstream `PACKED_VECTOR2_ARRAY`.
    PackedVector2Array(PackedVector2Array),
    /// Upstream `PACKED_VECTOR3_ARRAY`.
    PackedVector3Array(PackedVector3Array),
    /// Upstream `PACKED_COLOR_ARRAY`.
    PackedColorArray(PackedColorArray),
    /// Upstream `PACKED_VECTOR4_ARRAY`.
    PackedVector4Array(PackedVector4Array),
}

impl Variant {
    /// Upstream `Variant::get_type` — the type tag of this value.
    #[must_use]
    pub fn get_type(&self) -> Type {
        match self {
            Variant::Nil => Type::Nil,
            Variant::Bool(_) => Type::Bool,
            Variant::Int(_) => Type::Int,
            Variant::Float(_) => Type::Float,
            Variant::String(_) => Type::String,
            Variant::Vector2(_) => Type::Vector2,
            Variant::Vector2i(_) => Type::Vector2i,
            Variant::Rect2(_) => Type::Rect2,
            Variant::Rect2i(_) => Type::Rect2i,
            Variant::Vector3(_) => Type::Vector3,
            Variant::Vector3i(_) => Type::Vector3i,
            Variant::Transform2D(_) => Type::Transform2D,
            Variant::Vector4(_) => Type::Vector4,
            Variant::Vector4i(_) => Type::Vector4i,
            Variant::Plane(_) => Type::Plane,
            Variant::Quaternion(_) => Type::Quaternion,
            Variant::Aabb(_) => Type::Aabb,
            Variant::Basis(_) => Type::Basis,
            Variant::Transform3D(_) => Type::Transform3D,
            Variant::Projection(_) => Type::Projection,
            Variant::Color(_) => Type::Color,
            Variant::StringName(_) => Type::StringName,
            Variant::NodePath(_) => Type::NodePath,
            Variant::Rid(_) => Type::Rid,
            Variant::Object(_) => Type::Object,
            Variant::Callable(_) => Type::Callable,
            Variant::Signal(_) => Type::Signal,
            Variant::Dictionary(_) => Type::Dictionary,
            Variant::Array(_) => Type::Array,
            Variant::PackedByteArray(_) => Type::PackedByteArray,
            Variant::PackedInt32Array(_) => Type::PackedInt32Array,
            Variant::PackedInt64Array(_) => Type::PackedInt64Array,
            Variant::PackedFloat32Array(_) => Type::PackedFloat32Array,
            Variant::PackedFloat64Array(_) => Type::PackedFloat64Array,
            Variant::PackedStringArray(_) => Type::PackedStringArray,
            Variant::PackedVector2Array(_) => Type::PackedVector2Array,
            Variant::PackedVector3Array(_) => Type::PackedVector3Array,
            Variant::PackedColorArray(_) => Type::PackedColorArray,
            Variant::PackedVector4Array(_) => Type::PackedVector4Array,
        }
    }

    /// Upstream default constructor: a `NIL` variant.
    #[must_use]
    pub fn nil() -> Variant {
        Variant::Nil
    }

    /// Upstream `Variant::is_zero` — whether the value equals the
    /// default-constructed value of its type (NIL/`false`/`0`/`0.0`/
    /// empty strings and containers).
    #[must_use]
    pub fn is_zero(&self) -> bool {
        match self {
            Variant::Nil => true,
            Variant::Bool(b) => !b,
            Variant::Int(i) => *i == 0,
            Variant::Float(f) => *f == 0.0,
            Variant::String(s) => s.is_empty(),
            // Exact comparisons against the default-constructed
            // value — upstream `is_zero` uses `== Type()` (not
            // `is_zero_approx`), so NaN payloads are never zero.
            Variant::Vector2(v) => *v == Vector2::ZERO,
            Variant::Vector2i(v) => *v == Vector2i::ZERO,
            Variant::Rect2(r) => *r == Rect2::new(Vector2::ZERO, Vector2::ZERO),
            Variant::Rect2i(r) => *r == Rect2i::new(Vector2i::ZERO, Vector2i::ZERO),
            Variant::Vector3(v) => *v == Vector3::ZERO,
            Variant::Vector3i(v) => *v == Vector3i::ZERO,
            Variant::Transform2D(t) => *t == Transform2D::default(),
            Variant::Vector4(v) => *v == Vector4::ZERO,
            Variant::Vector4i(v) => *v == Vector4i::ZERO,
            Variant::Plane(p) => *p == Plane::new(Vector3::ZERO, 0.0),
            Variant::Quaternion(q) => *q == Quaternion::IDENTITY,
            Variant::Aabb(a) => *a == AABB::new(Vector3::ZERO, Vector3::ZERO),
            Variant::Basis(b) => *b == Basis::default(),
            Variant::Transform3D(t) => *t == Transform3D::default(),
            Variant::Projection(p) => *p == Projection::default(),
            Variant::Color(c) => *c == Color::default(),
            Variant::StringName(s) => s.to_string().is_empty(),
            Variant::NodePath(p) => p.is_empty(),
            Variant::Rid(r) => !r.is_valid(),
            Variant::Object(id) => *id == 0,
            Variant::Callable(c) => c.id == 0,
            Variant::Signal(s) => s.id == 0,
            Variant::Dictionary(d) => d.size() == 0,
            Variant::Array(a) => a.size() == 0,
            Variant::PackedByteArray(a) => a.0.is_empty(),
            Variant::PackedInt32Array(a) => a.0.is_empty(),
            Variant::PackedInt64Array(a) => a.0.is_empty(),
            Variant::PackedFloat32Array(a) => a.0.is_empty(),
            Variant::PackedFloat64Array(a) => a.0.is_empty(),
            Variant::PackedStringArray(a) => a.0.is_empty(),
            Variant::PackedVector2Array(a) => a.0.is_empty(),
            Variant::PackedVector3Array(a) => a.0.is_empty(),
            Variant::PackedColorArray(a) => a.0.is_empty(),
            Variant::PackedVector4Array(a) => a.0.is_empty(),
        }
    }

    /// Upstream `Variant::duplicate(p_deep)`.
    ///
    /// Shallow duplication clones the handle; deep duplication
    /// rebuilds nested `Array`/`Dictionary` buffers (everything else
    /// — including the packed arrays — is already a value copy in
    /// this port, so `clone` is deep for those). Resource-backed
    /// deep duplication stays deferred with the Resource phase.
    #[must_use]
    pub fn duplicate(&self, deep: bool) -> Variant {
        if !deep {
            return self.clone();
        }
        match self {
            Variant::Array(a) => Variant::Array(a.duplicate(true)),
            Variant::Dictionary(d) => Variant::Dictionary(d.duplicate(true)),
            _ => self.clone(),
        }
    }
}

/// Upstream `StringLikeVariantComparator::compare`
/// (`variant.cpp` @ `f2547cf`): semantic equality plus the
/// String ↔ StringName cross-type value comparison. Used by
/// `Array::find`/`count`/`has`/`rfind` and every `Dictionary` key
/// lookup (upstream keys its hash map with this comparator).
pub(crate) fn string_like_eq(a: &Variant, b: &Variant) -> bool {
    if a == b {
        return true;
    }
    match (a, b) {
        (Variant::String(s), Variant::StringName(n)) => n == s,
        (Variant::StringName(n), Variant::String(s)) => n == s,
        _ => false,
    }
}

/// Semantic equality (upstream `Variant::operator==` →
/// `hash_compare` with `semantic_comparison = true`):
/// different types are never equal, `NaN == NaN`, and float-bearing
/// payloads compare via their `is_same` methods (exact components,
/// NaN-aware).
impl PartialEq for Variant {
    fn eq(&self, other: &Self) -> bool {
        self.eq_depth(other, 0)
    }
}

impl Variant {
    /// Upstream `hash_compare(p_variant, p_recursion_count, …)`
    /// (`variant.cpp`): the Array/Dictionary arms delegate to
    /// `recursive_equal`, which carries the `MAX_RECURSION` (1024)
    /// cap so self-referential containers terminate instead of
    /// overflowing the stack. At the cap upstream `ERR_PRINT`s and
    /// returns `true`; we return `true` silently (documented —
    /// no stderr spam in Rust). All other payloads are the plain
    /// scalar/vector `hash_compare` body (no recursion possible).
    pub(crate) fn eq_depth(&self, other: &Variant, depth: i32) -> bool {
        use Variant::*;
        match (self, other) {
            (Nil, Nil) => true,
            (Bool(a), Bool(b)) => a == b,
            (Int(a), Int(b)) => a == b,
            (Float(a), Float(b)) => *a == *b || (a.is_nan() && b.is_nan()),
            (String(a), String(b)) => a == b,
            (Vector2(a), Vector2(b)) => a.is_same(*b),
            (Vector2i(a), Vector2i(b)) => a == b,
            (Rect2(a), Rect2(b)) => a.position.is_same(b.position) && a.size.is_same(b.size),
            (Rect2i(a), Rect2i(b)) => a == b,
            (Vector3(a), Vector3(b)) => a.is_same(*b),
            (Vector3i(a), Vector3i(b)) => a == b,
            (Transform2D(a), Transform2D(b)) => a.is_same(*b),
            (Vector4(a), Vector4(b)) => a.is_same(*b),
            (Vector4i(a), Vector4i(b)) => a == b,
            (Plane(a), Plane(b)) => a.is_same(*b),
            (Quaternion(a), Quaternion(b)) => a.is_same(*b),
            (Aabb(a), Aabb(b)) => a.is_same(*b),
            (Basis(a), Basis(b)) => a.is_same(*b),
            (Transform3D(a), Transform3D(b)) => a.is_same(*b),
            (Projection(a), Projection(b)) => a.is_same(*b),
            (Color(a), Color(b)) => a.is_same(*b),
            (StringName(a), StringName(b)) => a == b,
            (NodePath(a), NodePath(b)) => a == b,
            (Rid(a), Rid(b)) => a == b,
            (Object(a), Object(b)) => a == b,
            (Callable(a), Callable(b)) => a == b,
            (Signal(a), Signal(b)) => a == b,
            (Dictionary(a), Dictionary(b)) => a.recursive_equal_at(b, depth + 1),
            (Array(a), Array(b)) => a.recursive_equal_at(b, depth + 1),
            (PackedByteArray(a), PackedByteArray(b)) => a == b,
            (PackedInt32Array(a), PackedInt32Array(b)) => a == b,
            (PackedInt64Array(a), PackedInt64Array(b)) => a == b,
            (PackedFloat32Array(a), PackedFloat32Array(b)) => {
                a.0.len() == b.0.len() && a.0.iter().zip(b.0.iter()).all(|(x, y)| is_same(*x, *y))
            }
            (PackedFloat64Array(a), PackedFloat64Array(b)) => {
                a.0.len() == b.0.len()
                    && a.0
                        .iter()
                        .zip(b.0.iter())
                        .all(|(x, y)| *x == *y || (x.is_nan() && y.is_nan()))
            }
            (PackedStringArray(a), PackedStringArray(b)) => a == b,
            (PackedVector2Array(a), PackedVector2Array(b)) => {
                a.0.len() == b.0.len() && a.0.iter().zip(b.0.iter()).all(|(x, y)| x.is_same(*y))
            }
            (PackedVector3Array(a), PackedVector3Array(b)) => {
                a.0.len() == b.0.len() && a.0.iter().zip(b.0.iter()).all(|(x, y)| x.is_same(*y))
            }
            (PackedColorArray(a), PackedColorArray(b)) => {
                a.0.len() == b.0.len() && a.0.iter().zip(b.0.iter()).all(|(x, y)| x.is_same(*y))
            }
            (PackedVector4Array(a), PackedVector4Array(b)) => {
                a.0.len() == b.0.len() && a.0.iter().zip(b.0.iter()).all(|(x, y)| x.is_same(*y))
            }
            // Cross-type (and stub-vs-real) pairs are never equal —
            // upstream `hash_compare` returns false immediately when
            // `type != p_variant.type`.
            _ => false,
        }
    }
}

impl Eq for Variant {}

// Upstream constructors: `Variant(bool/int/float/String/...)`.
macro_rules! from_variant {
    ($($t:ty => $v:expr),* $(,)?) => {$(
        impl From<$t> for Variant {
            fn from(value: $t) -> Variant { ($v)(value) }
        }
    )*};
}

from_variant!(
    bool => Variant::Bool,
    i64 => Variant::Int,
    f64 => Variant::Float,
    GString => Variant::String,
    Vector2 => Variant::Vector2,
    Vector2i => Variant::Vector2i,
    Rect2 => Variant::Rect2,
    Rect2i => Variant::Rect2i,
    Vector3 => Variant::Vector3,
    Vector3i => Variant::Vector3i,
    Transform2D => Variant::Transform2D,
    Vector4 => Variant::Vector4,
    Vector4i => Variant::Vector4i,
    Plane => Variant::Plane,
    Quaternion => Variant::Quaternion,
    AABB => Variant::Aabb,
    Basis => Variant::Basis,
    Transform3D => Variant::Transform3D,
    Projection => Variant::Projection,
    Color => Variant::Color,
    StringName => Variant::StringName,
    NodePath => Variant::NodePath,
    RID => Variant::Rid,
    CallableStub => Variant::Callable,
    SignalStub => Variant::Signal,
    Array => Variant::Array,
    Dictionary => Variant::Dictionary,
    PackedByteArray => Variant::PackedByteArray,
    PackedInt32Array => Variant::PackedInt32Array,
    PackedInt64Array => Variant::PackedInt64Array,
    PackedFloat32Array => Variant::PackedFloat32Array,
    PackedFloat64Array => Variant::PackedFloat64Array,
    PackedStringArray => Variant::PackedStringArray,
    PackedVector2Array => Variant::PackedVector2Array,
    PackedVector3Array => Variant::PackedVector3Array,
    PackedColorArray => Variant::PackedColorArray,
    PackedVector4Array => Variant::PackedVector4Array,
);

impl From<&str> for Variant {
    fn from(value: &str) -> Variant {
        Variant::String(GString::from(value))
    }
}

impl From<String> for Variant {
    fn from(value: String) -> Variant {
        Variant::String(GString::from(value.as_str()))
    }
}

impl Default for Variant {
    /// Upstream default-constructed variant (`NIL`).
    fn default() -> Self {
        Variant::Nil
    }
}
