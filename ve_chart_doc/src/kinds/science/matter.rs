//! Chemistry and materials.

use ve_chart_kinds::Value;
use ve_chart_kinds::science::{
    self, COPPER_K_ALPHA_1, CellImpedance, Centring, Circuit, Computed, Convention, CountScale,
    Ion, Light, Phase, SpectrumBand, SpectrumCurve, Technique, UnitCell,
};

use super::{place, span};
use crate::error::{DocError, Why};
use crate::kinds::{Input, Made, at_most, same_length};
use crate::read::{Read, ReadCell};
use crate::take::{At, Beside, BesideColumn, Measured, Numbers, Text, Units, choices, inputs};

/// A technique by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum By {
    Infrared,
    Raman,
    UvVis,
    Fluorescence,
}

choices! {
    By {
        "infrared" => Self::Infrared, "over the wavenumber in cm⁻¹, falling to the right";
        "raman" => Self::Raman, "over the shift in cm⁻¹ from the laser";
        "uv-vis" => Self::UvVis, "over the wavelength in nm";
        "fluorescence" => Self::Fluorescence, "over the wavelength in nm, light that the sample gives off";
    }
    Light {
        "absorbance" => Light::Absorbance, "the decadic logarithm of what fell on over what came through";
        "transmittance" => Light::Transmittance, "the part that came through, from 0 to 1";
        "percent" => Light::Percent, "the part that came through, in percent";
        "intensity" => Light::Intensity, "light from the sample, on a scale of its own";
    }
    Convention {
        "iupac" => Convention::Iupac, "the potential rises to the right, oxidation points up";
        "us" => Convention::Us, "the potential falls to the right, reduction points up";
    }
    Circuit {
        "arc" => Circuit::Arc, "R0 + (R1 || C1)";
        "flat arc" => Circuit::FlatArc, "R0 + (R1 || Q1)";
        "diffusion" => Circuit::Diffusion, "R0 + ((R1 + W) || C1), after Randles";
        "flat diffusion" => Circuit::FlatDiffusion, "R0 + ((R1 + W) || Q1)";
        "two arcs" => Circuit::TwoArcs, "R0 + (R1 || C1) + (R2 || C2)";
        "two flat arcs" => Circuit::TwoFlatArcs, "R0 + (R1 || Q1) + (R2 || Q2)";
    }
    Centring {
        "primitive" => Centring::Primitive, "only the corners";
        "body" => Centring::Body, "the middle of the body";
        "face" => Centring::Face, "the middles of all faces";
        "side a" => Centring::Side(0), "the middle of the face without the axis a";
        "side b" => Centring::Side(1), "the middle of the face without the axis b";
        "side c" => Centring::Side(2), "the middle of the face without the axis c";
        "rhombohedral" => Centring::Rhombohedral, "two places in a hexagonal cell, obverse";
        "diamond" => Centring::Diamond, "diamond, silicon, germanium";
    }
}

inputs! {
    /// Spectra of light.
    struct Spectrum {
        /// The kind of spectrum.
        technique: By;
        /// The curves.
        curves: Vec<LightCurve>;
        /// What the values are.
        given: Option<Light>, else "absorbance, or intensity for Raman and fluorescence";
        /// What is shown.
        shown: Option<Light>;
        /// The wavelength of the laser of a Raman spectrum, for an axis of wavelengths above.
        laser: Option<f64> ["nm"];
        /// Named stretches of the axis across.
        bands: Option<Vec<Band>>;
        /// Whether the curves stand above each other instead of on one base line.
        stacked: bool = false;
    }

    /// A curve of a spectrum.
    struct LightCurve {
        /// Its name.
        name: Text;
        /// The places across, all rising or all falling.
        x: BesideColumn ["*"];
        /// The values.
        y: BesideColumn ["*"];
    }

    /// A named stretch.
    struct Band {
        /// Its name.
        name: Text;
        /// Its two ends.
        ends: [Beside; 2] ["*"];
    }

    /// The signal of a detector behind a column.
    struct Chromatogram {
        /// The times from the injection, rising.
        time: Numbers ["min"];
        /// The signal.
        signal: Measured;
        /// When something comes out that the column does not hold back.
        void: Option<f64> ["min"];
        /// Substances and when each is expected.
        substances: Option<Vec<Substance>>;
        /// How far a peak has to stand out.
        least: Option<Beside> ["*"], else "ten times the noise and 1 % of the highest peak";
    }

    /// A substance.
    struct Substance {
        /// Its name.
        name: Text;
        /// When it is expected.
        time: f64 ["min"];
    }

    /// The peaks of a mass spectrum.
    struct MassSpectrum {
        /// The mass over the charge of each peak.
        mz: Numbers;
        /// How high each is.
        intensity: Numbers ["*"];
        /// The sum formula of an ion to compare with, all its atoms: `C8H11N4O2` for caffeine with a proton.
        formula: Option<Text>;
        /// The charge of that ion.
        charge: f64 = 1.0;
        /// How far a peak may lie from an expected one, in mass over charge.
        tolerance: f64 = 0.3;
    }

    /// A cyclic voltammogram.
    struct Voltammogram {
        /// The potential of the working electrode, in the order of the sweep.
        potential: Numbers ["V"];
        /// The current, above 0 where the sample is oxidized.
        current: Numbers ["A"];
        /// How fast the potential changes.
        rate: f64 ["V/s"];
        /// What the potential is measured against, as `Ag/AgCl`.
        reference: Text;
        /// How many electrons a molecule gives or takes.
        electrons: u32 = 1;
        /// The temperature.
        temperature: f64 ["K"] = 298.15;
        /// Which cycle is read, counted from 0; the others are drawn quiet.
        cycle: u32 = 0;
        /// Which way the axes run.
        convention: Convention = Convention::Iupac;
    }

    /// The impedance of a cell.
    struct Impedance {
        /// The frequencies, in any order.
        frequency: Numbers ["Hz"];
        /// The real part of the impedance at each.
        real: Numbers ["Ω"];
        /// The imaginary part at each; below 0 for a capacitor.
        imaginary: Numbers ["Ω"];
        /// The circuit to fit.
        circuit: Option<Circuit>, else "none is fitted";
        /// The frequencies that take part in the fit.
        over: Option<[f64; 2]> ["Hz"];
    }

    /// A powder pattern.
    struct Diffraction {
        /// The angles 2θ, rising.
        angle: Numbers ["°"];
        /// The counts at each.
        counts: Numbers;
        /// The wavelength.
        wavelength: f64 ["Å"] = COPPER_K_ALPHA_1;
        /// The counts that a model gives at each angle, with the background.
        computed: Option<Numbers>;
        /// How many parameters of the model were refined.
        parameters: u32 = 0;
        /// The phases that may be in the powder.
        phases: Option<Vec<Crystal>>;
        /// How far a peak may lie from a line of a phase.
        tolerance: f64 ["°"] = 0.2;
        /// The axis of the counts.
        scale: CountScale = CountScale::Even;
    }

    /// A phase by its unit cell.
    struct Crystal {
        /// Its name.
        name: Text;
        /// The edges a, b and c.
        edges: [f64; 3] ["Å"];
        /// The angles α, β and γ.
        angles: [f64; 3] ["°"] = [90.0; 3];
        /// Which further places of the cell are alike.
        centring: Centring = Centring::Primitive;
    }
}

impl Input for Spectrum {
    fn make(self, at: &At<'_>) -> Made {
        let technique = match self.technique {
            By::Infrared => Technique::Infrared,
            By::Raman => Technique::Raman { laser: self.laser },
            By::UvVis => Technique::UltravioletVisible,
            By::Fluorescence => Technique::Fluorescence,
        };
        if self.laser.is_some() && self.technique != By::Raman {
            return Err(at
                .field("laser", "")
                .fail(Why::Value("only a Raman spectrum has a laser")));
        }
        at_most(at, "curves", "curves", self.curves.len(), 64)?;
        let mut spectrum = science::Spectrum::new(technique);
        spectrum.given = self.given.unwrap_or(spectrum.given);
        spectrum.shown = self.shown.or(self.given).unwrap_or(spectrum.shown);
        let across = Units::kept(match self.technique {
            By::Infrared | By::Raman => "cm⁻¹",
            By::UvVis | By::Fluorescence => "nm",
        });
        let up = Units::kept(match spectrum.given {
            Light::Percent => "%",
            // a scale of its own: that of the first curve
            Light::Intensity => self
                .curves
                .first()
                .and_then(|c| c.y.unit())
                .unwrap_or_default(),
            _ => "",
        });
        let list = at.field("curves", "");
        for (i, curve) in self.curves.into_iter().enumerate() {
            let at = list.entry(i);
            same_length(&at, curve.x.len(), &[("y", curve.y.len())])?;
            let x = curve.x.turned(&across, &at.field("x", ""))?;
            let y = curve.y.turned(&up, &at.field("y", ""))?;
            spectrum = spectrum.curve(SpectrumCurve::new(curve.name.0, x, y));
        }
        let bands = self.bands.unwrap_or_default();
        at_most(at, "bands", "bands", bands.len(), 100)?;
        let list = at.field("bands", "");
        let band = |(i, band): (usize, Band)| {
            let at = list.entry(i);
            let ends = Beside::all(&band.ends, &across, &at.field("ends", ""))?;
            Ok(SpectrumBand::new(band.name.0, ends))
        };
        let bands = bands.into_iter().enumerate().map(band);
        spectrum = spectrum.bands(bands.collect::<Result<Vec<_>, DocError>>()?);
        spectrum.is_stacked = self.stacked;
        let places = [
            ("curves", "curves"),
            ("laser", "laser!"),
            ("end of band", "bands!"),
            ("place", "curves!"),
            ("value", "curves!"),
        ];
        let (chart, got) = spectrum.draw().map_err(|e| place(at, &places, e))?;
        let mut read = Read::default();
        let peaks = got.curves.iter().flat_map(|curve| {
            curve.peaks.iter().map(|p| {
                [
                    curve.name.as_str().into(),
                    p.at.into(),
                    p.value.into(),
                    p.prominence.into(),
                    p.bands.join(", ").into(),
                ]
            })
        });
        let columns = [
            ("curve", ""),
            ("at", got.unit.symbol()),
            ("value", ""),
            ("stands out by", ""),
            ("bands", ""),
        ];
        read.table("peaks", columns, peaks);
        let missing: usize = got.curves.iter().map(|c| c.missing).sum();
        if missing > 0 {
            read.count("values that cannot be shown", missing);
        }
        Ok((chart, read))
    }
}

impl Input for Chromatogram {
    fn make(self, at: &At<'_>) -> Made {
        same_length(
            at,
            self.time.0.len(),
            &[("signal", self.signal.values.len())],
        )?;
        let unit = self.signal.unit.clone();
        let least = self
            .least
            .map(|l| l.turned(&self.signal.units, &at.field("least", "")));
        let least = least.transpose()?;
        let mut run = science::Chromatogram::new(self.time.0, self.signal.quantity());
        (run.void, run.least) = (self.void, least);
        let substances = self.substances.unwrap_or_default();
        at_most(at, "substances", "substances", substances.len(), 200)?;
        run.substances = substances.into_iter().map(|s| (s.name.0, s.time)).collect();
        let places = [
            ("time", "time"),
            ("signal", "signal"),
            ("void time or least height", "void!"),
            ("time of substance", "substances!"),
        ];
        let (chart, got) = run.draw().map_err(|e| place(at, &places, e))?;
        let mut read = Read::default();
        read.count("peaks", got.peaks.len());
        read.number("noise", got.noise, &unit);
        if !got.absent.is_empty() {
            read.words("no peak for", got.absent.join(", "));
        }
        let area = if unit.is_empty() {
            "min".to_owned()
        } else {
            format!("{unit}·min")
        };
        let columns = [
            ("name", ""),
            ("time", "min"),
            ("height", unit.as_str()),
            ("area", area.as_str()),
            ("part of all areas", "%"),
            ("width at half height", "min"),
            ("plates", ""),
            ("tailing", ""),
            ("retention factor", ""),
            ("resolution from the one before", ""),
        ];
        read.table(
            "peaks",
            columns,
            got.peaks.iter().map(|p| {
                [
                    p.name.clone().into(),
                    p.time.into(),
                    p.height.into(),
                    p.area
                        .as_ref()
                        .map_or_else(|e| e.to_string().into(), |a| a.value.into()),
                    p.part.map(|p| 100.0 * p).into(),
                    p.width.into(),
                    p.plates.into(),
                    p.tailing.into(),
                    p.retention.into(),
                    p.resolution.into(),
                ]
            }),
        );
        Ok((chart, read))
    }
}

impl Input for MassSpectrum {
    fn make(self, at: &At<'_>) -> Made {
        same_length(
            at,
            self.mz.0.len(),
            &[("intensity", self.intensity.0.len())],
        )?;
        let mut mass = science::MassSpectrum::new(self.mz.0, self.intensity.0);
        mass.tolerance = self.tolerance;
        if let Some(Text(formula)) = self.formula {
            let charge = self.charge;
            if charge != charge.trunc() || charge.abs() > 100.0 || charge == 0.0 {
                return Err(at
                    .field("charge", "")
                    .fail(Why::Value("a whole number other than 0 belongs here")));
            }
            mass.ion = Some(Ion::new(formula, charge as i8));
        }
        let places = [
            ("mass over charge", "mz"),
            ("intensity", "intensity"),
            ("tolerance", "tolerance!"),
            ("peaks", "mz"),
            ("charge", "charge!"),
        ];
        let (chart, got) = mass.draw().map_err(|e| match e {
            science::InputError::Formula { .. } => crate::kinds::wrong(at, "formula", e),
            _ => place(at, &places, e),
        })?;
        let mut read = Read::default();
        read.number("base peak, mass over charge", got.base, "");
        read.number("its intensity", got.base_intensity, "");
        match &got.pattern {
            None => {}
            Some(Err(why)) => read.words("isotope pattern", format_args!("not compared: {why}")),
            Some(Ok(pattern)) => {
                read.number(
                    "likeness of the isotope pattern, from 0 to 1",
                    pattern.likeness,
                    "",
                );
                let columns = [
                    ("computed m/z", ""),
                    ("expected", "%"),
                    ("measured m/z", ""),
                    ("measured", "%"),
                ];
                let row = |p: &science::PatternPeak| {
                    [
                        p.mz.into(),
                        (100.0 * p.expected).into(),
                        p.measured_mz.into(),
                        (100.0 * p.measured).into(),
                    ]
                };
                read.table("isotope pattern", columns, pattern.peaks.iter().map(row));
            }
        }
        Ok((chart, read))
    }
}

impl Input for Voltammogram {
    fn make(self, at: &At<'_>) -> Made {
        same_length(
            at,
            self.potential.0.len(),
            &[("current", self.current.0.len())],
        )?;
        let electrons = u8::try_from(self.electrons).map_err(|_| {
            at.field("electrons", "")
                .fail(Why::Value("a number from 1 to 255 belongs here"))
        })?;
        let sweep = science::Voltammogram::new(
            self.potential.0,
            self.current.0,
            self.rate,
            self.reference.0,
        )
        .electrons(electrons)
        .temperature(self.temperature)
        .cycle(self.cycle as usize)
        .convention(self.convention);
        let places = [
            ("potential", "potential"),
            ("current", "current"),
            ("sweep rate", "rate!"),
            ("temperature", "temperature!"),
            ("electrons", "electrons!"),
        ];
        let (chart, got) = sweep.draw().map_err(|e| place(at, &places, e))?;
        let mut read = Read::default();
        for (name, wave) in [("forward peak", &got.forward), ("peak back", &got.back)] {
            let of = |v: fn(&science::Wave) -> f64| {
                wave.as_ref()
                    .map(|w| Value::exact(v(w)))
                    .map_err(ToString::to_string)
            };
            read.result(&format!("{name}, potential"), of(|w| w.potential), "V");
            read.result(&format!("{name}, current"), of(|w| w.current), "A");
        }
        let height = got
            .height
            .as_ref()
            .map(|h| Value::exact(*h))
            .map_err(ToString::to_string);
        read.result("height of the forward peak over its base line", height, "A");
        for (name, value, unit) in [
            ("distance of the peaks", got.separation, "V"),
            ("distance of a fast exchange", Some(got.fast), "V"),
            ("half-wave potential", got.half_wave, "V"),
            ("peak back over the forward one", got.ratio, ""),
        ] {
            if let Some(value) = value {
                read.number(name, value, unit);
            }
        }
        read.count("sweeps", got.sweeps);
        Ok((chart, read))
    }
}

impl Input for Impedance {
    fn make(self, at: &At<'_>) -> Made {
        let rows = self.frequency.0.len();
        same_length(
            at,
            rows,
            &[
                ("real", self.real.0.len()),
                ("imaginary", self.imaginary.0.len()),
            ],
        )?;
        let impedance: Vec<[f64; 2]> = self
            .real
            .0
            .iter()
            .zip(&self.imaginary.0)
            .map(|(re, im)| [*re, *im])
            .collect();
        let mut cell = CellImpedance::new(self.frequency.0, impedance);
        cell.circuit = self.circuit;
        cell.over = span(self.over, at, "over")?;
        let places = [
            ("frequency", "frequency"),
            ("real part", "real"),
            ("imaginary part", "imaginary"),
            ("size of impedance", "real"),
        ];
        let (chart, got) = cell.draw().map_err(|e| place(at, &places, e))?;
        let mut read = Read::default();
        match &got.fitted {
            None => {}
            Some(Err(why)) => read.words("circuit", format_args!("none fitted: {why}")),
            Some(Ok(fitted)) => {
                read.words("circuit", fitted.circuit);
                for p in &fitted.parts {
                    read.value(p.name, p.value, p.unit.symbol());
                }
                for (i, farads) in fitted.capacitance.iter().enumerate() {
                    read.number(&format!("capacitor that Q{} acts as", i + 1), *farads, "F");
                }
                read.number("scatter about the circuit", 100.0 * fitted.scatter, "%");
            }
        }
        read.number("lowest frequency", got.frequencies[0], "Hz");
        read.number("highest frequency", got.frequencies[1], "Hz");
        read.count("points in the fit", got.used);
        read.count("points left out", got.left_out);
        Ok((chart, read))
    }
}

impl Input for Diffraction {
    fn make(self, at: &At<'_>) -> Made {
        /// The most phases: each may have two million planes to look through.
        const PHASES_MAX: usize = 8;
        let rows = self.angle.0.len();
        let computed = self.computed.as_ref().map_or(rows, |c| c.0.len());
        same_length(
            at,
            rows,
            &[("counts", self.counts.0.len()), ("computed", computed)],
        )?;
        let mut pattern = science::Diffraction::new(self.angle.0, self.counts.0, self.wavelength)
            .tolerance(self.tolerance)
            .scale(self.scale);
        pattern.computed = self
            .computed
            .map(|c| Computed::new(c.0, self.parameters as usize));
        let phases = self.phases.unwrap_or_default();
        at_most(at, "phases", "phases", phases.len(), PHASES_MAX)?;
        for phase in phases {
            let cell = UnitCell::new(phase.edges, phase.angles, phase.centring);
            pattern.phases.push(Phase::new(phase.name.0, cell));
        }
        let places = [
            ("angle", "angle"),
            ("count", "counts"),
            ("wavelength", "wavelength!"),
            ("tolerance", "tolerance!"),
            ("computed count", "computed"),
            ("computed counts", "computed"),
            ("edge of cell", "phases!"),
            ("angle of cell", "phases!"),
            ("number of planes", "phases!"),
            ("volume of cell", "phases!"),
        ];
        let (chart, got) = pattern.draw().map_err(|e| place(at, &places, e))?;
        let mut read = Read::default();
        if let Some(a) = &got.agreement {
            read.number("weighted residual Rwp", 100.0 * a.weighted, "%");
            read.number("expected residual Rexp", 100.0 * a.expected, "%");
            read.number("chi-square", a.chi_square, "");
        }
        read.count("peaks of no phase", got.strange().count());
        let columns = [
            ("2θ", "°"),
            ("spacing", "Å"),
            ("stands out by", "counts"),
            ("lines", ""),
        ];
        read.table(
            "peaks",
            columns,
            got.peaks.iter().map(|p| {
                let line = |(name, [h, k, l]): &(String, [i32; 3])| format!("{name} ({h} {k} {l})");
                let lines: Vec<_> = p.lines.iter().map(line).collect();
                let lines = if lines.is_empty() {
                    ReadCell::None
                } else {
                    lines.join(", ").into()
                };
                [
                    p.two_theta.into(),
                    p.spacing.into(),
                    p.prominence.into(),
                    lines,
                ]
            }),
        );
        Ok((chart, read))
    }
}
