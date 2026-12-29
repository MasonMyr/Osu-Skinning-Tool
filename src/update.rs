//! Is there a newer release on GitHub? Only the number is read; downloading is left to the browser.
use std::sync::mpsc;

/// Where to download the latest release.
pub const PAGE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");

/// The version of a newer release, or nothing.
pub type Answer = Result<Option<String>, String>;

/// `v1.2.3` or `1.2.3`.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    Some([parts.next()??, parts.next()??, parts.next()??])
}

/// Reads the answer of GitHub about the latest release.
fn newer(json: &[u8], current: &str) -> Answer {
    let release: serde_json::Value = serde_json::from_slice(json).map_err(|e| e.to_string())?;
    let tag = release["tag_name"].as_str().unwrap_or_default();
    let found = numbers(tag).ok_or_else(|| tr!("GitHub gave no version", "GitHub не назвал версию").to_string())?;
    Ok((Some(found) > numbers(current)).then(|| tag.trim_start_matches('v').to_string()))
}

/// Asks in the background.
#[cfg(not(test))]
pub fn check(ctx: egui::Context) -> mpsc::Receiver<Answer> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let url = env!("CARGO_PKG_REPOSITORY").replace("github.com/", "api.github.com/repos/") + "/releases/latest";
        let answer = crate::online::get(&crate::online::agent(), &url, &[]).and_then(|body| newer(&body, env!("CARGO_PKG_VERSION")));
        let _ = tx.send(answer);
        ctx.request_repaint();
    });
    rx
}

#[cfg(test)]
pub use fake::check;

/// Stands in for GitHub in tests of the interface.
#[cfg(test)]
pub mod fake {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        pub static ANSWER: RefCell<Answer> = const { RefCell::new(Ok(None)) };
    }

    pub fn check(_: egui::Context) -> mpsc::Receiver<Answer> {
        let (tx, rx) = mpsc::channel();
        tx.send(ANSWER.with_borrow(Clone::clone)).unwrap();
        rx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_version_is_news() {
        let of = |tag: &str| newer(format!("{{\"tag_name\":\"{tag}\"}}").as_bytes(), "0.1.3");
        assert_eq!(of("v0.1.4"), Ok(Some("0.1.4".into())));
        assert_eq!(of("v0.10.0"), Ok(Some("0.10.0".into())));
        assert_eq!((of("v0.1.3"), of("v0.1.2")), (Ok(None), Ok(None)));
        assert!(of("nightly").is_err() && newer(b"{\"message\":\"Not Found\"}", "0.1.3").is_err() && newer(b"<html>", "0.1.3").is_err());
    }

    /// Needs the network: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn github_answers() {
        let url = "https://api.github.com/repos/MasonMyr/Osu-Skinning-Tool/releases/latest";
        let body = crate::online::get(&crate::online::agent(), url, &[]).unwrap();
        assert!(newer(&body, "0.0.0").unwrap().is_some());
    }
}
