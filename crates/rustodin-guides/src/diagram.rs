//! The part of Mermaid flowcharts the guides use.
//!
//! GitHub draws them with Mermaid and the program draws them itself, so there
//! is a single source and no picture to keep translated.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Diagram {
    pub nodes: Vec<String>,
    pub edges: Vec<Edge>,
    /// Left to right instead of top to bottom.
    pub horizontal: bool,
}

impl Diagram {
    /// Accepts `flowchart LR` or `flowchart TD` followed by lines such as
    /// `a["Text"] --> b["Text"]` or `a -->|yes| b`.
    pub(crate) fn parse(lines: &[String]) -> Option<Self> {
        let mut lines = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty());
        let direction = lines.next()?.strip_prefix("flowchart ")?;
        let mut diagram = Self {
            horizontal: direction == "LR",
            ..Self::default()
        };
        let mut ids: Vec<String> = Vec::new();
        for line in lines {
            let mut previous: Option<usize> = None;
            for part in line.split("-->") {
                let part = part.trim();
                let (label, node) = match part.strip_prefix('|').and_then(|p| p.split_once('|')) {
                    Some((label, node)) => (Some(label.trim().to_owned()), node.trim()),
                    None => (None, part),
                };
                let (id, text) = match node.split_once("[\"") {
                    Some((id, text)) => (id.trim(), Some(text.strip_suffix("\"]")?)),
                    None => (node, None),
                };
                let index = match ids.iter().position(|i| i == id) {
                    Some(index) => index,
                    None => {
                        ids.push(id.to_owned());
                        diagram.nodes.push(text?.to_owned());
                        ids.len() - 1
                    }
                };
                if let Some(from) = previous {
                    diagram.edges.push(Edge {
                        from,
                        to: index,
                        label,
                    });
                }
                previous = Some(index);
            }
        }
        (!diagram.nodes.is_empty()).then_some(diagram)
    }

    /// The row (or column) of each node: one after the furthest predecessor.
    #[must_use]
    pub fn ranks(&self) -> Vec<usize> {
        let mut ranks = vec![0usize; self.nodes.len()];
        // Enough rounds for any graph without cycles; a cycle simply stops here.
        for _ in 0..self.nodes.len() {
            for edge in &self.edges {
                if edge.from < edge.to {
                    ranks[edge.to] = ranks[edge.to].max(ranks[edge.from] + 1);
                }
            }
        }
        ranks
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn nodes_edges_and_labels() {
        let diagram = Diagram::parse(&lines(
            "flowchart TD\n a[\"Start\"] --> b[\"Check\"]\n b -->|yes| c[\"Go\"]\n b -->|no| d[\"Stop\"]",
        ))
        .unwrap_or_default();
        assert_eq!(diagram.nodes, ["Start", "Check", "Go", "Stop"]);
        assert_eq!(diagram.edges[1].label.as_deref(), Some("yes"));
        assert_eq!(diagram.ranks(), [0, 1, 2, 2]);
        assert!(!diagram.horizontal);
    }

    #[test]
    fn anything_else_is_refused() {
        assert_eq!(Diagram::parse(&lines("sequenceDiagram\n a->>b: x")), None);
        assert_eq!(
            Diagram::parse(&lines("flowchart LR\n a --> b")),
            None,
            "nodes need text"
        );
    }
}
