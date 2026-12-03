use anyhow::{anyhow, Result};
use std::collections::{HashMap, HashSet};

const MAX_SVG_BYTES: usize = 64 * 1024;
const MAX_THEME_VALUE_LEN: usize = 128;

/// Allowed Noctilun CSS custom properties that a plugin with `ui.theme` may override.
const ALLOWED_THEME_TOKENS: &[&str] = &[
    "--color-accent",
    "--color-accent-hover",
    "--color-accent-text",
    "--color-accent-border",
    "--color-accent-subtle",
    "--color-accent-surface",
    "--bg-window",
    "--bg-sidebar",
    "--bg-sidebar-solid",
    "--bg-card",
    "--bg-surface",
    "--bg-elevated",
    "--bg-input",
    "--text-primary",
    "--text-secondary",
    "--text-muted",
    "--text-tertiary",
    "--border-divider",
    "--border-hover",
    "--border-subtle",
    "--color-success",
    "--color-warning",
    "--color-danger",
    "--font-family",
    "--font-mono",
];

/// Sanitize a plugin-provided SVG icon for safe inline rendering in the Noctilun Sidebar.
/// Strips scriptable elements (`<script>`, `<foreignObject>`, `<iframe>`, etc.), inline `on*`
/// event handlers, `javascript:` / `data:` URLs, and external resource references.
pub fn sanitize_svg(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("SVG icon cannot be empty"));
    }
    if trimmed.len() > MAX_SVG_BYTES {
        return Err(anyhow!("SVG icon exceeds 64 KB size limit"));
    }

    let lower = trimmed.to_ascii_lowercase();
    if !lower.contains("<svg") || !lower.contains("</svg>") {
        return Err(anyhow!("Invalid SVG markup: missing <svg> root element"));
    }

    const FORBIDDEN_TAGS: &[&str] = &[
        "<script",
        "</script",
        "<foreignobject",
        "</foreignobject",
        "<iframe",
        "<object",
        "<embed",
        "<link",
        "<meta",
        "<style",
        "<animate",
        "<set",
    ];
    for tag in FORBIDDEN_TAGS {
        if lower.contains(tag) {
            return Err(anyhow!("SVG contains forbidden element '{}'", tag));
        }
    }

    const FORBIDDEN_PATTERNS: &[&str] = &[
        "javascript:",
        "vbscript:",
        "data:text/html",
        "data:image/svg",
        "@import",
        "expression(",
        "xlink:href=\"http",
        "xlink:href='http",
        "href=\"http",
        "href='http",
    ];
    for pat in FORBIDDEN_PATTERNS {
        if lower.contains(pat) {
            return Err(anyhow!("SVG contains forbidden pattern '{}'", pat));
        }
    }

    // Reject inline event handler attributes such as onload=, onclick=, onmouseover=
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i + 3 < bytes.len() {
        let is_attr_boundary =
            i == 0 || bytes[i - 1].is_ascii_whitespace() || bytes[i - 1] == b'<' || bytes[i - 1] == b'/';
        if is_attr_boundary && bytes[i] == b'o' && bytes[i + 1] == b'n' && bytes[i + 2].is_ascii_alphabetic() {
            let mut j = i + 2;
            while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'-' || bytes[j] == b'_') {
                j += 1;
            }
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'=' {
                return Err(anyhow!("SVG contains forbidden event handler attribute"));
            }
        }
        i += 1;
    }

    // Ensure it starts cleanly with `<svg` (or XML declaration followed by `<svg`)
    let svg_start = lower.find("<svg").ok_or_else(|| anyhow!("Missing <svg>"))?;
    let svg_end = lower.rfind("</svg>").ok_or_else(|| anyhow!("Missing </svg>"))?;
    if svg_end <= svg_start {
        return Err(anyhow!("Malformed SVG structure"));
    }

    Ok(trimmed[svg_start..svg_end + "</svg>".len()].to_string())
}

/// Validate a CSS token override map provided by a plugin with `ui.theme` permission.
/// Prevents CSS injection, arbitrary property setting, and external resource fetching (`url(...)`).
pub fn sanitize_theme_tokens(tokens: &HashMap<String, String>) -> Result<HashMap<String, String>> {
    let allowed: HashSet<&str> = ALLOWED_THEME_TOKENS.iter().copied().collect();
    let mut clean = HashMap::new();

    for (k, v) in tokens {
        let key = k.trim();
        if !allowed.contains(key) {
            return Err(anyhow!("Theme token '{}' is not in the allowed token list", key));
        }

        let val = v.trim();
        if val.is_empty() || val.len() > MAX_THEME_VALUE_LEN {
            return Err(anyhow!("Theme token '{}' has invalid value length", key));
        }

        let val_lower = val.to_ascii_lowercase();
        const FORBIDDEN_CSS: &[&str] = &[
            ";", "{", "}", "/*", "*/", "<", ">", "\\", "url(", "expression(", "javascript:",
            "@import", "behavior:",
        ];
        for bad in FORBIDDEN_CSS {
            if val_lower.contains(bad) {
                return Err(anyhow!(
                    "Theme token '{}' contains forbidden CSS sequence '{}'",
                    key,
                    bad
                ));
            }
        }

        clean.insert(key.to_string(), val.to_string());
    }

    Ok(clean)
}

/// Build an effective Content-Security-Policy header for `noc-plugin://<id>/` custom pages.
pub fn build_plugin_csp(custom_csp: Option<&str>) -> Result<String> {
    let base = "default-src 'self' 'unsafe-inline' data: blob:; img-src 'self' data: blob: https:; media-src 'self' blob: https:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; connect-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none';";

    let Some(raw) = custom_csp.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(base.to_string());
    };

    if raw.contains('\r') || raw.contains('\n') {
        return Err(anyhow!("custom_csp must not contain CR/LF characters"));
    }

    let lower = raw.to_ascii_lowercase();
    if lower.contains("unsafe-eval") {
        return Err(anyhow!("custom_csp must not weaken security with 'unsafe-eval'"));
    }

    Ok(format!(
        "{}; object-src 'none'; base-uri 'none'; form-action 'none'",
        raw.trim_end_matches(';')
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_svg_allows_clean_and_blocks_xss() {
        let good = r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor"><path d="M12 2L2 22h20L12 2z"/></svg>"#;
        assert!(sanitize_svg(good).is_ok());

        let xss_script = r#"<svg><script>alert(1)</script><path d="M0 0"/></svg>"#;
        assert!(sanitize_svg(xss_script).is_err());

        let xss_onload = r#"<svg onload="alert(1)"><circle cx="5" cy="5" r="4"/></svg>"#;
        assert!(sanitize_svg(xss_onload).is_err());

        let xss_foreign = r#"<svg><foreignObject><body>bad</body></foreignObject></svg>"#;
        assert!(sanitize_svg(xss_foreign).is_err());
    }

    #[test]
    fn test_sanitize_theme_tokens_blocks_css_injection() {
        let mut ok_map = HashMap::new();
        ok_map.insert("--color-accent".to_string(), "#a855f7".to_string());
        ok_map.insert("--bg-window".to_string(), "rgba(15, 16, 21, 0.96)".to_string());
        let cleaned = sanitize_theme_tokens(&ok_map).unwrap();
        assert_eq!(cleaned.get("--color-accent").unwrap(), "#a855f7");

        let mut bad_key = HashMap::new();
        bad_key.insert("--arbitrary-unknown".to_string(), "#fff".to_string());
        assert!(sanitize_theme_tokens(&bad_key).is_err());

        let mut css_inj = HashMap::new();
        css_inj.insert(
            "--color-accent".to_string(),
            "#fff; } body { background: url(https://evil.test/leak);".to_string(),
        );
        assert!(sanitize_theme_tokens(&css_inj).is_err());
    }

    #[test]
    fn test_build_plugin_csp() {
        let default_csp = build_plugin_csp(None).unwrap();
        assert!(default_csp.contains("connect-src 'none'"));

        assert!(build_plugin_csp(Some("script-src 'unsafe-eval'")).is_err());
        assert!(build_plugin_csp(Some("default-src 'self'\nEvil: 1")).is_err());

        let custom = build_plugin_csp(Some("default-src 'self'; media-src https:")).unwrap();
        assert!(custom.contains("object-src 'none'"));
    }
}
