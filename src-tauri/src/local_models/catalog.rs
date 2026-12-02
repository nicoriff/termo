//! The models Termo recommends, shipped with it (catalog.json) and updated
//! with each release. All of them can use tools, which agents need. The
//! panel works out which ones this computer can run (src/lib/local-models/fit.ts).

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Description {
    pub es: String,
    pub en: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    /// What `ollama pull` takes.
    pub tag: String,
    /// The download, in GB.
    pub size_gb: f64,
    /// Memory it needs to run with an agent's context, in GB.
    pub min_memory_gb: f64,
    /// "small", "medium" or "large".
    pub tier: String,
    pub description: Description,
}

pub fn entries() -> Vec<CatalogEntry> {
    serde_json::from_str(include_str!("catalog.json")).expect("catalog.json is valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_is_complete() {
        let entries = entries();
        assert!(entries.len() >= 4);
        let mut tags: Vec<&str> = entries.iter().map(|entry| entry.tag.as_str()).collect();
        tags.sort();
        tags.dedup();
        assert_eq!(tags.len(), entries.len(), "tags are unique");
        for entry in &entries {
            assert!(super::super::ollama::is_valid_name(&entry.tag), "{}", entry.tag);
            assert!(entry.size_gb > 0.0 && entry.min_memory_gb >= entry.size_gb, "{}", entry.tag);
            assert!(["small", "medium", "large"].contains(&entry.tier.as_str()), "{}", entry.tag);
            assert!(!entry.description.es.is_empty() && !entry.description.en.is_empty(), "{}", entry.tag);
        }
    }
}
