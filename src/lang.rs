//! Language of the few texts that leave the engine without passing through the
//! interface. Its messages stay in Spanish and the interface translates them.
use std::sync::atomic::{AtomicBool, Ordering};

static ENGLISH: AtomicBool = AtomicBool::new(false);

#[cfg(feature = "desktop")]
pub(crate) fn use_english() {
    ENGLISH.store(true, Ordering::Relaxed);
}
pub(crate) fn pick(spanish: &'static str, english: &'static str) -> &'static str {
    if ENGLISH.load(Ordering::Relaxed) {
        english
    } else {
        spanish
    }
}
