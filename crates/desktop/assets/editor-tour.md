**How fast does a capacitor charge?** Predict the voltage after one second, then check it against the [[#Voltage over time|interactive plot]].

> [!TIP] Try it in your copy
> Change the first curve from `5` to `3`. Watch the blue line move and compare it with the original supply voltage.

## Plan the experiment

- [x] Choose a **5 V** supply and an *uncharged* capacitor.
- [x] Set the time constant to ~~two seconds~~ one second.
- [ ] Predict the voltage at one second.
  - Sketch the curve before looking at the answer.
  - Explain why the curve flattens out.

## Voltage over time

Hover over the graph to read both curves. The horizontal axis shows seconds and the vertical axis shows volts.

```plot
y = 5 * (1 - exp(-x))
y = 5
x from 0 to 5
```

### Check your prediction

| Time (s) | Voltage (V) | Charge |
| --- | --- | --- |
| 0 | 0.00 | 0% |
| 1 | 3.16 | 63% |
| 2 | 4.32 | 86% |
| 5 | 4.97 | 99% |

> After one time constant the voltage has risen about **63%** of the way to its final value.

## Equations and working

The time constant is $\tau = RC$. With a 1 kΩ resistor and a 1 mF capacitor, $\tau$ is one second. Use the **∑** menu to insert fractions, matrices, integrals and more.

$$
V_C(t) = 5\left(1-e^{-t/\tau}\right)
$$

### Try the step checker

Solve for the time in seconds when two identical intervals plus three seconds total seven seconds. In your copy, change the final answer to 3 and look for the hint.

$$2x + 3 = 7$$

$$2x = 4$$

$$x = 2$$

## Draw the circuit

A CircuitikZ block renders the schematic. Change a label or use **∑** to choose another circuit.

```circuitikz
\begin{circuitikz}
\draw (0,0) to[battery1, l=$5V$] (0,2)
  to[R=$R$, i=$i$] (3,2)
  to[C=$C$, v^=$V_C$] (3,0) -- (0,0);
\end{circuitikz}
```

## Reproduce the results

Review the code, then choose **Run** to calculate the table locally. Python, JavaScript, Bash, Ruby, Lua, Perl, R and Julia cells use the corresponding installed interpreter.

```python
from math import exp

for t in [0, 1, 2, 5]:
    volts = 5 * (1 - exp(-t))
    print(t, round(volts, 2))
```

### Map a workflow

```mermaid
flowchart LR
  A[Predict] --> B[Measure]
  B --> C[Compare]
```

### Design a research log

A DBML diagram connects each measurement to one trial.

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

### Keep a plain text sketch

```text
input ----[ R ]----+---- output
                   |
                  --- C
                  ---
                   |
                  GND
```

---

# From lab notes to revision

## Connect your notes

1. Type `[[Lab notebook]]` to link a note. Use `[[Physics/Lab notebook#Results|my data]]` for a named section in a folder.
2. Return to [[#Plan the experiment|the checklist]] or open **Outline** in Preview. Click a heading to fold it.
3. Add a source like the [Python math reference](https://docs.python.org/3/library/math.html). Choose **Insert → Image** for a figure. Replace both parts of `![Voltage trace](https://example.com/trace.png)` with your caption and image URL.
4. Use **Note** to pin the page, add tags, move it to a folder or see its revision history. Open **References** below a saved note to see links back to it.

## Make a study session

- **Organize** · Use **Note → Focus timer** while working. Right-click a note in Explorer and choose **Open beside** to compare it with your draft.
- **Recall** · Select the prediction in Edit. Use **Note → Create recall card** on a saved note. Ask what fraction of the final voltage is reached in one time constant.
- **Handwriting** · Choose **Note → Capture handwriting** to transcribe a page with a configured vision model. Check the symbols before inserting the text.
- **Review** · Choose **Note → Paper** for a grid. Switch to Preview and use **Annotate preview** to mark up a saved page.
- **Ask AI** · Select a passage and choose **Ask AI about selection**. Try “Quiz me on this paragraph, one question at a time.”
- **Share** · Copy Markdown or choose **Note → Export** for LaTeX or PDF.

## Work from the keyboard

| Action | Shortcut |
| --- | --- |
| Find a command | `F1` |
| Search blocks on an empty line | `/` |
| Switch Edit and Preview | `Ctrl+E` |
| Toggle split on wide screens | `Ctrl+Shift+E` |
| Toggle Explorer | `Ctrl+B` |
| Reading focus | `Ctrl+Shift+F` |
| Move a block | `Alt+↑` or `Alt+↓` |
| Duplicate a block | `Alt+Shift+↓` |

On Mac, use Cmd in place of Ctrl. Drag the handle beside a block to move it, or click it for more actions.

> [!NOTE] Optional Vim controls
> Enable Vim in **Settings → Editor**. Try `w` to jump a word, `ciw` to rewrite it, `Esc` to return to Normal and `u` to undo. You can change the bindings there.

Start another page with **Note → New from template**. Try a clinical concept review, engineering decision, physics lab, mathematical proof or research paper review.
