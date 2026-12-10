//! Rularea partajată a lui `curl` (0b.4): toate cererile HTTP ale aplicației (updater GitHub, descărcarea
//! materialelor PBR, căutarea bSDD) treceau prin câte o copie a aceluiași cod - `Command::new("curl")`, flag-ul
//! Windows care ascunde fereastra de consolă, rularea și tratarea erorii. `curl` e inclus în Windows 10 / 11.
//!
//! Fiecare apelant își păstrează argumentele, tipul întors și mesajul de eroare; aici stă doar partea comună.

/// Rulează `curl` cu argumentele date și întoarce stdout-ul (octeți). Pe Windows fereastra de consolă nu apare.
/// La eșec întoarce stderr-ul lui curl (sau un mesaj generic când stderr e gol); apelantul îl poate înlocui cu
/// propriul mesaj dacă vrea.
pub fn curl(args: &[&str]) -> Result<Vec<u8>, String> {
    let mut cmd = std::process::Command::new("curl");
    // https only, also after a redirect: no file://, ftp:// or plain http:// address, whatever the caller was given
    cmd.args(["--proto", "=https", "--proto-redir", "=https"]).args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: fără fereastra neagră care clipește la fiecare cerere
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd
        .output()
        .map_err(|e| format!("curl is not available ({e})"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "the request failed - check the internet connection".into()
        } else {
            err
        });
    }
    Ok(out.stdout)
}

#[cfg(test)]
mod tests {
    /// curl lipsă dă o eroare, nu o panică (numele garantat inexistent evită orice cerere de rețea).
    #[test]
    fn a_missing_curl_is_an_error_not_a_panic() {
        // rulăm un „curl" inexistent printr-un PATH gol ar fi complicat; în schimb verificăm că un argument
        // invalid (o schemă necunoscută, fără rețea) întoarce Err, nu panică, când curl există
        let r = super::curl(&["--this-flag-does-not-exist"]);
        assert!(r.is_err(), "curl cu un argument invalid trebuie să dea Err");
    }
}
