//! Skin search on osuskins.net: public listing pages and preview pictures only.
//! The site forbids automated file downloads, so downloading happens in the browser.
use std::{io::Read, sync::mpsc, time::Duration};

pub const SITE: &str = "https://osuskins.net";
const CDN: &str = "https://cdn.osuskins.net/";

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub downloads: String,
    pub thumb: String,
}

impl Found {
    pub fn page(&self) -> String {
        format!("{SITE}/skin/{}", self.id)
    }
}

pub enum Event {
    Results(Result<Vec<Found>, String>),
    Thumb(String, image::RgbaImage),
}

fn unescape(s: &str) -> String {
    s.replace("&#39;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

fn between<'a>(s: &'a str, from: &str, to: &str) -> Option<&'a str> {
    let start = s.find(from)? + from.len();
    Some(&s[start..start + s[start..].find(to)?])
}

pub fn parse(html: &str) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    for card in html.split("<a href=\"/skin/").skip(1) {
        let card = card.split("</a>").next().unwrap_or("");
        let Some((id, rest)) = card.split_once('"') else { continue };
        // Footer links have no heading, so they are not cards.
        let Some(name) = between(rest, "<h2", "</h2>").and_then(|h| Some(h.split_once('>')?.1)) else { continue };
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') || out.iter().any(|f| f.id == id) {
            continue;
        }
        let thumb = between(rest, &format!("src=\"{CDN}"), "\"").map(|t| format!("{CDN}{t}")).unwrap_or_default();
        let downloads = between(rest, "<span class=\"sr-only\">", " downloads").unwrap_or("").to_string();
        out.push(Found { id: id.into(), name: unescape(name.trim()), downloads, thumb });
    }
    out
}

/// One agent with the certificates of Windows.
pub fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder().tls_config(tls).user_agent(env!("CARGO_PKG_NAME")).timeout_global(Some(Duration::from_secs(20))).build().into()
}

pub fn get(agent: &ureq::Agent, url: &str, query: &[(&str, &str)]) -> Result<Vec<u8>, String> {
    let mut request = agent.get(url);
    for (k, v) in query {
        request = request.query(*k, *v);
    }
    let mut response = request.call().map_err(|e| e.to_string())?;
    let mut body = Vec::new();
    response.body_mut().as_reader().take(4 << 20).read_to_end(&mut body).map_err(|e| e.to_string())?;
    Ok(body)
}

/// Runs a search in the background; previews follow the result list one by one.
pub fn search(ctx: egui::Context, query: String, mode: &'static str, page: usize) -> mpsc::Receiver<Event> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let agent = agent();
        let page = page.to_string();
        let mut params = vec![("q", query.as_str()), ("p", page.as_str())];
        if !mode.is_empty() {
            params.push(("mode", mode));
        }
        let found = get(&agent, SITE, &params).map(|b| parse(&String::from_utf8_lossy(&b)));
        let thumbs: Vec<(String, String)> = found.iter().flatten().map(|f| (f.id.clone(), f.thumb.clone())).collect();
        // A closed channel means a newer search replaced this one.
        if tx.send(Event::Results(found)).is_err() {
            return;
        }
        ctx.request_repaint();
        for (id, url) in thumbs.into_iter().filter(|t| !t.1.is_empty()) {
            let Ok(Ok(img)) = get(&agent, &url, &[]).map(|b| image::load_from_memory(&b)) else { continue };
            if tx.send(Event::Thumb(id, img.to_rgba8())).is_err() {
                return;
            }
            ctx.request_repaint();
        }
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_cards_only() {
        let html = r##"<a href="/skin/ab1" class="x"><img src="https://cdn.osuskins.net/t/ab1.webp"><h2 class="y">Tom &amp; Jerry</h2>
            <span class="sr-only">1,478 downloads</span></a><a href="/skin/zz">Footer Skin</a><a href="/skin/..%2f"><h2>bad</h2></a>"##;
        let found = parse(html);
        assert_eq!(found, [Found { id: "ab1".into(), name: "Tom & Jerry".into(), downloads: "1,478".into(), thumb: "https://cdn.osuskins.net/t/ab1.webp".into() }]);
    }

    /// Needs the network: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn live_search() {
        let rx = search(egui::Context::default(), "cookiezi".into(), "", 1);
        let found = match rx.recv() { Ok(Event::Results(Ok(found))) => found, Ok(Event::Results(Err(e))) => panic!("{e}"), _ => panic!("no answer") };
        assert!(found.len() > 3 && found.iter().all(|f| !f.name.is_empty() && !f.thumb.is_empty()), "{found:?}");
        assert!(matches!(rx.recv(), Ok(Event::Thumb(..))));
    }
}
