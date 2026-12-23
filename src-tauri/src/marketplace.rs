use serde_json::{json, Value};

pub fn catalog() -> Value {
    json!([
        {
            "id": "lavender-dusk",
            "name": "Lavender Dusk",
            "kind": "theme",
            "description": "A calm violet accent for late-night listening.",
            "author": "TuneRust",
            "themeMode": "dark",
            "seedColor": "#cbb9f5"
        },
        {
            "id": "ocean-glass",
            "name": "Ocean Glass",
            "kind": "theme",
            "description": "Cool blue accents with a deep, quiet surface.",
            "author": "TuneRust",
            "themeMode": "dark",
            "seedColor": "#8fc9f5"
        },
        {
            "id": "rose-paper",
            "name": "Rose Paper",
            "kind": "theme",
            "description": "Soft rose accents with a light interface.",
            "author": "TuneRust",
            "themeMode": "light",
            "seedColor": "#9d5767"
        },
        {
            "id": "compact-sidebar",
            "name": "Compact Sidebar",
            "kind": "extension",
            "description": "Collapse navigation labels to make more room for content.",
            "author": "TuneRust"
        },
        {
            "id": "focus-mode",
            "name": "Focus Mode",
            "kind": "extension",
            "description": "Hide navigation for an uncluttered listening view.",
            "author": "TuneRust"
        }
    ])
}

pub fn supports(id: &str, kind: &str) -> bool {
    catalog().as_array().is_some_and(|items| {
        items
            .iter()
            .any(|item| item["id"].as_str() == Some(id) && item["kind"].as_str() == Some(kind))
    })
}

#[cfg(test)]
mod tests {
    use super::{catalog, supports};

    #[test]
    fn catalog_contains_native_themes_and_extensions() {
        let items = catalog();
        assert!(items.as_array().unwrap().len() >= 4);
        assert!(supports("lavender-dusk", "theme"));
        assert!(supports("compact-sidebar", "extension"));
    }

    #[test]
    fn marketplace_rejects_unknown_or_mismatched_packages() {
        assert!(!supports("not-installed", "extension"));
        assert!(!supports("lavender-dusk", "extension"));
    }
}
