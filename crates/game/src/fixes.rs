//! The fork's built-in fixes (docs/develop/OPENBA-PARITY.md). Each corrects a behavior of the
//! original game that its own description or its players call a bug. They are on unless the run is
//! a retail run (`--vanilla`), which keeps the original's results exactly.
//!
//! Deviation: not in the original, which has none of them.

use std::sync::atomic::{AtomicBool, Ordering};

static RETAIL: AtomicBool = AtomicBool::new(false);

/// Choose the original's behavior (`true`) or the fixed one (`false`, the default) for the run.
pub fn set_retail(retail: bool) {
    RETAIL.store(retail, Ordering::Relaxed);
}

/// Are the fixes off, so the game behaves as the original does?
pub fn retail() -> bool {
    RETAIL.load(Ordering::Relaxed)
}
