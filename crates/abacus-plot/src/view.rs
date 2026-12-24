//! Turning points of a curve into places on the screen.

/// A way to look at points with `D` coordinates.
pub trait Look<const D: usize> {
    /// Where a point is on the screen, from the top left corner.
    fn place(&self, point: [f64; D]) -> [f64; 2];

    /// The width and height of the screen.
    fn size(&self) -> [f64; 2];
}

/// A part of the plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plane {
    /// The point in the middle.
    pub center: [f64; 2],
    /// How far one step on the screen goes, for each axis.
    pub scale: [f64; 2],
    /// The width and height of the screen.
    pub size: [f64; 2],
}

/// The widest view, and the narrowest one at the origin.
const WIDTHS: (f64, f64) = (1e-12, 1e12);
/// The narrowest view, as part of its distance from the origin. An `f64` has few digits left there.
const NARROWEST: f64 = 1e-10;

impl Look<2> for Plane {
    fn place(&self, point: [f64; 2]) -> [f64; 2] {
        [
            self.size[0] / 2.0 + (point[0] - self.center[0]) / self.scale[0],
            self.size[1] / 2.0 - (point[1] - self.center[1]) / self.scale[1],
        ]
    }

    fn size(&self) -> [f64; 2] {
        self.size
    }
}

impl Plane {
    /// The point at a place on the screen.
    pub fn point(&self, place: [f64; 2]) -> [f64; 2] {
        [
            self.center[0] + (place[0] - self.size[0] / 2.0) * self.scale[0],
            self.center[1] - (place[1] - self.size[1] / 2.0) * self.scale[1],
        ]
    }

    /// The values of x from the left to the right side.
    pub fn across(&self) -> (f64, f64) {
        (self.point([0.0; 2])[0], self.point(self.size)[0])
    }

    /// The values of y from the bottom to the top.
    pub fn up(&self) -> (f64, f64) {
        (self.point(self.size)[1], self.point([0.0; 2])[1])
    }

    /// Moves what is seen by a distance on the screen.
    pub fn shift(&mut self, by: [f64; 2]) {
        self.center[0] -= by[0] * self.scale[0];
        self.center[1] += by[1] * self.scale[1];
        for axis in 0..2 {
            let farthest = (self.scale[axis] * self.size[axis] / NARROWEST).min(WIDTHS.1);
            self.center[axis] = self.center[axis].clamp(-farthest, farthest);
        }
    }

    /// Multiplies the scales, but no further than numbers are precise. The point at `around` stays.
    pub fn zoom(&mut self, around: [f64; 2], factor: [f64; 2]) {
        let fixed = self.point(around);
        let mut allowed = [0, 1].map(|axis| {
            let width = self.scale[axis] * self.size[axis];
            // The middle can end up at the fixed point, or stay where it is.
            let away = libm::fabs(fixed[axis]).max(libm::fabs(self.center[axis]));
            let least = (away * NARROWEST).max(WIDTHS.0) * 1.001 / width;
            factor[axis].clamp(least.min(1.0), (WIDTHS.1 / width).max(1.0))
        });
        if factor[0] == factor[1] {
            // Circles stay round.
            let both = if factor[0] < 1.0 {
                allowed[0].max(allowed[1])
            } else {
                allowed[0].min(allowed[1])
            };
            allowed = [both; 2];
        }
        for axis in 0..2 {
            self.center[axis] = fixed[axis] + (self.center[axis] - fixed[axis]) * allowed[axis];
            self.scale[axis] *= allowed[axis];
        }
    }
}
