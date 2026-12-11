//! Merge per-char boxes into per-line boxes.

use docintel_core::BBox;

/// Walk boxes in order (skipping `None`) and merge them into line boxes. A new
/// line starts when vertical overlap with the current line is < 50 % of the
/// smaller height, or x jumps backwards by more than 1 pt.
pub fn line_boxes(boxes: &[Option<BBox>]) -> Vec<BBox> {
    let mut out: Vec<BBox> = Vec::new();
    let mut last_x1 = f32::NEG_INFINITY;
    for b in boxes.iter().flatten() {
        let same_line = out.last().is_some_and(|cur| {
            let overlap = cur.y1.min(b.y1) - cur.y0.max(b.y0);
            let min_h = (cur.y1 - cur.y0).min(b.y1 - b.y0);
            overlap >= 0.5 * min_h && b.x0 >= last_x1 - 1.0
        });
        match out.last_mut() {
            Some(cur) if same_line => *cur = cur.union(b),
            _ => out.push(*b),
        }
        last_x1 = b.x1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn line_boxes_merge_same_line_split_new_line() {
        let b = |x0, y0, x1, y1| Some(BBox { x0, y0, x1, y1 });
        let v = vec![
            b(0., 0., 5., 10.),
            b(5., 0., 10., 10.),
            None,
            b(0., 12., 5., 22.),
        ];
        assert_eq!(
            line_boxes(&v),
            vec![
                BBox {
                    x0: 0.,
                    y0: 0.,
                    x1: 10.,
                    y1: 10.
                },
                BBox {
                    x0: 0.,
                    y0: 12.,
                    x1: 5.,
                    y1: 22.
                }
            ]
        );
    }
    #[test]
    fn x_going_backwards_starts_new_line() {
        let b = |x0, y0, x1, y1| Some(BBox { x0, y0, x1, y1 });
        let v = vec![b(50., 0., 60., 10.), b(0., 0., 5., 10.)];
        assert_eq!(line_boxes(&v).len(), 2);
    }
}
