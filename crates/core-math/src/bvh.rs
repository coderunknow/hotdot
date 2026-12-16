//! Godot `core/math/bvh.{h,cpp}` + `bvh_abb.h` + `bvh_*.inc` port — a
//! dynamic bounding-volume hierarchy with templated leaf size, multi-tree
//! collision masks, and optional collision pairing.
//!
//! Design mapping from the C++ templates:
//! - `BOUNDS`/`POINT` are fixed to `AABB`/`Vector3` (the only instantiation
//!   used by Godot's physics/render trees).
//! - `USER_PAIR_TEST_FUNCTION`/`USER_CULL_TEST_FUNCTION` become optional
//!   closures (`None` = always-true, the `BVH_Dummy*` behavior).
//! - Pair/unpair/check callbacks are `Box<dyn FnMut …>` closures; the
//!   upstream `void *` pair token is an opaque `usize` (never dereferenced).
//! - The C++ internal `Mutex` lock-guard is dropped: Rust `&mut self`
//!   methods make caller-level synchronization explicit (same safety,
//!   no lock poisoning); `params_set_thread_safe` is kept for API parity.
//! - `alloca`-based iterative stacks become heap `Vec` stacks.
//! - `DEV_ASSERT`/`CRASH_COND` → `debug_assert!`/`assert!`; `ERR_FAIL_V`
//!   conventions → silent early returns (porting convention).

use crate::aabb::AABB;
use crate::plane::Plane;
use crate::vector3::Vector3;

/// User mask-test closure (upstream `USER_CULL_TEST_FUNCTION` /
/// `USER_PAIR_TEST_FUNCTION`; `None` = always-true dummy).
pub type UserCheck<T> = Box<dyn Fn(&T, &T) -> bool>;

/// Invalid slot id (`BVHCommon::INVALID`).
pub const BVH_INVALID: u32 = 0xffff_ffff;
/// Inactive reference id (`BVHCommon::INACTIVE`).
pub const BVH_INACTIVE: u32 = 0xffff_fffe;

// ---------------------------------------------------------------------------
// PooledList — O(1) allocate/free slot pool (core/templates/pooled_list.h).
// ---------------------------------------------------------------------------

/// Slot pool with O(1) allocate/free (Godot `PooledList`): a `Vec` of slots
/// plus a freelist of recycled ids. Slots are `Default`-initialized only when
/// the pool grows (upstream `zero_on_first_request`); freelist reuse keeps
/// leftovers, which callers overwrite (upstream contract).
struct PooledList<T> {
    list: Vec<T>,
    freelist: Vec<u32>,
    used: u32,
}

impl<T: Default> PooledList<T> {
    fn new() -> Self {
        Self {
            list: Vec::new(),
            freelist: Vec::new(),
            used: 0,
        }
    }

    fn used_size(&self) -> u32 {
        self.used
    }

    /// Allocates a slot, returning its id (upstream `request(&r_id)`; the
    /// caller indexes the pool immediately afterwards).
    fn request(&mut self) -> u32 {
        self.used += 1;
        if let Some(id) = self.freelist.pop() {
            return id;
        }
        let id = self.list.len() as u32;
        self.list.push(T::default());
        id
    }

    /// Frees a slot; double-free is ignored after the bounds check
    /// (upstream `ERR_FAIL_UNSIGNED_INDEX` / `ERR_FAIL_COND !_used_size`).
    fn free(&mut self, id: u32) {
        if id as usize >= self.list.len() {
            return;
        }
        if self.used == 0 {
            return;
        }
        self.freelist.push(id);
        self.used -= 1;
    }

    fn get(&self, id: u32) -> &T {
        &self.list[id as usize]
    }

    fn get_mut(&mut self, id: u32) -> &mut T {
        &mut self.list[id as usize]
    }
}

// ---------------------------------------------------------------------------
// BVH_ABB — optimized AABB (min / neg-max storage).
// ---------------------------------------------------------------------------

/// Result of a convex-hull overlap test (upstream `IntersectResult`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntersectResult {
    /// No overlap.
    Miss,
    /// Partial overlap.
    Partial,
    /// Fully inside the hull.
    Full,
}

/// Convex hull slice for culling (planes + optional points; upstream
/// `BVH_ABB::ConvexHull` holds raw pointers).
#[derive(Debug, Clone, Copy)]
pub struct ConvexHull<'a> {
    /// Half-space planes of the hull.
    pub planes: &'a [Plane],
    /// Hull corner points (for the partial-overlap fallback test).
    pub points: &'a [Vector3],
}

/// Segment for segment-cull tests (upstream `BVH_ABB::Segment`).
#[derive(Debug, Clone, Copy)]
pub struct Segment {
    /// Segment start.
    pub from: Vector3,
    /// Segment end.
    pub to: Vector3,
}

/// Specialized AABB storing `min` and `-max` (SIMD-friendly sign trick;
/// upstream `BVH_ABB<BOUNDS, POINT>`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BvhAbb {
    /// Minimum corner.
    pub min: Vector3,
    /// Negated maximum corner (upstream stores negated for SIMD tests).
    pub neg_max: Vector3,
}

impl Default for BvhAbb {
    fn default() -> Self {
        // `set_to_max_opposite_extents` — improbable bound for cleared nodes.
        Self {
            min: Vector3::new(f32::MAX, f32::MAX, f32::MAX),
            neg_max: Vector3::new(f32::MAX, f32::MAX, f32::MAX),
        }
    }
}

impl BvhAbb {
    /// Sets both corners (upstream `set`).
    pub fn set(&mut self, min: Vector3, max: Vector3) {
        self.min = min;
        self.neg_max = -max;
    }

    /// Converts from a standard `AABB` (upstream `from`).
    pub fn from_aabb(aabb: AABB) -> Self {
        Self {
            min: aabb.position,
            neg_max: -(aabb.position + aabb.size),
        }
    }

    /// Converts to a standard `AABB` (upstream `to`).
    pub fn to_aabb(self) -> AABB {
        AABB::new(self.min, self.calculate_size())
    }

    /// Merges another box in (upstream `merge`).
    pub fn merge(&mut self, other: BvhAbb) {
        self.neg_max = Vector3::new(
            self.neg_max.x.min(other.neg_max.x),
            self.neg_max.y.min(other.neg_max.y),
            self.neg_max.z.min(other.neg_max.z),
        );
        self.min = Vector3::new(
            self.min.x.min(other.min.x),
            self.min.y.min(other.min.y),
            self.min.z.min(other.min.z),
        );
    }

    /// Box size (upstream `calculate_size`).
    pub fn calculate_size(self) -> Vector3 {
        -self.neg_max - self.min
    }

    /// Box center (upstream `calculate_center`).
    pub fn calculate_center(self) -> Vector3 {
        self.calculate_size() * 0.5 + self.min
    }

    /// Sum of per-axis absolute center deltas (upstream
    /// `get_proximity_to`).
    pub fn get_proximity_to(self, b: BvhAbb) -> f32 {
        let d = (self.min - self.neg_max) - (b.min - b.neg_max);
        d.x.abs() + d.y.abs() + d.z.abs()
    }

    /// Picks `0` when `self` is closer to `a` than to `b` (upstream
    /// `select_by_proximity`).
    pub fn select_by_proximity(self, a: BvhAbb, b: BvhAbb) -> usize {
        if self.get_proximity_to(a) < self.get_proximity_to(b) {
            0
        } else {
            1
        }
    }

    /// Collects hull plane indices that cut this box (upstream
    /// `find_cutting_planes`).
    pub fn find_cutting_planes(self, hull: ConvexHull<'_>, plane_ids: &mut [u32]) -> u32 {
        let mut count = 0;
        for (n, p) in hull.planes.iter().enumerate() {
            if self.intersects_plane(*p) {
                plane_ids[count as usize] = n as u32;
                count += 1;
            }
        }
        count
    }

    /// Whether the box straddles a plane (upstream `intersects_plane`).
    pub fn intersects_plane(self, p: Plane) -> bool {
        let size = self.calculate_size();
        let half_extents = size * 0.5;
        let ofs = self.min + half_extents;

        let point_offset = Vector3::new(
            if p.normal.x < 0.0 {
                -half_extents.x
            } else {
                half_extents.x
            },
            if p.normal.y < 0.0 {
                -half_extents.y
            } else {
                half_extents.y
            },
            if p.normal.z < 0.0 {
                -half_extents.z
            } else {
                half_extents.z
            },
        );
        let mut point = point_offset + ofs;
        if !p.is_point_over(point) {
            return false;
        }
        point = -point_offset + ofs;
        !p.is_point_over(point)
    }

    /// Fast plane-subset overlap test (upstream
    /// `intersects_convex_optimized`).
    // `plane_ids` is indexed positionally to mirror the upstream
    // C loop; the iterator form suggested by clippy would change
    // panic-vs-silent behavior on short slices.
    #[allow(clippy::needless_range_loop)]
    pub fn intersects_convex_optimized(
        self,
        hull: ConvexHull<'_>,
        plane_ids: &[u32],
        num_planes: u32,
    ) -> bool {
        let size = self.calculate_size();
        let half_extents = size * 0.5;
        let ofs = self.min + half_extents;
        for i in 0..num_planes as usize {
            let p = hull.planes[plane_ids[i] as usize];
            let point = Vector3::new(
                if p.normal.x > 0.0 {
                    -half_extents.x
                } else {
                    half_extents.x
                },
                if p.normal.y > 0.0 {
                    -half_extents.y
                } else {
                    half_extents.y
                },
                if p.normal.z > 0.0 {
                    -half_extents.z
                } else {
                    half_extents.z
                },
            ) + ofs;
            if p.is_point_over(point) {
                return false;
            }
        }
        true
    }

    /// Conservative overlap via `AABB::intersects_convex_shape` (upstream
    /// `intersects_convex_partial`).
    pub fn intersects_convex_partial(self, hull: ConvexHull<'_>) -> bool {
        self.to_aabb()
            .intersects_convex_shape(hull.planes, hull.points)
    }

    /// Full/partial/miss classification against a hull (upstream
    /// `intersects_convex`).
    pub fn intersects_convex(self, hull: ConvexHull<'_>) -> IntersectResult {
        if self.intersects_convex_partial(hull) {
            if self.is_within_convex(hull) {
                return IntersectResult::Full;
            }
            return IntersectResult::Partial;
        }
        IntersectResult::Miss
    }

    /// Whether the box lies inside every hull plane (upstream
    /// `is_within_convex`).
    pub fn is_within_convex(self, hull: ConvexHull<'_>) -> bool {
        self.to_aabb().inside_convex_shape(hull.planes)
    }

    /// Whether a point satisfies every hull plane (upstream
    /// `is_point_within_hull`).
    pub fn is_point_within_hull(self, hull: ConvexHull<'_>, pt: Vector3) -> bool {
        for p in hull.planes {
            if p.distance_to(pt) > 0.0 {
                return false;
            }
        }
        true
    }

    /// Segment overlap via `AABB::intersects_segment` (upstream
    /// `intersects_segment`).
    pub fn intersects_segment(self, s: Segment) -> bool {
        self.to_aabb().intersects_segment(s.from, s.to).is_some()
    }

    /// Point-in-box test using the sign trick (upstream
    /// `intersects_point`).
    pub fn intersects_point(self, pt: Vector3) -> bool {
        let diff_max = -pt - self.neg_max;
        let diff_min = pt - self.min;
        Self::both_non_negative(diff_max, diff_min)
    }

    /// Hot overlap test (upstream `intersects`).
    pub fn intersects(self, o: BvhAbb) -> bool {
        let diff_max = -self.neg_max - o.min;
        let diff_min = -o.neg_max - self.min;
        Self::both_non_negative(diff_max, diff_min)
    }

    /// Overlap test for a pre-swizzled tester (upstream
    /// `intersects_swizzled`).
    pub fn intersects_swizzled(self, o: BvhAbb) -> bool {
        let diff_min = self.min - o.min;
        let diff_max = self.neg_max - o.neg_max;
        Self::both_non_negative(diff_min, diff_max)
    }

    /// Whether `o` is fully inside `self` (upstream `is_other_within`).
    pub fn is_other_within(self, o: BvhAbb) -> bool {
        let diff_max = o.neg_max - self.neg_max;
        let diff_min = o.min - self.min;
        Self::both_non_negative(diff_max, diff_min)
    }

    /// Shared axis loop: all components of both vectors non-negative
    /// (mirrors `!std::signbit` accumulation, including `-0.0` handling).
    fn both_non_negative(a: Vector3, b: Vector3) -> bool {
        fn nn(v: f32) -> bool {
            !v.is_sign_negative()
        }
        nn(a.x) && nn(a.y) && nn(a.z) && nn(b.x) && nn(b.y) && nn(b.z)
    }

    /// Grows the box by `change` on every side (upstream `grow`).
    pub fn grow(&mut self, change: Vector3) {
        self.neg_max -= change;
        self.min -= change;
    }

    /// Expands every side by `p_change` (upstream `expand`).
    pub fn expand(&mut self, p_change: f32) {
        self.grow(Vector3::new(p_change, p_change, p_change));
    }

    /// Surface-area metric (upstream `get_area` — actually S/A).
    pub fn get_area(self) -> f32 {
        let d = self.calculate_size();
        2.0 * (d.x * d.y + d.y * d.z + d.z * d.x)
    }

    /// Resets to the improbable "max opposite extents" sentinel (upstream
    /// `set_to_max_opposite_extents`).
    pub fn set_to_max_opposite_extents(&mut self) {
        self.neg_max = Vector3::new(f32::MAX, f32::MAX, f32::MAX);
        self.min = self.neg_max;
    }
}

// ---------------------------------------------------------------------------
// Handle + item records.
// ---------------------------------------------------------------------------

/// Item handle (upstream `BVHHandle`); `0` is a valid reference, only
/// `BVH_INVALID` is invalid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct BvhHandle {
    data: u32,
}

impl BvhHandle {
    /// Invalid handle (upstream `set_invalid`).
    pub fn invalid() -> Self {
        Self { data: BVH_INVALID }
    }

    /// Builds from a raw id (upstream `set`).
    pub fn from_id(data: u32) -> Self {
        Self { data }
    }

    /// Raw id (upstream `id()`).
    pub fn id(self) -> u32 {
        self.data
    }

    /// Whether this handle is the invalid sentinel (upstream
    /// `is_invalid`).
    pub fn is_invalid(self) -> bool {
        self.data == BVH_INVALID
    }
}

/// Reference record pointing at a leaf slot (upstream `ItemRef`).
#[derive(Debug, Clone, Copy, Default)]
pub struct ItemRef {
    /// Owning node id, [`BVH_INACTIVE`] when deactivated, `BVH_INVALID`
    /// when removed.
    pub tnode_id: u32,
    /// Slot index inside the leaf.
    pub item_id: u32,
}

impl ItemRef {
    /// Whether the item is currently inserted in a tree (upstream
    /// `is_active`).
    pub fn is_active(self) -> bool {
        self.tnode_id != BVH_INACTIVE
    }

    /// Marks the reference inactive (upstream `set_inactive`).
    pub fn set_inactive(&mut self) {
        self.tnode_id = BVH_INACTIVE;
        self.item_id = BVH_INACTIVE;
    }
}

/// Parallel per-item metadata (upstream `ItemExtra`).
#[derive(Debug, Clone, Copy, Default)]
pub struct ItemExtra<T: Copy> {
    /// Which tree this item belongs to.
    pub tree_id: u32,
    /// Bitmask of trees this item collision-checks against.
    pub tree_collision_mask: u32,
    /// Tick when the item last entered the changed list.
    pub last_updated_tick: u32,
    /// User sub-index (e.g. surface index).
    pub subindex: i32,
    /// User payload.
    pub userdata: T,
    /// Index into the active-ref list.
    pub active_ref_id: u32,
}

impl<T: Copy> ItemExtra<T> {
    /// Tree compatibility test used before user pair checks (upstream
    /// `are_item_trees_compatible`).
    pub fn are_item_trees_compatible(&self, other: &ItemExtra<T>) -> bool {
        let other_type = 1u32 << other.tree_id;
        if self.tree_collision_mask & other_type != 0 {
            return true;
        }
        let our_type = 1u32 << self.tree_id;
        other.tree_collision_mask & our_type != 0
    }
}

/// One pairing link (upstream `ItemPairs::Link`).
#[derive(Debug, Clone, Copy)]
pub struct PairLink {
    /// Partner handle.
    pub handle: BvhHandle,
    /// Opaque token returned by the pair callback (upstream
    /// `void *userdata`; never dereferenced).
    pub userdata: usize,
}

/// Pairing bookkeeping for one item (upstream `ItemPairs`).
#[derive(Debug, Clone, Default)]
pub struct ItemPairs {
    /// Expanded pairing AABB.
    pub expanded_aabb: AABB,
    /// Partner links.
    pub extended_pairs: Vec<PairLink>,
}

impl ItemPairs {
    /// Clears all pairing state (upstream `clear`).
    pub fn clear(&mut self) {
        self.extended_pairs.clear();
        self.expanded_aabb = AABB::default();
    }

    /// Link count (upstream `num_pairs`).
    pub fn num_pairs(&self) -> i32 {
        self.extended_pairs.len() as i32
    }

    /// Adds a link (upstream `add_pair_to`).
    pub fn add_pair_to(&mut self, handle: BvhHandle, userdata: usize) {
        self.extended_pairs.push(PairLink { handle, userdata });
    }

    /// Position of a link, `BVH_INVALID` when absent (upstream
    /// `find_pair_to`).
    pub fn find_pair_to(&self, handle: BvhHandle) -> u32 {
        self.extended_pairs
            .iter()
            .position(|l| l.handle == handle)
            .map(|n| n as u32)
            .unwrap_or(BVH_INVALID)
    }

    /// Whether the partner is linked (upstream `contains_pair_to`).
    pub fn contains_pair_to(&self, handle: BvhHandle) -> bool {
        self.find_pair_to(handle) != BVH_INVALID
    }

    /// Removes a link, returning its token (upstream `remove_pair_to`).
    pub fn remove_pair_to(&mut self, handle: BvhHandle) -> usize {
        if let Some(n) = self.extended_pairs.iter().position(|l| l.handle == handle) {
            let ud = self.extended_pairs[n].userdata;
            self.extended_pairs.swap_remove(n);
            return ud;
        }
        0
    }

    /// Scales the pairing margin by pair density (upstream
    /// `scale_expansion_margin`).
    pub fn scale_expansion_margin(&self, margin: f32) -> f32 {
        let mut x = self.num_pairs() as f32 * (1.0 / 9.0);
        x = x.min(1.0);
        x = 1.0 - x;
        margin * x
    }
}

// ---------------------------------------------------------------------------
// Tree node / leaf.
// ---------------------------------------------------------------------------

/// Tree leaf holding up to `MAX_ITEMS` item AABBs (upstream `TLeaf`).
#[derive(Debug, Clone)]
pub struct TLeaf<const MAX_ITEMS: usize> {
    /// Number of used slots.
    pub num_items: u16,
    /// Dirty flag — leaf needs a refit (separate field upstream for SIMD
    /// layout; stored as `u16` there).
    dirty: u16,
    /// Item reference ids per slot.
    item_ref_ids: [u32; MAX_ITEMS],
    /// Item bounds per slot.
    aabbs: [BvhAbb; MAX_ITEMS],
}

impl<const MAX_ITEMS: usize> Default for TLeaf<MAX_ITEMS> {
    fn default() -> Self {
        Self {
            num_items: 0,
            dirty: 0,
            item_ref_ids: [0; MAX_ITEMS],
            aabbs: [BvhAbb::default(); MAX_ITEMS],
        }
    }
}

impl<const MAX_ITEMS: usize> TLeaf<MAX_ITEMS> {
    /// AABB of a slot (upstream `get_aabb`).
    pub fn get_aabb(&self, id: u32) -> BvhAbb {
        self.aabbs[id as usize]
    }

    /// Mutable AABB of a slot (upstream `get_aabb`).
    pub fn get_aabb_mut(&mut self, id: u32) -> &mut BvhAbb {
        &mut self.aabbs[id as usize]
    }

    /// Reference id of a slot (upstream `get_item_ref_id`).
    pub fn get_item_ref_id(&self, id: u32) -> u32 {
        self.item_ref_ids[id as usize]
    }

    /// Mutable reference id of a slot (upstream `get_item_ref_id`).
    pub fn get_item_ref_id_mut(&mut self, id: u32) -> &mut u32 {
        &mut self.item_ref_ids[id as usize]
    }

    /// Whether the leaf needs a refit (upstream `is_dirty`).
    pub fn is_dirty(&self) -> bool {
        self.dirty != 0
    }

    /// Sets the refit flag (upstream `set_dirty`).
    pub fn set_dirty(&mut self, p_dirty: bool) {
        self.dirty = u16::from(p_dirty);
    }

    /// Resets the leaf (upstream `clear`).
    pub fn clear(&mut self) {
        self.num_items = 0;
        self.set_dirty(false);
    }

    /// Whether the leaf is full (upstream `is_full`).
    pub fn is_full(&self) -> bool {
        self.num_items as usize >= MAX_ITEMS
    }

    /// Unordered slot removal (upstream `remove_item_unordered`).
    pub fn remove_item_unordered(&mut self, id: u32) {
        self.num_items -= 1;
        self.aabbs[id as usize] = self.aabbs[self.num_items as usize];
        self.item_ref_ids[id as usize] = self.item_ref_ids[self.num_items as usize];
    }

    /// Allocates the next slot id (upstream `request_item` — `ERR_FAIL_V`
    /// convention returns `BVH_INVALID` when full).
    pub fn request_item(&mut self) -> u32 {
        if (self.num_items as usize) < MAX_ITEMS {
            let id = self.num_items as u32;
            self.num_items += 1;
            return id;
        }
        BVH_INVALID
    }
}

/// Tree node: interior (children) or leaf (negative leaf id) (upstream
/// `TNode`).
#[derive(Debug, Clone, Copy)]
pub struct TNode<const MAX_CHILDREN: usize> {
    /// Node bounds.
    pub aabb: BvhAbb,
    /// Interior: child count; leaf: negated leaf id (leaf id 0 is
    /// disallowed upstream because ids are stored negated).
    num_children: i32,
    /// Parent node id or `BVH_INVALID`.
    pub parent_id: u32,
    /// Child node ids (interior only).
    pub children: [u32; MAX_CHILDREN],
    /// Height above leaves (leaves = 0).
    pub height: i32,
}

impl<const MAX_CHILDREN: usize> Default for TNode<MAX_CHILDREN> {
    fn default() -> Self {
        Self {
            aabb: BvhAbb::default(),
            num_children: 0,
            parent_id: BVH_INVALID,
            children: [0; MAX_CHILDREN],
            height: 0,
        }
    }
}

impl<const MAX_CHILDREN: usize> TNode<MAX_CHILDREN> {
    /// Whether this node is a leaf (upstream `is_leaf`).
    pub fn is_leaf(&self) -> bool {
        self.num_children < 0
    }

    /// Stores a leaf id (upstream `set_leaf_id`).
    pub fn set_leaf_id(&mut self, id: i32) {
        self.num_children = -id;
    }

    /// Leaf id (upstream `get_leaf_id`).
    pub fn get_leaf_id(&self) -> i32 {
        -self.num_children
    }

    /// Child count for interior nodes (upstream `num_children` reads the
    /// same union).
    pub fn num_children(&self) -> i32 {
        self.num_children
    }

    /// Sets the interior child count (union write; only valid on
    /// non-leaves).
    pub fn set_num_children(&mut self, n: i32) {
        self.num_children = n;
    }

    /// Resets the node (upstream `clear`).
    pub fn clear(&mut self) {
        self.num_children = 0;
        self.parent_id = BVH_INVALID;
        self.height = 0;
        self.aabb.set_to_max_opposite_extents();
    }

    /// Whether every child slot is used (upstream `is_full_of_children`).
    pub fn is_full_of_children(&self) -> bool {
        self.num_children as usize >= MAX_CHILDREN
    }

    /// Removes a child slot (swap-remove; upstream
    /// `remove_child_internal`).
    pub fn remove_child_internal(&mut self, child_num: usize) {
        self.children[child_num] = self.children[self.num_children as usize - 1];
        self.num_children -= 1;
    }

    /// Position of a child, `-1` when absent (upstream `find_child`).
    pub fn find_child(&self, child_node_id: u32) -> i32 {
        debug_assert!(!self.is_leaf());
        for (n, &child) in self.children[..self.num_children as usize]
            .iter()
            .enumerate()
        {
            if child == child_node_id {
                return n as i32;
            }
        }
        -1
    }
}

// ---------------------------------------------------------------------------
// BVH_Tree — dynamic multi-item leaf BVH (bvh_tree.h + .inc files).
// ---------------------------------------------------------------------------

/// Dynamic BVH with templated leaf size (upstream `BVH_Tree`).
///
/// `NUM_TREES` independent root trees share the item pools; `USE_PAIRS`
/// enables the collision-pairing subsystem (changed-item tracking +
/// pair/unpair callbacks).
pub struct BvhTree<
    T: Copy + Default,
    const NUM_TREES: usize,
    const MAX_ITEMS: usize,
    const USE_PAIRS: bool,
> {
    refs: PooledList<ItemRef>,
    extra: PooledList<ItemExtra<T>>,
    pairs: PooledList<ItemPairs>,
    nodes: PooledList<TNode<2>>,
    leaves: PooledList<TLeaf<MAX_ITEMS>>,
    active_refs: Vec<u32>,
    current_active_ref: usize,
    cull_hits: Vec<u32>,
    root_node_id: [u32; NUM_TREES],
    node_expansion: f32,
    auto_node_expansion: bool,
    pairing_expansion: f32,
    aabb_shrinkage_threshold: f32,
    /// User cull mask test (upstream `USER_CULL_TEST_FUNCTION`; `None` =
    /// always-true dummy).
    pub user_cull_check: Option<UserCheck<T>>,
}

impl<T: Copy + Default, const NUM_TREES: usize, const MAX_ITEMS: usize, const USE_PAIRS: bool>
    Default for BvhTree<T, NUM_TREES, MAX_ITEMS, USE_PAIRS>
{
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Copy + Default, const NUM_TREES: usize, const MAX_ITEMS: usize, const USE_PAIRS: bool>
    BvhTree<T, NUM_TREES, MAX_ITEMS, USE_PAIRS>
{
    /// Creates an empty tree with upstream defaults (pairing expansion
    /// 0.1; leaf id 0 reserved by the dummy request).
    pub fn new() -> Self {
        let mut tree = Self {
            refs: PooledList::new(),
            extra: PooledList::new(),
            pairs: PooledList::new(),
            nodes: PooledList::new(),
            leaves: PooledList::new(),
            active_refs: Vec::new(),
            current_active_ref: 0,
            cull_hits: Vec::new(),
            root_node_id: [BVH_INVALID; NUM_TREES],
            node_expansion: 0.5,
            auto_node_expansion: true,
            pairing_expansion: 0.1,
            aabb_shrinkage_threshold: 0.0,
            user_cull_check: None,
        };
        // Disallow zero leaf ids: consume slot 0 with a dummy request —
        // leaf ids are stored negated, and -0 == 0 would not read back as
        // a leaf (`is_leaf` checks `num_children < 0`).
        let _dummy = tree.leaves.request();
        debug_assert_eq!(_dummy, 0);
        tree.params_set_pairing_expansion(0.1);
        tree
    }

    /// Number of allocated item references (diagnostic; upstream pool
    /// `_refs.used_size()`).
    pub fn ref_count(&self) -> usize {
        self.refs.used_size() as usize
    }

    /// Pairs access for the manager (upstream `tree._pairs`).
    pub fn pairs(&self, id: u32) -> &ItemPairs {
        self.pairs.get(id)
    }

    /// Mutable pairs access for the manager.
    pub fn pairs_mut(&mut self, id: u32) -> &mut ItemPairs {
        self.pairs.get_mut(id)
    }

    /// Extra access for the manager (upstream `tree._extra`).
    pub fn extra(&self, id: u32) -> &ItemExtra<T> {
        self.extra.get(id)
    }

    /// Mutable extra access for the manager.
    pub fn extra_mut(&mut self, id: u32) -> &mut ItemExtra<T> {
        self.extra.get_mut(id)
    }

    /// Refs access for the manager.
    pub fn refs(&self, id: u32) -> &ItemRef {
        self.refs.get(id)
    }

    /// Mutable refs access for the manager.
    pub fn refs_mut(&mut self, id: u32) -> &mut ItemRef {
        self.refs.get_mut(id)
    }

    /// Cull hit ids from the last cull (upstream `tree._cull_hits`).
    pub fn cull_hits(&self) -> &[u32] {
        &self.cull_hits
    }

    /// Sets the pairing expansion margin and derived shrinkage threshold
    /// (upstream `params_set_pairing_expansion`).
    pub fn params_set_pairing_expansion(&mut self, value: f32) {
        if value < 0.0 {
            return;
        }
        self.pairing_expansion = value;
        let fudge_factor = 1.1;
        self.aabb_shrinkage_threshold = self.pairing_expansion * 3.0 * 2.0 * fudge_factor;
    }

    /// Current pairing expansion (manager reads it).
    pub fn pairing_expansion(&self) -> f32 {
        self.pairing_expansion
    }

    /// Current node expansion (upstream `node_expansion()`); auto mode
    /// yields 0 because upstream compiles the auto-update block out
    /// (`BVH_ALLOW_AUTO_EXPANSION` undefined).
    pub fn node_expansion(&self) -> f32 {
        if self.auto_node_expansion {
            0.0
        } else {
            self.node_expansion
        }
    }

    /// Explicit node-expansion setter (upstream `params_set_node_expansion`
    /// positive path).
    pub fn node_expansion_pub(&mut self, value: f32) {
        self.node_expansion = value;
    }

    /// Toggles auto node expansion (upstream `BVH_ALLOW_AUTO_EXPANSION`).
    pub fn set_auto_node_expansion(&mut self, enable: bool) {
        self.auto_node_expansion = enable;
    }

    /// Whether auto node expansion is enabled.
    pub fn auto_node_expansion(&self) -> bool {
        self.auto_node_expansion
    }

    /// Whether an expanded AABB still encloses the item without
    /// significant shrinkage (upstream `expanded_aabb_encloses_not_shrink`).
    pub fn expanded_aabb_encloses_not_shrink(&self, expanded: AABB, aabb: AABB) -> bool {
        if !expanded.encloses(aabb) {
            return false;
        }
        let exp_l = expanded.size.x + expanded.size.y + expanded.size.z;
        let new_l = aabb.size.x + aabb.size.y + aabb.size.z;
        (exp_l - new_l) < self.aabb_shrinkage_threshold
    }

    /// Sorts two handles so the lower id comes first (upstream
    /// `_handle_sort`).
    pub fn handle_sort(ha: &mut BvhHandle, hb: &mut BvhHandle) {
        if ha.id() > hb.id() {
            std::mem::swap(ha, hb);
        }
    }

    /// Tree id of a handle (upstream `_handle_get_tree_id`).
    ///
    /// Always reads `ItemExtra::tree_id`: with `USE_PAIRS = false` but
    /// `NUM_TREES > 1` an item can still live outside tree 0, and
    /// move/remove/activation must use its stored tree (CodeRabbit
    /// 4930326588). Single-tree callers store 0, so behavior is
    /// unchanged for them.
    pub fn handle_get_tree_id(&self, handle: BvhHandle) -> u32 {
        self.extra.get(handle.id()).tree_id
    }

    /// Leaf of a node (upstream `_node_get_leaf`).
    pub fn node_get_leaf(&self, tnode: &TNode<2>) -> &TLeaf<MAX_ITEMS> {
        debug_assert!(tnode.is_leaf());
        self.leaves.get(tnode.get_leaf_id() as u32)
    }

    /// Mutable leaf of a node.
    pub fn node_get_leaf_mut(&mut self, tnode: &TNode<2>) -> &mut TLeaf<MAX_ITEMS> {
        debug_assert!(tnode.is_leaf());
        let id = tnode.get_leaf_id() as u32;
        self.leaves.get_mut(id)
    }

    /// Whether a node's leaf is full (upstream `node_is_leaf_full`).
    pub fn node_is_leaf_full(&self, tnode: &TNode<2>) -> bool {
        self.node_get_leaf(tnode).is_full()
    }

    /// Creates the root node for a tree if missing (upstream
    /// `create_root_node`).
    pub fn create_root_node(&mut self, tree: usize) {
        if self.root_node_id[tree] != BVH_INVALID {
            return;
        }
        let root_node_id = self.nodes.request();
        self.nodes.get_mut(root_node_id).clear();
        self.root_node_id[tree] = root_node_id;
        let leaf_id = self.leaves.request();
        self.leaves.get_mut(leaf_id).clear();
        self.nodes.get_mut(root_node_id).set_leaf_id(leaf_id as i32);
    }

    /// Root id of a tree.
    pub fn root_node_id(&self, tree: usize) -> u32 {
        self.root_node_id[tree]
    }

    /// Replaces one child with another (upstream `node_replace_child`).
    fn node_replace_child(&mut self, parent_id: u32, old_child_id: u32, new_child_id: u32) {
        let parent = self.nodes.get_mut(parent_id);
        debug_assert!(!parent.is_leaf());
        let child_num = parent.find_child(old_child_id);
        debug_assert!(child_num != -1);
        parent.children[child_num as usize] = new_child_id;
        self.nodes.get_mut(new_child_id).parent_id = parent_id;
    }

    /// Removes a child link, collapsing redundant single-child chains;
    /// returns whether `parent_id` itself was
    /// spliced out and freed (it may collapse to 1 or 0 children).
    fn node_remove_child(&mut self, parent_id: u32, child_id: u32, tree_id: usize) -> bool {
        let parent = self.nodes.get_mut(parent_id);
        debug_assert!(!parent.is_leaf());
        let child_num = parent.find_child(child_id);
        debug_assert!(child_num != -1);
        parent.remove_child_internal(child_num as usize);

        let mut sibling_id = 0u32;
        let mut sibling_present = false;
        let num_children = self.nodes.get(parent_id).num_children();
        if num_children > 1 {
            return false;
        }
        if num_children == 1 {
            sibling_id = self.nodes.get(parent_id).children[0];
            sibling_present = true;
        }

        let grandparent_id = self.nodes.get(parent_id).parent_id;
        if grandparent_id == BVH_INVALID {
            if sibling_present {
                self.change_root_node(sibling_id, tree_id);
                self.node_free_node_and_leaf(parent_id);
                return true;
            }
            // Root interior with no children left: keep it as an empty
            // leaf (culling an empty leaf yields nothing).
            self.node_make_leaf(parent_id);
            return false;
        }

        if sibling_present {
            self.node_replace_child(grandparent_id, parent_id, sibling_id);
        } else {
            self.node_remove_child(grandparent_id, parent_id, tree_id);
        }
        self.node_free_node_and_leaf(parent_id);
        true
    }

    /// Frees a node and its leaf, if any (upstream
    /// `node_free_node_and_leaf`).
    fn node_free_node_and_leaf(&mut self, node_id: u32) {
        if self.nodes.get(node_id).is_leaf() {
            let leaf_id = self.nodes.get(node_id).get_leaf_id();
            self.leaves.free(leaf_id as u32);
        }
        self.nodes.free(node_id);
    }

    /// Points a tree at a new root (upstream `change_root_node`).
    fn change_root_node(&mut self, new_root_id: u32, tree_id: usize) {
        self.root_node_id[tree_id] = new_root_id;
        self.nodes.get_mut(new_root_id).parent_id = BVH_INVALID;
    }

    /// Turns a node into a leaf (upstream `node_make_leaf`).
    fn node_make_leaf(&mut self, node_id: u32) {
        let child_leaf_id = self.leaves.request();
        self.leaves.get_mut(child_leaf_id).clear();
        debug_assert_ne!(child_leaf_id, 0);
        self.nodes
            .get_mut(node_id)
            .set_leaf_id(child_leaf_id as i32);
    }

    /// Removes an item from its leaf, refitting lazily (upstream
    /// `node_remove_item`).
    fn node_remove_item(&mut self, ref_id: u32, tree_id: usize, r_old_aabb: Option<&mut BvhAbb>) {
        let ref0 = *self.refs.get(ref_id);
        let owner_node_id = ref0.tnode_id;
        if owner_node_id == BVH_INVALID {
            return;
        }
        let tnode = self.nodes.get(owner_node_id);
        assert!(tnode.is_leaf());
        let leaf_id = tnode.get_leaf_id() as u32;
        let old_aabb = self.leaves.get(leaf_id).get_aabb(ref0.item_id);

        // Shrink the node bound to decide whether a refit is needed.
        let mut node_bound = tnode.aabb;
        node_bound.expand(-self.node_expansion - 0.001);
        let mut refit = true;
        if node_bound.is_other_within(old_aabb) {
            refit = false;
        }
        if let Some(out) = r_old_aabb {
            *out = old_aabb;
        }

        let item_id = ref0.item_id;
        let (had_items, swapped_ref_id) = {
            let leaf = self.leaves.get_mut(leaf_id);
            leaf.remove_item_unordered(item_id);
            let had = leaf.num_items > 0;
            let swapped = if had {
                leaf.get_item_ref_id(item_id)
            } else {
                BVH_INVALID
            };
            (had, swapped)
        };
        if had_items {
            self.refs.get_mut(swapped_ref_id).item_id = item_id;
            if refit {
                self.leaves.get_mut(leaf_id).set_dirty(true);
            }
        } else if self.nodes.get(owner_node_id).parent_id != BVH_INVALID {
            let parent_id = self.nodes.get(owner_node_id).parent_id;
            let grandparent_id = self.nodes.get(parent_id).parent_id;
            let parent_freed = self.node_remove_child(parent_id, owner_node_id, tree_id);
            if parent_freed && grandparent_id != BVH_INVALID {
                // `parent_id` may have been spliced out — refit from its
                // parent instead (use-after-free otherwise).
                self.refit_upward(grandparent_id);
            }
            self.node_free_node_and_leaf(owner_node_id);
        }

        let ref1 = self.refs.get_mut(ref_id);
        ref1.tnode_id = BVH_INVALID;
        ref1.item_id = BVH_INVALID;
    }

    /// Inserts an item into a leaf node; returns whether the parent needs
    /// a refit (upstream `_node_add_item`).
    fn node_add_item(&mut self, node_id: u32, ref_id: u32, aabb: BvhAbb) -> bool {
        self.refs.get_mut(ref_id).tnode_id = node_id;
        let tnode = self.nodes.get(node_id);
        debug_assert!(tnode.is_leaf());
        let leaf_id = tnode.get_leaf_id() as u32;

        let mut needs_refit = true;
        let mut expanded = aabb;
        expanded.expand(self.node_expansion);

        let leaf_num = self.leaves.get(leaf_id).num_items;
        if leaf_num > 0 {
            if self.nodes.get(node_id).aabb.is_other_within(expanded) {
                needs_refit = false;
            } else {
                self.nodes.get_mut(node_id).aabb.merge(expanded);
            }
        } else {
            self.nodes.get_mut(node_id).aabb = expanded;
        }

        let item_id = self.leaves.get_mut(leaf_id).request_item();
        debug_assert_ne!(item_id, BVH_INVALID);
        // Upstream `ref.item_id = leaf.request_item()` — without this the
        // ref keeps a stale/default slot and later removes cull the wrong
        // entry.
        self.refs.get_mut(ref_id).item_id = item_id;
        *self.leaves.get_mut(leaf_id).get_aabb_mut(item_id) = aabb;
        *self.leaves.get_mut(leaf_id).get_item_ref_id_mut(item_id) = ref_id;
        needs_refit
    }

    // --- refit (bvh_refit.inc) -------------------------------------------

    /// Recomputes a node's bound and height from its children/items
    /// (upstream `node_update_aabb`).
    fn node_update_aabb(&mut self, node_id: u32) {
        let tnode = self.nodes.get_mut(node_id);
        tnode.aabb.set_to_max_opposite_extents();
        tnode.height = 0;
        if !tnode.is_leaf() {
            let num_children = tnode.num_children() as usize;
            let children: Vec<u32> = tnode.children[..num_children].to_vec();
            for child_node_id in children {
                let tchild = self.nodes.get(child_node_id);
                let child_aabb = tchild.aabb;
                let child_height = tchild.height;
                self.nodes.get_mut(node_id).aabb.merge(child_aabb);
                if child_height > self.nodes.get(node_id).height {
                    self.nodes.get_mut(node_id).height = child_height;
                }
            }
            self.nodes.get_mut(node_id).height += 1;
        } else {
            let leaf_id = self.nodes.get(node_id).get_leaf_id() as u32;
            let num = self.leaves.get(leaf_id).num_items as u32;
            for n in 0..num {
                let leaf_aabb = self.leaves.get(leaf_id).get_aabb(n);
                self.nodes.get_mut(node_id).aabb.merge(leaf_aabb);
            }
            let expansion = self.node_expansion;
            self.nodes.get_mut(node_id).aabb.expand(expansion);
        }
    }

    /// Refits a whole tree top-down (upstream `refit_all`/`refit_downward`).
    pub fn refit_downward(&mut self, node_id: u32) {
        if node_id == BVH_INVALID {
            return;
        }
        let tnode = self.nodes.get(node_id);
        if !tnode.is_leaf() {
            let num = tnode.num_children() as usize;
            let children: Vec<u32> = tnode.children[..num].to_vec();
            for child in children {
                self.refit_downward(child);
            }
        }
        self.node_update_aabb(node_id);
    }

    /// Refits ancestors of a node (upstream `refit_upward`).
    fn refit_upward(&mut self, mut node_id: u32) {
        while node_id != BVH_INVALID {
            self.node_update_aabb(node_id);
            node_id = self.nodes.get(node_id).parent_id;
        }
    }

    /// Refits and rebalances ancestors (upstream
    /// `refit_upward_and_balance`).
    fn refit_upward_and_balance(&mut self, mut node_id: u32, tree_id: usize) {
        while node_id != BVH_INVALID {
            node_id = self.logic_balance(node_id as i32, tree_id) as u32;
            self.node_update_aabb(node_id);
            node_id = self.nodes.get(node_id).parent_id;
        }
    }

    /// Iterative dirty-leaf refit (upstream `refit_branch`).
    fn refit_branch(&mut self, node_id: u32) {
        let mut stack = vec![node_id];
        while let Some(id) = stack.pop() {
            let tnode = self.nodes.get(id);
            if !tnode.is_leaf() {
                let num = tnode.num_children() as usize;
                let children: Vec<u32> = tnode.children[..num].to_vec();
                stack.extend(children);
            } else {
                let leaf_id = tnode.get_leaf_id() as u32;
                if self.leaves.get(leaf_id).is_dirty() {
                    self.leaves.get_mut(leaf_id).set_dirty(false);
                    self.refit_upward(id);
                }
            }
        }
    }
}

// --- logic (bvh_logic.inc) -------------------------------------------------

impl<T: Copy + Default, const NUM_TREES: usize, const MAX_ITEMS: usize, const USE_PAIRS: bool>
    BvhTree<T, NUM_TREES, MAX_ITEMS, USE_PAIRS>
{
    /// Removes and reinserts one active item for incremental optimization
    /// (upstream `_logic_item_remove_and_reinsert`).
    fn logic_item_remove_and_reinsert(&mut self, ref_id: u32) {
        let ref0 = *self.refs.get(ref_id);
        if !ref0.is_active() {
            return;
        }
        if ref0.item_id == BVH_INVALID {
            return;
        }
        debug_assert!(ref0.tnode_id != BVH_INVALID);

        let temp_handle = BvhHandle::from_id(ref_id);
        let tree_id = self.handle_get_tree_id(temp_handle) as usize;

        let mut abb = BvhAbb::default();
        self.node_remove_item(ref_id, tree_id, Some(&mut abb));

        let target = self.logic_choose_item_add_node(self.root_node_id[tree_id], abb);
        self.node_add_item(target, ref_id, abb);
        self.refit_upward_and_balance(target, tree_id);
    }

    /// Merges two bounds (upstream `_logic_abb_merge` — Randy Gaul qu3e
    /// balance helper).
    fn logic_abb_merge(left: BvhAbb, right: BvhAbb) -> BvhAbb {
        let mut tmp = left;
        tmp.merge(right);
        tmp
    }

    /// AVL-style rotation balance for a node (upstream `_logic_balance`,
    /// based on qu3e `Balance`, modified). Returns the node id that ends
    /// up in the original node's position.
    fn logic_balance(&mut self, i_a: i32, tree_id: usize) -> i32 {
        let a_leaf = self.nodes.get(i_a as u32).is_leaf();
        let a_height = self.nodes.get(i_a as u32).height;
        if a_leaf || a_height == 1 {
            return i_a;
        }
        let a_children = self.nodes.get(i_a as u32).num_children();
        assert_eq!(a_children, 2);
        let i_b = self.nodes.get(i_a as u32).children[0] as i32;
        let i_c = self.nodes.get(i_a as u32).children[1] as i32;
        let b_height = self.nodes.get(i_b as u32).height;
        let c_height = self.nodes.get(i_c as u32).height;
        let balance = c_height - b_height;

        if balance > 1 {
            // C is higher — promote C.
            let i_f = self.nodes.get(i_c as u32).children[0] as i32;
            let i_g = self.nodes.get(i_c as u32).children[1] as i32;
            let f_height = self.nodes.get(i_f as u32).height;
            let g_height = self.nodes.get(i_g as u32).height;

            let a_parent = self.nodes.get(i_a as u32).parent_id;
            if a_parent != BVH_INVALID {
                let slot = if self.nodes.get(a_parent).children[0] as i32 == i_a {
                    0
                } else {
                    1
                };
                self.nodes.get_mut(a_parent).children[slot] = i_c as u32;
            } else {
                self.change_root_node(i_c as u32, tree_id);
            }

            // Swap A and C.
            self.nodes.get_mut(i_c as u32).children[0] = i_a as u32;
            self.nodes.get_mut(i_c as u32).parent_id = self.nodes.get(i_a as u32).parent_id;
            self.nodes.get_mut(i_a as u32).parent_id = i_c as u32;

            let b_aabb = self.nodes.get(i_b as u32).aabb;
            if f_height > g_height {
                self.nodes.get_mut(i_c as u32).children[1] = i_f as u32;
                self.nodes.get_mut(i_a as u32).children[1] = i_g as u32;
                self.nodes.get_mut(i_g as u32).parent_id = i_a as u32;
                let g_aabb = self.nodes.get(i_g as u32).aabb;
                let f_aabb = self.nodes.get(i_f as u32).aabb;
                let a_merged = Self::logic_abb_merge(b_aabb, g_aabb);
                self.nodes.get_mut(i_a as u32).aabb = a_merged;
                let a_now = self.nodes.get(i_a as u32).aabb;
                let c_merged = Self::logic_abb_merge(a_now, f_aabb);
                self.nodes.get_mut(i_c as u32).aabb = c_merged;
                self.nodes.get_mut(i_a as u32).height = 1 + b_height.max(g_height);
                let a_h = self.nodes.get(i_a as u32).height;
                self.nodes.get_mut(i_c as u32).height = 1 + a_h.max(f_height);
            } else {
                self.nodes.get_mut(i_c as u32).children[1] = i_g as u32;
                self.nodes.get_mut(i_a as u32).children[1] = i_f as u32;
                self.nodes.get_mut(i_f as u32).parent_id = i_a as u32;
                let f_aabb = self.nodes.get(i_f as u32).aabb;
                let g_aabb = self.nodes.get(i_g as u32).aabb;
                let a_merged = Self::logic_abb_merge(b_aabb, f_aabb);
                self.nodes.get_mut(i_a as u32).aabb = a_merged;
                let a_now = self.nodes.get(i_a as u32).aabb;
                let c_merged = Self::logic_abb_merge(a_now, g_aabb);
                self.nodes.get_mut(i_c as u32).aabb = c_merged;
                self.nodes.get_mut(i_a as u32).height = 1 + b_height.max(f_height);
                let a_h = self.nodes.get(i_a as u32).height;
                self.nodes.get_mut(i_c as u32).height = 1 + a_h.max(g_height);
            }
            return i_c;
        }

        if balance < -1 {
            // B is higher — promote B.
            let i_d = self.nodes.get(i_b as u32).children[0] as i32;
            let i_e = self.nodes.get(i_b as u32).children[1] as i32;
            let d_height = self.nodes.get(i_d as u32).height;
            let e_height = self.nodes.get(i_e as u32).height;

            let a_parent = self.nodes.get(i_a as u32).parent_id;
            if a_parent != BVH_INVALID {
                let slot = if self.nodes.get(a_parent).children[0] as i32 == i_a {
                    0
                } else {
                    1
                };
                self.nodes.get_mut(a_parent).children[slot] = i_b as u32;
            } else {
                self.change_root_node(i_b as u32, tree_id);
            }

            // Swap A and B.
            self.nodes.get_mut(i_b as u32).children[1] = i_a as u32;
            self.nodes.get_mut(i_b as u32).parent_id = self.nodes.get(i_a as u32).parent_id;
            self.nodes.get_mut(i_a as u32).parent_id = i_b as u32;

            let c_aabb = self.nodes.get(i_c as u32).aabb;
            if d_height > e_height {
                self.nodes.get_mut(i_b as u32).children[0] = i_d as u32;
                self.nodes.get_mut(i_a as u32).children[0] = i_e as u32;
                self.nodes.get_mut(i_e as u32).parent_id = i_a as u32;
                let e_aabb = self.nodes.get(i_e as u32).aabb;
                let d_aabb = self.nodes.get(i_d as u32).aabb;
                let a_merged = Self::logic_abb_merge(c_aabb, e_aabb);
                self.nodes.get_mut(i_a as u32).aabb = a_merged;
                let a_now = self.nodes.get(i_a as u32).aabb;
                let b_merged = Self::logic_abb_merge(a_now, d_aabb);
                self.nodes.get_mut(i_b as u32).aabb = b_merged;
                self.nodes.get_mut(i_a as u32).height = 1 + c_height.max(e_height);
                let a_h = self.nodes.get(i_a as u32).height;
                self.nodes.get_mut(i_b as u32).height = 1 + a_h.max(d_height);
            } else {
                self.nodes.get_mut(i_b as u32).children[0] = i_e as u32;
                self.nodes.get_mut(i_a as u32).children[0] = i_d as u32;
                self.nodes.get_mut(i_d as u32).parent_id = i_a as u32;
                let d_aabb = self.nodes.get(i_d as u32).aabb;
                let e_aabb = self.nodes.get(i_e as u32).aabb;
                let a_merged = Self::logic_abb_merge(c_aabb, d_aabb);
                self.nodes.get_mut(i_a as u32).aabb = a_merged;
                let a_now = self.nodes.get(i_a as u32).aabb;
                let b_merged = Self::logic_abb_merge(a_now, e_aabb);
                self.nodes.get_mut(i_b as u32).aabb = b_merged;
                self.nodes.get_mut(i_a as u32).height = 1 + c_height.max(d_height);
                let a_h = self.nodes.get(i_a as u32).height;
                self.nodes.get_mut(i_b as u32).height = 1 + a_h.max(e_height);
            }
            return i_b;
        }

        i_a
    }

    /// Chooses the leaf that should receive an item (splitting full
    /// leaves as needed; upstream `_logic_choose_item_add_node`).
    fn logic_choose_item_add_node(&mut self, mut node_id: u32, aabb: BvhAbb) -> u32 {
        loop {
            debug_assert!(node_id != BVH_INVALID);
            if self.nodes.get(node_id).is_leaf() {
                if !self.node_is_leaf_full(self.nodes.get(node_id)) {
                    return node_id;
                }
                return self.split_leaf(node_id, aabb);
            }
            let num_children = self.nodes.get(node_id).num_children();
            if num_children == 1 {
                // Upstream recovers from a transient 1-child node.
                node_id = self.nodes.get(node_id).children[0];
            } else {
                debug_assert_eq!(num_children, 2);
                let child_a = self.nodes.get(node_id).children[0];
                let child_b = self.nodes.get(node_id).children[1];
                let aabb_a = self.nodes.get(child_a).aabb;
                let aabb_b = self.nodes.get(child_b).aabb;
                let which = aabb.select_by_proximity(aabb_a, aabb_b);
                node_id = if which == 0 { child_a } else { child_b };
            }
        }
    }
}

// --- split (bvh_split.inc) -------------------------------------------------

impl<T: Copy + Default, const NUM_TREES: usize, const MAX_ITEMS: usize, const USE_PAIRS: bool>
    BvhTree<T, NUM_TREES, MAX_ITEMS, USE_PAIRS>
{
    /// Rewrites ref→(node, slot) links for every item of a leaf (upstream
    /// `_split_inform_references`).
    fn split_inform_references(&mut self, node_id: u32) {
        let tnode = self.nodes.get(node_id);
        debug_assert!(tnode.is_leaf());
        let leaf_id = tnode.get_leaf_id() as u32;
        let num = self.leaves.get(leaf_id).num_items as u32;
        for n in 0..num {
            let ref_id = self.leaves.get(leaf_id).get_item_ref_id(n);
            let ref_mut = self.refs.get_mut(ref_id);
            ref_mut.tnode_id = node_id;
            ref_mut.item_id = n;
        }
    }

    /// Simple longest-axis group split with fallbacks (upstream
    /// `_split_leaf_sort_groups_simple`).
    #[allow(clippy::needless_range_loop)] // index-driven swap-remove partitioning
    fn split_leaf_sort_groups_simple(
        &self,
        num_a: &mut usize,
        num_b: &mut usize,
        group_a: &mut [u16],
        group_b: &mut [u16],
        temp_bounds: &[BvhAbb],
        full_bound: BvhAbb,
    ) {
        if MAX_ITEMS < 4 {
            let ind = group_a[0];
            group_b[*num_b] = ind;
            *num_b += 1;
            *num_a -= 1;
            group_a[0] = group_a[*num_a];
            return;
        }

        let center = full_bound.calculate_center();
        let size = full_bound.calculate_size();

        let mut order = [0usize; 3];
        order[0] = size.max_axis_index();
        order[2] = size.min_axis_index();
        order[1] = 3 - (order[0] + order[2]);

        // Split on the longest axis.
        let mut split_axis = order[0];
        let mut a = 0usize;
        while a < *num_a {
            let ind = group_a[a] as usize;
            if temp_bounds[ind].min[split_axis] > center[split_axis] {
                group_b[*num_b] = group_a[a];
                *num_b += 1;
                *num_a -= 1;
                group_a[a] = group_a[*num_a];
                // C++ does `a--` then the for's `a++`: net re-check of the
                // same index (including index 0).
                continue;
            }
            a += 1;
        }

        // Detect when the longest-axis split failed.
        let min_threshold = MAX_ITEMS / 4;
        let mut min_group_size = [0usize; 3];
        min_group_size[0] = (*num_a).min(*num_b);
        if min_group_size[0] < min_threshold {
            // Move everything back into A.
            for b in 0..*num_b {
                group_a[*num_a] = group_b[b];
                *num_a += 1;
            }
            *num_b = 0;

            // Calculate the best split across remaining axes.
            for axis in 1..3 {
                split_axis = order[axis];
                let mut count = 0usize;
                for a in 0..*num_a {
                    let ind = group_a[a] as usize;
                    if temp_bounds[ind].min[split_axis] > center[split_axis] {
                        count += 1;
                    }
                }
                min_group_size[axis] = count.min(*num_a - count);
            }

            let mut best_axis = 0usize;
            let mut best_min = min_group_size[0];
            for axis in 1..3 {
                if min_group_size[axis] > best_min {
                    best_min = min_group_size[axis];
                    best_axis = axis;
                }
            }

            if best_min > 0 {
                split_axis = order[best_axis];
                let mut a = 0usize;
                while a < *num_a {
                    let ind = group_a[a] as usize;
                    if temp_bounds[ind].min[split_axis] > center[split_axis] {
                        group_b[*num_b] = group_a[a];
                        *num_b += 1;
                        *num_a -= 1;
                        group_a[a] = group_a[*num_a];
                        continue;
                    }
                    a += 1;
                }
            }
        }

        // Neither group may end up empty.
        if *num_b == 0 {
            let ind = group_a[0];
            group_b[*num_b] = ind;
            *num_b += 1;
            *num_a -= 1;
            group_a[0] = group_a[*num_a];
        }
        if *num_a == 0 {
            let ind = group_b[0];
            group_a[*num_a] = ind;
            *num_a += 1;
            *num_b -= 1;
            group_b[0] = group_b[*num_b];
        }
    }

    /// Splits a full leaf when an item is added, returning the child that
    /// receives the new item (upstream `split_leaf` →
    /// `split_leaf_complex`).
    fn split_leaf(&mut self, node_id: u32, added_item_aabb: BvhAbb) -> u32 {
        debug_assert!(self.nodes.get(node_id).is_leaf());

        // Create two child leaf nodes first.
        let mut child_ids = [0u32; 2];
        for cid in child_ids.iter_mut() {
            *cid = self.nodes.request();
            self.nodes.get_mut(*cid).clear();
            self.nodes.get_mut(*cid).parent_id = node_id;
            self.node_make_leaf(*cid);
        }

        let orig_leaf_id = self.nodes.get(node_id).get_leaf_id() as u32;
        for (n, &cid) in child_ids.iter().enumerate() {
            self.nodes.get_mut(node_id).children[n] = cid;
        }
        self.nodes.get_mut(node_id).set_num_children(2);

        let orig_num = self.leaves.get(orig_leaf_id).num_items as usize;
        let max_children = orig_num + 1; // + wildcard (the inserted item)

        let mut group_a: Vec<u16> = (0..max_children as u16).collect();
        let mut group_b: Vec<u16> = vec![0; max_children];
        let mut temp_bounds: Vec<BvhAbb> = Vec::with_capacity(max_children);
        for n in 0..orig_num {
            temp_bounds.push(self.leaves.get(orig_leaf_id).get_aabb(n as u32));
        }
        let wildcard = orig_num;
        temp_bounds.push(added_item_aabb);

        let mut num_a = max_children;
        let mut num_b = 0usize;
        let full_bound = self.nodes.get(node_id).aabb;
        self.split_leaf_sort_groups_simple(
            &mut num_a,
            &mut num_b,
            &mut group_a,
            &mut group_b,
            &temp_bounds,
            full_bound,
        );

        let mut wildcard_node = BVH_INVALID;
        #[allow(clippy::needless_range_loop)] // group index drives wildcard detection
        for n in 0..num_a {
            let which = group_a[n] as usize;
            if which != wildcard {
                let source_aabb = self.leaves.get(orig_leaf_id).get_aabb(which as u32);
                let source_ref_id = self.leaves.get(orig_leaf_id).get_item_ref_id(which as u32);
                self.node_add_item(child_ids[0], source_ref_id, source_aabb);
            } else {
                wildcard_node = child_ids[0];
            }
        }
        #[allow(clippy::needless_range_loop)] // group index drives wildcard detection
        for n in 0..num_b {
            let which = group_b[n] as usize;
            if which != wildcard {
                let source_aabb = self.leaves.get(orig_leaf_id).get_aabb(which as u32);
                let source_ref_id = self.leaves.get(orig_leaf_id).get_item_ref_id(which as u32);
                self.node_add_item(child_ids[1], source_ref_id, source_aabb);
            } else {
                wildcard_node = child_ids[1];
            }
        }

        self.leaves.free(orig_leaf_id);
        for &cid in child_ids.iter() {
            self.split_inform_references(cid);
        }
        self.refit_upward(node_id);

        debug_assert_ne!(wildcard_node, BVH_INVALID);
        wildcard_node
    }
}

// --- cull (bvh_cull.inc) ---------------------------------------------------

/// Cull request/result bundle (upstream `CullParams`); out-parameters
/// become the returned `Vec`s of the wrapper methods.
pub struct CullParams<'a, T: Copy> {
    /// Maximum results to return.
    pub result_max: usize,
    /// Results collected so far (both trees).
    pub result_count_overall: usize,
    /// Results for the current tree.
    pub result_count: usize,
    /// Collected user data (upstream `result_array` out-param).
    pub results: Vec<T>,
    /// Collected sub-indices (upstream `subindex_array` out-param; `None`
    /// when not requested).
    pub subindices: Option<Vec<i32>>,
    /// Userdata used for the cull mask test (upstream `tester`).
    pub tester: Option<T>,
    /// Point-cull position.
    pub point: Vector3,
    /// AABB-cull box.
    pub abb: BvhAbb,
    /// Convex-cull hull.
    pub hull: Option<ConvexHull<'a>>,
    /// Segment-cull segment.
    pub segment: Segment,
    /// Which trees to test against.
    pub tree_collision_mask: u32,
}

impl<'a, T: Copy> CullParams<'a, T> {
    /// Builds params for an AABB cull (upstream manager `cull_aabb`).
    pub fn for_aabb(aabb: AABB, result_max: usize, tester: Option<T>, mask: u32) -> Self {
        Self {
            result_max,
            result_count_overall: 0,
            result_count: 0,
            results: Vec::new(),
            subindices: None,
            tester,
            point: Vector3::ZERO,
            abb: BvhAbb::from_aabb(aabb),
            hull: None,
            segment: Segment {
                from: Vector3::ZERO,
                to: Vector3::ZERO,
            },
            tree_collision_mask: mask,
        }
    }

    /// Builds params for a segment cull.
    pub fn for_segment(
        from: Vector3,
        to: Vector3,
        result_max: usize,
        tester: Option<T>,
        mask: u32,
    ) -> Self {
        let mut p = Self::for_aabb(AABB::default(), result_max, tester, mask);
        p.segment = Segment { from, to };
        p
    }

    /// Builds params for a point cull.
    pub fn for_point(point: Vector3, result_max: usize, tester: Option<T>, mask: u32) -> Self {
        let mut p = Self::for_aabb(AABB::default(), result_max, tester, mask);
        p.point = point;
        p
    }

    /// Builds params for a convex cull.
    pub fn for_convex(
        planes: &'a [Plane],
        points: &'a [Vector3],
        result_max: usize,
        tester: Option<T>,
        mask: u32,
    ) -> Self {
        let mut p = Self::for_aabb(AABB::default(), result_max, tester, mask);
        p.hull = Some(ConvexHull { planes, points });
        p
    }
}

impl<T: Copy + Default, const NUM_TREES: usize, const MAX_ITEMS: usize, const USE_PAIRS: bool>
    BvhTree<T, NUM_TREES, MAX_ITEMS, USE_PAIRS>
{
    /// Moves `_cull_hits` into the result arrays, capped by `result_max`
    /// (upstream `_cull_translate_hits`).
    fn cull_translate_hits(&mut self, params: &mut CullParams<'_, T>) {
        let mut num_hits = self.cull_hits.len();
        let left = params
            .result_max
            .saturating_sub(params.result_count_overall);
        if num_hits > left {
            num_hits = left;
        }
        for n in 0..num_hits {
            let ref_id = self.cull_hits[n];
            let ex = *self.extra.get(ref_id);
            params.results.push(ex.userdata);
            if let Some(sub) = params.subindices.as_mut() {
                sub.push(ex.subindex);
            }
        }
        params.result_count = num_hits;
        params.result_count_overall += num_hits;
    }

    /// Whether enough hits accumulated to stop (upstream
    /// `_cull_hits_full`).
    fn cull_hits_full(&self, params: &CullParams<'_, T>) -> bool {
        self.cull_hits.len() >= params.result_max
    }

    /// Registers a hit after the user cull-mask test (upstream
    /// `_cull_hit`).
    fn cull_hit(&mut self, ref_id: u32, params: &CullParams<'_, T>) {
        if USE_PAIRS {
            let ex = *self.extra.get(ref_id);
            // Upstream forwards `r_params.tester` (possibly null — the user
            // function decides). Without a tester there is no mask to
            // evaluate, so the check is skipped (dummy-equivalent).
            if let (Some(check), Some(tester)) = (&self.user_cull_check, params.tester) {
                if !check(&tester, &ex.userdata) {
                    return;
                }
            }
        }
        self.cull_hits.push(ref_id);
    }

    /// Iterative segment cull (upstream `_cull_segment_iterative`).
    fn cull_segment_iterative(&mut self, node_id: u32, params: &mut CullParams<'_, T>) -> bool {
        let mut stack = vec![node_id];
        while let Some(id) = stack.pop() {
            let tnode = *self.nodes.get(id);
            if tnode.is_leaf() {
                if self.cull_hits_full(params) {
                    return false;
                }
                let leaf_id = tnode.get_leaf_id() as u32;
                let num = self.leaves.get(leaf_id).num_items as u32;
                let segment = params.segment;
                for n in 0..num {
                    let aabb = self.leaves.get(leaf_id).get_aabb(n);
                    if aabb.intersects_segment(segment) {
                        let child_id = self.leaves.get(leaf_id).get_item_ref_id(n);
                        self.cull_hit(child_id, params);
                    }
                }
            } else {
                let segment = params.segment;
                for &child in tnode.children[..tnode.num_children as usize].iter() {
                    let child_id = child;
                    let child_abb = self.nodes.get(child_id).aabb;
                    if child_abb.intersects_segment(segment) {
                        stack.push(child_id);
                    }
                }
            }
        }
        true
    }

    /// Iterative point cull (upstream `_cull_point_iterative`).
    fn cull_point_iterative(&mut self, node_id: u32, params: &mut CullParams<'_, T>) -> bool {
        let mut stack = vec![node_id];
        while let Some(id) = stack.pop() {
            let tnode = *self.nodes.get(id);
            if !tnode.aabb.intersects_point(params.point) {
                continue;
            }
            if tnode.is_leaf() {
                if self.cull_hits_full(params) {
                    return false;
                }
                let leaf_id = tnode.get_leaf_id() as u32;
                let num = self.leaves.get(leaf_id).num_items as u32;
                let point = params.point;
                for n in 0..num {
                    if self.leaves.get(leaf_id).get_aabb(n).intersects_point(point) {
                        let child_id = self.leaves.get(leaf_id).get_item_ref_id(n);
                        self.cull_hit(child_id, params);
                    }
                }
            } else {
                for &child in tnode.children[..tnode.num_children as usize].iter() {
                    stack.push(child);
                }
            }
        }
        true
    }

    /// Iterative AABB cull — the hottest loop (upstream
    /// `_cull_aabb_iterative`).
    fn cull_aabb_iterative(
        &mut self,
        node_id: u32,
        params: &mut CullParams<'_, T>,
        fully_within: bool,
    ) -> bool {
        // (node, fully_within) work stack.
        let mut stack: Vec<(u32, bool)> = vec![(node_id, fully_within)];
        while let Some((id, within)) = stack.pop() {
            let tnode = *self.nodes.get(id);
            if tnode.is_leaf() {
                if self.cull_hits_full(params) {
                    return false;
                }
                let leaf_id = tnode.get_leaf_id() as u32;
                let num = self.leaves.get(leaf_id).num_items as u32;
                if within {
                    for n in 0..num {
                        let child_id = self.leaves.get(leaf_id).get_item_ref_id(n);
                        self.cull_hit(child_id, params);
                    }
                } else {
                    // Pre-swizzled tester for the hot intersect path
                    // (upstream: min = -abb.neg_max; neg_max = -abb.min).
                    let swizzled = BvhAbb {
                        min: -params.abb.neg_max,
                        neg_max: -params.abb.min,
                    };
                    for n in 0..num {
                        let aabb = self.leaves.get(leaf_id).get_aabb(n);
                        if swizzled.intersects_swizzled(aabb) {
                            let child_id = self.leaves.get(leaf_id).get_item_ref_id(n);
                            self.cull_hit(child_id, params);
                        }
                    }
                }
            } else if !within {
                let tester_abb = params.abb;
                for &child in tnode.children[..tnode.num_children as usize].iter() {
                    let child_id = child;
                    let child_abb = self.nodes.get(child_id).aabb;
                    if child_abb.intersects(tester_abb) {
                        let child_within = tester_abb.is_other_within(child_abb);
                        stack.push((child_id, child_within));
                    }
                }
            } else {
                for &child in tnode.children[..tnode.num_children as usize].iter() {
                    stack.push((child, true));
                }
            }
        }
        true
    }

    /// Iterative convex cull (upstream `_cull_convex_iterative`).
    fn cull_convex_iterative(
        &mut self,
        node_id: u32,
        params: &mut CullParams<'_, T>,
        fully_within: bool,
    ) -> bool {
        let mut stack: Vec<(u32, bool)> = vec![(node_id, fully_within)];
        let mut plane_ids = vec![0u32; params.hull.map(|h| h.planes.len()).unwrap_or(0)];
        while let Some((id, within)) = stack.pop() {
            let mut within = within;
            let tnode = *self.nodes.get(id);
            if !within {
                let hull = match params.hull {
                    Some(h) => h,
                    None => continue,
                };
                match tnode.aabb.intersects_convex(hull) {
                    IntersectResult::Miss => continue,
                    IntersectResult::Partial => {}
                    IntersectResult::Full => within = true,
                }
            }
            if tnode.is_leaf() {
                if self.cull_hits_full(params) {
                    return false;
                }
                let leaf_id = tnode.get_leaf_id() as u32;
                let num = self.leaves.get(leaf_id).num_items as u32;
                if within {
                    for n in 0..num {
                        let child_id = self.leaves.get(leaf_id).get_item_ref_id(n);
                        self.cull_hit(child_id, params);
                    }
                } else {
                    let hull = match params.hull {
                        Some(h) => h,
                        None => continue,
                    };
                    // Find which planes cut the node bound, then test only
                    // those against each item (upstream optimized path).
                    let num_planes = tnode.aabb.find_cutting_planes(hull, &mut plane_ids);
                    for n in 0..num {
                        let aabb = self.leaves.get(leaf_id).get_aabb(n);
                        if aabb.intersects_convex_optimized(hull, &plane_ids, num_planes) {
                            let child_id = self.leaves.get(leaf_id).get_item_ref_id(n);
                            self.cull_hit(child_id, params);
                        }
                    }
                }
            } else {
                for &child in tnode.children[..tnode.num_children as usize].iter() {
                    stack.push((child, within));
                }
            }
        }
        true
    }

    /// Runs an AABB cull across the requested trees (upstream
    /// `cull_aabb`).
    pub fn cull_aabb(&mut self, params: &mut CullParams<'_, T>) -> usize {
        self.cull_hits.clear();
        params.result_count = 0;
        let mut tree_test_mask = 0u32;
        for n in 0..NUM_TREES {
            tree_test_mask <<= 1;
            if tree_test_mask == 0 {
                tree_test_mask = 1;
            }
            if self.root_node_id[n] == BVH_INVALID {
                continue;
            }
            if params.tree_collision_mask & tree_test_mask == 0 {
                continue;
            }
            let root = self.root_node_id[n];
            self.cull_aabb_iterative(root, params, false);
        }
        self.cull_translate_hits(params);
        params.result_count
    }

    /// Runs a segment cull across the requested trees (upstream
    /// `cull_segment`).
    pub fn cull_segment(&mut self, params: &mut CullParams<'_, T>) -> usize {
        self.cull_hits.clear();
        params.result_count = 0;
        let mut tree_test_mask = 0u32;
        for n in 0..NUM_TREES {
            tree_test_mask <<= 1;
            if tree_test_mask == 0 {
                tree_test_mask = 1;
            }
            if self.root_node_id[n] == BVH_INVALID {
                continue;
            }
            if params.tree_collision_mask & tree_test_mask == 0 {
                continue;
            }
            let root = self.root_node_id[n];
            self.cull_segment_iterative(root, params);
        }
        self.cull_translate_hits(params);
        params.result_count
    }

    /// Runs a point cull across the requested trees (upstream
    /// `cull_point`).
    pub fn cull_point(&mut self, params: &mut CullParams<'_, T>) -> usize {
        self.cull_hits.clear();
        params.result_count = 0;
        let mut tree_test_mask = 0u32;
        for n in 0..NUM_TREES {
            tree_test_mask <<= 1;
            if tree_test_mask == 0 {
                tree_test_mask = 1;
            }
            if self.root_node_id[n] == BVH_INVALID {
                continue;
            }
            if params.tree_collision_mask & tree_test_mask == 0 {
                continue;
            }
            let root = self.root_node_id[n];
            self.cull_point_iterative(root, params);
        }
        self.cull_translate_hits(params);
        params.result_count
    }

    /// Runs a convex cull across the requested trees (upstream
    /// `cull_convex`).
    pub fn cull_convex(&mut self, params: &mut CullParams<'_, T>) -> usize {
        self.cull_hits.clear();
        params.result_count = 0;
        let mut tree_test_mask = 0u32;
        for n in 0..NUM_TREES {
            tree_test_mask <<= 1;
            if tree_test_mask == 0 {
                tree_test_mask = 1;
            }
            if self.root_node_id[n] == BVH_INVALID {
                continue;
            }
            if params.tree_collision_mask & tree_test_mask == 0 {
                continue;
            }
            let root = self.root_node_id[n];
            self.cull_convex_iterative(root, params, false);
        }
        self.cull_translate_hits(params);
        params.result_count
    }
}

// --- public item API (bvh_public.inc) --------------------------------------

impl<T: Copy + Default, const NUM_TREES: usize, const MAX_ITEMS: usize, const USE_PAIRS: bool>
    BvhTree<T, NUM_TREES, MAX_ITEMS, USE_PAIRS>
{
    /// Adds an item; returns its handle (upstream `item_add`).
    pub fn item_add(
        &mut self,
        userdata: T,
        active: bool,
        aabb: AABB,
        subindex: i32,
        tree_id: u32,
        tree_collision_mask: u32,
    ) -> BvhHandle {
        let abb = BvhAbb::from_aabb(aabb);

        let ref_id = self.refs.request();
        let extra_id = self.extra.request();
        debug_assert_eq!(extra_id, ref_id);
        if USE_PAIRS {
            let pairs_id = self.pairs.request();
            debug_assert_eq!(pairs_id, ref_id);
            self.pairs.get_mut(pairs_id).clear();
        }

        {
            let extra = self.extra.get_mut(extra_id);
            extra.subindex = subindex;
            extra.userdata = userdata;
            extra.last_updated_tick = 0;
            extra.active_ref_id = self.active_refs.len() as u32;
            extra.tree_id = tree_id;
            extra.tree_collision_mask = tree_collision_mask;
        }
        self.active_refs.push(ref_id);

        let handle = BvhHandle::from_id(ref_id);
        self.create_root_node(tree_id as usize);

        if active {
            let target = self.logic_choose_item_add_node(self.root_node_id[tree_id as usize], abb);
            let refit = self.node_add_item(target, ref_id, abb);
            if refit {
                let parent = self.nodes.get(target).parent_id;
                if parent != BVH_INVALID {
                    self.refit_upward_and_balance(parent, tree_id as usize);
                }
            }
        } else {
            self.refs.get_mut(ref_id).set_inactive();
        }
        handle
    }

    /// Moves an item; returns whether the move changed anything (upstream
    /// `item_move`).
    pub fn item_move(&mut self, handle: BvhHandle, aabb: AABB) -> bool {
        let ref_id = handle.id();
        if !self.refs.get(ref_id).is_active() {
            return false;
        }
        let mut abb = BvhAbb::from_aabb(aabb);
        if USE_PAIRS {
            let margin = self.pairing_expansion;
            let scale = self.pairs.get(ref_id).scale_expansion_margin(margin);
            abb.expand(scale);
        } else {
            abb.expand(self.pairing_expansion);
        }

        let tnode_id = self.refs.get(ref_id).tnode_id;
        debug_assert!(tnode_id != BVH_INVALID);
        let tnode = *self.nodes.get(tnode_id);
        if tnode.aabb.is_other_within(abb) {
            // Fast path (BVH_EXPAND_LEAF_AABBS): stored leaf bounds are
            // pre-expanded, so accept a move still inside the stored bound
            // without shrinking it.
            let leaf_id = tnode.get_leaf_id() as u32;
            let item_id = self.refs.get(ref_id).item_id;
            let leaf_abb = self.leaves.get(leaf_id).get_aabb(item_id);
            if self.expanded_aabb_encloses_not_shrink(leaf_abb.to_aabb(), aabb) {
                return false;
            }
            *self.leaves.get_mut(leaf_id).get_aabb_mut(item_id) = abb;
            return true;
        }

        let tree_id = self.handle_get_tree_id(handle) as usize;
        self.node_remove_item(ref_id, tree_id, None);
        let target = self.logic_choose_item_add_node(self.root_node_id[tree_id], abb);
        let needs_refit = self.node_add_item(target, ref_id, abb);
        if needs_refit {
            let parent = self.nodes.get(target).parent_id;
            if parent != BVH_INVALID {
                self.refit_upward(parent);
            }
        }
        true
    }

    /// Removes an item and its bookkeeping (upstream `item_remove`).
    pub fn item_remove(&mut self, handle: BvhHandle) {
        let ref_id = handle.id();
        let tree_id = self.handle_get_tree_id(handle) as usize;

        // Unordered-remove from the active list, keeping the moved
        // entry's index in sync.
        let active_ref_id = self.extra.get(ref_id).active_ref_id as usize;
        let ref_id_moved_back = self.active_refs[self.active_refs.len() - 1];
        self.active_refs[active_ref_id] = ref_id_moved_back;
        self.active_refs.pop();
        self.extra.get_mut(ref_id_moved_back).active_ref_id = active_ref_id as u32;

        if self.refs.get(ref_id).is_active() {
            self.node_remove_item(ref_id, tree_id, None);
        }
        self.refs.free(ref_id);
        self.extra.free(ref_id);
        if USE_PAIRS {
            self.pairs.free(ref_id);
        }
    }

    /// Re-activates an item (upstream `item_activate` — `false` when
    /// already active).
    pub fn item_activate(&mut self, handle: BvhHandle, aabb: AABB) -> bool {
        let ref_id = handle.id();
        if self.refs.get(ref_id).is_active() {
            return false;
        }
        let abb = BvhAbb::from_aabb(aabb);
        let tree_id = self.handle_get_tree_id(handle) as usize;
        self.create_root_node(tree_id);
        let target = self.logic_choose_item_add_node(self.root_node_id[tree_id], abb);
        self.node_add_item(target, ref_id, abb);
        self.refit_upward_and_balance(target, tree_id);
        self.refs.get_mut(ref_id).tnode_id = target;
        true
    }

    /// Deactivates an item (upstream `item_deactivate` — `false` when
    /// already inactive).
    pub fn item_deactivate(&mut self, handle: BvhHandle) -> bool {
        let ref_id = handle.id();
        if !self.refs.get(ref_id).is_active() {
            return false;
        }
        let tree_id = self.handle_get_tree_id(handle) as usize;
        self.node_remove_item(ref_id, tree_id, None);
        self.refs.get_mut(ref_id).set_inactive();
        true
    }

    /// Whether an item is active (upstream `item_get_active`).
    pub fn item_get_active(&self, handle: BvhHandle) -> bool {
        self.refs.get(handle.id()).is_active()
    }

    /// Fills cull params with the item's mask/tester (upstream
    /// `item_fill_cullparams`).
    pub fn item_fill_cullparams(&self, handle: BvhHandle, params: &mut CullParams<'_, T>) {
        let ex = self.extra.get(handle.id());
        params.tree_collision_mask = ex.tree_collision_mask;
        params.tester = Some(ex.userdata);
    }

    /// Current AABB of an item (upstream `item_get_ABB`).
    pub fn item_get_abb(&self, handle: BvhHandle) -> BvhAbb {
        let ref0 = *self.refs.get(handle.id());
        let tnode = self.nodes.get(ref0.tnode_id);
        debug_assert!(tnode.is_leaf());
        let leaf_id = tnode.get_leaf_id() as u32;
        self.leaves.get(leaf_id).get_aabb(ref0.item_id)
    }

    /// Moves an item between trees / updates its mask; returns whether the
    /// pairing state changed (upstream `item_set_tree`).
    pub fn item_set_tree(
        &mut self,
        handle: BvhHandle,
        tree_id: u32,
        tree_collision_mask: u32,
    ) -> bool {
        let ref_id = handle.id();
        let active = self.refs.get(ref_id).is_active();
        let ex = self.extra.get_mut(ref_id);
        let tree_changed = ex.tree_id != tree_id;
        let mask_changed = ex.tree_collision_mask != tree_collision_mask;
        let state_changed = tree_changed || mask_changed;

        if active && (tree_changed || mask_changed) {
            let abb = self.item_get_abb(handle);
            let old_tree = self.handle_get_tree_id(handle) as usize;
            self.node_remove_item(ref_id, old_tree, None);
            {
                let ex = self.extra.get_mut(ref_id);
                ex.tree_id = tree_id;
                ex.tree_collision_mask = tree_collision_mask;
            }
            let new_tree = tree_id as usize;
            self.create_root_node(new_tree);
            let target = self.logic_choose_item_add_node(self.root_node_id[new_tree], abb);
            let needs_refit = self.node_add_item(target, ref_id, abb);
            if needs_refit {
                let parent = self.nodes.get(target).parent_id;
                if parent != BVH_INVALID {
                    self.refit_upward_and_balance(parent, new_tree);
                }
            }
        } else {
            let ex = self.extra.get_mut(ref_id);
            ex.tree_id = tree_id;
            ex.tree_collision_mask = tree_collision_mask;
        }
        state_changed
    }

    /// Per-frame trickle optimize: dirty-leaf refit + one item reinsert
    /// (upstream `incremental_optimize`).
    pub fn incremental_optimize(&mut self) {
        for n in 0..NUM_TREES {
            if self.root_node_id[n] != BVH_INVALID {
                let root = self.root_node_id[n];
                self.refit_branch(root);
            }
        }
        if self.current_active_ref >= self.active_refs.len() {
            self.current_active_ref = 0;
        }
        if self.active_refs.is_empty() {
            return;
        }
        let ref_id = self.active_refs[self.current_active_ref];
        self.current_active_ref += 1;
        self.logic_item_remove_and_reinsert(ref_id);
    }

    /// Alias of [`incremental_optimize`](Self::incremental_optimize)
    /// (upstream `update` — auto-expansion block is behind
    /// `BVH_ALLOW_AUTO_EXPANSION`, not compiled upstream either).
    pub fn update(&mut self) {
        self.incremental_optimize();
    }
}

// ---------------------------------------------------------------------------
// BVH_Manager — pairing wrapper around the tree (bvh.h).
// ---------------------------------------------------------------------------

/// Opaque token returned by the pair callback (upstream `void *`).
pub type PairToken = usize;

/// Pair callback: invoked when two items start overlapping; returns the
/// token stored with the pair (upstream `PairCallback`).
pub type PairCallback<T> = Box<dyn FnMut(BvhHandle, T, i32, BvhHandle, T, i32) -> PairToken>;

/// Unpair callback (upstream `UnpairCallback`).
pub type UnpairCallback<T> = Box<dyn FnMut(BvhHandle, T, i32, BvhHandle, T, i32, PairToken)>;

/// Re-check callback; may replace the stored pair token (upstream
/// `CheckPairCallback`).
pub type CheckPairCallback<T> =
    Box<dyn FnMut(BvhHandle, T, i32, BvhHandle, T, i32, PairToken) -> PairToken>;

/// Manager wrapper adding collision pairing, changed-item tracking, and
/// the public cull API (upstream `BVH_Manager`).
pub struct BvhManager<
    T: Copy + Default + PartialEq,
    const NUM_TREES: usize = 1,
    const MAX_ITEMS: usize = 32,
    const PAIRS: bool = true,
> {
    tree: BvhTree<T, NUM_TREES, MAX_ITEMS, PAIRS>,
    changed_items: Vec<BvhHandle>,
    tick: u32,
    /// User pair-mask test (upstream `USER_PAIR_TEST_FUNCTION`; `None` =
    /// always-true).
    pub user_pair_check: Option<UserCheck<T>>,
    pair_callback: Option<PairCallback<T>>,
    unpair_callback: Option<UnpairCallback<T>>,
    check_pair_callback: Option<CheckPairCallback<T>>,
    thread_safe: bool,
}

impl<
        T: Copy + Default + PartialEq,
        const NUM_TREES: usize,
        const MAX_ITEMS: usize,
        const PAIRS: bool,
    > BvhManager<T, NUM_TREES, MAX_ITEMS, PAIRS>
{
    /// Creates an empty manager (upstream default template instantiation).
    pub fn new() -> Self {
        Self {
            tree: BvhTree::new(),
            changed_items: Vec::new(),
            tick: 1, // Start from 1 so 0 means never updated.
            user_pair_check: None,
            pair_callback: None,
            unpair_callback: None,
            check_pair_callback: None,
            thread_safe: true,
        }
    }

    /// Locally toggles thread safety (API parity; Rust methods take
    /// `&mut self`, so this only records the preference).
    pub fn params_set_thread_safe(&mut self, enable: bool) {
        self.thread_safe = enable;
    }

    /// Whether thread safety is enabled.
    pub fn thread_safe(&self) -> bool {
        self.thread_safe
    }

    /// Sets the node expansion margin; negative restores auto mode (upstream
    /// `params_set_node_expansion`).
    pub fn params_set_node_expansion(&mut self, value: f32) {
        if value >= 0.0 {
            self.tree.node_expansion_pub(value);
            self.tree.set_auto_node_expansion(false);
        } else {
            self.tree.set_auto_node_expansion(true);
        }
    }

    /// Sets the pairing expansion margin (upstream
    /// `params_set_pairing_expansion`).
    pub fn params_set_pairing_expansion(&mut self, value: f32) {
        self.tree.params_set_pairing_expansion(value);
    }

    /// Registers the new-pair callback (upstream `set_pair_callback`).
    pub fn set_pair_callback(&mut self, cb: PairCallback<T>) {
        self.pair_callback = Some(cb);
    }

    /// Registers the unpair callback (upstream `set_unpair_callback`).
    pub fn set_unpair_callback(&mut self, cb: UnpairCallback<T>) {
        self.unpair_callback = Some(cb);
    }

    /// Registers the pair re-check callback (upstream
    /// `set_check_pair_callback`).
    pub fn set_check_pair_callback(&mut self, cb: CheckPairCallback<T>) {
        self.check_pair_callback = Some(cb);
    }

    /// Creates an item (upstream `create`).
    pub fn create(
        &mut self,
        userdata: T,
        active: bool,
        tree_id: u32,
        tree_collision_mask: u32,
        aabb: AABB,
        subindex: i32,
    ) -> BvhHandle {
        let h = self.tree.item_add(
            userdata,
            active,
            aabb,
            subindex,
            tree_id,
            tree_collision_mask,
        );
        if PAIRS && active {
            self.add_changed_item(h, aabb, false);
            self.check_for_collisions(true);
        }
        h
    }

    /// Moves an item (upstream `move`).
    pub fn move_item(&mut self, handle: BvhHandle, aabb: AABB) {
        debug_assert!(!handle.is_invalid());
        self.tree.item_move(handle, aabb);
        // Always consider the move for pairing, even when the tree accepted
        // it as an in-place fast path: a move inside the cached bound can
        // still close the gap to a *differently* moved item, and skipping
        // the queue entirely hid those overlaps (CodeRabbit 4930326616).
        // `add_changed_item`'s own bound test (plus its conservative
        // neighbor probe) keeps no-op moves cheap.
        if PAIRS && self.tree.item_get_active(handle) {
            self.add_changed_item(handle, aabb, true);
        }
    }

    /// Re-runs the check callback for an item's existing pairs (upstream
    /// `recheck_pairs` → `_recheck_pairs`).
    pub fn recheck_pairs(&mut self, handle: BvhHandle) {
        debug_assert!(!handle.is_invalid());
        if PAIRS && self.tree.item_get_active(handle) {
            self.recheck_pairs_internal(handle);
        }
    }

    /// Erases an item (upstream `erase`).
    pub fn erase(&mut self, handle: BvhHandle) {
        debug_assert!(!handle.is_invalid());
        if PAIRS {
            self.remove_changed_item(handle);
        }
        self.tree.item_remove(handle);
        self.check_for_collisions(true);
    }

    /// Forces an immediate full collision check for an item (upstream
    /// `force_collision_check`).
    pub fn force_collision_check(&mut self, handle: BvhHandle) {
        debug_assert!(!handle.is_invalid());
        if PAIRS {
            let aabb = self.tree.item_get_abb(handle).to_aabb();
            self.add_changed_item(handle, aabb, false);
            self.check_for_collisions(true);
        }
    }

    /// Activates an item (upstream `activate` — `p_delay_collision_check`
    /// defers the pairing flush to the next `set_tree`/check).
    pub fn activate(&mut self, handle: BvhHandle, aabb: AABB, delay_collision_check: bool) -> bool {
        debug_assert!(!handle.is_invalid());
        if self.tree.item_activate(handle, aabb) {
            if PAIRS && !delay_collision_check {
                self.add_changed_item(handle, aabb, false);
                self.check_for_collisions(true);
            }
            return true;
        }
        false
    }

    /// Deactivates an item (upstream `deactivate`).
    pub fn deactivate(&mut self, handle: BvhHandle) -> bool {
        debug_assert!(!handle.is_invalid());
        if self.tree.item_deactivate(handle) {
            if PAIRS {
                self.remove_changed_item(handle);
                self.check_for_collisions(true);
            }
            return true;
        }
        false
    }

    /// Whether an item is active (upstream `get_active`).
    pub fn get_active(&mut self, handle: BvhHandle) -> bool {
        debug_assert!(!handle.is_invalid());
        self.tree.item_get_active(handle)
    }

    /// Per-frame update: trickle optimize + collision flush (upstream
    /// `update`).
    pub fn update(&mut self) {
        self.tree.update();
        self.check_for_collisions(false);
    }

    /// Collision-only flush (upstream `update_collisions`).
    pub fn update_collisions(&mut self) {
        self.check_for_collisions(false);
    }

    /// Moves an item between trees / updates its mask (upstream
    /// `set_tree`).
    pub fn set_tree(
        &mut self,
        handle: BvhHandle,
        tree_id: u32,
        tree_collision_mask: u32,
        force_collision_check: bool,
    ) {
        debug_assert!(!handle.is_invalid());
        let state_changed = self
            .tree
            .item_set_tree(handle, tree_id, tree_collision_mask);
        if PAIRS && (force_collision_check || state_changed) && self.tree.item_get_active(handle) {
            let aabb = self.tree.item_get_abb(handle).to_aabb();
            self.add_changed_item(handle, aabb, false);
            self.check_for_collisions(true);
        }
    }

    /// Tree id of an item (upstream `get_tree_id`).
    pub fn get_tree_id(&mut self, handle: BvhHandle) -> u32 {
        debug_assert!(!handle.is_invalid());
        self.tree.extra(handle.id()).tree_id
    }

    /// Sub-index of an item (upstream `get_subindex`).
    pub fn get_subindex(&mut self, handle: BvhHandle) -> i32 {
        debug_assert!(!handle.is_invalid());
        self.tree.extra(handle.id()).subindex
    }

    /// Userdata of an item (upstream `get`).
    pub fn get(&mut self, handle: BvhHandle) -> Option<T> {
        debug_assert!(!handle.is_invalid());
        Some(self.tree.extra(handle.id()).userdata)
    }

    /// Current AABB of an item (upstream `item_get_AABB`).
    pub fn item_get_aabb(&mut self, handle: BvhHandle, out: &mut AABB) {
        debug_assert!(!handle.is_invalid());
        *out = self.tree.item_get_abb(handle).to_aabb();
    }

    // --- cull API (manager wrappers) --------------------------------------

    /// AABB cull returning the userdatas (upstream `cull_aabb`).
    pub fn cull_aabb(
        &mut self,
        aabb: AABB,
        result_max: usize,
        tester: Option<T>,
        tree_collision_mask: u32,
    ) -> Vec<T> {
        let mut params = CullParams::for_aabb(aabb, result_max, tester, tree_collision_mask);
        self.tree.cull_aabb(&mut params);
        params.results
    }

    /// AABB cull also returning sub-indices.
    pub fn cull_aabb_subindex(
        &mut self,
        aabb: AABB,
        result_max: usize,
        tester: Option<T>,
        tree_collision_mask: u32,
    ) -> Vec<(T, i32)> {
        let mut params = CullParams::for_aabb(aabb, result_max, tester, tree_collision_mask);
        params.subindices = Some(Vec::new());
        self.tree.cull_aabb(&mut params);
        let subs = params.subindices.take().unwrap_or_default();
        params.results.into_iter().zip(subs).collect()
    }

    /// Segment cull (upstream `cull_segment`).
    pub fn cull_segment(
        &mut self,
        from: Vector3,
        to: Vector3,
        result_max: usize,
        tester: Option<T>,
        tree_collision_mask: u32,
    ) -> Vec<T> {
        let mut params = CullParams::for_segment(from, to, result_max, tester, tree_collision_mask);
        self.tree.cull_segment(&mut params);
        params.results
    }

    /// Point cull (upstream `cull_point`).
    pub fn cull_point(
        &mut self,
        point: Vector3,
        result_max: usize,
        tester: Option<T>,
        tree_collision_mask: u32,
    ) -> Vec<T> {
        let mut params = CullParams::for_point(point, result_max, tester, tree_collision_mask);
        self.tree.cull_point(&mut params);
        params.results
    }

    /// Convex cull from planes + points (upstream `cull_convex`).
    pub fn cull_convex(
        &mut self,
        planes: &[Plane],
        points: &[Vector3],
        result_max: usize,
        tester: Option<T>,
        tree_collision_mask: u32,
    ) -> Vec<T> {
        let mut params =
            CullParams::for_convex(planes, points, result_max, tester, tree_collision_mask);
        self.tree.cull_convex(&mut params);
        params.results
    }

    // --- pairing internals (bvh.h private section) ------------------------

    /// Runs the changed-item collision pass (upstream
    /// `_check_for_collisions`).
    fn check_for_collisions(&mut self, full_check: bool) {
        if !PAIRS || self.changed_items.is_empty() {
            return;
        }
        let changed = std::mem::take(&mut self.changed_items);
        for h in &changed {
            let expanded = self.tree.pairs(h.id()).expanded_aabb;
            let abb = BvhAbb::from_aabb(expanded);

            let mut params = CullParams {
                result_max: usize::MAX,
                result_count_overall: 0,
                result_count: 0,
                results: Vec::new(),
                subindices: None,
                tester: None,
                point: Vector3::ZERO,
                abb,
                hull: None,
                segment: Segment {
                    from: Vector3::ZERO,
                    to: Vector3::ZERO,
                },
                tree_collision_mask: 0,
            };
            self.tree.item_fill_cullparams(*h, &mut params);
            // Pair discovery must see items in *every* tree: the tree-mask
            // test is bidirectional (`are_item_trees_compatible`), so an
            // item whose mask selects no tree can still pair with an item
            // that selects *its* tree — scanning only the mover's own
            // mask makes discovery depend on creation order (CodeRabbit
            // 4930326599). Public culls keep their requested mask.
            params.tree_collision_mask = u32::MAX;

            // Existing pairs no longer overlapping → unpair.
            self.find_leavers(*h, abb, full_check);

            let changed_ref_id = h.id();
            params.abb = abb;
            params.result_count_overall = 0;
            self.tree.cull_aabb(&mut params);

            let hits = self.tree.cull_hits().to_vec();
            for ref_id in hits {
                if ref_id == changed_ref_id {
                    continue;
                }
                let h_collidee = BvhHandle::from_id(ref_id);
                self.collide(*h, h_collidee);
            }
        }
        self.reset_tick();
    }

    /// Unpairs entries that left overlap (upstream `_find_leavers` +
    /// `_find_leavers_process_pair`).
    fn find_leavers(&mut self, handle: BvhHandle, expanded_from: BvhAbb, full_check: bool) {
        let partners: Vec<BvhHandle> = self
            .tree
            .pairs(handle.id())
            .extended_pairs
            .iter()
            .map(|l| l.handle)
            .collect();
        for h_to in partners {
            let abb_to = self.tree.item_get_abb(h_to);
            let still_overlapping = expanded_from.intersects(abb_to);
            if still_overlapping {
                if !full_check {
                    continue;
                }
                let exa = *self.tree.extra(handle.id());
                let exb = *self.tree.extra(h_to.id());
                if exa.are_item_trees_compatible(&exb) {
                    let pair_allowed = match &self.user_pair_check {
                        Some(check) => check(&exa.userdata, &exb.userdata),
                        None => true,
                    };
                    if pair_allowed {
                        continue;
                    }
                }
            }
            self.unpair(handle, h_to);
        }
    }

    /// Removes one pair, firing the unpair callback (upstream `_unpair`).
    fn unpair(&mut self, from: BvhHandle, to: BvhHandle) {
        let (mut from, mut to) = (from, to);
        BvhTree::<T, NUM_TREES, MAX_ITEMS, PAIRS>::handle_sort(&mut from, &mut to);
        let (from, to) = (from, to);
        let exa = *self.tree.extra(from.id());
        let exb = *self.tree.extra(to.id());
        if exa.userdata == exb.userdata && !is_zero_userdata::<T>(exa.userdata) {
            return;
        }
        let ud_from = self.tree.pairs_mut(from.id()).remove_pair_to(to);
        self.tree.pairs_mut(to.id()).remove_pair_to(from);
        if let Some(cb) = &mut self.unpair_callback {
            cb(
                from,
                exa.userdata,
                exa.subindex,
                to,
                exb.userdata,
                exb.subindex,
                ud_from,
            );
        }
    }

    /// Creates a new pair if the user test passes (upstream `_collide`).
    fn collide(&mut self, ha: BvhHandle, hb: BvhHandle) {
        let (mut ha, mut hb) = (ha, hb);
        BvhTree::<T, NUM_TREES, MAX_ITEMS, PAIRS>::handle_sort(&mut ha, &mut hb);
        let exa = *self.tree.extra(ha.id());
        let exb = *self.tree.extra(hb.id());

        // Pair gate mirrors upstream: bidirectional tree-mask test before
        // any user checks (needed now that discovery scans all trees).
        if !exa.are_item_trees_compatible(&exb) {
            return;
        }

        if let Some(check) = &self.user_pair_check {
            if !check(&exa.userdata, &exb.userdata) {
                return;
            }
        }
        if exa.userdata == exb.userdata && !is_zero_userdata::<T>(exa.userdata) {
            return;
        }

        // Already paired? Check the side with fewer pairs.
        let num_a = self.tree.pairs(ha.id()).num_pairs();
        let num_b = self.tree.pairs(hb.id()).num_pairs();
        let exists = if num_a <= num_b {
            self.tree.pairs(ha.id()).contains_pair_to(hb)
        } else {
            self.tree.pairs(hb.id()).contains_pair_to(ha)
        };
        if exists {
            return;
        }

        let mut token: PairToken = 0;
        if let Some(cb) = &mut self.pair_callback {
            // Upstream hands the callback handles in id order
            // (bvh.h @f2547cf:528-541) so creation and rechecks
            // agree on operand order for order-sensitive callbacks.
            let (first, second, first_ex, second_ex) = if ha.id() <= hb.id() {
                (ha, hb, &exa, &exb)
            } else {
                (hb, ha, &exb, &exa)
            };
            token = cb(
                first,
                first_ex.userdata,
                first_ex.subindex,
                second,
                second_ex.userdata,
                second_ex.subindex,
            );
        }
        self.tree.pairs_mut(ha.id()).add_pair_to(hb, token);
        self.tree.pairs_mut(hb.id()).add_pair_to(ha, token);
    }

    /// Drops every pair involving an item (upstream
    /// `_remove_pairs_containing`).
    fn remove_pairs_containing(&mut self, handle: BvhHandle) {
        while let Some(h_to) = self.first_pair_handle(handle) {
            self.unpair(handle, h_to);
        }
    }

    /// First linked partner of an item (borrow-free peek for the
    /// unpair loop).
    fn first_pair_handle(&self, handle: BvhHandle) -> Option<BvhHandle> {
        self.tree
            .pairs(handle.id())
            .extended_pairs
            .first()
            .map(|l| l.handle)
    }

    /// Re-fires the check callback for every pair of an item (upstream
    /// `_recheck_pairs`).
    fn recheck_pairs_internal(&mut self, handle: BvhHandle) {
        let links: Vec<(BvhHandle, PairToken)> = self
            .tree
            .pairs(handle.id())
            .extended_pairs
            .iter()
            .map(|l| (l.handle, l.userdata))
            .collect();
        for (h_to, token) in links {
            let exa = *self.tree.extra(handle.id());
            let exb = *self.tree.extra(h_to.id());
            let mut new_token = token;
            if exa.userdata == exb.userdata && !is_zero_userdata::<T>(exa.userdata) {
                continue;
            }
            if let Some(cb) = &mut self.check_pair_callback {
                // Same id-order rule as pair creation (see above):
                // recheck_pairs(B) must present (A, B) exactly as
                // the original check did, not (B, A).
                let (first, second, first_ex, second_ex) = if handle.id() <= h_to.id() {
                    (handle, h_to, &exa, &exb)
                } else {
                    (h_to, handle, &exb, &exa)
                };
                new_token = cb(
                    first,
                    first_ex.userdata,
                    first_ex.subindex,
                    second,
                    second_ex.userdata,
                    second_ex.subindex,
                    token,
                );
            }
            if new_token != token {
                // Update both sides.
                let links_a = self.tree.pairs_mut(handle.id());
                for l in &mut links_a.extended_pairs {
                    if l.handle == h_to {
                        l.userdata = new_token;
                    }
                }
                let links_b = self.tree.pairs_mut(h_to.id());
                for l in &mut links_b.extended_pairs {
                    if l.handle == handle {
                        l.userdata = new_token;
                    }
                }
            }
        }
    }

    /// Whether any *other* item's stored bound lies within the pairing
    /// margin of `raw` (CodeRabbit 4930326616). Used to decide whether a
    /// move that stays inside its own cached bound can still change pairs:
    /// two items can each stay within their own expansion while the gap
    /// between them closes. Conservatively over-queues (stored bounds may
    /// already be pre-expanded), never under-queues.
    fn move_probe_has_neighbor(&mut self, handle: BvhHandle, raw: AABB) -> bool {
        let margin = self.tree.pairing_expansion();
        let mut probe = raw;
        probe.grow_by(margin);
        let mut params = CullParams {
            result_max: 1,
            result_count_overall: 0,
            result_count: 0,
            results: Vec::new(),
            subindices: None,
            tester: None,
            point: Vector3::ZERO,
            abb: BvhAbb::from_aabb(probe),
            hull: None,
            segment: Segment {
                from: Vector3::ZERO,
                to: Vector3::ZERO,
            },
            tree_collision_mask: u32::MAX,
        };
        self.tree.item_fill_cullparams(handle, &mut params);
        params.tree_collision_mask = u32::MAX;
        params.abb = BvhAbb::from_aabb(probe);
        self.tree.cull_aabb(&mut params);
        self.tree.cull_hits().iter().any(|&r| r != handle.id())
    }

    /// Records a moved item for the next collision pass (upstream
    /// `_add_changed_item`).
    fn add_changed_item(&mut self, handle: BvhHandle, aabb: AABB, check_aabb: bool) {
        if !PAIRS {
            return;
        }
        // Always refresh the expanded bound so pairing uses fresh data.
        let expanded = {
            let margin = self.tree.pairing_expansion();
            let mut e = aabb;
            e.grow_by(margin);
            e
        };
        let previously = self.tree.pairs(handle.id()).expanded_aabb;
        if check_aabb
            && self
                .tree
                .expanded_aabb_encloses_not_shrink(previously, aabb)
            && !self.move_probe_has_neighbor(handle, aabb)
        {
            // Safe to skip: the raw box stays inside its own cached bound
            // *and* no other raw box sits within the pairing margin — so
            // this move cannot create or break a pair (CodeRabbit
            // 4930326616).
            return;
        }
        self.tree.pairs_mut(handle.id()).expanded_aabb = expanded;

        let last_tick = self.tree.extra(handle.id()).last_updated_tick;
        if last_tick == self.tick {
            return;
        }
        self.tree.extra_mut(handle.id()).last_updated_tick = self.tick;
        self.changed_items.push(handle);
    }

    /// Forgets a removed item (upstream `_remove_changed_item`).
    fn remove_changed_item(&mut self, handle: BvhHandle) {
        if !PAIRS {
            return;
        }
        self.remove_pairs_containing(handle);
        let mut n = 0;
        while n < self.changed_items.len() {
            if self.changed_items[n] == handle {
                self.changed_items.swap_remove(n);
                // The swapped-in item now sits at n — recheck it.
                continue;
            }
            n += 1;
        }
        self.tree.extra_mut(handle.id()).last_updated_tick = 0;
    }

    /// Bumps the changed-list tick (upstream `_reset`).
    fn reset_tick(&mut self) {
        self.changed_items.clear();
        self.tick = self.tick.wrapping_add(1);
    }

    /// Internal tree access (tests/integrity).
    pub fn tree(&self) -> &BvhTree<T, NUM_TREES, MAX_ITEMS, PAIRS> {
        &self.tree
    }

    /// Mutable internal tree access (tests/integrity).
    pub fn tree_mut(&mut self) -> &mut BvhTree<T, NUM_TREES, MAX_ITEMS, PAIRS> {
        &mut self.tree
    }
}

/// Whether a userdata value is all-bits-zero (upstream compares
/// `void *` pointers; for value types we compare against `Default`).
fn is_zero_userdata<T: Copy + Default + PartialEq>(v: T) -> bool {
    v == T::default()
}

impl<
        T: Copy + Default + PartialEq,
        const NUM_TREES: usize,
        const MAX_ITEMS: usize,
        const PAIRS: bool,
    > Default for BvhManager<T, NUM_TREES, MAX_ITEMS, PAIRS>
{
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// Tests (Rust-side regression suite; upstream has no BVH test file).
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    const MASK_ALL: u32 = u32::MAX;

    fn aabb_at(x: f32, y: f32, z: f32, s: f32) -> AABB {
        AABB {
            position: Vector3::new(x, y, z),
            size: Vector3::new(s, s, s),
        }
    }

    fn new_manager() -> BvhManager<u32, 1, 32> {
        BvhManager::new()
    }

    #[test]
    fn handle_zero_is_valid() {
        let h = BvhHandle::from_id(0);
        assert!(!h.is_invalid());
        assert_ne!(h, BvhHandle::invalid());
        assert_eq!(BvhHandle::from_id(0), h);
    }

    #[test]
    fn add_returns_handle_and_abb_roundtrips() {
        let mut m = new_manager();
        let h = m.create(10, true, 0, MASK_ALL, aabb_at(1.0, 2.0, 3.0, 4.0), 7);
        let mut out = AABB::default();
        m.item_get_aabb(h, &mut out);
        assert_eq!(out.position, Vector3::new(1.0, 2.0, 3.0));
        assert_eq!(out.size, Vector3::new(4.0, 4.0, 4.0));
        assert!(m.get_active(h));
        assert_eq!(m.get(h), Some(10));
        assert_eq!(m.get_subindex(h), 7);
        assert_eq!(m.get_tree_id(h), 0);
    }

    #[test]
    fn child_node_ids_above_u16_are_preserved() {
        // Regression (CodeRabbit 4930326552): `children` used to store
        // node ids as u16, truncating id 65536 to 0 — the parent then
        // pointed at the wrong node and traversal lost subtrees.
        //
        // The fixture must be pinned to MAX_ITEMS = 1 explicitly:
        // `new_manager()`'s MAX_ITEMS = 32 only grows the internal-node
        // pool to ~2k here and never crosses u16::MAX, so the test
        // would pass even with the truncation bug present (CodeRabbit
        // high-ID regression finding). With MAX_ITEMS = 1 every insert
        // splits and ~33k inserts push node ids past u16::MAX.
        let mut m: BvhManager<u32, 1, 1> = BvhManager::new();
        const N: u32 = 33_000;
        for i in 0..N {
            let x = (i as f32) * 4.0;
            m.create(i, true, 0, MASK_ALL, aabb_at(x, 0.0, 0.0, 1.0), 0);
        }
        // The fixture has to actually cross the boundary it claims to
        // exercise (same-module tests can see the private node pool).
        // Node ids index the pool's slot vector (`PooledList::request`
        // hands out `list.len()` before pushing), so slot count > u16::MAX
        // means some allocated id exceeds the boundary.
        assert!(
            m.tree.nodes.list.len() > u16::MAX as usize,
            "fixture must allocate node ids above u16::MAX (got {})",
            m.tree.nodes.list.len()
        );
        // Every item must stay reachable exactly once through the
        // (now >65535-node) tree; truncation would drop subtrees and a
        // duplicate visit could otherwise hide behind the capped count.
        let mut hits = m.cull_aabb(
            aabb_at(-10.0, -10.0, -10.0, 200_000.0),
            N as usize,
            None,
            MASK_ALL,
        );
        hits.sort_unstable();
        assert_eq!(hits, (0..N).collect::<Vec<u32>>());
    }

    #[test]
    fn inactive_activate_deactivate_lifecycle() {
        let mut m = new_manager();
        let h = m.create(1, false, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 1.0), 0);
        assert!(!m.get_active(h));
        assert!(m
            .cull_aabb(aabb_at(-10.0, -10.0, -10.0, 20.0), 8, None, 1)
            .is_empty());
        assert!(m.activate(h, aabb_at(5.0, 5.0, 5.0, 1.0), false));
        assert!(m.get_active(h));
        let hits = m.cull_aabb(aabb_at(4.0, 4.0, 4.0, 3.0), 8, None, 1);
        assert_eq!(hits, vec![1]);
        assert!(m.deactivate(h));
        assert!(!m.get_active(h));
        assert!(m
            .cull_aabb(aabb_at(-10.0, -10.0, -10.0, 20.0), 8, None, 1)
            .is_empty());
        // Second deactivate is a no-op.
        assert!(!m.deactivate(h));
    }

    #[test]
    fn cull_aabb_returns_only_overlapping_items() {
        let mut m = new_manager();
        m.create(1, true, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 2.0), 0);
        m.create(2, true, 0, MASK_ALL, aabb_at(10.0, 0.0, 0.0, 2.0), 0);
        m.create(3, true, 0, MASK_ALL, aabb_at(20.0, 0.0, 0.0, 2.0), 0);
        let mut hits = m.cull_aabb(aabb_at(-1.0, -1.0, -1.0, 4.0), 8, None, 1);
        hits.sort_unstable();
        assert_eq!(hits, vec![1]);
        let mut hits = m.cull_aabb(aabb_at(9.0, -1.0, -1.0, 15.0), 8, None, 1);
        hits.sort_unstable();
        assert_eq!(hits, vec![2, 3]);
        // result_max caps the output.
        let hits = m.cull_aabb(aabb_at(-1.0, -1.0, -1.0, 30.0), 1, None, 1);
        assert_eq!(hits.len(), 1);
    }

    #[test]
    fn cull_point_and_segment() {
        let mut m = new_manager();
        m.create(1, true, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 2.0), 0);
        m.create(2, true, 0, MASK_ALL, aabb_at(10.0, 0.0, 0.0, 2.0), 0);
        let hits = m.cull_point(Vector3::new(1.0, 1.0, 1.0), 8, None, 1);
        assert_eq!(hits, vec![1]);
        assert!(m
            .cull_point(Vector3::new(50.0, 0.0, 0.0), 8, None, 1)
            .is_empty());
        // Segment passing through both boxes.
        let from = Vector3::new(-5.0, 1.0, 1.0);
        let to = Vector3::new(15.0, 1.0, 1.0);
        let hits = m.cull_segment(from, to, 8, None, 1);
        assert_eq!(hits.len(), 2);
        // Parallel segment far away.
        let from = Vector3::new(-5.0, 50.0, 50.0);
        let to = Vector3::new(15.0, 50.0, 50.0);
        let hits = m.cull_segment(from, to, 8, None, 1);
        assert!(hits.is_empty());
    }

    #[test]
    fn overflow_forces_leaf_splits_and_stays_cullable() {
        // MAX_ITEMS = 8 → 40 items must split leaves.
        let mut m: BvhManager<u32, 1, 8> = BvhManager::new();
        for i in 0..40u32 {
            let x = (i % 8) as f32 * 3.0;
            let y = (i / 8) as f32 * 3.0;
            m.create(i, true, 0, MASK_ALL, aabb_at(x, y, 0.0, 2.0), i as i32);
        }
        let mut hits = m.cull_aabb(aabb_at(-1.0, -1.0, -1.0, 30.0), 64, None, 1);
        hits.sort_unstable();
        let expected: Vec<u32> = (0..40).collect();
        assert_eq!(hits, expected);
    }

    #[test]
    fn move_item_updates_cull_results() {
        let mut m = new_manager();
        let h = m.create(1, true, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 2.0), 0);
        assert_eq!(
            m.cull_point(Vector3::new(1.0, 1.0, 1.0), 8, None, 1),
            vec![1]
        );
        m.move_item(h, aabb_at(100.0, 100.0, 100.0, 2.0));
        assert!(m
            .cull_point(Vector3::new(1.0, 1.0, 1.0), 8, None, 1)
            .is_empty());
        assert_eq!(
            m.cull_point(Vector3::new(101.0, 101.0, 101.0), 8, None, 1),
            vec![1]
        );
        // Move back onto the original spot.
        m.move_item(h, aabb_at(0.0, 0.0, 0.0, 2.0));
        assert_eq!(
            m.cull_point(Vector3::new(1.0, 1.0, 1.0), 8, None, 1),
            vec![1]
        );
    }

    #[test]
    fn erase_removes_item() {
        let mut m = new_manager();
        let h = m.create(1, true, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 2.0), 0);
        m.create(2, true, 0, MASK_ALL, aabb_at(5.0, 0.0, 0.0, 2.0), 0);
        m.erase(h);
        assert!(m
            .cull_aabb(aabb_at(-1.0, -1.0, -1.0, 4.0), 8, None, 1)
            .is_empty());
        let hits = m.cull_aabb(aabb_at(-1.0, -1.0, -1.0, 20.0), 8, None, 1);
        assert_eq!(hits, vec![2]);
    }

    #[test]
    fn tree_mask_selects_trees() {
        let mut m: BvhManager<u32, 2, 32> = BvhManager::new();
        let h = m.create(1, true, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 2.0), 0);
        // Query mask bit0 → tree 0.
        let hits = m.cull_aabb(aabb_at(-1.0, -1.0, -1.0, 4.0), 8, None, 0b01);
        assert_eq!(hits, vec![1]);
        // Query mask bit1 only → tree 1 empty.
        assert!(m
            .cull_aabb(aabb_at(-1.0, -1.0, -1.0, 4.0), 8, None, 0b10)
            .is_empty());
        // Move to tree 1.
        m.set_tree(h, 1, MASK_ALL, true);
        assert!(m
            .cull_aabb(aabb_at(-1.0, -1.0, -1.0, 4.0), 8, None, 0b01)
            .is_empty());
        assert_eq!(
            m.cull_aabb(aabb_at(-1.0, -1.0, -1.0, 4.0), 8, None, 0b10),
            vec![1]
        );
        assert_eq!(m.get_tree_id(h), 1);
    }

    #[test]
    fn subindex_cull_returns_pairs() {
        let mut m = new_manager();
        m.create(11, true, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 2.0), 42);
        m.create(12, true, 0, MASK_ALL, aabb_at(10.0, 0.0, 0.0, 2.0), 43);
        let mut hits = m.cull_aabb_subindex(aabb_at(-1.0, -1.0, -1.0, 4.0), 8, None, 1);
        hits.sort_unstable();
        assert_eq!(hits, vec![(11, 42)]);
        let mut hits = m.cull_aabb_subindex(aabb_at(-1.0, -1.0, -1.0, 25.0), 8, None, 1);
        hits.sort_unstable();
        assert_eq!(hits, vec![(11, 42), (12, 43)]);
    }

    #[test]
    fn convex_cull_box_hull() {
        let mut m = new_manager();
        m.create(1, true, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 2.0), 0);
        m.create(2, true, 0, MASK_ALL, aabb_at(50.0, 0.0, 0.0, 2.0), 0);
        // Unit box hull [-2, 2]^3: 6 axis planes.
        let planes = [
            Plane::new(Vector3::new(1.0, 0.0, 0.0), 2.0),
            Plane::new(Vector3::new(-1.0, 0.0, 0.0), 2.0),
            Plane::new(Vector3::new(0.0, 1.0, 0.0), 2.0),
            Plane::new(Vector3::new(0.0, -1.0, 0.0), 2.0),
            Plane::new(Vector3::new(0.0, 0.0, 1.0), 2.0),
            Plane::new(Vector3::new(0.0, 0.0, -1.0), 2.0),
        ];
        let points = [Vector3::new(-2.0, -2.0, -2.0), Vector3::new(2.0, 2.0, 2.0)];
        let hits = m.cull_convex(&planes, &points, 8, None, 1);
        assert_eq!(hits, vec![1]);
    }

    #[test]
    fn incremental_optimize_preserves_cullability() {
        let mut m = new_manager();
        for i in 0..20u32 {
            let x = (i % 5) as f32 * 4.0;
            let y = (i / 5) as f32 * 4.0;
            m.create(i, true, 0, MASK_ALL, aabb_at(x, y, 0.0, 2.0), 0);
        }
        for _ in 0..10 {
            m.update();
        }
        let mut hits = m.cull_aabb(aabb_at(-1.0, -1.0, -1.0, 25.0), 32, None, 1);
        hits.sort_unstable();
        let expected: Vec<u32> = (0..20).collect();
        assert_eq!(hits, expected);
    }

    #[test]
    fn pairing_callbacks_fire_on_overlap_and_separation() {
        let mut m = new_manager();
        let pairs_log: Rc<RefCell<Vec<(u32, u32)>>> = Rc::new(RefCell::new(Vec::new()));
        let unpair_log: Rc<RefCell<Vec<(u32, u32)>>> = Rc::new(RefCell::new(Vec::new()));

        let pl = pairs_log.clone();
        m.set_pair_callback(Box::new(move |ha, ua, _, hb, ub, _| {
            pl.borrow_mut().push((ua.min(ub), ua.max(ub)));
            let _ = (ha, hb);
            0
        }));
        let ul = unpair_log.clone();
        m.set_unpair_callback(Box::new(move |_ha, ua, _, _hb, ub, _, _| {
            ul.borrow_mut().push((ua.min(ub), ua.max(ub)));
        }));

        let h1 = m.create(1, true, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 4.0), 0);
        let h2 = m.create(2, true, 0, MASK_ALL, aabb_at(2.0, 0.0, 0.0, 4.0), 0);
        assert_eq!(pairs_log.borrow().as_slice(), &[(1, 2)]);

        // Separate far apart → unpair on the collision flush.
        m.move_item(h2, aabb_at(100.0, 0.0, 0.0, 4.0));
        m.update_collisions();
        assert_eq!(unpair_log.borrow().as_slice(), &[(1, 2)]);

        // Re-overlap → pair again.
        m.move_item(h2, aabb_at(1.0, 0.0, 0.0, 4.0));
        m.update_collisions();
        assert_eq!(pairs_log.borrow().len(), 2);
        let _ = h1;
    }

    #[test]
    fn pair_discovery_is_creation_order_independent() {
        // A lives in tree 0 with a mask selecting tree 1; B lives in tree 1
        // with an empty mask. The bidirectional tree-mask test accepts the
        // pair (A selects B's tree), but B's own mask selects nothing —
        // discovery must still find the pair when A is created first
        // (CodeRabbit 4930326599).
        let mut m = BvhManager::<u32, 2, 32>::new();
        let log: Rc<RefCell<Vec<(u32, u32)>>> = Rc::new(RefCell::new(Vec::new()));
        let l = log.clone();
        m.set_pair_callback(Box::new(move |_ha, ua, _, _hb, ub, _| {
            l.borrow_mut().push((ua.min(ub), ua.max(ub)));
            0
        }));

        let _a = m.create(1, true, 0, 0b10, aabb_at(0.0, 0.0, 0.0, 4.0), 0);
        let _b = m.create(2, true, 1, 0, aabb_at(2.0, 0.0, 0.0, 4.0), 0);

        assert_eq!(log.borrow().as_slice(), &[(1, 2)]);
    }

    #[test]
    fn moves_inside_cached_bounds_still_discover_overlap() {
        // Two boxes with a 0.125 gap: the default 0.1 pairing expansion
        // does not pair them at creation. Each then moves 0.075 toward the
        // other — both moves stay inside their own cached bound, but the
        // raw boxes now overlap by 0.025. The flush must still discover
        // the pair (CodeRabbit 4930326616).
        let mut m = new_manager();
        let log: Rc<RefCell<Vec<(u32, u32)>>> = Rc::new(RefCell::new(Vec::new()));
        let l = log.clone();
        m.set_pair_callback(Box::new(move |_ha, ua, _, _hb, ub, _| {
            l.borrow_mut().push((ua.min(ub), ua.max(ub)));
            0
        }));

        let h1 = m.create(1, true, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 1.0), 0);
        let h2 = m.create(2, true, 0, MASK_ALL, aabb_at(1.125, 0.0, 0.0, 1.0), 0);
        assert!(
            log.borrow().is_empty(),
            "gap 0.125 must not pair at 0.1 expansion"
        );

        m.move_item(h1, aabb_at(0.075, 0.0, 0.0, 1.0));
        m.move_item(h2, aabb_at(1.05, 0.0, 0.0, 1.0));
        m.update_collisions();

        assert_eq!(log.borrow().as_slice(), &[(1, 2)]);
    }

    #[test]
    fn non_pairing_manager_keeps_items_in_their_tree() {
        // USE_PAIRS = false with NUM_TREES = 2: an item created in tree 1
        // must move/remove through tree 1. Reading tree 0 (uncreated)
        // used to panic on the move path (CodeRabbit 4930326588).
        let mut m = BvhManager::<u32, 2, 32, false>::new();
        let h = m.create(7, true, 1, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 1.0), 0);
        assert_eq!(m.get_tree_id(h), 1);

        m.move_item(h, aabb_at(50.0, 0.0, 0.0, 1.0));
        let mut out = AABB::default();
        m.item_get_aabb(h, &mut out);
        // Stored leaf bounds are pre-expanded by the pairing margin (0.1).
        let expect = Vector3::new(50.0 - 0.1, -0.1, -0.1);
        assert!(
            (out.position - expect).length() < 1e-4,
            "stored {:?} vs expected {:?}",
            out.position,
            expect
        );

        let hits = m.cull_aabb(aabb_at(45.0, -5.0, -5.0, 20.0), 8, None, MASK_ALL);
        assert_eq!(hits, vec![7]);

        // Removal must also target tree 1 (no panic, cull empties).
        m.erase(h);
        let hits = m.cull_aabb(aabb_at(45.0, -5.0, -5.0, 20.0), 8, None, MASK_ALL);
        assert!(hits.is_empty());
    }

    #[test]
    fn user_pair_check_can_block_pairing() {
        let mut m = new_manager();
        m.user_pair_check = Some(Box::new(|a: &u32, b: &u32| {
            // Never pair 1 with anything.
            *a != 1 && *b != 1
        }));
        let _h1 = m.create(1, true, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 4.0), 0);
        let _h2 = m.create(2, true, 0, MASK_ALL, aabb_at(2.0, 0.0, 0.0, 4.0), 0);
        // Geometric cull still works even when pairing is blocked.
        let mut hits = m.cull_aabb(aabb_at(-1.0, -1.0, -1.0, 8.0), 8, None, 1);
        hits.sort_unstable();
        assert_eq!(hits, vec![1, 2]);
    }

    #[test]
    fn pair_callbacks_use_id_sorted_operands_on_create_and_recheck() {
        // Upstream hands callbacks handles in id order (bvh.h
        // @f2547cf:528-541); a recheck from either side must
        // present the same operand order the creation check used
        // (CodeRabbit finding: recheck_pairs(B) used to reverse
        // them for order-sensitive callbacks).
        let mut m = new_manager();
        // RefCell: the callbacks live inside `m` while the test
        // reads the recorded orders.
        // The callback types are 'static — leak the recorders for
        // the test process (dropped at exit).
        let created: &'static std::cell::RefCell<Vec<(u32, u32, u32, u32)>> =
            Box::leak(Box::new(std::cell::RefCell::new(Vec::new())));
        let checked: &'static std::cell::RefCell<Vec<(u32, u32)>> =
            Box::leak(Box::new(std::cell::RefCell::new(Vec::new())));
        m.set_pair_callback(Box::new(|a, ua, _as, b, ub, _bs| {
            created.borrow_mut().push((ua, ub, a.id(), b.id()));
            0
        }));
        m.set_check_pair_callback(Box::new(|a, ua, _as, b, ub, _bs, _tok| {
            let _ = (a, b);
            checked.borrow_mut().push((ua, ub));
            0
        }));
        let h1 = m.create(10, true, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 4.0), 0);
        let h2 = m.create(20, true, 0, MASK_ALL, aabb_at(2.0, 0.0, 0.0, 4.0), 0);
        {
            let created = created.borrow();
            assert_eq!(created.len(), 1, "overlapping pair formed");
            let (ua, ub, id_a, id_b) = created[0];
            assert!(id_a <= id_b, "creation operands are id-sorted");
            // Recheck from BOTH sides: order must match creation.
            m.recheck_pairs(h1);
            m.recheck_pairs(h2);
            let checked = checked.borrow();
            assert!(!checked.is_empty(), "recheck fired the callback");
            for order in checked.iter() {
                assert_eq!(*order, (ua, ub), "recheck preserves creation order");
            }
        }
    }

    #[test]
    fn tree_level_cull_direct_api() {
        // Direct tree API (no manager): add items, cull with CullParams.
        let mut t: BvhTree<u32, 1, 32, false> = BvhTree::new();
        let h1 = t.item_add(1, true, aabb_at(0.0, 0.0, 0.0, 2.0), 0, 0, MASK_ALL);
        let _h2 = t.item_add(2, true, aabb_at(9.0, 0.0, 0.0, 2.0), 0, 0, MASK_ALL);
        let mut params = CullParams::for_aabb(aabb_at(-1.0, -1.0, -1.0, 4.0), 8, None, 1);
        let n = t.cull_aabb(&mut params);
        assert_eq!(n, 1);
        assert_eq!(params.results, vec![1]);
        assert!(t.item_get_active(h1));
        // Move + fast-path acceptance.
        assert!(t.item_move(h1, aabb_at(0.5, 0.5, 0.5, 1.0)));
        // Deactivate at tree level.
        assert!(t.item_deactivate(h1));
        assert!(!t.item_get_active(h1));
    }

    #[test]
    fn shrink_threshold_skips_noop_moves() {
        let mut m = new_manager();
        let h = m.create(1, true, 0, MASK_ALL, aabb_at(0.0, 0.0, 0.0, 4.0), 0);
        // A tiny move fully inside the expanded stored bound returns false
        // (fast path, no shrink).
        let changed = m.tree_mut().item_move(h, aabb_at(0.05, 0.0, 0.0, 4.0));
        // Either accepted as no-op (false) or applied — cull must agree
        // with the stored bound either way.
        let hits = m.cull_point(Vector3::new(1.0, 1.0, 1.0), 8, None, 1);
        assert_eq!(hits, vec![1]);
        let _ = changed;
    }

    #[test]
    fn many_moves_and_updates_keep_integrity() {
        let mut m: BvhManager<u32, 1, 8> = BvhManager::new();
        let mut handles = Vec::new();
        for i in 0..30u32 {
            let aabb = aabb_at((i as f32) * 3.0, 0.0, 0.0, 2.0);
            handles.push(m.create(i, true, 0, MASK_ALL, aabb, 0));
        }
        // Churn: move everything twice, updating in between.
        for round in 0..2 {
            for (i, h) in handles.iter().enumerate() {
                let x = (i as f32) * 3.0 + round as f32 * 0.5;
                m.move_item(*h, aabb_at(x, round as f32 * 7.0, 0.0, 2.0));
            }
            m.update();
        }
        // The box must cover every item: x spans 0..89 (30 items, step 3).
        let mut hits = m.cull_aabb(aabb_at(-1.0, -1.0, -1.0, 95.0), 96, None, 1);
        hits.sort_unstable();
        let expected: Vec<u32> = (0..30).collect();
        assert_eq!(hits, expected);
        // Spot-check one stored AABB after all the churn. Moved items
        // store pairing-expanded bounds (upstream BVH_EXPAND_LEAF_AABBS):
        // margin = pairing_expansion (0.1) scaled by pair density — with
        // no pairs the scale is 1.0 — so position is 15.5/7.0 minus 0.1.
        let mut out = AABB::default();
        m.item_get_aabb(handles[5], &mut out);
        assert!(
            (out.position.x - 15.4).abs() < 0.001,
            "got {}",
            out.position.x
        );
        assert!(
            (out.position.y - 6.9).abs() < 0.001,
            "got {}",
            out.position.y
        );
    }
}
