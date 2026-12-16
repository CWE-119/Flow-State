**Everything on this page is a live example.** Read it in Preview, then choose **Edit a copy** to change any block and watch it update. Hover the dashes at the right edge to jump between sections.

> [!TIP] Try it in your copy
> Drag the sliders under the graphs, press ▶ to animate them, and turn the 3D surface with the mouse. Change a number in any block and the drawing follows.

# Write

## Text, lists and tasks

Write **bold**, *italic*, ~~struck out~~ and `inline code`. Link to the [Python math reference](https://docs.python.org/3/library/math.html) or add a footnote.[^tau]

- [x] Choose a **5 V** supply and an *uncharged* capacitor.
- [x] Set the time constant to ~~two seconds~~ one second.
- [ ] Predict the voltage at one second.
  - Sketch the curve before looking at the answer.
  - Explain why the curve flattens out.

1. Measure.
2. Compare.
3. Revise.

[^tau]: The time constant τ = RC is the time to reach about 63% of the final voltage.

## Callouts

> [!NOTE]
> A note holds background you may want later.

> [!IMPORTANT] Units
> Write the unit next to every number you measure.

> [!WARNING]
> Discharge the capacitor before touching the leads.

> [!CAUTION]
> Electrolytic capacitors have a polarity. Reversing it can damage them.

> A plain quote works too. After one time constant the voltage has risen about **63%** of the way.

## Tables

| Time (s) | Voltage (V) | Charge |
| --- | ---: | ---: |
| 0 | 0.00 | 0% |
| 1 | 3.16 | 63% |
| 2 | 4.32 | 86% |
| 5 | 4.97 | 99% |

## Links between notes

Type `[[Lab notebook]]` to link a note, `[[Physics/Lab notebook#Results|my data]]` for a section in a folder, or jump within this page to [[#Graphs you can play with|the graphs]]. **References** under a saved note lists the notes that link to it, and **Related notes** suggests ones that should. The graph view (the network icon in the header) shows every link at once.

# Math

## Equations

Inline math sits in a sentence: the time constant is $\tau = RC$, and $V_C(t) = V_0\left(1 - e^{-t/\tau}\right)$. Display math gets its own line:

$$
\oint_{\partial S} \mathbf{B}\cdot d\boldsymbol{\ell} = \mu_0 I_{\text{enc}}
$$

Matrices, cases and big operators all work. Use the **∑** menu while editing to insert any of them.

$$
A = \begin{pmatrix} 2 & 1 \\ 1 & 3 \end{pmatrix}, \qquad \det A = 5, \qquad |x| = \begin{cases} x & x \ge 0 \\ -x & x < 0 \end{cases}
$$

$$
\int_0^\infty e^{-x^2}\,dx = \frac{\sqrt{\pi}}{2}, \qquad \sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6}
$$

## The step checker

Each run of display equations is checked as a derivation. This one is right:

$$2x + 3 = 7$$

$$2x = 4$$

$$x = 2$$

This one has a slip on purpose. The note under it names the kind of mistake without giving away the answer.

$$3(x - 2) = 12$$

$$3x - 2 = 12$$

$$x = \frac{14}{3}$$

# Graphs you can play with

## A simple curve

Hover to read both curves; the dots mark where they cross, turn or meet the axis.

```plot
y = 5 * (1 - exp(-x))
y = 5
x from 0 to 5
```

## Sliders and animation

A line such as `a = 2 from 0 to 4` becomes a slider. Press ▶ to sweep it back and forth.

```plot
a = 2 from 0.5 to 4
b = 1 from 0.5 to 3
y = a*sin(b*x)
y = a*cos(b*x)
x from -pi to pi
```

## Calculus: slope, tangent and area

Move `c` to slide the tangent along the curve and grow the shaded integral.

```plot
c = 1.5 from -2 to 2
y = x^3/3 - x
derivative of x^3/3 - x
tangent to x^3/3 - x at c
integral of x^3/3 - x from 0 to c
x from -2.5 to 2.5
```

## Inequalities

Shaded regions show where each inequality holds; the overlap is where both do.

```plot
y > x^2 - 4
y < 4 - x^2/2
x from -4 to 4
y from -5 to 6
```

## Parametric and polar curves

Change `k` to grow a rose with more petals; the Lissajous curve is traced by $t$.

```plot
k = 4 from 1 to 8
r = cos(k*theta)
(1.2*cos(3*t), 1.2*sin(2*t))
```

## Points and labels

```plot
y = x^2/4
(2, 1) A
(-2, 1) B
(0, 0) Vertex
x from -4 to 4
```

## Vector fields

Arrows show the direction of $(-y, x)$; brighter arrows are stronger. The circle is one of its flow lines.

```plot
field (-y, x)
(2*cos(t), 2*sin(t))
x from -3 to 3
y from -3 to 3
```

## Surfaces in 3D

Drag to turn the surface, Ctrl+scroll to zoom, and move `a` to change the waves.

```plot
a = 1 from 0.3 to 2
z = sin(a*x)*cos(a*y)
x from -4 to 4
y from -4 to 4
```

# Diagrams

## Circuits

A CircuiTikZ block draws the schematic without a TeX installation. The **∑** menu has more starting circuits.

```circuitikz
\begin{circuitikz}
\draw (0,0) to[battery1, l=$5V$] (0,2)
  to[R=$R$, i=$i$] (3,2)
  to[C=$C$, v^=$V_C$] (3,0) -- (0,0);
\end{circuitikz}
```

```circuitikz
\begin{circuitikz}
\draw (0,0) node[op amp] (A) {};
\draw (A.-) -- ++(-0.4,0) coordinate (n);
\draw (n) to[R=$R_{in}$, -o] ++(-2.2,0) node[left]{$v_{in}$};
\draw (n) -- ++(0,1.4) to[R=$R_f$] ++(2.4,0) |- (A.out);
\draw (A.+) -- ++(0,-0.6) node[ground]{};
\draw (A.out) to[short, -o] ++(1,0) node[right]{$v_{out}$};
\end{circuitikz}
```

## Schemdraw

The same amplifier written with the Python Schemdraw library. FlowState previews it without running Python; **Render with Python** uses your own schemdraw.

```schemdraw
import schemdraw
import schemdraw.elements as elm
with schemdraw.Drawing() as d:
    op = elm.Opamp(leads=True)
    elm.Line().down(d.unit/4).at(op.in2)
    elm.Ground(lead=False)
    Rin = elm.Resistor().at(op.in1).left().idot().label('$R_{in}$', loc='bot').label('$v_{in}$', loc='left')
    elm.Line().up(d.unit/2).at(op.in1)
    elm.Resistor().tox(op.out).label('$R_f$')
    elm.Line().toy(op.out).dot()
    elm.Line().right(d.unit/4).at(op.out).label('$v_{o}$', loc='right')
```

## Timing diagrams and registers

```wavedrom
{ signal: [
  { name: 'clk',  wave: 'p.......' },
  { name: 'req',  wave: '0.1...0.' },
  { name: 'data', wave: 'x.=.=.x.', data: ['A', 'B'] },
  { name: 'ack',  wave: '0..1..0.' }
]}
```

```wavedrom
{ reg: [
  { bits: 4, name: 'rd' },
  { bits: 4, name: 'rs' },
  { bits: 8, name: 'opcode', attr: 'RW' }
], config: { lanes: 1 } }
```

## Flowcharts, sequences and charts

```mermaid
flowchart LR
  A[Predict] --> B[Measure]
  B --> C{Matches?}
  C -- yes --> D[Write up]
  C -- no --> A
```

```mermaid
sequenceDiagram
  Student->>Coach: How long until the exam?
  Coach-->>Student: 6 weeks, 2 of them revision
  Student->>Notes: Plan learning blocks
```

```mermaid
pie title Where the study time went
  "Lectures" : 40
  "Practice" : 35
  "Recall cards" : 25
```

## Databases

A DBML diagram connects each reading to its trial.

```dbml
Table trials {
  id integer [pk]
  label varchar
}
Table readings {
  trial_id integer [ref: > trials.id]
  seconds float
  volts float
}
```

## Drawings and sketches

An `svg` block shows a drawing; a `text` block keeps a plain sketch exactly as typed.

```svg
<svg xmlns="http://www.w3.org/2000/svg" width="320" height="120" viewBox="0 0 320 120">
  <defs>
    <linearGradient id="flow" x1="0" x2="1">
      <stop offset="0" stop-color="#4f92c9"/>
      <stop offset="1" stop-color="#d67828"/>
    </linearGradient>
  </defs>
  <rect x="8" y="8" width="304" height="104" rx="18" fill="url(#flow)"/>
  <circle cx="64" cy="60" r="30" fill="#ffffff" opacity="0.9"/>
  <path d="M48 62 L60 74 L82 46" stroke="#4f92c9" stroke-width="7" fill="none" stroke-linecap="round"/>
  <text x="112" y="70" font-size="28" fill="#ffffff" font-family="sans-serif">FlowState</text>
</svg>
```

```text
input ----[ R ]----+---- output
                   |
                  --- C
                  ---
                   |
                  GND
```

# Build and compute

## CAD parts

An `openscad` block is a 3D part. Turn it, resize it with the sliders, pick a material to see its mass, and save an STL or an A4 drawing.

```openscad
// material: Aluminium 6061
/* [Flange] */
diameter = 60;  // [30:5:120] Outer diameter (mm)
thickness = 6;  // [2:1:20] Thickness (mm)
holes = 6;      // [3:1:12] Bolt holes

difference() {
  cylinder(d = diameter, h = thickness, $fn = 96);
  translate([0, 0, -1]) cylinder(d = diameter / 3, h = thickness + 2, $fn = 64);
  for (i = [0 : holes - 1])
    rotate([0, 0, i * 360 / holes])
      translate([diameter * 0.36, 0, -1]) cylinder(d = 6, h = thickness + 2, $fn = 32);
}
```

**Note → New from template → New engineering project** builds a whole folder: requirements, calculations, materials, manufacturing and a CAD model.

## Code that runs

Choose **Run** to run a cell on this computer. Python, JavaScript, Bash, Ruby, Lua, Perl, R and Julia use their installed interpreter.

```python
from math import exp

for t in [0, 1, 2, 5]:
    volts = 5 * (1 - exp(-t))
    print(t, round(volts, 2))
```

```javascript
const tau = 1;
console.log([0, 1, 2, 5].map(t => (5 * (1 - Math.exp(-t / tau))).toFixed(2)).join("  "));
```

# Study

## Learn and remember

- **Recall cards** · Select a sentence in Edit and choose **Note → Create recall card**. Review in **Study → Active recall**.
- **Practice exams** · **Study → Start an exam** draws questions from your weakest cards.
- **Exam coach** · **Study → Exam coach** plans learning up to a protected revision window, warns when you fall behind, and asks the local AI for a weekly routine.
- **Focus timer** · Start it on **Focus** or from **Note → Focus timer**; every session counts toward your streak.
- **Handwriting** · **Note → Capture handwriting** turns a photo of your page into text, equations or a circuit, offline with a local model.
- **Ask AI** · Select a passage and choose **Ask AI about selection**. Try "Quiz me on this paragraph, one question at a time."
- **Share** · **Note → Export** saves Markdown, a LaTeX article or a PDF.

## Work from the keyboard

| Action | Shortcut |
| --- | --- |
| Find a command | `F1` or `Ctrl+K` |
| Open a note | `Ctrl+P` |
| Switch Edit and Preview | `Ctrl+E` |
| Toggle split on wide screens | `Ctrl+Shift+E` |
| Insert a block | `Ctrl+/` |
| Toggle Explorer | `Ctrl+B` |
| Reading focus | `Ctrl+Shift+F` |
| Move or duplicate a block | `Alt+↑`, `Alt+↓`, `Alt+Shift+↓` |
| Back and forward | `Alt+←`, `Alt+→` |
| Settings | `Ctrl+,` |
| Quit | `Ctrl+Q` |

On a Mac, use Cmd in place of Ctrl. Drag the handle beside a block to move it, or click it for more actions.

> [!NOTE] Optional Vim controls
> Enable Vim in **Settings → Editor**. Try `w` to jump a word, `ciw` to rewrite it, `Esc` to return to Normal and `u` to undo.

Start another page with **Note → New from template**: a clinical concept review, an engineering decision, a physics lab, a proof or a paper review.
