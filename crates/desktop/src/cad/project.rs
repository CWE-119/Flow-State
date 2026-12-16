//! The notes a new engineering project starts with: the design brief through to the
//! parametric CAD model, linked to each other.

/// (title, Markdown) for each note; the CAD model comes last.
pub fn notes() -> Vec<(String, String)> {
    let cad = format!(
        "# CAD model\n\n\
         The mounting plate from [[Specifications]], as parametric OpenSCAD. Drag the 3D view to \
         turn it, move the sliders to try other sizes, then press **Apply to note** to keep \
         them. The panel shows the size, volume and mass for the material named in the code.\n\n\
         - **Save STL…** exports the mesh for printing or other CAD tools.\n\
         - **Save drawing…** exports an A4 sheet with top, front and right views, dimensions and \
         a title block.\n\
         - **Render with OpenSCAD** builds the exact mesh when OpenSCAD is installed.\n\n\
         ```openscad\n{}```\n\n\
         Next: check the numbers in [[Calculations]] and the plan in [[Manufacturing]].\n",
        super::PLATE
    );
    [
        ("Requirements", REQUIREMENTS.to_string()),
        ("Specifications", SPECIFICATIONS.to_string()),
        ("Calculations", CALCULATIONS.to_string()),
        ("Material selection", MATERIALS.to_string()),
        ("Manufacturing", MANUFACTURING.to_string()),
        ("CAD model", cad),
    ]
    .into_iter()
    .map(|(title, text)| (title.to_string(), text))
    .collect()
}

const REQUIREMENTS: &str = r#"# Requirements

What must the part do, and how will we know it does? Replace the example with your own brief.

## Purpose

A flat plate that mounts a small motor or bearing (22 mm outer diameter) to a frame with four M5 screws.

## Functional requirements

| ID | Requirement | How it is verified |
| --- | --- | --- |
| R1 | Carries a 200 N load at the centre without yielding | [[Calculations]]: safety factor ≥ 3 |
| R2 | Deflects less than 0.1 mm under that load | [[Calculations]]: deflection |
| R3 | Fits four M5 screws on the frame's hole pattern | [[Specifications]]: hole positions |
| R4 | Weighs under 100 g | CAD model mass |

## Constraints

- Envelope: 80 × 50 mm or smaller, at most 6 mm thick.
- Made in a small workshop: see [[Manufacturing]].
- Corrosion resistant for indoor use: see [[Material selection]].

## Design workflow

```mermaid
flowchart LR
  R[Requirements] --> S[Specifications]
  S --> C[Calculations]
  C --> M[Material selection]
  M --> K[CAD model]
  K --> F[Manufacturing]
  F -->|test results| R
```

## Acceptance

- [ ] Every requirement has a verification result.
- [ ] The drawing is exported from the [[CAD model]] and checked.
- [ ] A first part is measured and the results are recorded here.
"#;

const SPECIFICATIONS: &str = r#"# Specifications

The numbers the [[CAD model]] is built from. Keep this table and the sliders in step.

| Parameter | Value | Tolerance | Why |
| --- | --- | --- | --- |
| Width | 80 mm | ±0.2 | Frame opening |
| Depth | 50 mm | ±0.2 | Frame opening |
| Thickness | 5 mm | ±0.1 | Stiffness, from [[Calculations]] |
| Corner radius | 6 mm | — | Safe handling |
| Mounting holes | 4 × Ø5.5 mm | +0.1 / 0 | M5 clearance (medium fit) |
| Hole inset | 8 mm from each edge | ±0.1 | Frame hole pattern: 64 × 34 mm |
| Centre bore | Ø22 mm | H7 | 608 bearing outer ring |

## Interfaces

- Frame: four M5 screws on a 64 × 34 mm pattern.
- Bearing: 608-2RS (8 × 22 × 7 mm), pressed into the bore.

## Open questions

- Is a 22 mm bore with an H7 tolerance practical with the chosen process ([[Manufacturing]])?
"#;

const CALCULATIONS: &str = r#"# Calculations

Checks for [[Requirements]] R1 and R2. The plate is treated as a simply supported beam between the hole rows, with the load at the centre. That is a conservative simplification; the bore weakens the middle, so keep a margin.

## Section

Span between the mounting holes and the width of the beam:

$$L = 80 - 2 \cdot 8 = 64\ \text{mm}, \qquad b = 50\ \text{mm}, \qquad t = 5\ \text{mm}$$

$$I = \frac{b\,t^3}{12} = \frac{50 \cdot 5^3}{12} \approx 520.8\ \text{mm}^4$$

## Bending stress (R1)

$$M = \frac{F L}{4} = \frac{200 \cdot 64}{4} = 3200\ \text{N mm}$$

$$\sigma = \frac{M\,(t/2)}{I} = \frac{3200 \cdot 2.5}{520.8} \approx 15.4\ \text{MPa}$$

For aluminium 6061-T6 with a yield strength of 276 MPa:

$$n = \frac{\sigma_y}{\sigma} = \frac{276}{15.4} \approx 18 \;\geq\; 3 \quad \checkmark$$

## Deflection (R2)

$$\delta = \frac{F L^3}{48\,E\,I} = \frac{200 \cdot 64^3}{48 \cdot 68\,900 \cdot 520.8} \approx 0.030\ \text{mm} \;<\; 0.1\ \text{mm} \quad \checkmark$$

## Mass (R4)

The [[CAD model]] reports the volume; with the density of the chosen material:

$$m = \rho V \approx 2.70\ \tfrac{\text{g}}{\text{cm}^3} \cdot 17.5\ \text{cm}^3 \approx 47\ \text{g} \;<\; 100\ \text{g} \quad \checkmark$$

If you change the sliders, update these numbers or note why they still hold.
"#;

const MATERIALS: &str = r#"# Material selection

Candidates for the plate, with typical room-temperature values. Check a supplier's datasheet before you rely on a number. The mass is for the 17.5 cm³ [[CAD model]].

| Material | Density (g/cm³) | Yield strength (MPa) | Young's modulus (GPa) | Mass | Notes |
| --- | --- | --- | --- | --- | --- |
| Aluminium 6061-T6 | 2.70 | 276 | 68.9 | 47 g | Machines well, corrosion resistant |
| Mild steel (S235) | 7.85 | 235 | 210 | 137 g | Stiffest and cheapest; needs a coating |
| Stainless 304 | 8.00 | 215 | 193 | 140 g | Corrosion proof, harder to machine |
| PETG (printed) | 1.27 | ≈ 50 | ≈ 2.1 | 22 g | Fast to prototype; creeps under load |
| PLA (printed) | 1.24 | ≈ 55 | ≈ 3.5 | 22 g | Prototype only; softens near 55 °C |

## Decision

**Aluminium 6061-T6**: the lightest metal that meets R1 and R2 with a large margin, and easy to machine in a small workshop. A PETG print is fine for a fit check first.

To change the material, pick it in the [[CAD model]] panel and press **Apply to note**. That rewrites the `// material:` line, and the mass updates.
"#;

const MANUFACTURING: &str = r#"# Manufacturing

How the plate from the [[CAD model]] gets made and checked.

## Process plan

1. Cut a 6 mm 6061-T6 blank to about 85 × 55 mm.
2. Face both sides to 5.0 mm.
3. Mill the outline with the 6 mm corner radius.
4. Spot drill, then drill the four Ø5.5 mm holes.
5. Bore the Ø22 H7 seat (rough at 21.5 mm, then finish).
6. Deburr every edge; break sharp corners at 0.3 mm.

A 3D-printed fit check: **Save STL…** in the CAD panel, print in PETG with 4 walls and 40 % infill.

## Inspection

| Feature | Nominal | Tolerance | Measured | OK |
| --- | --- | --- | --- | --- |
| Width | 80.0 | ±0.2 |  |  |
| Depth | 50.0 | ±0.2 |  |  |
| Thickness | 5.0 | ±0.1 |  |  |
| Hole pattern | 64 × 34 | ±0.1 |  |  |
| Bore | 22.000 | +0.021 / 0 |  |  |

## Drawing

Export the sheet with **Save drawing…** in the [[CAD model]] panel and attach it to the order or the workshop job.

- [ ] Drawing exported and checked against [[Specifications]].
- [ ] First part inspected; results copied to [[Requirements]].
"#;
