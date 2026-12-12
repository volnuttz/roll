//! Polyhedral dice: shapes, faces, and where each number is printed.

use rapier3d::glamx::Vec3;
use std::collections::HashSet;

/// Die sizes that have a 3D model. Other sizes are rolled but not thrown.
pub const DRAWABLE_SIDES: [u32; 6] = [4, 6, 8, 10, 12, 20];

/// A printed number: a square on a face, owned by the face (or, on a d4, by
/// the corner it points at).
#[derive(Debug, Clone)]
pub struct Label {
    pub owner: usize,
    pub center: Vec3,
    pub normal: Vec3,
    pub up: Vec3,
    pub half_size: f32,
}

/// A die model in its own space, roughly one unit across.
#[derive(Debug, Clone)]
pub struct DieModel {
    pub sides: u32,
    pub vertices: Vec<Vec3>,
    /// Each face as vertex indices, counter-clockwise seen from outside.
    pub faces: Vec<Vec<usize>>,
    pub face_normals: Vec<Vec3>,
    pub labels: Vec<Label>,
    /// Direction that points up when an owner is the result: the face
    /// normal, or on a d4 the corner direction.
    pub owner_dirs: Vec<Vec3>,
    /// The number each owner shows before a roll is steered.
    pub base_values: Vec<u32>,
}

impl DieModel {
    /// Build the model for a supported die size.
    pub fn new(sides: u32) -> Option<Self> {
        let (raw, size) = match sides {
            4 => (tetrahedron(), 1.25),
            6 => (cube(), 0.95),
            8 => (octahedron(), 1.05),
            10 => (trapezohedron(), 1.0),
            12 => (dodecahedron(), 1.0),
            20 => (icosahedron(), 1.05),
            _ => return None,
        };
        let max_len = raw.iter().map(|v| v.length()).fold(0.0_f32, f32::max);
        let vertices: Vec<Vec3> = raw.iter().map(|v| *v / max_len * size).collect();
        let faces = hull_faces(&vertices);
        let face_normals: Vec<Vec3> = faces.iter().map(|f| face_normal(&vertices, f)).collect();

        let (labels, owner_dirs) = if sides == 4 {
            d4_labels(&vertices, &faces, &face_normals)
        } else {
            face_labels(sides, &vertices, &faces, &face_normals)
        };
        let base_values = base_values(sides, &owner_dirs);
        Some(Self {
            sides,
            vertices,
            faces,
            face_normals,
            labels,
            owner_dirs,
            base_values,
        })
    }

    /// The owner whose direction points most nearly along `up_in_model`,
    /// and how closely (1.0 = exactly).
    pub fn top_owner(&self, up_in_model: Vec3) -> (usize, f32) {
        self.owner_dirs
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.dot(up_in_model)))
            .fold(
                (0, f32::MIN),
                |best, cur| if cur.1 > best.1 { cur } else { best },
            )
    }

    /// Values per owner such that `top` shows `value`, swapping two labels
    /// of the base layout.
    pub fn steered_values(&self, top: usize, value: u32) -> Vec<u32> {
        let mut values = self.base_values.clone();
        if let Some(current) = values.iter().position(|&v| v == value) {
            values.swap(top, current);
        }
        values
    }
}

/// How a die's numbers are printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Faces {
    /// `1` to `sides`; a d10 prints its 10 as `0`.
    #[default]
    Plain,
    /// The tens die of a d100 pair: a d10 printed `10` to `90`, and `00` for
    /// its 10.
    Tens,
}

/// Text printed for a value on a die with `sides` faces.
pub fn label_text(sides: u32, value: u32) -> String {
    face_text(sides, value, Faces::Plain)
}

/// Text printed for a value, for either kind of face.
pub fn face_text(sides: u32, value: u32, faces: Faces) -> String {
    match (faces, sides, value) {
        (Faces::Tens, 10, 10) => "00".to_string(),
        (Faces::Tens, 10, _) => format!("{value}0"),
        (_, 10, 10) => "0".to_string(),
        (_, s, 6 | 9) if s >= 8 => format!("{value}."),
        _ => value.to_string(),
    }
}

/// The two d10 values that show a d100 result: tens (`10` prints `00`) and
/// units (`10` prints `0`). `00` and `0` together read 100.
pub fn percentile_pair(value: u32) -> (u32, u32) {
    let tens = value % 100 / 10;
    let units = value % 10;
    let as_d10 = |digit: u32| if digit == 0 { 10 } else { digit };
    (as_d10(tens), as_d10(units))
}

/// Every distinct label text any drawable die can show.
pub fn all_label_texts() -> Vec<String> {
    let mut texts: Vec<String> = Vec::new();
    let tens = (1..=10).map(|v| face_text(10, v, Faces::Tens));
    for text in DRAWABLE_SIDES
        .iter()
        .flat_map(|&sides| (1..=sides).map(move |v| label_text(sides, v)))
        .chain(tens)
    {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
    texts
}

// ── Raw shapes ────────────────────────────────────────────────────────────────

const PHI: f32 = 1.618_034;

fn tetrahedron() -> Vec<Vec3> {
    vec![
        Vec3::new(1.0, 1.0, 1.0),
        Vec3::new(1.0, -1.0, -1.0),
        Vec3::new(-1.0, 1.0, -1.0),
        Vec3::new(-1.0, -1.0, 1.0),
    ]
}

fn cube() -> Vec<Vec3> {
    let mut v = Vec::new();
    for x in [-1.0, 1.0] {
        for y in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                v.push(Vec3::new(x, y, z));
            }
        }
    }
    v
}

fn octahedron() -> Vec<Vec3> {
    vec![
        Vec3::X,
        Vec3::NEG_X,
        Vec3::Y,
        Vec3::NEG_Y,
        Vec3::Z,
        Vec3::NEG_Z,
    ]
}

/// Pentagonal trapezohedron. Ring height is chosen so the kites are planar:
/// apex height = ring height * (1 + cos 36°) / (1 - cos 36°).
fn trapezohedron() -> Vec<Vec3> {
    let c = 36.0_f32.to_radians().cos();
    let ring_z = 0.12;
    let apex = ring_z * (1.0 + c) / (1.0 - c);
    let mut v = vec![Vec3::new(0.0, 0.0, apex), Vec3::new(0.0, 0.0, -apex)];
    for k in 0..5_u8 {
        let a = (72.0 * f32::from(k)).to_radians();
        v.push(Vec3::new(a.cos(), a.sin(), ring_z));
        let b = (72.0 * f32::from(k) + 36.0).to_radians();
        v.push(Vec3::new(b.cos(), b.sin(), -ring_z));
    }
    v
}

fn dodecahedron() -> Vec<Vec3> {
    let mut v = cube();
    let (a, b) = (1.0 / PHI, PHI);
    for s1 in [-1.0, 1.0] {
        for s2 in [-1.0, 1.0] {
            v.push(Vec3::new(0.0, s1 * a, s2 * b));
            v.push(Vec3::new(s1 * a, s2 * b, 0.0));
            v.push(Vec3::new(s1 * b, 0.0, s2 * a));
        }
    }
    v
}

fn icosahedron() -> Vec<Vec3> {
    let mut v = Vec::new();
    for s1 in [-1.0, 1.0] {
        for s2 in [-1.0, 1.0] {
            v.push(Vec3::new(0.0, s1, s2 * PHI));
            v.push(Vec3::new(s1, s2 * PHI, 0.0));
            v.push(Vec3::new(s2 * PHI, 0.0, s1));
        }
    }
    v
}

// ── Faces ─────────────────────────────────────────────────────────────────────

/// Faces of a convex polyhedron given only its vertices: every plane through
/// three vertices that has all vertices on one side is a face.
fn hull_faces(vertices: &[Vec3]) -> Vec<Vec<usize>> {
    const EPS: f32 = 1e-3;
    let n = vertices.len();
    let mut seen: HashSet<Vec<usize>> = HashSet::new();
    let mut faces = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            for k in j + 1..n {
                let normal = (vertices[j] - vertices[i]).cross(vertices[k] - vertices[i]);
                if normal.length() < EPS {
                    continue;
                }
                let mut normal = normal.normalize();
                let mut d = normal.dot(vertices[i]);
                let side: Vec<f32> = vertices.iter().map(|v| normal.dot(*v) - d).collect();
                if side.iter().all(|&s| s >= -EPS) {
                    normal = -normal;
                    d = -d;
                } else if !side.iter().all(|&s| s <= EPS) {
                    continue;
                }
                let mut on_plane: Vec<usize> = (0..n)
                    .filter(|&m| (normal.dot(vertices[m]) - d).abs() < EPS)
                    .collect();
                on_plane.sort_unstable();
                if seen.insert(on_plane.clone()) {
                    faces.push(order_face(vertices, on_plane, normal));
                }
            }
        }
    }
    faces
}

/// Sort a face's vertices counter-clockwise around its outward normal.
fn order_face(vertices: &[Vec3], mut face: Vec<usize>, normal: Vec3) -> Vec<usize> {
    let center = centroid(vertices, &face);
    let u = (vertices[face[0]] - center).normalize();
    let w = normal.cross(u);
    face.sort_by(|&a, &b| {
        let pa = vertices[a] - center;
        let pb = vertices[b] - center;
        let aa = pa.dot(w).atan2(pa.dot(u));
        let ab = pb.dot(w).atan2(pb.dot(u));
        aa.total_cmp(&ab)
    });
    face
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a face has at most five vertices"
)]
fn centroid(vertices: &[Vec3], face: &[usize]) -> Vec3 {
    face.iter().map(|&i| vertices[i]).sum::<Vec3>() / face.len() as f32
}

fn face_normal(vertices: &[Vec3], face: &[usize]) -> Vec3 {
    let a = vertices[face[0]];
    (vertices[face[1]] - a)
        .cross(vertices[face[2]] - a)
        .normalize()
}

/// Distance from a face's centre to its nearest edge.
fn inradius(vertices: &[Vec3], face: &[usize]) -> f32 {
    let c = centroid(vertices, face);
    (0..face.len())
        .map(|i| {
            let a = vertices[face[i]];
            let b = vertices[face[(i + 1) % face.len()]];
            let ab = (b - a).normalize();
            let ac = c - a;
            (ac - ab * ac.dot(ab)).length()
        })
        .fold(f32::MAX, f32::min)
}

// ── Labels ────────────────────────────────────────────────────────────────────

fn face_labels(
    sides: u32,
    vertices: &[Vec3],
    faces: &[Vec<usize>],
    normals: &[Vec3],
) -> (Vec<Label>, Vec<Vec3>) {
    let labels = faces
        .iter()
        .zip(normals)
        .enumerate()
        .map(|(owner, (face, &normal))| {
            let center = centroid(vertices, face);
            // d10 numbers point at the kite's apex; others at the first corner.
            let toward = if sides == 10 {
                face.iter()
                    .map(|&i| vertices[i])
                    .max_by(|a, b| a.z.abs().total_cmp(&b.z.abs()))
                    .unwrap_or(vertices[face[0]])
            } else {
                vertices[face[0]]
            };
            let up = (toward - center).reject_from(normal).normalize();
            let scale = match sides {
                6 | 10 => 0.95,
                20 => 1.05,
                _ => 1.0,
            };
            Label {
                owner,
                center,
                normal,
                up,
                half_size: inradius(vertices, face) * scale,
            }
        })
        .collect();
    (labels, normals.to_vec())
}

/// d4: each face shows the three corner values, each printed near its corner;
/// the result is the corner pointing up.
fn d4_labels(vertices: &[Vec3], faces: &[Vec<usize>], normals: &[Vec3]) -> (Vec<Label>, Vec<Vec3>) {
    let mut labels = Vec::new();
    for (face, &normal) in faces.iter().zip(normals) {
        let center = centroid(vertices, face);
        let r = inradius(vertices, face);
        for &corner in face {
            let toward = vertices[corner] - center;
            labels.push(Label {
                owner: corner,
                center: center + toward * 0.5,
                normal,
                up: toward.reject_from(normal).normalize(),
                half_size: r * 0.62,
            });
        }
    }
    let dirs = vertices.iter().map(|v| v.normalize()).collect();
    (labels, dirs)
}

/// 1..=n, with opposite owners summing to n + 1 where opposites exist.
fn base_values(sides: u32, dirs: &[Vec3]) -> Vec<u32> {
    let n = dirs.len();
    let mut values = vec![0_u32; n];
    let mut next = 1;
    for i in 0..n {
        if values[i] != 0 {
            continue;
        }
        values[i] = next;
        let opposite = (0..n).find(|&j| values[j] == 0 && dirs[i].dot(dirs[j]) < -0.99);
        if let Some(j) = opposite {
            values[j] = sides + 1 - next;
        }
        next += 1;
        while values.contains(&next) {
            next += 1;
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawable_die_has_the_right_faces_and_values() {
        for sides in DRAWABLE_SIDES {
            let die = DieModel::new(sides).unwrap();
            assert_eq!(die.faces.len(), sides as usize, "d{sides} faces");
            let mut values = die.base_values.clone();
            values.sort_unstable();
            assert_eq!(values, (1..=sides).collect::<Vec<_>>(), "d{sides} values");
            let labels_expected = if sides == 4 { 12 } else { sides as usize };
            assert_eq!(die.labels.len(), labels_expected, "d{sides} labels");
        }
        assert!(DieModel::new(7).is_none());
    }

    #[test]
    fn opposite_faces_sum_to_sides_plus_one() {
        for sides in [6, 8, 10, 12, 20] {
            let die = DieModel::new(sides).unwrap();
            for (i, a) in die.owner_dirs.iter().enumerate() {
                for (j, b) in die.owner_dirs.iter().enumerate() {
                    if a.dot(*b) < -0.99 {
                        assert_eq!(die.base_values[i] + die.base_values[j], sides + 1);
                    }
                }
            }
        }
    }

    #[test]
    fn steering_puts_the_value_on_top() {
        for sides in DRAWABLE_SIDES {
            let die = DieModel::new(sides).unwrap();
            for top in 0..die.owner_dirs.len() {
                for value in 1..=sides {
                    let values = die.steered_values(top, value);
                    assert_eq!(values[top], value);
                    let mut sorted = values.clone();
                    sorted.sort_unstable();
                    assert_eq!(sorted, (1..=sides).collect::<Vec<_>>());
                }
            }
        }
    }

    #[test]
    fn label_texts_mark_six_and_nine() {
        assert_eq!(label_text(6, 6), "6");
        assert_eq!(label_text(20, 6), "6.");
        assert_eq!(label_text(12, 9), "9.");
        assert_eq!(label_text(10, 10), "0");
        assert_eq!(face_text(10, 10, Faces::Tens), "00");
        assert_eq!(face_text(10, 6, Faces::Tens), "60");
        assert!(all_label_texts().contains(&"00".to_string()));
        assert!(all_label_texts().len() <= 40);
    }

    #[test]
    fn percentile_pairs_read_back() {
        let read = |(tens, units): (u32, u32)| {
            let t = if tens == 10 { 0 } else { tens * 10 };
            let u = if units == 10 { 0 } else { units };
            if t + u == 0 { 100 } else { t + u }
        };
        for value in 1..=100 {
            assert_eq!(read(percentile_pair(value)), value, "{value}");
        }
        assert_eq!(percentile_pair(100), (10, 10));
        assert_eq!(percentile_pair(7), (10, 7));
        assert_eq!(percentile_pair(40), (4, 10));
    }
}
