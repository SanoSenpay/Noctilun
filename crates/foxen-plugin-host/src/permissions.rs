use crate::manifest::{PermissionDescriptor, PluginManifest};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PermissionDiff {
    pub added_required: Vec<PermissionDescriptor>,
    pub added_optional: Vec<PermissionDescriptor>,
    pub requires_reapproval: bool,
}

#[derive(Debug, Clone)]
pub struct PermissionGuard {
    manifest: PluginManifest,
    granted: HashSet<String>,
}

impl PermissionGuard {
    /// Create a guard from a manifest and an explicit set of user-granted permissions.
    /// If `granted` is None (e.g. bundled/legacy plugins), all `required` and `network` permissions
    /// declared in the manifest are treated as granted.
    pub fn new(manifest: PluginManifest, granted: Option<HashSet<String>>) -> Self {
        let granted_set = match granted {
            Some(set) => set,
            None => {
                let mut set: HashSet<String> = manifest.permissions.required.iter().cloned().collect();
                for net in &manifest.permissions.network {
                    set.insert(format!("network:{}", net.trim()));
                }
                set
            }
        };
        Self {
            manifest,
            granted: granted_set,
        }
    }

    pub fn has_permission(&self, perm: &str) -> bool {
        let declared = self.manifest.permissions.required.iter().any(|p| p == perm)
            || self.manifest.permissions.optional.iter().any(|p| p == perm);
        if !declared {
            return false;
        }
        self.granted.contains(perm)
    }

    pub fn require(&self, perm: &str) -> anyhow::Result<()> {
        if self.has_permission(perm) {
            Ok(())
        } else {
            anyhow::bail!("PermissionDenied: {}", perm)
        }
    }

    pub fn check_network(&self, url: &str) -> anyhow::Result<()> {
        let parsed = reqwest::Url::parse(url)
            .map_err(|e| anyhow::anyhow!("Invalid URL '{}': {}", url, e))?;

        if parsed.scheme() != "https" {
            anyhow::bail!("NetworkDenied: only https:// URLs are allowed");
        }

        let host = parsed
            .host_str()
            .ok_or_else(|| anyhow::anyhow!("NetworkDenied: URL has no host"))?
            .to_ascii_lowercase();

        if host == "funpay.com" || host.ends_with(".funpay.com") {
            anyhow::bail!("NetworkDenied: direct requests to funpay.com are strictly forbidden");
        }

        for pattern in &self.manifest.permissions.network {
            let perm_key = format!("network:{}", pattern.trim());
            if self.granted.contains(&perm_key) && matches_network_pattern(pattern, &parsed) {
                return Ok(());
            }
        }

        anyhow::bail!(
            "PermissionDenied: network access to '{}' is not declared or not granted",
            host
        )
    }

    pub fn granted_list(&self) -> Vec<String> {
        let mut out: Vec<String> = self.granted.iter().cloned().collect();
        out.sort();
        out
    }

    /// Compute newly added permissions when upgrading from `old_manifest` to `new_manifest`.
    pub fn diff_upgrade(old_manifest: &PluginManifest, new_manifest: &PluginManifest) -> PermissionDiff {
        let old_required: HashSet<&str> = old_manifest
            .permissions
            .required
            .iter()
            .map(|s| s.as_str())
            .collect();
        let old_network: HashSet<&str> = old_manifest
            .permissions
            .network
            .iter()
            .map(|s| s.trim())
            .collect();
        let old_optional: HashSet<&str> = old_manifest
            .permissions
            .optional
            .iter()
            .map(|s| s.as_str())
            .collect();

        let mut added_required = Vec::new();
        let mut added_optional = Vec::new();

        for desc in new_manifest.describe_permissions() {
            if desc.optional {
                if !old_optional.contains(desc.code.as_str()) && !old_required.contains(desc.code.as_str()) {
                    added_optional.push(desc);
                }
            } else if let Some(net) = desc.code.strip_prefix("network:") {
                if !old_network.contains(net) {
                    added_required.push(desc);
                }
            } else if !old_required.contains(desc.code.as_str()) {
                added_required.push(desc);
            }
        }

        let requires_reapproval = !added_required.is_empty();
        PermissionDiff {
            added_required,
            added_optional,
            requires_reapproval,
        }
    }
}

/// Match a concrete parsed URL against an AMO-style HTTPS pattern like:
/// - `https://api.anilibria.tv/*`
/// - `https://*.anilibria.tv/v3/*`
pub fn matches_network_pattern(pattern: &str, url: &reqwest::Url) -> bool {
    let pattern = pattern.trim();
    if !pattern.starts_with("https://") || url.scheme() != "https" {
        return false;
    }

    let rest = &pattern["https://".len()..];
    let (pat_host_port, pat_path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/*"),
    };

    let (pat_host, pat_port) = match pat_host_port.split_once(':') {
        Some((h, p)) => (h.to_ascii_lowercase(), p.parse::<u16>().ok()),
        None => (pat_host_port.to_ascii_lowercase(), None),
    };

    if let Some(expected_port) = pat_port {
        if url.port_or_known_default() != Some(expected_port) {
            return false;
        }
    }

    let Some(actual_host) = url.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };

    let host_ok = if let Some(suffix) = pat_host.strip_prefix("*.") {
        // Matches `sub.domain.tld` or `domain.tld`
        actual_host == suffix || actual_host.ends_with(&format!(".{}", suffix))
    } else {
        actual_host == pat_host
    };

    if !host_ok {
        return false;
    }

    let actual_path = url.path();
    if pat_path == "/*" || pat_path == "*" {
        return true;
    }
    if let Some(prefix) = pat_path.strip_suffix('*') {
        actual_path.starts_with(prefix)
    } else {
        actual_path == pat_path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::PluginPermissions;

    fn sample_manifest(req: Vec<&str>, net: Vec<&str>) -> PluginManifest {
        PluginManifest {
            manifest_version: 2,
            id: "com.test.perm".to_string(),
            name: "Perm Test".to_string(),
            version: "1.0.0".to_string(),
            description: "Test".to_string(),
            author: "Tester".to_string(),
            license: "MIT".to_string(),
            homepage_url: None,
            icon: None,
            api_version: "2.0".to_string(),
            min_app_version: "0.1.0".to_string(),
            entry: "main.js".to_string(),
            slots: vec![],
            ui: Default::default(),
            permissions: PluginPermissions {
                required: req.into_iter().map(String::from).collect(),
                optional: vec!["notifications".to_string()],
                network: net.into_iter().map(String::from).collect(),
            },
            permission_reasons: Default::default(),
        }
    }

    #[test]
    fn test_permission_guard_network_matching_and_funpay_block() {
        let m = sample_manifest(vec!["storage"], vec!["https://*.anilibria.tv/v3/*"]);
        let guard = PermissionGuard::new(m, None);

        assert!(guard.require("storage").is_ok());
        assert!(guard.require("notifications").is_err()); // optional not granted
        assert!(guard.require("chat.send").is_err());

        assert!(guard
            .check_network("https://api.anilibria.tv/v3/title/updates")
            .is_ok());
        assert!(guard
            .check_network("https://anilibria.tv/v3/genres")
            .is_ok());
        assert!(guard
            .check_network("https://api.anilibria.tv/v2/other")
            .is_err());
        assert!(guard.check_network("https://evil.com/steal").is_err());
        assert!(guard.check_network("https://funpay.com/chat/").is_err());
        assert!(guard.check_network("http://api.anilibria.tv/v3/test").is_err());
    }

    #[test]
    fn test_permission_upgrade_diff() {
        let old = sample_manifest(vec!["chat.read", "storage"], vec!["https://api.anilibria.tv/*"]);
        let new = sample_manifest(
            vec!["chat.read", "chat.send", "storage"],
            vec!["https://api.anilibria.tv/*", "https://shikimori.one/api/*"],
        );

        let diff = PermissionGuard::diff_upgrade(&old, &new);
        assert!(diff.requires_reapproval);
        assert_eq!(diff.added_required.len(), 2);
        assert!(diff.added_required.iter().any(|d| d.code == "chat.send"));
        assert!(diff
            .added_required
            .iter()
            .any(|d| d.code == "network:https://shikimori.one/api/*"));
    }
}
