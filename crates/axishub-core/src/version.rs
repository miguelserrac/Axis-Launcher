use semver::Version;

/// Interpreta `v1.2.3` o `1.2.3`.
pub fn parse(text: &str) -> Option<Version> {
    let text = text.trim();
    Version::parse(text.strip_prefix(['v', 'V']).unwrap_or(text)).ok()
}

/// Hay actualización solo si lo publicado es estrictamente mayor que lo instalado.
/// Los metadatos de compilación (`+algo`) no cuentan.
pub fn is_newer(published: &Version, installed: &Version) -> bool {
    published.cmp_precedence(installed).is_gt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tags() {
        assert_eq!(parse("v0.10.0").unwrap().to_string(), "0.10.0");
        assert_eq!(parse(" 1.2.3 ").unwrap().to_string(), "1.2.3");
        assert!(parse("updater-channel").is_none());
        assert!(parse("1.2").is_none());
    }

    #[test]
    fn compares_as_semver() {
        let v = |s| parse(s).unwrap();
        assert!(is_newer(&v("0.10.0"), &v("0.9.0")));
        assert!(!is_newer(&v("0.9.0"), &v("0.10.0")));
        assert!(!is_newer(&v("1.0.0"), &v("1.0.0")));
        assert!(is_newer(&v("1.0.0"), &v("1.0.0-beta.2")));
        assert!(!is_newer(&v("1.0.0+b"), &v("1.0.0+a")));
    }
}
