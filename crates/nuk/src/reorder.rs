//! The model helper of the reorder list (phase-3-widgets.md section 5.19).
//!
//! `ReorderList` reports `moved(from, to)` where `to` is the **final** index of the row (what
//! `ReorderMath.final-index` gives), and leaves the model to the app. This is the one line the app writes:
//!
//! ```ignore
//! list.on_moved(move |from, to| nuk::reorder::move_in(&rows, from as usize, to as usize));
//! ```

use slint::{Model, VecModel};

/// Move the row at `from` so that it ends at index `to` (a final index, as `moved(from, to)` reports it): the row is
/// taken out and put back in, so the rows between shift by one. Does nothing when `from == to` or when either index
/// is out of range (a stale event of a list that has changed since).
pub fn move_in<T: Clone + 'static>(model: &VecModel<T>, from: usize, to: usize) {
    let n = model.row_count();
    if from >= n || to >= n || from == to {
        return;
    }
    let row = model.remove(from);
    model.insert(to, row);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(items: &[&str]) -> VecModel<String> {
        VecModel::from(items.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    fn rows(m: &VecModel<String>) -> String {
        m.iter().collect::<Vec<_>>().join("")
    }

    /// RL6: the row ends at `to`, forward and backward, and the others keep their order.
    #[test]
    fn moves_forward_and_backward() {
        let m = model(&["a", "b", "c", "d"]);
        move_in(&m, 0, 2);
        assert_eq!(rows(&m), "bcad");
        move_in(&m, 3, 0);
        assert_eq!(rows(&m), "dbca");
        move_in(&m, 1, 2);
        assert_eq!(rows(&m), "dcba");
        move_in(&m, 2, 1);
        assert_eq!(rows(&m), "dbca");
    }

    /// The ends are reachable.
    #[test]
    fn moves_to_the_ends() {
        let m = model(&["a", "b", "c"]);
        move_in(&m, 0, 2);
        assert_eq!(rows(&m), "bca");
        move_in(&m, 2, 0);
        assert_eq!(rows(&m), "abc");
    }

    /// No change: the same index, an index past the end, an empty model, a one-row model.
    #[test]
    fn ignores_nothing_to_do() {
        let m = model(&["a", "b", "c"]);
        move_in(&m, 1, 1);
        move_in(&m, 3, 0);
        move_in(&m, 0, 3);
        move_in(&m, usize::MAX, 0);
        assert_eq!(rows(&m), "abc");
        let empty = model(&[]);
        move_in(&empty, 0, 0);
        assert_eq!(empty.row_count(), 0);
        let one = model(&["a"]);
        move_in(&one, 0, 1);
        assert_eq!(rows(&one), "a");
    }

    /// Slint's rule behind it: dropping into gap `k` lands at `k - 1` when `k > from` (what the list reports).
    #[test]
    fn a_reported_move_reproduces_the_final_order() {
        for from in 0..5usize {
            for final_index in 0..5usize {
                let m = model(&["a", "b", "c", "d", "e"]);
                let moved = m.row_data(from).unwrap();
                move_in(&m, from, final_index);
                assert_eq!(m.row_data(final_index).unwrap(), moved, "{from} -> {final_index}");
                assert_eq!(m.row_count(), 5);
            }
        }
    }
}
