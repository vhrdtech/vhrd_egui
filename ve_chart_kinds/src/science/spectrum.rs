//! Optical spectra: infrared, Raman, ultraviolet and visible, fluorescence, each with the axes of its field.

use libm::{exp10, log10};
use ve_chart::{
    Axis, Chart, Layer, Look, Mark, Name, Pane, Relation, Role, Second, Series, Unit, Xy,
};

use super::input::{InputError, check_curve, check_values, is_positive};
use super::peaks::{find, noise_at};
use super::stats::rough;

/// A peak stands out by this part of the height of its curve, or more.
const PART: f64 = 0.03;
/// A peak stands out by this many times the noise about it, or more. Noise alone reaches 6 or 7 between its
/// highest and its lowest point.
const OVER_NOISE: f64 = 8.0;
/// The most peaks named at one curve, the most prominent ones.
const NAMED_MAX: usize = 10;
/// How far stacked curves are apart, in heights of the highest.
const STACKED: f64 = 1.1;

/// Which kind of spectrum it is: what its axis across counts and which way it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum Technique {
    /// Over the wavenumber in cm⁻¹, which falls to the right.
    Infrared,
    /// Over the shift in cm⁻¹ from the laser.
    Raman {
        /// The wavelength of the laser in nm, for an axis of wavelengths above.
        laser: Option<f64>,
    },
    /// Over the wavelength in nm, with the energy of a photon above.
    UltravioletVisible,
    /// As [`Self::UltravioletVisible`], for light that the sample gives off.
    Fluorescence,
}

/// What the values of a spectrum are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    /// The decadic logarithm of what fell on the sample over what came through.
    Absorbance,
    /// The part that came through, from 0 to 1.
    Transmittance,
    /// The part that came through, in percent.
    Percent,
    /// Light that came from the sample, on a scale of its own.
    Intensity,
}

/// Spectra of one kind to draw, over or above each other.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Spectrum {
    /// The kind.
    pub technique: Technique,
    /// The curves.
    pub curves: Vec<SpectrumCurve>,
    /// What their values are.
    pub given: Light,
    /// What is shown.
    pub shown: Light,
    /// Named stretches of the axis across, such as the bands of a group of atoms.
    pub bands: Vec<SpectrumBand>,
    /// Whether the curves stand above each other instead of on one base line.
    pub is_stacked: bool,
}

/// A curve of a spectrum.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpectrumCurve {
    /// Its name.
    pub name: String,
    /// The places across, all rising or all falling.
    pub x: Vec<f64>,
    /// The values.
    pub y: Vec<f64>,
}

/// A named stretch of the axis across.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpectrumBand {
    /// Its name.
    pub name: String,
    /// Its two ends.
    pub ends: [f64; 2],
}

/// What was read from spectra.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpectrumRead {
    /// Each curve, in the order given.
    pub curves: Vec<SpectrumCurveRead>,
    /// The unit across.
    pub unit: Unit,
}

/// What was read from a curve of a spectrum.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpectrumCurveRead {
    /// Its name.
    pub name: String,
    /// Its peaks, in the order of the axis from low to high. In transmittance they point down.
    pub peaks: Vec<SpectrumPeak>,
    /// How many values cannot be shown: no light came through, so nobody knows the absorbance.
    pub missing: usize,
    /// How far the curve is moved up.
    pub lift: f64,
}

/// A peak of a spectrum.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SpectrumPeak {
    /// Its place across.
    pub at: f64,
    /// Its value, as shown.
    pub value: f64,
    /// How far it stands out from the higher valley beside it.
    pub prominence: f64,
    /// The names of the bands that it lies in.
    pub bands: Vec<String>,
}

impl SpectrumCurve {
    /// The curve `name` through `y` at `x`.
    pub fn new(name: impl Into<String>, x: impl Into<Vec<f64>>, y: impl Into<Vec<f64>>) -> Self {
        Self {
            name: name.into(),
            x: x.into(),
            y: y.into(),
        }
    }
}

impl SpectrumBand {
    /// The stretch `name` between `ends`.
    pub fn new(name: impl Into<String>, ends: [f64; 2]) -> Self {
        Self {
            name: name.into(),
            ends,
        }
    }
}

impl Technique {
    fn unit(self) -> &'static str {
        match self {
            Self::Infrared | Self::Raman { .. } => "cm⁻¹",
            Self::UltravioletVisible | Self::Fluorescence => "nm",
        }
    }

    fn axis(self) -> Axis {
        let unit = Unit::new(self.unit());
        match self {
            Self::Infrared => Axis::new("Wavenumber", unit).reversed(),
            Self::Raman { laser } => {
                let axis = Axis::new("Raman shift", unit);
                match laser {
                    Some(nm) => axis.second(Second::new("Wavelength", "nm", wavelength(nm))),
                    None => axis,
                }
            }
            Self::UltravioletVisible | Self::Fluorescence => Axis::new("Wavelength", unit)
                .second(Second::new("Photon energy", "eV", Relation::PHOTON_ENERGY)),
        }
    }

    /// What its instruments give.
    fn light(self) -> Light {
        match self {
            Self::Infrared => Light::Percent,
            Self::UltravioletVisible => Light::Absorbance,
            Self::Raman { .. } | Self::Fluorescence => Light::Intensity,
        }
    }
}

impl Light {
    fn axis(self) -> Axis {
        match self {
            Self::Absorbance => Axis::new("Absorbance", ""),
            Self::Transmittance => Axis::new("Transmittance", ""),
            Self::Percent => Axis::new("Transmittance", "%"),
            Self::Intensity => Axis::new("Intensity", ""),
        }
    }

    /// Whether a peak points down.
    fn is_down(self) -> bool {
        matches!(self, Self::Transmittance | Self::Percent)
    }

    /// `v` as `to`, NaN where no light came through.
    fn shown(self, to: Self, v: f64) -> f64 {
        let through = match self {
            _ if self == to => return v,
            Self::Absorbance => exp10(-v),
            Self::Percent => v / 100.0,
            Self::Transmittance | Self::Intensity => v,
        };
        match to {
            Self::Absorbance if through > 0.0 => -log10(through),
            Self::Absorbance => f64::NAN,
            Self::Percent => 100.0 * through,
            Self::Transmittance | Self::Intensity => through,
        }
    }
}

impl Spectrum {
    /// A spectrum of `technique` with its usual values: percent of transmittance for infrared, absorbance for the
    /// visible, intensities for light from the sample.
    pub fn new(technique: Technique) -> Self {
        Self {
            technique,
            curves: Vec::new(),
            given: technique.light(),
            shown: technique.light(),
            bands: Vec::new(),
            is_stacked: false,
        }
    }

    /// With `curve`.
    #[must_use]
    pub fn curve(mut self, curve: SpectrumCurve) -> Self {
        self.curves.push(curve);
        self
    }

    /// With values that are `given` and are drawn as `shown`.
    #[must_use]
    pub fn values(mut self, given: Light, shown: Light) -> Self {
        (self.given, self.shown) = (given, shown);
        self
    }

    /// With named stretches of the axis across.
    #[must_use]
    pub fn bands(mut self, bands: impl IntoIterator<Item = SpectrumBand>) -> Self {
        self.bands = bands.into_iter().collect();
        self
    }

    /// With the curves above each other.
    #[must_use]
    pub fn stacked(mut self) -> Self {
        self.is_stacked = true;
        self
    }

    fn check(&self) -> Result<(), InputError> {
        if self.curves.is_empty() {
            return Err(InputError::Empty { what: "curves" });
        }
        let is_light = |of: Light| of == Light::Intensity;
        if is_light(self.given) != is_light(self.shown) {
            return Err(InputError::Conversion);
        }
        if let Technique::Raman { laser: Some(nm) } = self.technique {
            check_values("laser", &[nm], is_positive)?;
        }
        for band in &self.bands {
            check_values("end of band", &band.ends, f64::is_finite)?;
        }
        Ok(())
    }

    fn peaks(&self, x: &[f64], y: &[f64]) -> Vec<SpectrumPeak> {
        let sign = if self.shown.is_down() { -1.0 } else { 1.0 };
        let rows: Vec<usize> = (0..x.len()).filter(|r| y[*r].is_finite()).collect();
        let xs: Vec<f64> = rows.iter().map(|r| x[*r]).collect();
        let ys: Vec<f64> = rows.iter().map(|r| sign * y[*r]).collect();
        let (low, high) = super::groups::ends(ys.iter().copied());
        let least = PART * (high - low);
        // a peak beside missing values has its top among them
        let is_whole = |row: usize| {
            let at = rows[row];
            y[at.saturating_sub(1)].is_finite() && y[(at + 1).min(y.len() - 1)].is_finite()
        };
        let found = find(&xs, &ys, least).into_iter();
        found
            .filter(|p| is_whole(p.row) && p.prominence >= OVER_NOISE * noise_at(&ys, p.row))
            .map(|p| {
                let is_in = |b: &&SpectrumBand| {
                    p.at >= b.ends[0].min(b.ends[1]) && p.at <= b.ends[0].max(b.ends[1])
                };
                SpectrumPeak {
                    at: p.at,
                    value: sign * p.height,
                    prominence: p.prominence,
                    bands: self
                        .bands
                        .iter()
                        .filter(is_in)
                        .map(|b| b.name.clone())
                        .collect(),
                }
            })
            .collect()
    }

    /// The chart and what was read from it.
    pub fn draw(&self) -> Result<(Chart, SpectrumRead), InputError> {
        self.check()?;
        let mut curves = Vec::new();
        for curve in &self.curves {
            let [x, mut y] = check_curve(["place", "value"], &curve.x, &curve.y)?;
            y.iter_mut()
                .for_each(|v| *v = self.given.shown(self.shown, *v));
            curves.push([x, y]);
        }
        let height = |y: &[f64]| {
            let (low, high) = super::groups::ends(y.iter().copied().filter(|v| v.is_finite()));
            (high - low).max(0.0)
        };
        let step = if self.is_stacked {
            STACKED * curves.iter().map(|[_, y]| height(y)).fold(0.0, f64::max)
        } else {
            0.0
        };
        let mut layers = Vec::new();
        for band in &self.bands {
            let region = Mark::Region {
                x: Some(band.ends),
                y: None,
            };
            let look = Look::role(Role::Quiet);
            layers.push(Layer::new(band.name.clone(), region, look));
        }
        let mut read = Vec::new();
        for (n, ([x, y], curve)) in curves.into_iter().zip(&self.curves).enumerate() {
            let lift = step * n as f64;
            let peaks = self.peaks(&x, &y);
            let look = Look::series(u8::try_from(n % 256).unwrap_or(0)).width(1.25);
            let missing = y.iter().filter(|v| v.is_nan()).count();
            let line = Mark::Line(Series::new(x, y)?);
            layers.push(Layer::new(curve.name.clone(), line, look).lift(lift));
            let ink = if self.curves.len() > 1 {
                Role::Outline
            } else {
                look.role
            };
            layers.extend(names(&peaks, ink).map(|layer| layer.lift(lift)));
            read.push(SpectrumCurveRead {
                name: curve.name.clone(),
                peaks,
                missing,
                lift,
            });
        }
        let read = SpectrumRead {
            curves: read,
            unit: Unit::new(self.technique.unit()),
        };
        let plane = Xy::new(self.technique.axis(), self.shown.axis());
        let chart = Chart::new([Pane::new(plane, layers)]).notes(read.notes());
        Ok((chart, read))
    }
}

/// The wavelength in nm over the shift in cm⁻¹ from a laser of `laser` nm: the other way round than
/// [`Relation::raman`].
fn wavelength(laser: f64) -> Relation {
    Relation::Reciprocal {
        over: -1e7,
        shift: -1e7 / laser,
        plus: 0.0,
    }
}

/// The places of the most prominent `peaks`, written at them.
fn names(peaks: &[SpectrumPeak], ink: Role) -> Option<Layer> {
    let mut strong: Vec<_> = peaks.iter().collect();
    strong.sort_by(|a, b| b.prominence.total_cmp(&a.prominence));
    strong.truncate(NAMED_MAX);
    let name = |p: &&SpectrumPeak| Name::new([p.at, p.value], format!("{:.0}", p.at));
    let names: Vec<_> = strong.iter().map(name).collect();
    (!names.is_empty()).then(|| Layer::new("", Mark::Names(names), Look::role(ink)))
}

impl SpectrumRead {
    /// What was read, a line each.
    pub fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        for curve in &self.curves {
            let of = |p: &SpectrumPeak| {
                let bands = if p.bands.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", p.bands.join(", "))
                };
                format!("{:.0}{bands}", p.at)
            };
            let peaks: Vec<_> = curve.peaks.iter().map(of).collect();
            let peaks = if peaks.is_empty() {
                "no peaks".to_owned()
            } else {
                format!(
                    "{} at {} {}",
                    if peaks.len() == 1 { "peak" } else { "peaks" },
                    peaks.join(", "),
                    self.unit.symbol()
                )
            };
            let mut line = format!("{}: {peaks}", curve.name);
            if curve.missing > 0 {
                line.push_str(&format!(
                    "; {} values without light, where nobody knows the absorbance",
                    curve.missing
                ));
            }
            if curve.lift != 0.0 {
                line.push_str(&format!("; moved up by {}", rough(curve.lift)));
            }
            out.push(line);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifted_light_has_a_longer_wavelength() {
        let green = wavelength(532.0);
        assert!((green.of(0.0) - 532.0).abs() < 1e-9);
        // 18 796.99 cm⁻¹ less 1000
        assert!((green.of(1_000.0) - 561.893).abs() < 1e-3);
        assert!((green.of(-1_000.0) - 505.128).abs() < 1e-3);
        assert!((Relation::raman(532.0).of(green.of(520.5)) - 520.5).abs() < 1e-9);
    }
}
