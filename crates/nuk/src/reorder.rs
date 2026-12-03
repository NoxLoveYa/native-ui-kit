//! STUB (WP5): the model helper of the reorder list (phase-3-widgets.md section 5.19). The signature is final;
//! the body is empty until WP5 builds it. WP5 replaces this file and keeps the public name.

/// Move the row at `from` so that it ends at index `to` (a final index, as `moved(from, to)` reports it).
/// STUB: does nothing yet.
pub fn move_in<T: Clone + 'static>(model: &slint::VecModel<T>, from: usize, to: usize) {
    let _ = (model, from, to);
}
