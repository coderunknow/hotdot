//! Godot `Delaunay2D` port (upstream `core/math/delaunay_2d.h`,
//! header-only). Bowyer–Watson triangulation over point indices with a
//! super-triangle built from the bounding rect.
use crate::rect::Rect2;
use crate::vector2::Vector2;

/// Upstream `Delaunay2D::Triangle`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Triangle {
    /// Vertex indices into the input point list.
    pub points: [i32; 3],
    /// Circumcenter of the triangle.
    pub circum_center: Vector2,
    /// Squared circumradius.
    pub circum_radius_squared: f32,
}

impl Triangle {
    /// Upstream `Triangle(a, b, c)`; circumcircle fields start zeroed
    /// (upstream leaves them uninitialized until `create_triangle`).
    pub fn new(a: i32, b: i32, c: i32) -> Self {
        Self {
            points: [a, b, c],
            circum_center: Vector2::ZERO,
            circum_radius_squared: 0.0,
        }
    }
}

/// Upstream `Delaunay2D::Edge` (endpoint indices stored sorted).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    /// Sorted endpoint indices.
    pub points: [i32; 2],
    /// Set when two triangles share this edge (kept edges stay `false`).
    pub bad: bool,
}

impl Edge {
    /// Upstream `Edge(a, b)` — stores indices in sorted order so both
    /// orientations compare equal later.
    pub fn new(a: i32, b: i32) -> Self {
        let points = if a > b { [b, a] } else { [a, b] };
        Self { points, bad: false }
    }
}

/// Namespaced port of upstream `Delaunay2D`.
pub struct Delaunay2D;

impl Delaunay2D {
    /// Builds a triangle and fills in its circumcircle (upstream
    /// `create_triangle`).
    pub fn create_triangle(vertices: &[Vector2], a: i32, b: i32, c: i32) -> Triangle {
        let mut triangle = Triangle::new(a, b, c);
        let va = vertices[a as usize];
        let vb = vertices[b as usize];
        let vc = vertices[c as usize];
        let pa = vb - va;
        let pb = vc - va;
        let o = (pb * pa.length_squared() - pa * pb.length_squared()).orthogonal()
            / (pa.cross(pb) * 2.0);
        triangle.circum_radius_squared = o.length_squared();
        triangle.circum_center = o + va;
        triangle
    }

    /// Delaunay triangulation of `p_points`; returns triangles over the
    /// original indices (super-triangle vertices filtered out). Fewer than
    /// 3 points → empty (upstream contract).
    pub fn triangulate(p_points: &[Vector2]) -> Vec<Triangle> {
        let point_count = p_points.len();
        if point_count <= 2 {
            return Vec::new();
        }
        let mut points = p_points.to_vec();
        // Bounding rectangle of the input.
        let mut rect = Rect2::new(p_points[0], Vector2::ZERO);
        for p in p_points.iter().skip(1) {
            rect.expand_to(*p);
        }
        let delta_max = rect.size.x.max(rect.size.y);
        let center = rect.get_center();
        // Bounding triangle around the rectangle.
        points.push(Vector2::new(
            center.x - delta_max * 16.0,
            center.y - delta_max,
        ));
        points.push(Vector2::new(center.x, center.y + delta_max * 16.0));
        points.push(Vector2::new(
            center.x + delta_max * 16.0,
            center.y - delta_max,
        ));
        let pc = point_count as i32;
        let mut triangles = vec![Self::create_triangle(&points, pc, pc + 1, pc + 2)];
        for i in 0..point_count {
            let mut polygon: Vec<Edge> = Vec::new();
            // Save the edges of triangles whose circumcircles contain the
            // i-th vertex, then delete those triangles.
            for j in (0..triangles.len()).rev() {
                if points[i].distance_squared_to(triangles[j].circum_center)
                    < triangles[j].circum_radius_squared
                {
                    polygon.push(Edge::new(triangles[j].points[0], triangles[j].points[1]));
                    polygon.push(Edge::new(triangles[j].points[1], triangles[j].points[2]));
                    polygon.push(Edge::new(triangles[j].points[2], triangles[j].points[0]));
                    triangles.remove(j);
                }
            }
            // Create a triangle for every unique edge.
            for j in 0..polygon.len() {
                if polygon[j].bad {
                    continue;
                }
                for k in j + 1..polygon.len() {
                    if polygon[k].points == polygon[j].points {
                        polygon[j].bad = true;
                        polygon[k].bad = true;
                        // No more than two triangles share an edge, so no
                        // more than two edges can share vertices.
                        break;
                    }
                }
                if !polygon[j].bad {
                    triangles.push(Self::create_triangle(
                        &points,
                        polygon[j].points[0],
                        polygon[j].points[1],
                        i as i32,
                    ));
                }
            }
        }
        // Filter out triangles containing vertices of the bounding triangle.
        triangles.retain(|t| t.points[0] < pc && t.points[1] < pc && t.points[2] < pc);
        triangles
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOL: f32 = 1e-4;

    #[test]
    fn edge_sorts_endpoints() {
        assert_eq!(Edge::new(5, 2).points, [2, 5]);
        assert_eq!(Edge::new(2, 5).points, [2, 5]);
        assert!(!Edge::new(1, 2).bad);
    }

    #[test]
    fn create_triangle_circumcircle() {
        // Right triangle → circumcenter at the hypotenuse midpoint.
        let pts = [
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, 1.0),
        ];
        let t = Delaunay2D::create_triangle(&pts, 0, 1, 2);
        assert!(t.circum_center.distance_to(Vector2::new(0.5, 0.5)) <= TOL);
        assert!((t.circum_radius_squared - 0.5).abs() <= TOL);
    }

    #[test]
    fn triangulate_simple_shapes() {
        // Fewer than 3 points → empty.
        assert!(Delaunay2D::triangulate(&[Vector2::new(0.0, 0.0)]).is_empty());
        assert!(Delaunay2D::triangulate(&[]).is_empty());
        // One triangle.
        let tri = Delaunay2D::triangulate(&[
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, 1.0),
        ]);
        assert_eq!(tri.len(), 1);
        assert_eq!(tri[0].points, [0, 1, 2]);
        // Square → two triangles, all indices in range.
        let square = Delaunay2D::triangulate(&[
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(1.0, 1.0),
            Vector2::new(0.0, 1.0),
        ]);
        assert_eq!(square.len(), 2, "got {square:?}");
        for t in square.iter() {
            for idx in t.points.iter() {
                assert!((0..4).contains(idx));
            }
        }
    }
}
