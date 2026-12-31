//! Cargo manifest discovery from supplied TOML, without invoking Cargo.
#![forbid(unsafe_code)]

pub const MANIFESTS: &[(&str, &str)] = &[("Cargo.toml", "rust")];
pub const MODULE_MANIFEST: &str = "Cargo.toml";
pub const LOCKFILES: &[(&str, &str)] = &[("Cargo.lock", "cargo")];
pub const FILE_HINTS: &[(&str, &str, &str)] = &[("Cargo.toml", "rust", "high")];
pub const GATES: &[(&str, &str, &str)] = &[
    ("Cargo.toml", "build", "cargo build"),
    ("Cargo.toml", "test", "cargo test"),
];

pub struct CargoManifest(toml::Table);

impl CargoManifest {
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        std::str::from_utf8(bytes).ok()?.parse().ok().map(Self)
    }

    pub fn package_name(&self) -> Option<&str> {
        self.0
            .get("package")?
            .get("name")?
            .as_str()
            .filter(|name| !name.is_empty())
    }

    pub fn workspace_members(&self, limit: usize) -> Option<Vec<String>> {
        members(self.0.get("workspace")?.as_table()?, limit)
    }
}

fn members(workspace: &toml::Table, limit: usize) -> Option<Vec<String>> {
    let Some(value) = workspace.get("members") else {
        return Some(Vec::new());
    };
    value
        .as_array()?
        .iter()
        .take(limit)
        .map(|item| {
            item.as_str()
                .filter(|path| !path.is_empty())
                .map(str::to_owned)
        })
        .collect()
}

pub fn has_cargo_workspace(bytes: &[u8]) -> bool {
    CargoManifest::parse(bytes)
        .is_some_and(|doc| doc.0.get("workspace").is_some_and(toml::Value::is_table))
}

pub fn cargo_workspace_members(bytes: &[u8], limit: usize) -> Vec<String> {
    let Some(doc) = CargoManifest::parse(bytes) else {
        return Vec::new();
    };
    // This helper also accepts a standalone workspace table body.
    if doc.0.contains_key("workspace") {
        doc.workspace_members(limit)
    } else {
        members(&doc.0, limit)
    }
    .unwrap_or_default()
}

pub fn cargo_package_name_bytes(bytes: &[u8]) -> Option<String> {
    CargoManifest::parse(bytes)?
        .package_name()
        .map(str::to_owned)
}
