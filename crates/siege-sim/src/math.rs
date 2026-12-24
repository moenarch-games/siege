//! Vectors and headings. The vector types are physics-engine's.

pub use physics_engine::approximate::{Quaternion, Vector};

/// The horizontal direction of `heading` (radians): 0 is −Z, positive turns right.
#[must_use]
pub fn forward(heading: f32) -> Vector {
    let (sin, cos) = libm::sincosf(heading);
    Vector(sin, 0.0, -cos)
}

/// The horizontal direction to the right of `heading`.
#[must_use]
pub fn right(heading: f32) -> Vector {
    let (sin, cos) = libm::sincosf(heading);
    Vector(cos, 0.0, sin)
}

/// The turn about +Y by `yaw` radians: it takes +Z to `(sin, 0, cos)`.
#[must_use]
pub fn turn(yaw: f32) -> Quaternion {
    let (sin, cos) = libm::sincosf(yaw / 2.0);
    Quaternion(0.0, sin, 0.0, cos)
}

/// The orientation that turns −Z onto `heading`.
#[must_use]
pub fn facing(heading: f32) -> Quaternion {
    let (sin, cos) = libm::sincosf(-heading / 2.0);
    Quaternion(0.0, sin, 0.0, cos)
}

/// A turn of `angle` radians about the local +X axis.
#[must_use]
pub fn pitch(angle: f32) -> Quaternion {
    let (sin, cos) = libm::sincosf(angle / 2.0);
    Quaternion(sin, 0.0, 0.0, cos)
}

/// A turn of `angle` radians about the local +Z axis.
#[must_use]
pub fn roll(angle: f32) -> Quaternion {
    let (sin, cos) = libm::sincosf(angle / 2.0);
    Quaternion(0.0, 0.0, sin, cos)
}

/// `a` after `b`: the orientation that applies `b` first.
#[must_use]
pub fn compose(a: Quaternion, b: Quaternion) -> Quaternion {
    let Quaternion(ax, ay, az, aw) = a;
    let Quaternion(bx, by, bz, bw) = b;
    Quaternion(
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    )
    .normalized()
}

/// The turn that undoes `a`.
#[must_use]
pub fn undone(a: Quaternion) -> Quaternion {
    let Quaternion(x, y, z, w) = a;
    Quaternion(-x, -y, -z, w)
}

/// The half extents of the axis-aligned box around a box of `half` extents turned by
/// `orientation`.
#[must_use]
pub fn turned_extents(half: Vector, orientation: Quaternion) -> Vector {
    let [x, y, z] = orientation.axes();
    x.abs() * half.0 + y.abs() * half.1 + z.abs() * half.2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headings_turn_right() {
        let quarter = std::f32::consts::FRAC_PI_2;
        assert!((forward(quarter) - Vector::X).length() < 1e-6);
        assert!((right(0.0) - Vector::X).length() < 1e-6);
        assert!((facing(0.4).rotate(-Vector::Z) - forward(0.4)).length() < 1e-6);
        let both = compose(facing(0.4), pitch(0.3));
        let apart = facing(0.4).rotate(pitch(0.3).rotate(Vector::Z));
        assert!((both.rotate(Vector::Z) - apart).length() < 1e-6);
    }
}
