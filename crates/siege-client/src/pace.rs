//! Finds out whether a page keeps drawing slowly, as without a graphics card.

/// See the module. Counts the frames of a few seconds at a time.
#[derive(Default)]
pub struct Pace {
    frames: u32,
    seconds: f32,
    /// How many times in a row there were too few.
    slow: u32,
}

/// So long is counted (seconds), and so many frames are too few.
const COUNTED: f32 = 4.0;
const FEW: u32 = 32;

impl Pace {
    /// Whether, with a frame that took `seconds`, there have been too few for long. The first
    /// frames, which make shaders, or a tab out of sight are slow once and not twice in a row.
    pub fn is_slow(&mut self, seconds: f32) -> bool {
        self.frames += 1;
        self.seconds += seconds;
        if self.seconds < COUNTED {
            return false;
        }
        self.slow = if self.frames < FEW { self.slow + 1 } else { 0 };
        (self.frames, self.seconds) = (0, 0.0);
        self.slow > 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is_slow(frames: impl IntoIterator<Item = f32>) -> bool {
        let mut pace = Pace::default();
        frames.into_iter().any(|seconds| pace.is_slow(seconds))
    }

    #[test]
    fn only_who_keeps_drawing_slowly_is_slow() {
        assert!(is_slow([2.5; 8]));
        assert!(is_slow([0.2; 60]));
        // Shaders at the start, and a tab that was out of sight for a while.
        let smooth = || std::iter::repeat_n(0.016, 600);
        let start = [1.5, 0.9, 1.2, 0.8].into_iter();
        assert!(!is_slow(
            start.chain(smooth()).chain([90.0]).chain(smooth())
        ));
    }
}
