//! An approval is valid only for categories in the latest in-memory report.
use std::collections::{HashMap, HashSet};
use rf_app::cleanup::{self, Kind};
use rf_win::duplicates::{self, Candidate};
use serde_json::{Value, json};

fn category(key: &Value) -> Result<Kind, String> {
    Kind::ALL.into_iter().find(|k| key == k.name()).ok_or_else(|| "Expected temp, cache or downloads".into())
}

fn selection(value: &Value) -> Result<Vec<Kind>, String> {
    let names = value.as_array().ok_or("Expected a list of categories")?;
    if names.is_empty() { return Err("Choose at least one category".into()); }
    let mut selected = Vec::new();
    for name in names {
        let kind = category(name)?;
        if selected.contains(&kind) { return Err("Each category can be selected only once".into()); }
        selected.push(kind);
    }
    Ok(selected)
}

pub(super) fn preview(key: &Value) -> Result<Value, String> {
    let report = cleanup::scan(category(key)?, &Default::default());
    Ok(json!({"category":key,"files":report.items.len(),"skipped":report.skipped,
        "bytes":report.items.iter().map(|i| i.bytes).sum::<u64>()}))
}

#[derive(Default)]
pub(super) struct Plan {
    id: String,
    entries: HashMap<Kind, Vec<cleanup::Snapshot>>,
}

impl Plan {
    pub(super) fn apply(&mut self, args: &Value) -> Result<Value, String> {
        if self.id.is_empty() || args["report_id"].as_str() != Some(&self.id) ||
            !args.as_object().is_some_and(|o| o.len() == 2) {
            return Err("Expected the current report_id and approved categories".into());
        }
        // Validate the entire selection before consuming even one category.
        let approved = selection(&args["categories"])?;
        if approved.iter().any(|k| !self.entries.contains_key(k)) {
            return Err("Category missing from report or already processed".into());
        }
        let mut results = vec![];
        for kind in approved {
            let files = self.entries.remove(&kind).unwrap();
            let n = files.len();
            let mut deleted = 0usize;
            let mut bytes = 0u64;
            for file in files {
                if let Some(size) = file.delete() { bytes += size; deleted += 1; }
            }
            results.push(json!({"category":kind.name(),"deleted":deleted,"logical_bytes":bytes,"skipped":n-deleted}));
        }
        Ok(json!({"permanent":true,"categories":results}))
    }
}

pub(super) fn report(args: &Value, current: &mut Plan) -> Result<Value, String> {
    let selected = if args.is_null() {
        Kind::ALL.to_vec()
    } else {
        let obj = args.as_object().ok_or("Expected an object")?;
        if obj.keys().any(|k| k != "categories") { return Err("Only categories is supported".into()); }
        match obj.get("categories") {
            Some(value) => selection(value)?,
            None => Kind::ALL.to_vec(),
        }
    };

    let mut plan = Plan::default();
    plan.id = format!("{}-{}", std::process::id(), std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos());
    let cancel = Default::default();
    let mut seen = HashSet::new();
    let mut by_size: HashMap<u64, Vec<Candidate>> = HashMap::new();
    let mut categories = vec![];
    let mut total = 0u64;
    let mut skipped = 0usize;
    for kind in Kind::ALL {
        if !selected.contains(&kind) { continue; }
        let scope = match kind {
            Kind::Temp => "LocalAppData/Temp",
            Kind::Cache => "Chrome, Edge and Brave browser caches",
            Kind::Downloads => "Downloads, top-level files only",
        };
        let report = cleanup::scan(kind, &cancel);
        let mut bytes = 0u64;
        let mut large_bytes = 0u64;
        let mut large_files = 0usize;
        let mut unavailable = 0usize;
        let snapshots = plan.entries.entry(kind).or_default();
        for item in report.items {
            let Some(snapshot) = cleanup::Snapshot::capture(&item) else { unavailable += 1; continue };
            if !seen.insert(item.path.clone()) { continue; }
            snapshots.push(snapshot);
            bytes += item.bytes;
            if item.bytes >= 100 * 1024 * 1024 {
                large_bytes += item.bytes;
                large_files += 1;
            }
            by_size.entry(item.bytes).or_default().push(Candidate { path: item.path, size: item.bytes });
        }
        total += bytes;
        skipped += report.skipped + unavailable;
        categories.push(json!({"category":kind.name(),"scope":scope,"minimum_age_days":kind.minimum_age_days(),
            "files":snapshots.len(),"bytes":bytes,"skipped":report.skipped + unavailable,
            "review":if kind == Kind::Downloads { "personal files; review individually" } else { "review before deletion" },
            "at_least_100_mib":{"files":large_files,"bytes":large_bytes}}));
    }
    // The duplicate and large-file views are subsets, not additional storage.
    let groups = by_size.into_values().filter(|g| g.len() > 1).collect();
    let dupes = duplicates::find(groups, 2, &cancel, &Default::default());
    *current = plan;
    Ok(json!({
        "report_id":current.id,
        "categories":categories,
        "total":{"files":seen.len(),"bytes":total,"skipped":skipped},
        "duplicates":{"groups":dupes.groups.len(),"extra_copy_bytes":dupes.groups.iter().map(|g| g.wasted()).sum::<u64>(),
            "skipped":dupes.skipped,"scope":"selected candidates only; keep one copy per group"},
        "accounting":"Logical file sizes, not guaranteed free space. Large files and duplicates are included, not additive.",
        "next_step":"Show the report and ask which categories to permanently delete. Only call cleanup_apply after explicit approval."
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_approval_consumes_nothing_and_success_cannot_be_replayed() {
        let mut plan = Plan {
            id: "test".into(),
            entries: HashMap::from([(Kind::Cache, vec![]), (Kind::Temp, vec![])]),
        };
        for bad in [json!([]), json!(["temp", "temp"]), json!(["temp", "downloads"]), json!(["temp", "other"])] {
            assert!(plan.apply(&json!({"report_id":"test", "categories":bad})).is_err());
            assert_eq!(plan.entries.len(), 2);
        }
        let request = json!({"report_id":"test", "categories":["temp"]});
        assert!(plan.apply(&request).is_ok());
        assert!(plan.apply(&request).is_err());
        assert!(plan.entries.contains_key(&Kind::Cache));
    }
}
