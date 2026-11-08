//! Verify that PDF reading and writing use one shared crate and the patched backends, all from
//! the vendored snapshots under `vendor/` (see `vendor/README.md`).

use std::path::Path;
use std::process::Command;

use serde_json::Value;

/// Each package must resolve exactly once, at this version, from `vendor/<name>/Cargo.toml`.
const PACKAGES: &[(&str, &str)] =
    &[("craft-pdf", "0.1.0"), ("krilla", "0.8.2"), ("hayro-syntax", "0.7.2"), ("hayro-interpret", "0.7.0"), ("hayro-jbig2", "0.3.0")];

pub fn run(root: &Path) -> Result<(), String> {
    let output = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(root)
        .args(["metadata", "--locked", "--format-version", "1"])
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo metadata: {}", String::from_utf8_lossy(&output.stderr)));
    }
    let metadata: Value = serde_json::from_slice(&output.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
    validate(&metadata)?;
    println!("PDF: shared crate and patched backends resolve once each, from vendor/");
    Ok(())
}

fn validate(metadata: &Value) -> Result<(), String> {
    let packages = metadata.get("packages").and_then(Value::as_array).ok_or("cargo metadata has no packages")?;
    for &(name, version) in PACKAGES {
        let mut found = packages.iter().filter(|p| p.get("name").and_then(Value::as_str) == Some(name));
        let package = found.next().ok_or_else(|| format!("{name}: missing resolved package"))?;
        if found.next().is_some() {
            return Err(format!("{name}: expected one resolved package"));
        }
        let manifest = package.get("manifest_path").and_then(Value::as_str).unwrap_or_default().replace('\\', "/");
        let vendored = manifest.ends_with(&format!("/vendor/{name}/Cargo.toml"));
        // A path dependency has no `source`; a registry or git copy would have one.
        let local = package.get("source").is_none_or(Value::is_null);
        if package.get("version").and_then(Value::as_str) != Some(version) || !local || !vendored {
            return Err(format!("{name}: expected {version} from vendor/{name}; got {package}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn metadata() -> Value {
        let packages: Vec<_> = PACKAGES
            .iter()
            .map(|(name, version)| {
                json!({
                    "name":name, "version":version, "source":null,
                    "manifest_path":format!("D:\\work\\bezio\\vendor\\{name}\\Cargo.toml")
                })
            })
            .collect();
        json!({"packages": packages})
    }

    #[test]
    fn accepts_vendored_pdf_packages_without_changing_printer_transport() {
        let mut m = metadata();
        m["packages"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name":"craft-print", "version":"0.1.0", "source":null, "manifest_path":"/work/bezio/vendor/craft-print/Cargo.toml"}));
        assert!(validate(&m).is_ok());
    }

    #[test]
    fn rejects_missing_or_duplicate_pdf_packages() {
        for index in 0..PACKAGES.len() {
            let mut m = metadata();
            m["packages"].as_array_mut().unwrap().remove(index);
            assert!(validate(&m).is_err());
            let mut m = metadata();
            let duplicate = m["packages"][index].clone();
            m["packages"].as_array_mut().unwrap().push(duplicate);
            assert!(validate(&m).is_err());
        }
    }

    #[test]
    fn rejects_registry_git_unvendored_and_version_drift() {
        for index in 0..PACKAGES.len() {
            for (field, value) in [
                ("source", json!("registry+https://github.com/rust-lang/crates.io-index")),
                ("source", json!("git+https://example.com/libs?rev=abc#abc")),
                ("manifest_path", json!("/home/u/.cargo/registry/src/x/Cargo.toml")),
                ("manifest_path", Value::Null),
                ("version", json!("0.99.0")),
            ] {
                let mut m = metadata();
                m["packages"][index][field] = value;
                assert!(validate(&m).is_err());
            }
        }
    }
}
