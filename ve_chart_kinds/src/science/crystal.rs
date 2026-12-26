//! A unit cell, and at which angles it reflects.

use libm::{asin, cos, sin};

use super::input::{InputError, check_values, is_positive};

/// The most lattice planes that are looked at for one cell.
const PLANES_MAX: f64 = 2_000_000.0;
/// Reflections closer than this many degrees are one.
const SAME: f64 = 1e-6;

/// The unit cell of a crystal.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct UnitCell {
    /// Its edges a, b and c in ångström.
    pub edges: [f64; 3],
    /// Its angles α, β and γ in degrees.
    pub angles: [f64; 3],
    /// Which further places of it are alike.
    pub centring: Centring,
}

/// Which places of a cell are alike, and so which planes do not reflect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Centring {
    /// Only the corners.
    Primitive,
    /// The middle of the body.
    Body,
    /// The middles of all faces.
    Face,
    /// The middle of the face without this axis: 0 for a, 1 for b, 2 for c.
    Side(u8),
    /// Two places in a hexagonal cell, obverse.
    Rhombohedral,
    /// The faces and atoms at a quarter of the body: diamond, silicon, germanium.
    Diamond,
}

/// Planes that reflect at one angle.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Reflection {
    /// Their Miller indices; those of the plane that is written first where several reflect at this angle.
    pub planes: [i32; 3],
    /// How far they are apart, in ångström.
    pub spacing: f64,
    /// The angle between the beam and the reflection, 2θ in degrees.
    pub two_theta: f64,
}

impl Centring {
    fn reflects(self, [h, k, l]: [i32; 3]) -> bool {
        let is_even = |v: i32| v.rem_euclid(2) == 0;
        let is_face = is_even(h + k) && is_even(k + l);
        match self {
            Self::Primitive => true,
            Self::Body => is_even(h + k + l),
            Self::Face => is_face,
            Self::Side(0) => is_even(k + l),
            Self::Side(1) => is_even(h + l),
            Self::Side(_) => is_even(h + k),
            Self::Rhombohedral => (-h + k + l).rem_euclid(3) == 0,
            Self::Diamond => is_face && (!is_even(h) || (h + k + l).rem_euclid(4) == 0),
        }
    }
}

impl UnitCell {
    /// The cell with `edges` in ångström and `angles` in degrees.
    pub fn new(edges: [f64; 3], angles: [f64; 3], centring: Centring) -> Self {
        Self {
            edges,
            angles,
            centring,
        }
    }

    /// A cube with edges of `a` ångström.
    pub fn cubic(a: f64, centring: Centring) -> Self {
        Self::new([a; 3], [90.0; 3], centring)
    }

    /// A hexagonal cell with the edges `a` and `c` in ångström.
    pub fn hexagonal(a: f64, c: f64, centring: Centring) -> Self {
        Self::new([a, a, c], [90.0, 90.0, 120.0], centring)
    }

    /// The reflections with light of `wavelength` in ångström up to `two_theta` in degrees, by rising angle.
    pub fn reflections(
        &self,
        wavelength: f64,
        two_theta: f64,
    ) -> Result<Vec<Reflection>, InputError> {
        check_values("edge of cell", &self.edges, is_positive)?;
        check_values("angle of cell", &self.angles, |v| v > 0.0 && v < 180.0)?;
        check_values("wavelength", &[wavelength], is_positive)?;
        check_values("angle", &[two_theta], |v| v > 0.0 && v <= 180.0)?;
        let inverse = self.reciprocal()?;
        let most = 2.0 * sin(0.5 * two_theta.to_radians()) / wavelength;
        let reach = self.edges.map(|e| (e * most).floor());
        let planes: f64 = reach.iter().map(|r| 2.0 * r + 1.0).product();
        check_values("number of planes", &[planes], |n| n <= PLANES_MAX)?;
        let [h_max, k_max, l_max] = reach.map(|r| r as i32);
        let mut out = Vec::new();
        for h in -h_max..=h_max {
            for k in -k_max..=k_max {
                let all = (-l_max..=l_max).map(|l| [h, k, l]);
                let seen = all.filter(|p| *p != [0; 3] && self.centring.reflects(*p));
                let seen = seen.filter_map(|p| reflection(p, &inverse, wavelength));
                out.extend(seen.filter(|r| r.two_theta <= two_theta));
            }
        }
        Ok(merge(out))
    }

    /// The inverse of the products of the edges with each other: with it, planes give one over their squared distance.
    fn reciprocal(&self) -> Result<[[f64; 3]; 3], InputError> {
        let c = self.angles.map(|a| {
            // exactly 0 for a right angle
            if a == 90.0 { 0.0 } else { cos(a.to_radians()) }
        });
        let e = self.edges;
        let [ab, ac, bc] = [e[0] * e[1] * c[2], e[0] * e[2] * c[1], e[1] * e[2] * c[0]];
        let [aa, bb, cc] = e.map(|e| e * e);
        let minors = [
            [bb * cc - bc * bc, ac * bc - ab * cc, ab * bc - ac * bb],
            [ac * bc - ab * cc, aa * cc - ac * ac, ab * ac - aa * bc],
            [ab * bc - ac * bb, ab * ac - aa * bc, aa * bb - ab * ab],
        ];
        let volume = aa * minors[0][0] + ab * minors[0][1] + ac * minors[0][2];
        // three angles that do not close to a body
        check_values("volume of cell", &[volume], |v| v > 1e-9 * aa * bb * cc)?;
        Ok(minors.map(|row| row.map(|v| v / volume)))
    }
}

/// Where `planes` reflect; `None` where the light is too long for them.
fn reflection(planes: [i32; 3], inverse: &[[f64; 3]; 3], wavelength: f64) -> Option<Reflection> {
    let root = quadratic(inverse, planes).sqrt();
    let part = 0.5 * wavelength * root;
    (part <= 1.0).then(|| Reflection {
        planes,
        spacing: 1.0 / root,
        two_theta: 2.0 * asin(part).to_degrees(),
    })
}

/// The reflections by rising angle, those at one angle as one.
fn merge(mut all: Vec<Reflection>) -> Vec<Reflection> {
    all.sort_by(|a, b| a.two_theta.total_cmp(&b.two_theta));
    let mut merged: Vec<Reflection> = Vec::new();
    for one in all {
        match merged.last_mut() {
            Some(last) if one.two_theta - last.two_theta < SAME => {
                last.planes = last.planes.max(one.planes);
            }
            _ => merged.push(one),
        }
    }
    merged
}

fn quadratic(m: &[[f64; 3]; 3], planes: [i32; 3]) -> f64 {
    let v = planes.map(f64::from);
    let row = |r: usize| (0..3).map(|c| m[r][c] * v[c]).sum::<f64>();
    (0..3).map(|r| v[r] * row(r)).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silicon_reflects_where_nist_computes_it() {
        // table A1 of the certificate of SRM 640g, for Cu Kα1 of 1.5405929 Å
        let want = [
            ([1, 1, 1], 28.441),
            ([2, 2, 0], 47.301),
            ([3, 1, 1], 56.120),
            ([4, 0, 0], 69.127),
            ([3, 3, 1], 76.373),
            ([4, 2, 2], 88.026),
            ([5, 1, 1], 94.948),
        ];
        let cell = UnitCell::cubic(5.431_1, Centring::Diamond);
        let got = cell.reflections(1.540_592_9, 100.0).unwrap();
        assert_eq!(got.len(), want.len());
        for (got, (planes, angle)) in got.iter().zip(want) {
            assert_eq!(got.planes, planes);
            assert!((got.two_theta - angle).abs() < 0.002, "{got:?}");
        }
    }

    #[test]
    fn cells_of_any_shape_give_the_distance_of_their_planes() {
        // hexagonal: 1/d² = 4/3 · (h² + hk + k²)/a² + l²/c²
        let (a, c) = (3.0, 5.0);
        let cell = UnitCell::hexagonal(a, c, Centring::Primitive);
        for one in cell.reflections(1.0, 60.0).unwrap() {
            let [h, k, l] = one.planes.map(f64::from);
            let square = 4.0 / 3.0 * (h * h + h * k + k * k) / (a * a) + l * l / (c * c);
            assert!((1.0 / (one.spacing * one.spacing) - square).abs() < 1e-12);
        }
        // a cube written as its slanted primitive cell reflects at the same angles
        let half = 5.0 / 2f64.sqrt();
        let slanted = UnitCell::new([half; 3], [60.0; 3], Centring::Primitive);
        let cube = UnitCell::cubic(5.0, Centring::Face);
        let angles = |cell: UnitCell| -> Vec<f64> {
            let all = cell.reflections(1.2, 70.0).unwrap();
            all.iter().map(|r| r.two_theta).collect()
        };
        let (slanted, cube) = (angles(slanted), angles(cube));
        assert_eq!(slanted.len(), cube.len());
        assert!(slanted.iter().zip(&cube).all(|(a, b)| (a - b).abs() < 1e-9));
        let flat = UnitCell::new([1.0; 3], [120.0; 3], Centring::Primitive);
        assert!(flat.reflections(1.0, 60.0).is_err());
        assert!(
            UnitCell::cubic(1e6, Centring::Face)
                .reflections(1.0, 90.0)
                .is_err()
        );
    }
}
