fn main() {
    // The certificate is public. Never embed the server's .pairing file or password.
    let path = "office-certificate.txt";
    println!("cargo:rerun-if-changed={path}");
    let cert = match std::fs::read_to_string(path) {
        Ok(value) => value,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => panic!("Cannot read office certificate: {e}"),
    };
    let cert = cert.trim();
    assert!(
        cert.bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')),
        "Expected only the base64url public certificate"
    );
    println!("cargo:rustc-env=MATCHDUCK_OFFICE_CERT={cert}");
    tauri_build::build()
}
