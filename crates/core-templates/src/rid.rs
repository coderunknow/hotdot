//! Port of Godot's `core/templates/rid.h` @ `f2547cf`.
//!
//! `RID` is a 64-bit resource identifier: the upper bits identify
//! the allocator generation, the low 32 bits the local index
//! (see `get_local_index`). The allocator itself (`rid_owner.h`)
//! is deferred with the resource phases.

use std::cmp::Ordering;

/// Resource identifier (upstream `RID`).
#[derive(Debug, Clone, Copy, Default, Hash, PartialEq, Eq)]
pub struct RID {
    id: u64,
}

impl RID {
    /// Factory (upstream `RID::from_uint64`).
    #[must_use]
    pub const fn from_uint64(p_id: u64) -> Self {
        Self { id: p_id }
    }

    /// Raw id (upstream `get_id`).
    #[must_use]
    pub const fn get_id(self) -> u64 {
        self.id
    }

    /// Valid ids are non-zero (upstream `is_valid`).
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.id != 0
    }

    /// Null ids are zero (upstream `is_null`).
    #[must_use]
    pub const fn is_null(self) -> bool {
        self.id == 0
    }

    /// Low 32 bits of the id (upstream `get_local_index`).
    #[must_use]
    pub const fn get_local_index(self) -> u32 {
        (self.id & 0xFFFF_FFFF) as u32
    }
}

impl PartialOrd for RID {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for RID {
    fn cmp(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}
