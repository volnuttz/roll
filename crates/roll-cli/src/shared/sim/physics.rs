//! Throws dice in a rapier world ahead of time and records the motion.
//!
//! The roll's values are already decided by `roll_detailed()`. The simulation
//! only decides how the dice tumble; afterwards each die's labels are swapped
//! so that the face that landed on top shows the decided value.

use super::geometry::DieModel;
use rand::Rng;
use rapier3d::glamx::{Quat, Vec2, Vec3};
use rapier3d::prelude::*;

/// Recording rate of the throw, in frames per second.
pub const FPS: f32 = 60.0;
const STEPS_PER_FRAME: usize = 2;
const MAX_SECONDS: f32 = 6.0;
const GRAVITY: f32 = -45.0;

/// A die's place in the world at one moment.
#[derive(Debug, Clone, Copy)]
pub struct Placement {
    pub position: Vec3,
    pub rotation: Quat,
}

/// A recorded throw.
#[derive(Debug, Clone)]
pub struct Throw {
    /// `frames[f][d]`: placement of die `d` at frame `f`.
    pub frames: Vec<Vec<Placement>>,
    /// Owner (face or d4 corner) of each die that ended up on top.
    pub top_owners: Vec<usize>,
}

impl Throw {
    pub fn last(&self) -> &[Placement] {
        self.frames.last().map_or(&[], Vec::as_slice)
    }
}

/// Throw `dice` (models scaled by `scale`) across a floor whose walls sit at
/// `±half_extent`. Retries a few times if a die comes to rest cocked.
pub fn throw(dice: &[&DieModel], scale: f32, half_extent: Vec2, rng: &mut impl Rng) -> Throw {
    let mut best = simulate(dice, scale, half_extent, rng);
    for _ in 0..5 {
        if best.1 {
            break;
        }
        best = simulate(dice, scale, half_extent, rng);
    }
    best.0
}

/// Returns the throw and whether every die rests flat.
#[expect(
    clippy::too_many_lines,
    reason = "one rapier world, built and stepped in order"
)]
#[expect(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "small positive counts (dice, rows, frames) converted to and from f32"
)]
fn simulate(dice: &[&DieModel], scale: f32, half: Vec2, rng: &mut impl Rng) -> (Throw, bool) {
    let mut bodies = RigidBodySet::new();
    let mut colliders = ColliderSet::new();

    // Floor, walls and a lid so nothing escapes the tray.
    let floor = ColliderBuilder::cuboid(half.x * 2.0, half.y * 2.0, 1.0)
        .translation(Vec3::new(0.0, 0.0, -1.0))
        .friction(0.7)
        .restitution(0.3)
        .build();
    colliders.insert(floor);
    let wall_h = 20.0;
    let t = 1.0;
    for (pos, size) in [
        (
            Vec3::new(half.x + t, 0.0, wall_h),
            Vec3::new(t, half.y * 2.0, wall_h),
        ),
        (
            Vec3::new(-half.x - t, 0.0, wall_h),
            Vec3::new(t, half.y * 2.0, wall_h),
        ),
        (
            Vec3::new(0.0, half.y + t, wall_h),
            Vec3::new(half.x * 2.0, t, wall_h),
        ),
        (
            Vec3::new(0.0, -half.y - t, wall_h),
            Vec3::new(half.x * 2.0, t, wall_h),
        ),
        (
            Vec3::new(0.0, 0.0, wall_h * 2.0),
            Vec3::new(half.x * 2.0, half.y * 2.0, t),
        ),
    ] {
        colliders.insert(
            ColliderBuilder::cuboid(size.x, size.y, size.z)
                .translation(pos)
                .friction(0.3)
                .restitution(0.55)
                .build(),
        );
    }

    // Dice enter from the left or right edge in a loose grid and fly across.
    let from_left = rng.random_bool(0.5);
    let dir = if from_left { 1.0 } else { -1.0 };
    let spacing = scale * 2.3;
    let rows = ((half.y * 1.4) / spacing).floor().max(1.0) as usize;
    let mut handles = Vec::with_capacity(dice.len());
    for (i, model) in dice.iter().enumerate() {
        let row = i % rows;
        let col = i / rows;
        let y = (row as f32 - (rows as f32 - 1.0) / 2.0) * spacing + rng.random_range(-0.2..0.2);
        let x = -dir * (half.x - scale * 1.5 - col as f32 * spacing);
        let z = scale * rng.random_range(2.0..4.0);
        let rotation = Quat::from_euler(
            rapier3d::glamx::EulerRot::XYZ,
            rng.random_range(0.0..std::f32::consts::TAU),
            rng.random_range(0.0..std::f32::consts::TAU),
            rng.random_range(0.0..std::f32::consts::TAU),
        );
        let speed = half.x * rng.random_range(1.6..2.4);
        let body = RigidBodyBuilder::dynamic()
            .translation(Vec3::new(x, y.clamp(-half.y + scale, half.y - scale), z))
            .rotation(rotation.to_scaled_axis())
            .linvel(Vec3::new(
                dir * speed,
                rng.random_range(-0.4..0.4) * half.y,
                rng.random_range(0.0..4.0),
            ))
            .angvel(Vec3::new(
                rng.random_range(-25.0..25.0),
                rng.random_range(-25.0..25.0),
                rng.random_range(-25.0..25.0),
            ))
            .linear_damping(0.15)
            .angular_damping(0.4)
            .ccd_enabled(true)
            .build();
        let handle = bodies.insert(body);
        let points: Vec<Vec3> = model.vertices.iter().map(|v| *v * scale).collect();
        let collider = ColliderBuilder::convex_hull(&points)
            .unwrap_or_else(|| ColliderBuilder::ball(scale))
            .friction(0.55)
            .restitution(0.35)
            .density(1.0)
            .build();
        colliders.insert_with_parent(collider, handle, &mut bodies);
        handles.push(handle);
    }

    let mut pipeline = PhysicsPipeline::new();
    let params = IntegrationParameters {
        dt: 1.0 / (FPS * STEPS_PER_FRAME as f32),
        ..IntegrationParameters::default()
    };
    let mut islands = IslandManager::new();
    let mut broad_phase = DefaultBroadPhase::new();
    let mut narrow_phase = NarrowPhase::new();
    let mut impulse_joints = ImpulseJointSet::new();
    let mut multibody_joints = MultibodyJointSet::new();
    let mut ccd = CCDSolver::new();
    let gravity = Vec3::new(0.0, 0.0, GRAVITY);

    let max_frames = (MAX_SECONDS * FPS) as usize;
    let mut frames = Vec::with_capacity(max_frames);
    let mut still_frames = 0;
    for _ in 0..max_frames {
        for _ in 0..STEPS_PER_FRAME {
            pipeline.step(
                gravity,
                &params,
                &mut islands,
                &mut broad_phase,
                &mut narrow_phase,
                &mut bodies,
                &mut colliders,
                &mut impulse_joints,
                &mut multibody_joints,
                &mut ccd,
                &(),
                &(),
            );
        }
        let frame: Vec<Placement> = handles
            .iter()
            .map(|h| {
                let pose = bodies[*h].position();
                Placement {
                    position: pose.translation,
                    rotation: pose.rotation,
                }
            })
            .collect();
        frames.push(frame);
        let moving = handles.iter().any(|h| {
            let b = &bodies[*h];
            !b.is_sleeping() && (b.linvel().length() > 0.05 || b.angvel().length() > 0.05)
        });
        still_frames = if moving { 0 } else { still_frames + 1 };
        if still_frames >= 6 {
            break;
        }
    }

    let last = frames.last().cloned().unwrap_or_default();
    let mut flat = true;
    let top_owners = dice
        .iter()
        .zip(&last)
        .map(|(model, placement)| {
            let up_in_model = placement.rotation.inverse() * Vec3::Z;
            let (owner, alignment) = model.top_owner(up_in_model);
            let needed = if model.sides == 4 { 0.3 } else { 0.9 };
            flat &= alignment > needed;
            owner
        })
        .collect();
    (Throw { frames, top_owners }, flat)
}

#[cfg(test)]
mod tests {
    use super::super::geometry::DRAWABLE_SIDES;
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    #[test]
    fn dice_settle_inside_the_tray_with_a_face_up() {
        let models: Vec<DieModel> = DRAWABLE_SIDES
            .iter()
            .filter_map(|&s| DieModel::new(s))
            .collect();
        let refs: Vec<&DieModel> = models.iter().collect();
        let half = Vec2::new(9.0, 6.0);
        let mut rng = StdRng::seed_from_u64(7);
        let throw = throw(&refs, 0.8, half, &mut rng);
        assert!(throw.frames.len() > 10);
        assert_eq!(throw.top_owners.len(), refs.len());
        for ((model, placement), owner) in refs.iter().zip(throw.last()).zip(&throw.top_owners) {
            assert!(placement.position.x.abs() < half.x + 0.5);
            assert!(placement.position.y.abs() < half.y + 0.5);
            assert!(
                placement.position.z < 3.0,
                "d{} still in the air",
                model.sides
            );
            assert!(*owner < model.owner_dirs.len());
        }
    }
}
