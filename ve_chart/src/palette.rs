//! Colours for the meanings of a scene, for a picture without a theme: paper, light and dark. An app has its own from
//! its theme.

use std::borrow::Cow;

use crate::chart::Role;
use crate::scene::Ink;
use crate::ticks::Weight;

/// Red, green and blue.
pub type Rgb = [u8; 3];

/// The colours of a picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Palette {
    /// The ground.
    pub ground: Rgb,
    /// Numbers and titles.
    pub text: Rgb,
    /// The frame of a pane.
    pub frame: Rgb,
    /// The lines of the axes, with their arrowheads and ticks.
    pub axis: Rgb,
    /// The lines of the grid: at 0, with a number, between.
    pub grid: [Rgb; 3],
    /// The series, in turn.
    pub series: [Rgb; 5],
    /// The frame of something else.
    pub outline: Rgb,
    /// There, but not looked at.
    pub quiet: Rgb,
    /// Going on.
    pub busy: Rgb,
    /// To be looked at.
    pub warning: Rgb,
    /// Wrong.
    pub fault: Rgb,
    /// From the faintest value to the strongest, evenly; two at least.
    pub heat: Cow<'static, [Rgb]>,
}

const fn hex(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

impl Palette {
    /// Dark on light grey.
    pub const LIGHT: Self = Self {
        ground: hex(0xf6_f6_f6),
        text: hex(0x3a_3a_3c),
        frame: hex(0x8e_8e_92),
        axis: hex(0x4a_4a_4d),
        grid: [hex(0xa0_a0_a4), hex(0xd4_d4_d6), hex(0xe8_e8_ea)],
        series: [
            hex(0x71_4c_a6),
            hex(0x00_80_81),
            hex(0x25_6b_b1),
            hex(0xb2_54_8d),
            hex(0x72_7d_0a),
        ],
        outline: hex(0x3a_3a_3c),
        quiet: hex(0x76_76_7a),
        busy: hex(0x25_6b_b1),
        warning: hex(0x77_54_03),
        fault: hex(0xa9_04_3e),
        heat: Cow::Borrowed(&[
            hex(0xf6_f6_f6),
            hex(0xfc_c5_c0),
            hex(0xf7_68_a1),
            hex(0xae_01_7e),
            hex(0x49_00_6a),
            hex(0x1d_00_30),
        ]),
    };

    /// Dark on white, for print.
    pub const PAPER: Self = Self {
        ground: hex(0xff_ff_ff),
        text: hex(0x0f_0f_10),
        axis: hex(0x0f_0f_10),
        ..Self::LIGHT
    };

    /// Light on dark.
    pub const DARK: Self = Self {
        ground: hex(0x0f_0f_10),
        text: hex(0xd4_d4_d6),
        frame: hex(0x6a_6a_6e),
        axis: hex(0xa8_a8_ac),
        grid: [hex(0x5c_5c_60), hex(0x30_30_33), hex(0x1f_1f_21)],
        series: [
            hex(0xb4_94_ed),
            hex(0x50_bf_be),
            hex(0x70_af_f4),
            hex(0xee_97_c9),
            hex(0xa4_c6_65),
        ],
        outline: hex(0xd4_d4_d6),
        quiet: hex(0x8e_8e_92),
        busy: hex(0x70_af_f4),
        warning: hex(0xe4_a4_09),
        fault: hex(0xff_6d_87),
        heat: Cow::Borrowed(&[
            hex(0x0f_0f_10),
            hex(0x3b_0f_70),
            hex(0x8c_29_81),
            hex(0xde_49_68),
            hex(0xfe_9f_6d),
            hex(0xfc_fd_bf),
        ]),
    };

    /// The colour of `ink`.
    pub fn of(&self, ink: Ink) -> Rgb {
        match ink {
            Ink::Role(role) => self.role(role),
            Ink::Grid(Weight::Zero) => self.grid[0],
            Ink::Grid(Weight::Main) => self.grid[1],
            Ink::Grid(Weight::Fine) => self.grid[2],
            Ink::Frame => self.frame,
            Ink::Axis => self.axis,
            Ink::Text => self.text,
            Ink::Heat(strength) => self.heat_at(strength),
        }
    }

    /// The colour of what `role` means.
    pub fn role(&self, role: Role) -> Rgb {
        match role {
            Role::Series(n) => self.series[usize::from(n) % self.series.len()],
            Role::Outline => self.outline,
            Role::Quiet => self.quiet,
            Role::Busy => self.busy,
            Role::Warning => self.warning,
            Role::Fault => self.fault,
        }
    }

    /// The colour of a strength from 1 to 255.
    pub fn heat_at(&self, strength: u8) -> Rgb {
        if self.heat.len() < 2 {
            return self.heat.first().copied().unwrap_or(self.text);
        }
        let at = f32::from(strength.saturating_sub(1)) / 254.0 * (self.heat.len() - 1) as f32;
        let i = (at.floor() as usize).min(self.heat.len() - 2);
        let t = at - i as f32;
        let mix = |k: usize| {
            let (a, b) = (f32::from(self.heat[i][k]), f32::from(self.heat[i + 1][k]));
            (a + (b - a) * t).round() as u8
        };
        [mix(0), mix(1), mix(2)]
    }
}

/// The contrast of two colours by WCAG 2, from 1 to 21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let light = |c: Rgb| {
        let [r, g, b] = c.map(|v| {
            let v = f64::from(v) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                libm::pow((v + 0.055) / 1.055, 2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (light(a) + 0.05, light(b) + 0.05);
    a.max(b) / a.min(b)
}

/// Whether a colour looks red or orange, which only trouble may.
pub fn is_alarming([r, g, b]: Rgb) -> bool {
    let [r, g, b] = [r, g, b].map(i32::from);
    let most = r.max(g).max(b);
    let spread = most - r.min(g).min(b);
    if most != r || spread * 3 < most {
        return false;
    }
    // the hue in degrees, from -60 to 60 where red is the strongest
    let hue = 60 * (g - b) / spread;
    (-25..=50).contains(&hue)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_is_that_of_wcag() {
        assert_eq!(contrast([0; 3], [255; 3]), 21.0);
        assert!((contrast(hex(0x77_77_77), [255; 3]) - 4.48).abs() < 0.01);
    }

    #[test]
    fn red_and_orange_alarm_and_pink_does_not() {
        for c in [0xff_00_00, 0xe4_a4_09, 0xff_6d_87, 0xff_80_00, 0xa9_04_3e] {
            assert!(is_alarming(hex(c)), "{c:x}");
        }
        for c in [0xb2_54_8d, 0xee_97_c9, 0x72_7d_0a, 0x71_4c_a6, 0x8e_8e_92] {
            assert!(!is_alarming(hex(c)), "{c:x}");
        }
    }

    #[test]
    fn the_ramp_ends_at_its_ends() {
        assert_eq!(Palette::DARK.heat_at(1), Palette::DARK.heat[0]);
        assert_eq!(Palette::DARK.heat_at(255), Palette::DARK.heat[5]);
    }
}
