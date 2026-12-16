//! Internal ear-clipping triangulation (upstream `triangulate.h/.cpp`),
//! used by `Geometry2D::triangulate_polygon`. Not part of the public API.
use crate::math::CMP_EPSILON;
use crate::vector2::Vector2;

/// Upstream `Triangulate` helpers (module-private).
pub(crate) struct Triangulate;

impl Triangulate {
    /// Signed area of the contour (upstream `get_area`; the loop starts
    /// with `p = n - 1` to wrap the last edge into the first vertex).
    pub(crate) fn get_area(contour: &[Vector2]) -> f32 {
        let n = contour.len();
        if n == 0 {
            return 0.0;
        }
        let mut a = 0.0_f32;
        let mut p = n - 1;
        for q in 0..n {
            a += contour[p].cross(contour[q]);
            p = q;
        }
        a * 0.5
    }

    /// Point-in-triangle by cross-product signs. Counterintuitive upstream
    /// mapping preserved verbatim: `include_edges = true` selects the
    /// *strict* (`> 0`) test; `false` allows zero crosses (`>= 0`).
    #[allow(clippy::too_many_arguments)]
    fn is_inside_triangle(
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        cx: f32,
        cy: f32,
        px: f32,
        py: f32,
        include_edges: bool,
    ) -> bool {
        let ax2 = cx - bx;
        let ay2 = cy - by;
        let bx2 = ax - cx;
        let by2 = ay - cy;
        let cx2 = bx - ax;
        let cy2 = by - ay;
        let apx = px - ax;
        let apy = py - ay;
        let bpx = px - bx;
        let bpy = py - by;
        let cpx = px - cx;
        let cpy = py - cy;
        let a_cross_bp = ax2 * bpy - ay2 * bpx;
        let c_cross_ap = cx2 * apy - cy2 * apx;
        let b_cross_cp = bx2 * cpy - by2 * cpx;
        if include_edges {
            a_cross_bp > 0.0 && b_cross_cp > 0.0 && c_cross_ap > 0.0
        } else {
            a_cross_bp >= 0.0 && b_cross_cp >= 0.0 && c_cross_ap >= 0.0
        }
    }

    /// Ear test for the candidate triangle `<u, v, w>` (indices into
    /// `values`, which maps polygon positions to contour vertices).
    fn snip(
        contour: &[Vector2],
        u: usize,
        v: usize,
        w: usize,
        n: usize,
        values: &[usize],
        relaxed: bool,
    ) -> bool {
        let a = contour[values[u]];
        let b = contour[values[v]];
        let c = contour[values[w]];
        // Aligned vertices may force a zero-area last triangle; the strict
        // threshold would reject it and prevent completion, so the relaxed
        // pass allows them (upstream comment).
        let threshold = if relaxed { -CMP_EPSILON } else { CMP_EPSILON };
        if threshold > ((b.x - a.x) * (c.y - a.y)) - ((b.y - a.y) * (c.x - a.x)) {
            return false;
        }
        for p in 0..n {
            if p == u || p == v || p == w {
                continue;
            }
            let pt = contour[values[p]];
            if Self::is_inside_triangle(a.x, a.y, b.x, b.y, c.x, c.y, pt.x, pt.y, relaxed) {
                return false;
            }
        }
        true
    }

    /// Ear-clipping triangulation; appends index triples to `r_result`
    /// (contour vertex indices). Returns `false` for `< 3` vertices or a
    /// probable bad polygon (after one relaxed retry, per upstream).
    pub(crate) fn triangulate(contour: &[Vector2], r_result: &mut Vec<i32>) -> bool {
        let n = contour.len();
        if n < 3 {
            return false;
        }
        // We want a counter-clockwise polygon in `values`.
        let mut values: Vec<usize> = if 0.0 < Self::get_area(contour) {
            (0..n).collect()
        } else {
            (0..n).map(|v| (n - 1) - v).collect()
        };
        let mut relaxed = false;
        let mut nv = n;
        // Error-detection counter (signed like upstream's int so the
        // post-decrement can go negative before the trigger fires).
        let mut count: i32 = 2 * nv as i32;
        let mut v_idx = nv - 1;
        while nv > 2 {
            let trigger = count <= 0;
            count -= 1;
            if trigger {
                if relaxed {
                    // Triangulate: ERROR - probable bad polygon!
                    return false;
                }
                // Aligned vertices may need the relaxed pass; retry once.
                count = 2 * nv as i32;
                relaxed = true;
            }
            // Three consecutive vertices of the current polygon.
            let mut u = v_idx;
            if nv <= u {
                u = 0;
            }
            v_idx = u + 1;
            if nv <= v_idx {
                v_idx = 0;
            }
            let mut w = v_idx + 1;
            if nv <= w {
                w = 0;
            }
            if Self::snip(contour, u, v_idx, w, nv, &values, relaxed) {
                // Output the triangle, then remove v from the polygon.
                r_result.push(values[u] as i32);
                r_result.push(values[v_idx] as i32);
                r_result.push(values[w] as i32);
                for s in v_idx..nv - 1 {
                    values[s] = values[s + 1];
                }
                nv -= 1;
                count = 2 * nv as i32;
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_sign_follows_winding() {
        let ccw = [
            Vector2::new(0.0, 0.0),
            Vector2::new(2.0, 0.0),
            Vector2::new(2.0, 2.0),
            Vector2::new(0.0, 2.0),
        ];
        let mut cw = ccw;
        cw.reverse();
        assert!((Triangulate::get_area(&ccw) - 4.0).abs() < 1e-5);
        assert!((Triangulate::get_area(&cw) + 4.0).abs() < 1e-5);
        assert_eq!(Triangulate::get_area(&[]), 0.0);
    }

    #[test]
    fn triangulate_square_both_windings() {
        let ccw = [
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(1.0, 1.0),
            Vector2::new(0.0, 1.0),
        ];
        let mut out = Vec::new();
        assert!(Triangulate::triangulate(&ccw, &mut out));
        assert_eq!(out.len(), 6, "two triangles: {out:?}");
        let mut cw = ccw;
        cw.reverse();
        let mut out2 = Vec::new();
        assert!(Triangulate::triangulate(&cw, &mut out2));
        assert_eq!(out2.len(), 6, "two triangles: {out2:?}");
    }

    #[test]
    fn triangulate_rejects_degenerate_input() {
        let mut out = Vec::new();
        assert!(!Triangulate::triangulate(
            &[Vector2::new(0.0, 0.0)],
            &mut out
        ));
        assert!(out.is_empty());
        assert!(!Triangulate::triangulate(&[], &mut out));
        assert!(out.is_empty());
    }
}
