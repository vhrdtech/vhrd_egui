//! How far a browser's picture is from the native one.

/// A channel further apart than this counts as another colour.
const APART: u8 = 40;
/// The most of a model's pixels that may differ, in percent: two renderers shade the outlines differently.
const PERCENT_MAX: usize = 3;
/// The side of the blocks a picture is searched in for a spot that differs.
const BLOCK: usize = 8;
/// The most pixels of a block that may differ: the outlines that cross it, not a face.
const BLOCK_MAX: usize = BLOCK * BLOCK / 2;

/// The pixels of a picture that differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Difference {
    /// Pixels whose colour the other picture has nowhere within one pixel. Two renderers round an outline to
    /// one pixel or its neighbour; a part missing, moved or in another colour is wider than that.
    pub differ: usize,
    /// Pixels the model covers in either picture.
    pub covered: usize,
    /// The most of `differ` in one block of 8 x 8 pixels: a face that is missing or in another colour fills it.
    pub in_block: usize,
}

impl Difference {
    /// Between two pictures `width` pixels wide, four bytes a pixel; `None` when they are not the same size.
    pub fn between(a: &[u8], b: &[u8], width: usize) -> Option<Self> {
        if a.len() != b.len() || width == 0 {
            return None;
        }
        let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
        let lost = |i: usize| !near(b, width, i, a[i]) || !near(a, width, i, b[i]);
        let across = width.div_ceil(BLOCK);
        let mut blocks = vec![0; across * (a.len() / width).div_ceil(BLOCK)];
        for i in (0..a.len()).filter(|&i| lost(i)) {
            blocks[i / width / BLOCK * across + i % width / BLOCK] += 1;
        }
        Some(Self {
            differ: blocks.iter().sum(),
            in_block: blocks.iter().copied().max().unwrap_or(0),
            covered: a
                .iter()
                .zip(b)
                .filter(|(a, b)| a[3] > 0 || b[3] > 0)
                .count(),
        })
    }

    /// The same picture, up to its outlines, and not an empty one.
    pub fn is_same(&self) -> bool {
        self.covered > 0
            && self.differ * 100 <= self.covered * PERCENT_MAX
            && self.in_block <= BLOCK_MAX
    }
}

/// Whether `pixels` have `color` at pixel `i` or beside it.
fn near(pixels: &[[u8; 4]], width: usize, i: usize, color: [u8; 4]) -> bool {
    let (x, y) = (i % width, i / width);
    let height = pixels.len() / width;
    let rows = y.saturating_sub(1)..=(y + 1).min(height - 1);
    let columns = x.saturating_sub(1)..=(x + 1).min(width - 1);
    let same = |p: &[u8; 4]| p.iter().zip(color).all(|(a, b)| a.abs_diff(b) <= APART);
    rows.flat_map(|y| columns.clone().map(move |x| y * width + x))
        .any(|i| same(&pixels[i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 4] = [200, 60, 40, 255];

    /// A square of `size` in a picture of 40 x 40, `x` from the left.
    fn square(x: usize, size: usize, color: [u8; 4]) -> Vec<u8> {
        let inside =
            |i: usize| (x..x + size).contains(&(i % 40)) && (10..10 + size).contains(&(i / 40));
        (0..1600)
            .flat_map(|i| if inside(i) { color } else { [0; 4] })
            .collect()
    }

    #[test]
    fn only_an_outline_a_pixel_off_is_the_same() {
        let one = square(10, 20, RED);
        let same = |b: &[u8]| {
            Difference::between(&one, b, 40)
                .expect("one size")
                .is_same()
        };
        assert!(same(&one));
        assert!(same(&square(11, 20, RED)));
        assert!(!same(&square(13, 20, RED)), "moved");
        assert!(!same(&square(10, 14, RED)), "smaller");
        assert!(!same(&square(10, 20, [40, 60, 200, 255])), "another colour");
        assert!(!same(&[0; 6400]), "nothing");
        assert_eq!(Difference::between(&one, &one[..4], 40), None);
        // one small part of a large picture: few pixels in all, but in one spot
        let whole = RED.repeat(1600);
        let mut spot = whole.clone();
        for y in 16..22 {
            spot[(y * 40 + 8) * 4..(y * 40 + 14) * 4].fill(0);
        }
        let spot = Difference::between(&whole, &spot, 40).expect("one size");
        assert!(spot.differ * 100 <= spot.covered * PERCENT_MAX, "{spot:?}");
        assert!(!spot.is_same(), "{spot:?}");
        let none = [0; 6400];
        let empty = Difference::between(&none, &none, 40).expect("one size");
        assert!(!empty.is_same(), "nothing was drawn in either");
    }
}
