//! Lectura de `SHA256SUMS.txt`.

/// Devuelve el SHA-256 (64 hexadecimales en minúscula) de `file`.
///
/// Admite finales de línea CRLF, BOM, el asterisco del modo binario de
/// `sha256sum` y otras líneas cualesquiera. Si el archivo aparece dos veces con
/// hashes distintos no es de fiar y no se devuelve ninguno.
pub fn find(text: &str, file: &str) -> Option<String> {
    let mut found: Option<String> = None;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let Some((hash, name)) = line.trim().split_once(char::is_whitespace) else { continue };
        let name = name.trim_start();
        let name = name.strip_prefix('*').unwrap_or(name);
        if name != file || hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let hash = hash.to_ascii_lowercase();
        match &found {
            Some(previous) if *previous != hash => return None,
            _ => found = Some(hash),
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "21ee6e789b2d3fd505fb2c4d6e1ec30a8290e75d91620b3e58e66a707edab6a8";
    const B: &str = "fda81d418741e89019e39c4ad89b17add62f37c6b52d107a315a0c4c1c1674af";

    #[test]
    fn crlf_and_extra_files() {
        let text = format!("{B}  BackAxis-0.9.0-x64.msi\r\n{A}  BackAxis-Setup.exe\r\n");
        assert_eq!(find(&text, "BackAxis-Setup.exe").as_deref(), Some(A));
        assert_eq!(find(&text, "Setup.exe"), None);
    }

    #[test]
    fn binary_mark_bom_and_uppercase() {
        let text = format!("\u{feff}{} *App-Setup.exe\n", A.to_uppercase());
        assert_eq!(find(&text, "App-Setup.exe").as_deref(), Some(A));
    }

    #[test]
    fn rejects_bad_or_contradictory_hashes() {
        assert_eq!(find("1234  App-Setup.exe\n", "App-Setup.exe"), None);
        assert_eq!(find(&format!("{}  App-Setup.exe", "z".repeat(64)), "App-Setup.exe"), None);
        assert_eq!(find(&format!("{A}  App-Setup.exe\n{B}  App-Setup.exe\n"), "App-Setup.exe"), None);
        assert_eq!(find(&format!("{A}  App-Setup.exe\n{A}  App-Setup.exe\n"), "App-Setup.exe").as_deref(), Some(A));
        assert_eq!(find("", "App-Setup.exe"), None);
    }
}
