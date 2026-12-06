//! ASCII diagrams are lossless source text, never inferred shapes.
use anyhow::{Result, ensure};
pub const TEMPLATES: &[(&str, &str)] = &[
    (
        "Architecture",
        "+------------+     +-------------+     +---------+\n| Desktop UI | --> | Application | --> | Storage |\n+------------+     +-------------+     +---------+\n                         ^\n                         |\n                   +-----+-----+\n                   | AI/Plugin |\n                   +-----------+\n",
    ),
    (
        "Sequence",
        "User           App            Store\n |              |                |\n |---- save --->|                |\n |              |---- write ---->|\n |              |<----- ok ------|\n |<---- saved --|                |\n",
    ),
    (
        "Tree",
        "Workspace\n├── Notes\n│   ├── Research\n│   └── Daily\n└── Projects\n    └── FocusFlow\n",
    ),
    (
        "Memory layout",
        "+--------+--------+--------------------+\n| Header | Length | Payload            |\n+--------+--------+--------------------+\n0        8        16                   N\n",
    ),
];
pub fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}
pub fn svg(source: &str) -> Result<String> {
    ensure!(source.len() <= super::MAX_TEXT, "Diagram too large");
    let lines: Vec<_> = source.split('\n').collect();
    ensure!(lines.len() <= 10_000, "Diagram has too many lines");
    let columns = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let width = columns * 10 + 32;
    let height = lines.len() * 20 + 32;
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\"><rect width=\"100%\" height=\"100%\" fill=\"#101722\"/><g fill=\"#e0e8f2\" font-family=\"monospace\" font-size=\"16\" xml:space=\"preserve\">"
    );
    for (i, line) in lines.iter().enumerate() {
        out.push_str(&format!(
            "<text x=\"16\" y=\"{}\">{}</text>",
            32 + i * 20,
            escape_xml(line)
        ));
    }
    out.push_str("</g></svg>");
    Ok(out)
}
#[cfg(test)]
mod tests {
    #[test]
    fn svg_preserves_spaces_and_escapes_markup() {
        let value = super::svg("  A --> <B>\n│  x\n").unwrap();
        assert!(value.contains("  A --&gt; &lt;B&gt;"));
        assert!(value.contains("xml:space=\"preserve\""));
        assert!(value.contains("│  x"));
    }
}
