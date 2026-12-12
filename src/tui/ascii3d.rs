//! Software renderer that draws the 3D dice tray as coloured ASCII.
//!
//! The dice use the same models ([`DieModel`]) and recorded throws as the
//! `--gui` window. Each terminal cell is one sample: the faces are projected
//! with a perspective camera looking straight down, rasterised with a depth
//! buffer, and shaded with a character ramp plus a foreground and background
//! colour. The number on the face that points up is printed on top.

use crate::shared::sim::geometry::{DieModel, Faces, face_text};
use crate::shared::sim::physics::Placement;
use rapier3d::glamx::{Vec2, Vec3};

/// Half the visible floor height in world units; the width follows the aspect.
pub const HALF_Y: f32 = 3.0;
/// Width of a terminal cell divided by its height.
const CELL_ASPECT: f32 = 0.5;
const FOV_Y_DEGREES: f32 = 35.0;
/// Characters from dark to bright.
const RAMP: &[u8] = b".:-=+*#%@";

/// A die to draw.
pub struct DieView<'a> {
    pub model: &'a DieModel,
    /// Value printed for each label owner.
    pub values: &'a [u32],
    pub placement: Placement,
    pub scale: f32,
    /// 1.0 for full colour, lower to dim a die that does not count.
    pub tint: f32,
    /// How the numbers are printed (the tens die of a d100 differs).
    pub faces: Faces,
    /// A halo of this colour around the die, at this strength (0 to 1).
    pub glow: Option<([u8; 3], f32)>,
}

/// Colours of the tray.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub tray: [u8; 3],
    pub dice: [u8; 3],
    pub ink: [u8; 3],
}

/// One terminal cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub ch: char,
    pub fg: [u8; 3],
    pub bg: [u8; 3],
    pub bold: bool,
}

/// A rendered tray, row by row.
pub struct Canvas {
    pub width: usize,
    pub cells: Vec<Cell>,
}

impl Canvas {
    pub fn get(&self, x: usize, y: usize) -> Cell {
        self.cells[y * self.width + x]
    }
}

/// The floor area a canvas of `cols` × `rows` cells shows, as half extents.
pub fn half_extent(cols: u16, rows: u16) -> Vec2 {
    let aspect = f32::from(cols.max(1)) * CELL_ASPECT / f32::from(rows.max(1));
    Vec2::new(HALF_Y * aspect, HALF_Y)
}

/// Which face of which die covers a cell, and how far up it is.
#[derive(Clone, Copy)]
struct Hit {
    die: usize,
    face: usize,
    z: f32,
    light: f32,
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "terminal cell coordinates converted to and from f32"
)]
#[expect(
    clippy::too_many_lines,
    reason = "one rasteriser pass: project, fill, shade, label"
)]
pub fn render(dice: &[DieView<'_>], width: usize, height: usize, palette: &Palette) -> Canvas {
    let half = half_extent(
        u16::try_from(width).unwrap_or(u16::MAX),
        u16::try_from(height).unwrap_or(u16::MAX),
    );
    let camera = HALF_Y / (FOV_Y_DEGREES.to_radians() / 2.0).tan();
    let (w, h) = (width as f32, height as f32);
    let project = |p: Vec3| -> Vec2 {
        let k = camera / (camera - p.z).max(0.5);
        Vec2::new(
            (p.x * k / half.x).midpoint(1.0) * w,
            (1.0 - p.y * k / half.y) / 2.0 * h,
        )
    };
    let cell_world = |x: usize, y: usize| -> Vec2 {
        Vec2::new(
            ((x as f32 + 0.5) / w * 2.0 - 1.0) * half.x,
            (1.0 - (y as f32 + 0.5) / h * 2.0) * half.y,
        )
    };

    // Felt with a soft vignette and contact shadows.
    let mut cells = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let p = cell_world(x, y);
            let edge = (p.x / half.x).powi(2).max((p.y / half.y).powi(2));
            let mut light = 1.0 - 0.25 * edge;
            for d in dice {
                let pos = d.placement.position;
                let lift = (pos.z / (d.scale * 6.0)).clamp(0.0, 1.0);
                let radius = d.scale * (1.15 + lift * 0.8);
                let centre = Vec2::new(pos.x + 0.2 * d.scale, pos.y - 0.25 * d.scale);
                let dist = (p - centre).length() / radius;
                if dist < 1.0 {
                    let strength = (1.0 - lift).max(0.2) * d.tint.max(0.6);
                    light *= 1.0 - 0.55 * strength * (1.0 - dist * dist);
                }
            }
            cells.push(Cell {
                ch: ' ',
                fg: palette.tray,
                bg: shade(palette.tray, light),
                bold: false,
            });
        }
    }

    // Dice bodies.
    let light_dir = Vec3::new(-0.35, 0.45, 1.0).normalize();
    let eye = Vec3::new(0.0, 0.0, camera);
    let mut hits: Vec<Option<Hit>> = vec![None; width * height];
    for (di, d) in dice.iter().enumerate() {
        let to_world = |v: Vec3| d.placement.rotation * (v * d.scale) + d.placement.position;
        let world: Vec<Vec3> = d.model.vertices.iter().map(|&v| to_world(v)).collect();
        let screen: Vec<Vec2> = world.iter().map(|&v| project(v)).collect();
        for (fi, (face, n)) in d.model.faces.iter().zip(&d.model.face_normals).enumerate() {
            let normal = d.placement.rotation * *n;
            let centroid = face.iter().map(|&i| world[i]).sum::<Vec3>() / face.len() as f32;
            if normal.dot(eye - centroid) <= 0.0 {
                continue;
            }
            let diffuse = normal.dot(light_dir).max(0.0);
            let shine = normal
                .dot((light_dir + Vec3::Z).normalize())
                .max(0.0)
                .powi(12);
            let light = 0.3 + 0.7 * diffuse + 0.35 * shine;
            let (mut min, mut max) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
            for &i in face {
                min = min.min(screen[i]);
                max = max.max(screen[i]);
            }
            let x0 = min.x.floor().max(0.0) as usize;
            let y0 = min.y.floor().max(0.0) as usize;
            let x1 = (max.x.ceil().max(0.0) as usize).min(width);
            let y1 = (max.y.ceil().max(0.0) as usize).min(height);
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let Some(z) = fan_depth(face, &screen, &world, p) else {
                        continue;
                    };
                    let slot = &mut hits[y * width + x];
                    if slot.is_none_or(|hit| z > hit.z) {
                        *slot = Some(Hit {
                            die: di,
                            face: fi,
                            z,
                            light,
                        });
                    }
                }
            }
        }
    }

    for y in 0..height {
        for x in 0..width {
            let Some(hit) = hits[y * width + x] else {
                continue;
            };
            // Darken the first cell past a face boundary so faces read apart.
            let differs =
                |other: Option<Hit>| other.is_none_or(|o| o.die != hit.die || o.face != hit.face);
            let edge = (x + 1 < width && differs(hits[y * width + x + 1]))
                || (y + 1 < height && differs(hits[(y + 1) * width + x]));
            let tint = dice[hit.die].tint;
            let light = hit.light * tint * if edge { 0.72 } else { 1.0 };
            let ramp = ((light / 1.2).clamp(0.0, 1.0) * (RAMP.len() - 1) as f32).round() as usize;
            cells[y * width + x] = Cell {
                ch: char::from(RAMP[ramp]),
                fg: shade(palette.dice, light * 0.72),
                bg: shade(palette.dice, light),
                bold: false,
            };
        }
    }

    // Halo: felt cells next to a glowing die take on its colour.
    let glowing = |x: usize, y: usize| hits[y * width + x].and_then(|hit| dice[hit.die].glow);
    for y in 0..height {
        for x in 0..width {
            if hits[y * width + x].is_some() {
                continue;
            }
            let near = (y.saturating_sub(1)..(y + 2).min(height))
                .flat_map(|ny| (x.saturating_sub(2)..(x + 3).min(width)).map(move |nx| (nx, ny)))
                .find_map(|(nx, ny)| glowing(nx, ny));
            if let Some((colour, strength)) = near {
                let cell = &mut cells[y * width + x];
                cell.bg = mix(cell.bg, colour, 0.65 * strength);
            }
        }
    }

    // Numbers on the face that points up, lowest die first.
    let mut order: Vec<usize> = (0..dice.len()).collect();
    order.sort_by(|&a, &b| {
        dice[a]
            .placement
            .position
            .z
            .total_cmp(&dice[b].placement.position.z)
    });
    for di in order {
        let d = &dice[di];
        let up = d.placement.rotation.inverse() * Vec3::Z;
        let (top, _) = d.model.top_owner(up);
        let Some(&value) = d.values.get(top) else {
            continue;
        };
        let owned: Vec<Vec3> = d
            .model
            .labels
            .iter()
            .filter(|l| l.owner == top)
            .map(|l| d.placement.rotation * (l.center * d.scale) + d.placement.position)
            .collect();
        if owned.is_empty() {
            continue;
        }
        let at = project(owned.iter().copied().sum::<Vec3>() / owned.len() as f32);
        let text = face_text(d.model.sides, value, d.faces);
        let len = text.chars().count();
        let row = at.y.floor();
        let start = (at.x - len as f32 / 2.0).round();
        if row < 0.0 || row >= h || start < 0.0 || start + len as f32 > w {
            continue;
        }
        let (row, start) = (row as usize, start as usize);
        let covered =
            (start..start + len).all(|x| hits[row * width + x].is_some_and(|hit| hit.die == di));
        if !covered {
            continue;
        }
        let ink = mix(palette.ink, palette.dice, 1.0 - d.tint);
        for (i, ch) in text.chars().enumerate() {
            let cell = &mut cells[row * width + start + i];
            *cell = Cell {
                ch,
                fg: ink,
                bg: shade(palette.dice, (1.05 * d.tint).max(0.4)),
                bold: true,
            };
        }
    }

    Canvas { width, cells }
}

/// Depth of the face at screen point `p`, if `p` falls inside it.
#[expect(
    clippy::many_single_char_names,
    reason = "barycentric coordinates use the usual a, b, c, p, u, v, t"
)]
fn fan_depth(face: &[usize], screen: &[Vec2], world: &[Vec3], p: Vec2) -> Option<f32> {
    let a = screen[face[0]];
    for i in 1..face.len() - 1 {
        let (b, c) = (screen[face[i]], screen[face[i + 1]]);
        let area = cross(b - a, c - a);
        if area.abs() < 1e-6 {
            continue;
        }
        let u = cross(b - p, c - p) / area;
        let v = cross(c - p, a - p) / area;
        let t = 1.0 - u - v;
        if u >= 0.0 && v >= 0.0 && t >= 0.0 {
            return Some(u * world[face[0]].z + v * world[face[i]].z + t * world[face[i + 1]].z);
        }
    }
    None
}

fn cross(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0..=255 first"
)]
fn shade(c: [u8; 3], light: f32) -> [u8; 3] {
    c.map(|v| (f32::from(v) * light).clamp(0.0, 255.0).round() as u8)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a blend of two u8 channels stays in 0..=255"
)]
fn mix(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    let mut out = [0; 3];
    for i in 0..3 {
        out[i] = (f32::from(a[i]) * (1.0 - t) + f32::from(b[i]) * t).round() as u8;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rapier3d::glamx::Quat;

    const PALETTE: Palette = Palette {
        tray: [0x9c, 0x1d, 0x22],
        dice: [0xef, 0xe6, 0xd8],
        ink: [0, 0, 0],
    };

    fn text(canvas: &Canvas) -> String {
        (0..canvas.cells.len() / canvas.width)
            .map(|y| {
                (0..canvas.width)
                    .map(|x| canvas.get(x, y).ch)
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn empty_tray_is_felt() {
        let canvas = render(&[], 40, 12, &PALETTE);
        assert_eq!(canvas.cells.len(), 40 * 12);
        assert!(canvas.cells.iter().all(|c| c.ch == ' '));
        // The vignette darkens the corners.
        assert!(canvas.get(0, 0).bg[0] < canvas.get(20, 6).bg[0]);
    }

    #[test]
    fn a_flat_cube_shows_its_top_number() {
        let model = DieModel::new(6).unwrap();
        let up = Vec3::Z;
        let (top, _) = model.top_owner(up);
        let values = model.steered_values(top, 5);
        let die = DieView {
            model: &model,
            values: &values,
            placement: Placement {
                position: Vec3::new(0.0, 0.0, 0.0),
                rotation: Quat::IDENTITY,
            },
            scale: 1.4,
            tint: 1.0,
            faces: Faces::Plain,
            glow: None,
        };
        let canvas = render(&[die], 48, 16, &PALETTE);
        let drawn = text(&canvas);
        assert!(drawn.contains('5'), "{drawn}");
        let body = canvas.cells.iter().filter(|c| c.ch != ' ').count();
        assert!(body > 20, "{drawn}");
        let five = canvas.cells.iter().find(|c| c.ch == '5').unwrap();
        assert!(five.bold);
        assert_eq!(five.fg, PALETTE.ink);
    }

    #[test]
    fn every_die_renders_and_dimmed_dice_are_darker() {
        for sides in crate::shared::sim::geometry::DRAWABLE_SIDES {
            let model = DieModel::new(sides).unwrap();
            let values = model.base_values.clone();
            let place = Placement {
                position: Vec3::new(0.0, 0.0, 0.5),
                rotation: Quat::from_rotation_x(0.4) * Quat::from_rotation_z(0.3),
            };
            let bright = render(
                &[DieView {
                    model: &model,
                    values: &values,
                    placement: place,
                    scale: 1.5,
                    tint: 1.0,
                    faces: Faces::Plain,
                    glow: None,
                }],
                40,
                14,
                &PALETTE,
            );
            let dim = render(
                &[DieView {
                    model: &model,
                    values: &values,
                    placement: place,
                    scale: 1.5,
                    tint: 0.5,
                    faces: Faces::Plain,
                    glow: None,
                }],
                40,
                14,
                &PALETTE,
            );
            let sum = |c: &Canvas| -> u32 {
                c.cells
                    .iter()
                    .filter(|c| c.ch != ' ' && !c.bold)
                    .map(|c| u32::from(c.fg[0]))
                    .sum()
            };
            assert!(sum(&bright) > 0, "d{sides} not drawn");
            assert!(sum(&dim) < sum(&bright), "d{sides} not dimmed");
        }
    }

    #[test]
    fn tens_dice_print_tens_and_glowing_dice_have_a_halo() {
        let model = DieModel::new(10).unwrap();
        let (top, _) = model.top_owner(Vec3::Z);
        let values = model.steered_values(top, 7);
        let place = Placement {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
        };
        let view = |glow| DieView {
            model: &model,
            values: &values,
            placement: place,
            scale: 1.4,
            tint: 1.0,
            faces: Faces::Tens,
            glow,
        };
        let plain = render(&[view(None)], 48, 16, &PALETTE);
        assert!(text(&plain).contains("70"), "{}", text(&plain));
        let gold = [0xff, 0xd0, 0x40];
        let lit = render(&[view(Some((gold, 1.0)))], 48, 16, &PALETTE);
        let changed: Vec<(Cell, Cell)> = plain
            .cells
            .iter()
            .zip(&lit.cells)
            .filter(|(a, b)| a != b)
            .map(|(a, b)| (*a, *b))
            .collect();
        assert!(changed.len() > 10, "no halo");
        // Only felt around the die changes, and it turns towards the glow.
        for (before, after) in changed {
            assert_eq!(before.ch, ' ');
            assert!(after.bg[1] > before.bg[1]);
        }
    }
}
