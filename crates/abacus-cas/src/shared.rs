//! The reference-counted pointer behind every expression.

#[cfg(all(feature = "sync", not(target_has_atomic = "ptr")))]
compile_error!("this target has no atomic pointers; use default-features = false");

#[cfg(all(feature = "sync", target_has_atomic = "ptr"))]
pub(crate) type Shared<T> = alloc::sync::Arc<T>;

#[cfg(not(all(feature = "sync", target_has_atomic = "ptr")))]
pub(crate) type Shared<T> = alloc::rc::Rc<T>;
