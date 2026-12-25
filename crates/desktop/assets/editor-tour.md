**Everything on this page is a live example.** Read it in Preview, then choose **Edit a copy** to edit any block and watch it update. Hover the dashes at the right edge to jump between sections.

> [!TIP] Five things to try first
> - Select **Visualize** under [[#Graph an equation|an equation]] and drag its sliders. Press **▶** to animate one.
> - Press **Ctrl/Cmd+G** to change the paper, then **Ctrl/Cmd+Shift+A** to draw on it.
> - In your copy, **double-click** [[#Circuits|a circuit]] in Preview to edit it in place.
> - Turn [[#CAD parts|the 3D part]] and change its size.
> - While you edit, press **Tab** to accept a suggestion and **Ctrl+/** to insert any block. Preview follows your cursor.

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

Add `-` after the type to start a callout folded, or `+` to start it open. Select its title to switch.

> [!TIP]- Check yourself: why does the curve flatten?
> The current falls as the capacitor charges, so each second adds less charge than the last.

> [!side] Margin notes
> `[!side]` puts a comment in the margin on wide pages and above the text on narrow ones.

Mark a passage with ==two equals signs== and file it with a tag such as #lab. Selecting a tag lists its notes in the Explorer.

## Symbols

Signs work in text, headings, tables and code, in every typeface: Aᵀ, x₀, ⟨u, v⟩, x ∈ ℝ, ∀ε ∃δ, A ∪ B, p ∧ q, ∇·E, ∠ABC, a ∥ b, ∴ and ∵. So do ✓ ✗ ★ and emoji such as 💡 🧠 🧪 🟢.

## Design your page

Press **Ctrl/Cmd+G** in a note, or select the grid button above it. The paper covers the whole Preview, and Edit stays plain. Your Markdown never changes.

| Choose | From |
| --- | --- |
| **Preset** | Flow, Manuscript, Exercise book, Lab book, Cornell, Blueprint, Chalkboard, Terminal |
| **Paper** | 20 colours from white to black, or your own; text, ink and graphs adapt |
| **Pattern** | Lined, grid, dots, Seyès, Cornell, crosses, graph, millimetre, semi-log, isometric, hexagons, staves and more |
| **Type** | Four typefaces, text size, line width, Roman numerals, table style |

**Settings → Notes** has every control, with a sample page beside them.

## Draw on the page

Press **Ctrl/Cmd+Shift+A** in a saved note, or select the pen above it, and write anywhere on the sheet. Ink belongs to the paragraph under it and moves along when you edit the note.

| Key | Tool |
| --- | --- |
| `P` `H` `E` | Pen, highlighter, eraser |
| `T` `N` | Text, sticky note |
| `L` `A` `R` `O` | Line, arrow, rectangle, ellipse |
| `V` | Select, then recolour, resize, lock or copy to another note |

Hold the pen still at the end of a stroke to straighten it into a line, an arrow or a shape. The offline AI can turn selected handwriting into text.

## Properties, embeds and live lists

Start a note with properties between two `---` lines. They show as a table of keys and values, and queries can read them:

```yaml
---
course: Circuits I
status: in progress
source: "[[Lab notebook]]"
---
```

`![[Lab notebook#Results]]` on its own line shows that section here and follows its changes. Hover any note link for a preview. A `notes` block lists notes as a `table`, `list` or `board`:

````text
```notes
table status, tags, updated
from #circuits
where status != done
sort updated desc
limit 20
```
````

Use `board by stage show tags` for columns. `from` takes a folder or a `#tag`; `where` understands `=`, `!=`, `<`, `>` and `contains`.

## Tables

| Time (s) | Voltage (V) | Charge |
| --- | ---: | ---: |
| 0 | 0.00 | 0% |
| 1 | 3.16 | 63% |
| 2 | 4.32 | 86% |
| 5 | 4.97 | 99% |

## Links between notes

Type `[[Lab notebook]]` to link a note, `[[Physics/Lab notebook#Results|my data]]` for a section in a folder, or jump within this page to [[#Graphs you can play with|the graphs]]. **References** under a saved note lists the notes that link to it, and **Related notes** suggests ones that should. The graph view (the network icon in the header) shows every link at once.

## Knowledge lifecycle & inline completion

Every saved note tracks a five-stage maturity lifecycle right below its title:

| Stage | Meaning |
| --- | --- |
| **Captured** | Raw lecture notes, clippings, or unfinished ideas |
| **Processing** | Actively studying, solving examples, clarifying gaps |
| **Structured** | Reconstructed in your own words with formulas and diagrams |
| **Validated** | Verified through active recall or structured questions |
| **Mastered** | Long-term understanding (can return to review when mastery decays) |

Filter notes by stage in the **Explorer**, and track unprocessed `Captured`/`Processing` notes automatically inside **Study & research → Knowledge debt**.

While typing in Edit mode, Flow State offers instant offline **Tier-0 inline completion** for `[[wiki links]]`, `[@citations]`, glossary terms, LaTeX commands (`\frac`, `\int`, `\sum`, Greek letters), fenced blocks (```` ```ge ````, ```` ```ne ````, ```` ```pl ````, ```` ```op ````), and CircuiTikZ/TikZ `to[...]` / `node[...]` tokens. Press **Tab** to accept, **Esc** to dismiss, or **Ctrl+Space** for an explicit **Tier-1 AI continuation** when the AI Assistant plugin and a connection are configured.

## Built-in linter & problems

Press **Ctrl/Cmd+Shift+M** (or click the diagnostic badge in the note header) to open the **Problems** panel. The deterministic offline linter validates **8 categories** in real time:

1. **Markdown** — heading hierarchy, unclosed fences, empty links, formatting hygiene
2. **LaTeX** — math syntax verified directly with `RaTeX`, balanced delimiters
3. **TikZ** — environment structure, coordinates, anchors, and syntax
4. **CircuiTikZ** — component definitions, ports, and connectivity checks
5. **Code** — JSON, DBML, Mermaid, and fenced block language diagnostics
6. **References** — broken `[[wiki links]]`, missing footnotes, and unresolved citations
7. **Knowledge** — lifecycle readiness (`KNOW004` warns if a Validated/Mastered note still has unchecked TODOs)
8. **Accessibility** — missing image alt text and long-paragraph readability

Click any diagnostic to jump straight to its line in Edit mode, toggle individual rules, or run headlessly via `flowstate --db workspace.db lint`.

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

## Graph an equation

Select **Visualize** under an equation. Every letter gets a slider, and you choose which one runs along the axis. **Keep in note** writes the graph below the equation.

$$v = V \left(1 - e^{-t/(R C)}\right)$$

Letters take their values from the note when it defines them, such as $R = 4.7\,\mathrm{k\Omega}$. An equation in x and y draws as a shape, here a circle you can resize:

$$x^2 + y^2 = r^2$$

A table of numbers offers **Plot & fit** in the same place, and finds the curve that suits it best:

| Time (s) | Distance (m) |
| --- | --- |
| 0 | 0.1 |
| 1 | 4.8 |
| 2 | 19.7 |
| 3 | 44.0 |
| 4 | 78.6 |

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

## Pieces and limits

A function can change its rule along the way. The second graph has no value at 0, so an open circle marks its limit there.

```plot
y = {x < 0: -x, x >= 0: x^2}
x from -3 to 3
y from -1 to 5
```

```plot
y = sin(x)/x
limit of sin(x)/x at 0
x from -12 to 12
```

## Area between curves

```plot
y = x
y = x^2
area between x and x^2 from 0 to 1
x from -0.5 to 1.5
y from -0.5 to 1.5
```

## Measurements and best fits

Type your readings and name a fit: line, power, sine, exponential and others. The equation it finds stands beside the curve.

```plot
points U(t): (0, 5), (1, 3.1), (2, 1.8), (3, 1.15), (4, 0.7), (5, 0.4)
fit exponential
```

## Sequences

```plot
a(n) = n/(n + 1)
y = 1
n from 0 to 20
```

## Differential equations

The strokes show the slope everywhere. Drag the point to start the solution somewhere else.

```plot
a = 1 from -2 to 3
y' = x - y
y(0) = a
x from -1 to 4
y from -2 to 4
```

## Inequalities

Shaded regions show where each inequality holds; the overlap is where both do.

```plot
y > x^2 - 4
y < 4 - x^2/2
x from -4 to 4
y from -5 to 6
```

Any relation between x and y works too, including a modulus in the complex plane.

```plot
|z - 1| <= 2
x*y = 1
x from -4 to 4
y from -3 to 3
```

## Complex numbers

The three cube roots of one sit on a circle. Move `r` to change it.

```plot
r = 1 from 0.5 to 2
z^3 = 1
|z| = r
```

## Matrices

Press ▶ to watch the matrix bend the plane. The note under the plot gives its area factor and directions that stay put.

```plot
matrix [2, 1; 0, 1] at s
s = 1 from 0 to 1
```

## Vectors

```plot
3i + 4j
vector (2, -1) v from (1, 1)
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

## Heights, slopes and flow

Lines of equal height, the direction of steepest climb, and the path a point takes along it.

```plot
contours of x^2 - y^2
gradient of x^2 - y^2
flow from (0.4, 1.5)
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

A curve in space and a solid turn the same way.

```plot
(cos(t), sin(t), t/4)
t from 0 to 20
```

```plot
a = 1 from 0.5 to 2
x^2/a^2 + y^2 + z^2 = 4
```

# Diagrams

## Circuits

A CircuiTikZ block draws the schematic natively on the active app background without a TeX installation. **Double-click** any circuit in your own note's Preview to turn that block into an inline visual canvas (drag/place passives, sources, logic gates, nodes, inspect labels, undo/redo, and export SVG/PNG/`.tex`) while Edit mode stays clean Markdown. The **∑** menu has more starting circuits.

Try wiring the op amp below in a copy of this note. Press **W**, start at the output pin and move the pointer away from the circuit. Press **Space** to switch bends, then click to finish. Press **V** and move the amplifier to watch the leads follow. **Ctrl/Cmd+Z** undoes each step. Choose **Snap** to adjust connections or **View** for isometric drawing and pin labels.

```circuitikz
\begin{circuitikz}
\draw (0,0) to[battery1, l=$5V$] (0,2)
  to[R=$R$, i=$i$] (3,2)
  to[C=$C$, v^=$V_C$] (3,0) -- (0,0);
\end{circuitikz}
```

Drag a box to select several parts, or **Shift**-click them. Then move, rotate, copy, cut or duplicate the group; pasting accepts TikZ from any source. **Check** marks loose wires and shorts, and shows the DC voltage of each net with every part's current and power once the parts have values. **Export → Copy SPICE netlist** takes the circuit to a simulator.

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

Paste LaTeX as it is, even a whole document. Filled shapes, loops, arcs, macros and text in several lines draw too, and a small slip in the block's name doesn't matter.

```circuitikz
\documentclass{standalone}
\usepackage{circuitikz}
\begin{document}
\begin{circuitikz}
  \draw[thick, fill=blue!15] (0,1.5) -- (0,-1.5) -- (2.2,0) -- cycle;
  \node at (0.8,0) {Mux};
  \foreach \y/\n in {0.8/a, -0.8/b} \draw (0,\y) -- ++(-0.8,0) node[left] {\n};
  \draw (2.2,0) -- ++(0.8,0) node[right] {out};
  \draw (1.1,-0.75) -- (1.1,-1.8) node[below] {sel};
  \node[right, align=left, font=\ttfamily] at (4.2,0) {if (sel==0)\\ \hspace*{2em}out=a\\ else\\ \hspace*{2em}out=b};
\end{circuitikz}
\end{document}
```

```circuitikz
\begin{circuitikz}
\draw (0,0) node[and port, number inputs=3] (g) {};
\foreach \i/\n in {1/A, 2/B, 3/C} \draw (g.in \i) -- ++(-0.6,0) node[left] {$\n$};
\draw (g.out) -- ++(0.6,0) node[right] {$ABC$};
\end{circuitikz}
```

## Geometry & force diagrams

A `geometry` (or `tikz`) block draws triangles, right-angle markers, angle arcs, labeled points, dashed construction lines, vectors, and dimension arrows. Double-click it in Preview (in your copy) to edit visually with the **Geom** palette.

```geometry
\begin{tikzpicture}
  \draw (0,0) -- (5,0);
  \draw (5,0) -- (5,3);
  \draw (0,0) -- (5,3);
  \draw[dashed] (5,0) -- (3.68,2.21);
  \draw (5,0) node[right angle] {};
  \draw (0,0) node[angle arc] {$\theta$};
  \draw (0,0) node[point] {$A$};
  \draw (5,0) node[point] {$B$};
  \draw (5,3) node[point] {$C$};
  \draw[dashed, <->] (0,-0.6) -- node[midway, above] {$a = 5$} (5,-0.6);
\end{tikzpicture}
```

## Network topologies

A `network` block draws client hosts, routers, switches, servers, databases, and clouds connected by directional or bidirectional links. Double-click it in Preview (in your copy) to edit visually with the **Net** palette.

```network
\begin{tikzpicture}
  \draw (0,2) node[client] (c1) {Client};
  \draw (3,2) node[router] (r1) {Gateway};
  \draw (6,2) node[switch] (sw1) {Core SW};
  \draw (9,3) node[server] (s1) {API};
  \draw (9,1) node[database] (db1) {SQLite};
  \draw[->] (0.7,2) -- node[midway, above] {HTTPS} (2.3,2);
  \draw[<->] (3.7,2) -- (5.2,2);
  \draw[->] (6.8,2.2) -- (8.3,3);
  \draw[dashed, <->] (6.8,1.8) -- (8.3,1);
\end{tikzpicture}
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

# Study & Academic OS

## Practise inside a note

A `question` block checks your answer on this device. A wrong answer never shows the right one; **Show answer** does.

```question
What is $2\,k\Omega$ in parallel with $3\,k\Omega$?
answer: 1.2 kohm
tolerance: 1%
hint: Product over sum.
why: $\frac{2 \cdot 3}{2 + 3} = 1.2$
```

```question
Which part stores energy in an electric field?
- [ ] Resistor
- [x] Capacitor
- [ ] Inductor
```

Point at a paragraph or equation and select the **?** beside it to ask the AI tutor about that part.

## Learn and remember

Flow State connects notes directly to a closed-loop **Learning Intelligence** engine (open **More → Active recall**, gated by the `LearningIntelligence` plugin):

- **Active recall & practice exams** · Create SM-2 recall cards from any block or glossary term, or press **Start an exam** to drill your weakest topics.
- **Structured question bank & deterministic grader** · Author **Multiple choice**, **Numeric** (supports fractions like `1/2`, scientific notation, tolerance, unit verification, and sign-flip detection), **Short answer** (keyword coverage), and **Proof / Derivation** prompts linked to concepts and notes.
- **Concept mastery tracking** · Mastery (0–100%) rises strictly from validated attempts (reading alone never inflates it) and naturally decays over time via an FSRS-inspired forgetting curve, surfacing weakest-first ready-to-study recommendations.
- **Mistake journal** · Every missed validation attempt is logged automatically with category (*Conceptual*, *Calculation*, *Memory*, *Misreading*, *Methodology*), repetition counter, root-cause note, review date, one-click retry, and auto-resolution on a clean pass.
- **Knowledge dependency graph** · Build a cycle-safe directed prerequisite DAG (e.g. *Vectors → Linear Transformations → Eigenvalues*), color-coded by mastery status, with recursive prerequisite gap diagnosis before drilling advanced topics.
- **Exam coach** · **Study → Exam coach** protects a revision window before your exam, tracks completion rate & peak hours, flags pace warnings, and streams an optional local-AI routine.

## Academic planning & knowledge debt

Open **Study** (gated by the `AcademicPlanner` plugin) to plan realistic schedules around real-life constraints:

- **Fixed commitments & protected sleep** · Under **Study → Capacity & routine**, set sleep start/end, recurring weekly blocks (*University*, *Work*, *Commute*, *Meals*, *Personal*, *Exercise*), rest days, contingency buffer, max study hours, and overload threshold (default 80%). The solver never silently cuts sleep, and one click syncs computed weekly capacity into **Study Availability**.
- **Workload estimation & adaptive routine** · Add syllabus/exam goals (or pull imported Canvas/Google Calendar deadlines). Flow State estimates remaining hours using live concept mastery and splits effort into **Conceptual learning**, **Problem solving**, **Active recall**, and **Mock exams**, generating a 7-day or 14-day clock-slotted routine with one-click **Apply routine to Study Plan**.
- **Knowledge debt recovery** · Under **Study → Knowledge debt**, inspect unprocessed `Captured`/`Processing` notes, weak/pending concepts, overdue flashcards/questions, open mistakes, and overdue study blocks. Instead of endlessly piling up tasks, the routine automatically reserves your daily debt recovery budget (e.g. `45 min/day`).
- **Bibliography & focus** · Manage BibTeX/RIS citations and Crossref DOI lookups under **Study → Reading & sources**, track focus sessions on **Focus**, transcribe handwritten equations/circuits via **Note → Capture handwriting**, and export notes to Markdown, LaTeX, or PDF.

## Your files and backups

- **Notes folder** · Choose one under **Settings → Updates & data** and every note is a Markdown file too. Edit it with any program, keep it in Git or sync it. Changes flow both ways, and a conflict keeps both versions.
- **History and Trash** · Go back to earlier versions from the icon beside the title. Deleted notes wait in Trash.
- **Export** · **Note → Export** writes Markdown, a LaTeX article or a PDF. Plots become `pgfplots` and circuits stay `circuitikz`.
- **Backups and sync** · Create encrypted backups, or sync through a private GitHub repository.
- **Updates** · **More → Check for updates** looks for a new release.

## Modular built-in plugins

Core Markdown, LaTeX, Explorer, lifecycle stages, FTS5 search, tasks, and encrypted backups stay lean and always on. Open **More → Plugins** to toggle any heavy or specialized subsystem individually or apply one-click presets (**Core notes only**, **Engineering**, **Research & study**, **Full workspace**):

| Built-in plugin | Weight | Capabilities |
| --- | --- | --- |
| Technical Diagrams & CircuiTikZ Studio | Medium | Inline visual CircuiTikZ/TikZ/Geometry/Network canvas, Mermaid, DBML, WaveDrom, Schemdraw, ASCII |
| 3D CAD (OpenSCAD Engine) | Heavy | Parametric 3D meshing, shaded viewport, orthographic sheets, STL/SVG export |
| Interactive Math & 3D Plots | Medium | Sliders, calculus tangents/integrals, polar/parametric curves, vector fields, 3D surfaces |
| Executable Code Cells | Light | Local Python, JS, Bash, Ruby, Lua, Perl, R, Julia code runner |
| Academic & Diagram Linter | Medium | 8-category deterministic linter & Problems panel (`Ctrl/Cmd+Shift+M`) |
| AI Assistant & Handwriting OCR | Heavy | Ollama/OpenAI/Anthropic sidebar, Tier-1 inline completion, offline handwriting OCR |
| Freehand Drawing Canvas | Medium | Infinite whiteboard with ink, text, images, transforms, PNG/SVG export |
| Learning Intelligence | Light | Recall, Question Bank, Grader, Concept Mastery, Mistake Journal, Prerequisite Graph, Exam Coach |
| Academic Planner | Light | Workspaces, Fixed Commitments, Protected Sleep, Workload/Routine Solver, Knowledge Debt, Calendar Sync |

Sandboxed **WebAssembly** text-transform extensions can also be loaded under **More → Plugins** with bounded memory and zero disk/network access.

## Work from the keyboard

| Action | Shortcut |
| --- | --- |
| Find a command | `F1` or `Ctrl+K` |
| Open a note | `Ctrl+P` |
| Switch Edit and Preview | `Ctrl+E` |
| Change the paper | `Ctrl+G` |
| Draw on the page | `Ctrl+Shift+A` |
| Toggle split on wide screens | `Ctrl+Shift+E` |
| Accept / dismiss inline completion | `Tab` / `Esc` |
| Request Tier-1 AI continuation | `Ctrl+Space` |
| Open Problems linter panel | `Ctrl+Shift+M` |
| Double-click diagram in Preview | Inline visual canvas |
| Insert a block | `Ctrl+/` |
| Toggle Explorer | `Ctrl+B` |
| Reading focus | `Ctrl+Shift+F` |
| Capture handwriting | `Ctrl+Shift+H` |
| Move or duplicate a block | `Alt+↑`, `Alt+↓`, `Alt+Shift+↓` |
| Back and forward | `Alt+←`, `Alt+→` |
| Settings | `Ctrl+,` |
| Quit | `Ctrl+Q` |

On a Mac, use Cmd in place of Ctrl. Drag the handle beside a block to move it, or click it for more actions.

> [!NOTE] Optional Vim controls
> Enable Vim in **Settings → Editor**. Try `w` to jump a word, `ciw` to rewrite it, `Esc` to return to Normal and `u` to undo.

Start another page with **Note → New from template**: a clinical concept review, an engineering decision, a physics lab, a proof, a paper review, or a full engineering project.
