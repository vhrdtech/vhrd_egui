# ve_chart_kinds

Ready kinds of charts over [`ve_chart`](../ve_chart): a Bode plot, an eye, a Smith chart, a fit with its residuals.

A kind takes plain numbers with their units and gives two things: a `Chart`, and what was read from the numbers, such as
a margin or a half-life with its error. It does not know where the numbers come from, and no egui, store or GPU. Its
sines and logarithms are libm's, so a chart is the same on every target.

| Module | Kinds |
|---|---|
| `analog` | loops, steps |
| `timing` | edges, eyes, bathtubs |
| `protocol` | ladders of messages, answer times, bus load |
| `radio` | Smith charts with circles, S-parameters, constellations, spectral masks, waterfalls with their spectrum; a reader of Touchstone files |
| `science` | fits, spectra, decays, diffraction and other charts of the sciences |

Every kind has a picture in `tests/pictures/` and passes the checker of `ve_chart` at several sizes.
