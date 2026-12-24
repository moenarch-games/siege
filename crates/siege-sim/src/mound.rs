//! The rise a castle stands on: flat on top inside a convex outline, sloping evenly to the
//! ground around it. The physics carries it as boxes and wedges, the only fixed shapes every
//! piece collides with.

use crate::math::{Vector, turn};

/// See the module.
#[derive(Clone, Debug, PartialEq)]
pub struct Mound {
    pub height: f32,
    /// How far the slope runs out.
    pub run: f32,
    /// The top's corners, counter-clockwise from above (from +Z towards +X), around the origin.
    pub outline: Vec<Vector>,
}

/// A fixed solid of a mound: a box, or a wedge that falls towards its own +X.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub wedge: bool,
    pub centre: Vector,
    pub half: Vector,
    pub yaw: f32,
}

/// A side of the outline: its ends and the yaw that turns +Z onto its outward normal.
struct Side {
    from: Vector,
    to: Vector,
    yaw: f32,
}

impl Mound {
    fn sides(&self) -> impl Iterator<Item = Side> + '_ {
        let next = self.outline.iter().cycle().skip(1);
        self.outline.iter().zip(next).map(|(&from, &to)| {
            let along = (to - from).unit();
            // Counter-clockwise from above, so out is to the right of the way along.
            Side {
                from,
                to,
                yaw: libm::atan2f(-along.2, along.0),
            }
        })
    }

    /// How far a point is outside the outline; 0 within.
    fn outside(&self, at: Vector) -> f32 {
        let mut within = true;
        let mut nearest = f32::INFINITY;
        for side in self.sides() {
            let out = turn(side.yaw).rotate(Vector::Z);
            within &= (at - side.from).dot(out) <= 0.0;
            let along = side.to - side.from;
            let share = ((at - side.from).dot(along) / along.dot(along)).clamp(0.0, 1.0);
            nearest = nearest.min((at - side.from - along * share).length());
        }
        if within { 0.0 } else { nearest }
    }

    /// The ground's height at a point.
    #[must_use]
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let far = self.outside(Vector(x, 0.0, z));
        self.height * (1.0 - far / self.run).max(0.0)
    }

    /// What it is made of.
    #[must_use]
    pub fn solids(&self) -> Vec<Solid> {
        /// Wedges that round a corner off.
        const FAN: u8 = 4;
        /// How deep the slabs along each side go, one after the other; the last cover the rest.
        const STAIRS: [f32; 5] = [0.0, 0.3, 0.8, 1.8, 3.5];
        let mut solids = Vec::new();
        let half_height = self.height / 2.0;
        let sides: Vec<Side> = self.sides().collect();
        for (index, side) in sides.iter().enumerate() {
            let out = turn(side.yaw).rotate(Vector::Z);
            let along = turn(side.yaw).rotate(Vector::X);
            // Slabs that stay within the outline: as long as it is at both their edges.
            let mut slab = |from: f32, to: f32| {
                let [near, far] =
                    [from, to].map(|depth| self.across(side.from - out * depth, along));
                let (start, end) = (near.0.max(far.0), near.1.min(far.1));
                if end - start > 0.1 {
                    let middle = side.from - out * ((from + to) / 2.0);
                    solids.push(Solid {
                        wedge: false,
                        centre: middle
                            + along * f32::midpoint(start, end)
                            + Vector(0.0, half_height, 0.0),
                        half: Vector((end - start) / 2.0, half_height, (to - from) / 2.0),
                        yaw: side.yaw,
                    });
                }
            };
            for stair in STAIRS.windows(2) {
                slab(stair[0], stair[1]);
            }
            if index == 0 {
                let depth = |corner: &Vector| (side.from - *corner).dot(out);
                let deepest = self.outline.iter().map(depth).fold(0.0, f32::max);
                let mut from = STAIRS[STAIRS.len() - 1];
                while from < deepest {
                    let to = (from + 1.0).min(deepest);
                    slab(from, to);
                    from = to;
                }
            }
            let mut slope = |foot: Vector, yaw: f32, half_width: f32| {
                let out = turn(yaw).rotate(Vector::Z);
                solids.push(Solid {
                    wedge: true,
                    centre: foot + out * (self.run / 2.0) + Vector(0.0, half_height, 0.0),
                    half: Vector(self.run / 2.0, half_height, half_width),
                    // The wedge falls towards +X, a quarter turn from +Z.
                    yaw: yaw - std::f32::consts::FRAC_PI_2,
                });
            };
            let half_length = (side.to - side.from).length() / 2.0;
            slope((side.from + side.to) * 0.5, side.yaw, half_length);
            let next = &sides[(index + 1) % sides.len()];
            let full = std::f32::consts::TAU;
            let bend = next.yaw - side.yaw;
            let bend = bend - (bend / full).floor() * full;
            for wedge in 0..FAN {
                let share = (f32::from(wedge) + 0.5) / f32::from(FAN);
                let half_width = self.run * libm::tanf(bend / f32::from(FAN) / 2.0);
                slope(side.to, side.yaw + bend * share, half_width);
            }
        }
        solids
    }

    /// Where the line from `at` along `way` enters and leaves the outline.
    fn across(&self, at: Vector, way: Vector) -> (f32, f32) {
        let mut span = (f32::NEG_INFINITY, f32::INFINITY);
        for side in self.sides() {
            let out = turn(side.yaw).rotate(Vector::Z);
            let (room, pace) = ((side.from - at).dot(out), way.dot(out));
            if pace > 1e-4 {
                span.1 = span.1.min(room / pace);
            } else if pace < -1e-4 {
                span.0 = span.0.max(room / pace);
            } else if room < -1e-3 {
                return (0.0, 0.0);
            }
        }
        span
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mound() -> Mound {
        Mound {
            height: 2.0,
            run: 6.0,
            outline: vec![
                Vector(-9.0, 0.0, 8.0),
                Vector(10.0, 0.0, 8.0),
                Vector(12.0, 0.0, -4.0),
                Vector(0.0, 0.0, -12.0),
                Vector(-11.0, 0.0, -5.0),
            ],
        }
    }

    #[test]
    fn it_is_flat_on_top_and_runs_out_to_the_ground() {
        let mound = mound();
        assert_eq!(mound.height_at(0.0, 0.0), 2.0);
        assert_eq!(mound.height_at(0.0, 7.9), 2.0);
        assert!((mound.height_at(0.0, 11.0) - 1.0).abs() < 1e-3);
        assert_eq!(mound.height_at(0.0, 14.1), 0.0);
        assert_eq!(mound.height_at(40.0, 0.0), 0.0);
    }

    fn top_of(solids: &[Solid], at: Vector) -> f32 {
        solids
            .iter()
            .filter_map(|solid| {
                let local = turn(-solid.yaw).rotate(at - solid.centre);
                // Neighbours meet exactly; a millimetre belongs to both.
                if local.0.abs() > solid.half.0 + 1e-3 || local.2.abs() > solid.half.2 + 1e-3 {
                    return None;
                }
                Some(if solid.wedge {
                    2.0 * solid.half.1 * (0.5 - local.0 / (2.0 * solid.half.0))
                } else {
                    2.0 * solid.half.1
                })
            })
            .fold(0.0, f32::max)
    }

    #[test]
    fn castles_stand_on_their_mounds_whole() {
        for seed in 0..60 {
            let castle = crate::Castle::generate(seed, crate::Difficulty::Normal);
            let Some(mound) = &castle.structure.mound else {
                continue;
            };
            let solids = mound.solids();
            for block in &castle.structure.blocks {
                let Some(half) = block.part.single() else {
                    continue;
                };
                for (x, z) in [
                    (1.0, 1.0),
                    (1.0, -1.0),
                    (-1.0, 1.0),
                    (-1.0, -1.0),
                    (0.0, 0.0),
                ] {
                    let corner = Vector(x * half.0, 0.0, z * half.2);
                    let at = block.position + turn(block.yaw).rotate(corner);
                    let top = top_of(&solids, at);
                    assert!(
                        (top - mound.height).abs() < 1e-3,
                        "seed {seed}: {at:?} on {top}"
                    );
                }
            }
        }
    }

    /// The solids' top is the drawn ground: exact where a castle stands, close on the slopes.
    #[test]
    fn its_solids_have_its_shape() {
        let mound = mound();
        let solids = mound.solids();
        for ix in -20i8..=20 {
            for iz in -20i8..=20 {
                let at = Vector(f32::from(ix), 0.0, f32::from(iz));
                let top = top_of(&solids, at);
                let drawn = mound.height_at(at.0, at.2);
                let allowed = if drawn == mound.height { 1e-3 } else { 0.45 };
                assert!((top - drawn).abs() <= allowed, "{at:?}: {top} for {drawn}");
            }
        }
    }
}
