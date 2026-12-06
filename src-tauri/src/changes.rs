#[cfg(feature = "desktop")]
use crate::{
    core::{Metric, MetricStatus, Snapshot},
    inventory::{self, InventoryEntry},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(any(feature = "desktop", test))]
const MAX_ROWS: usize = 4096;
const MAX_DIFF_ROWS: usize = 1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Applications,
    Services,
    OperatingSystem,
    Hardware,
    GraphicsDrivers,
    NetworkInterfaces,
}

#[derive(Deserialize, Serialize, Default)]
pub struct ChangeSnapshot(BTreeMap<Category, Sample>);

#[derive(Deserialize, Serialize)]
struct Sample {
    rows: BTreeMap<String, Item>,
    complete: bool,
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
pub struct Item {
    name: String,
    detail: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum ChangeKind {
    Added,
    Removed,
    Changed,
}

#[derive(Serialize)]
pub struct Change {
    category: Category,
    kind: ChangeKind,
    before: Option<Item>,
    after: Option<Item>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    changes: Vec<Change>,
    incomplete_categories: Vec<Category>,
    truncated: bool,
}

impl ChangeSnapshot {
    #[cfg(feature = "desktop")]
    pub fn capture(snapshot: Option<&Snapshot>) -> Self {
        let mut categories = BTreeMap::from([
            (
                Category::Applications,
                inventory_rows(inventory::applications()),
            ),
            (Category::Services, inventory_rows(inventory::services())),
        ]);
        if let Some(snapshot) = snapshot {
            if let Some(hardware) = snapshot.hardware.value.as_ref() {
                categories.insert(
                    Category::OperatingSystem,
                    observed([record(
                        "os",
                        "Operating system",
                        hardware.os_version.clone(),
                    )]),
                );
                categories.insert(
                    Category::Hardware,
                    observed([
                        record("cpu", "Processor", hardware.cpu_brand.clone()),
                        record(
                            "architecture",
                            "Architecture",
                            Some(hardware.architecture.clone()),
                        ),
                        record(
                            "cores",
                            "Logical cores",
                            hardware.logical_processors.map(|count| count.to_string()),
                        ),
                    ]),
                );
            }
            if let Some(gpus) = snapshot.gpu.value.as_ref() {
                categories.insert(
                    Category::GraphicsDrivers,
                    observed(
                        gpus.iter()
                            .map(|gpu| record(&gpu.id, &gpu.name, gpu.driver_version.clone())),
                    ),
                );
            }
            if let Some(interfaces) = snapshot.network_details.as_ref() {
                categories.insert(
                    Category::NetworkInterfaces,
                    observed(interfaces.iter().map(|adapter| {
                        record(
                            &adapter.name,
                            &adapter.name,
                            adapter.connection_type.clone(),
                        )
                    })),
                );
            }
        }
        Self(categories)
    }

    pub fn compare(mut self, mut latest: Self) -> Comparison {
        let categories: BTreeSet<_> = self.0.keys().chain(latest.0.keys()).copied().collect();
        let mut result = Comparison {
            changes: Vec::new(),
            incomplete_categories: Vec::new(),
            truncated: false,
        };
        for category in categories {
            let (Some(mut before), Some(mut after)) =
                (self.0.remove(&category), latest.0.remove(&category))
            else {
                result.incomplete_categories.push(category);
                continue;
            };
            if !before.complete || !after.complete {
                result.incomplete_categories.push(category);
                continue;
            }
            let keys: BTreeSet<_> = before
                .rows
                .keys()
                .chain(after.rows.keys())
                .cloned()
                .collect();
            for key in keys {
                let before = before.rows.remove(&key);
                let after = after.rows.remove(&key);
                if before == after {
                    continue;
                }
                let kind = match (&before, &after) {
                    (Some(_), Some(_)) => ChangeKind::Changed,
                    (Some(_), None) => ChangeKind::Removed,
                    _ => ChangeKind::Added,
                };
                if result.changes.len() >= MAX_DIFF_ROWS {
                    result.truncated = true;
                    return result;
                }
                result.changes.push(Change {
                    category,
                    kind,
                    before,
                    after,
                });
            }
        }
        result
    }
}

#[cfg(feature = "desktop")]
fn inventory_rows(metric: Metric<Vec<InventoryEntry>>) -> Sample {
    if metric.status != MetricStatus::Ok {
        return Sample {
            rows: BTreeMap::new(),
            complete: false,
        };
    }
    let mut result = observed(metric.value.unwrap_or_default().into_iter().map(|entry| {
        let detail = match (entry.detail, entry.state) {
            (Some(detail), Some(state)) => Some(format!("{detail} · {state}")),
            (detail, state) => detail.or(state),
        };
        record(&entry.id, &entry.name, detail)
    }));
    // The OS inventories themselves use the same ceiling.
    result.complete &= result.rows.len() < MAX_ROWS;
    result
}

#[cfg(any(feature = "desktop", test))]
fn observed(rows: impl IntoIterator<Item = (String, Item)>) -> Sample {
    let mut from = rows.into_iter();
    let rows = from.by_ref().take(MAX_ROWS).collect();
    Sample {
        rows,
        complete: from.next().is_none(),
    }
}

#[cfg(any(feature = "desktop", test))]
fn record(key: &str, name: &str, detail: Option<String>) -> (String, Item) {
    let bounded = |value: &str| value.chars().take(180).collect();
    #[cfg(feature = "desktop")]
    let key = {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(key.as_bytes()))
    };
    (
        key.to_owned(),
        Item {
            name: bounded(name),
            detail: detail.as_deref().map(bounded),
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_observed_categories_and_ignores_missing_sources() {
        let previous = ChangeSnapshot(BTreeMap::from([
            (
                Category::Applications,
                observed([record("app", "Example", Some("1".into()))]),
            ),
            (
                Category::NetworkInterfaces,
                observed([record("adapter", "Ethernet", None)]),
            ),
        ]));
        let current = ChangeSnapshot(BTreeMap::from([(
            Category::Applications,
            observed([record("app", "Example", Some("2".into()))]),
        )]));
        let result = previous.compare(current);
        assert_eq!(result.changes.len(), 1);
        assert!(matches!(result.changes[0].kind, ChangeKind::Changed));
        assert_eq!(result.incomplete_categories, [Category::NetworkInterfaces]);
    }
}
