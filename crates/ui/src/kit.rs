//! The component library as callers outside this crate took it before this
//! crate had a type of its own for each part, its paths kept so a caller
//! changed only its import.
//!
//! Temporary: each family leaves as it gets this crate's own type, and the
//! module goes with the last. A guard lists what callers still take through
//! here, so the list is the work left.

pub use gpui_component::*;

/// The layer under the library.
pub mod base {
    pub use gpui_base::*;
}

/// The library's icon catalog and the asset source serving it.
pub mod assets {
    pub use gpui_kit_assets::*;
}
