//! echo: your homeserver's own page, as MSC4079 describes it (`m.server_info` in
//! `/.well-known/matrix/client`): formatted text and a list of links the server's admin wrote.
//!
//! The proposal is still open, so servers publish it as `org.matrix.msc4079.server_info`; the
//! final name is read too, and preferred. The file is on the domain of your Matrix ID, which is
//! often not the homeserver's own address.
//!
//! Everything in it is untrusted. The HTML goes through the messages' sanitiser
//! (`matrix_html::display_html`) and may only show images from Matrix media, never from the web.
//! Links with a scheme the proposal doesn't allow are dropped, and each one says where it leads.
//!
//! The last good copy is kept in the account's store and used for as long as the server's
//! `Cache-Control` says (an hour if it says nothing, a day at most), or when the file can't be
//! fetched. After that the server is asked whether it changed (`ETag`).
//!
//! Hooked into Sable's `session` calls (`crates/sable-core/src/api/session.rs`) as
//! `session.server_info`; drawn by echo/components/ServerInfo.svelte.

use std::sync::Arc;

use matrix_sdk::Client;
use matrix_sdk::ruma::html::{Html, NodeData, NodeRef};
use matrix_sdk::ruma::{MatrixUri, MilliSecondsSinceUnixEpoch, MxcUri, matrix_uri::MatrixId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::Handler;
use crate::protocol::RpcError;
use crate::{Core, matrix_html};

const KEYS: [&str; 2] = ["m.server_info", "org.matrix.msc4079.server_info"];
const STORE_KEY: &[u8] = b"echo.server_info";
const FRESH_MS: u64 = 60 * 60 * 1000;
/// Bounds on what a server may ask for: opening Home over and over must not flood it, and the
/// proposal wants a check at least daily.
const MIN_FRESH_MS: u64 = 60 * 1000;
const MAX_FRESH_MS: u64 = 24 * 60 * 60 * 1000;
const MAX_FILE_BYTES: usize = 1024 * 1024;
const MAX_BODY_BYTES: usize = 64 * 1024;
const MAX_REPRESENTATIONS: usize = 4;
const MAX_LINKS: usize = 20;
const MAX_NAME_CHARS: usize = 100;
const MAX_DESCRIPTION_CHARS: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(specta::Type))]
pub struct ServerInfoLinkView {
    pub name: String,
    pub url: String,
    /// Where the link really leads: a web address's host (in Punycode, so look-alike letters
    /// show), an email address or a Matrix ID.
    pub destination: String,
    /// An `mxc:` URI.
    pub icon: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "typegen", derive(specta::Type))]
pub struct ServerInfoView {
    /// Your homeserver's name, the domain of your Matrix ID.
    pub server: String,
    /// Sanitised.
    pub html: Option<String>,
    pub links: Vec<ServerInfoLinkView>,
    #[cfg_attr(feature = "typegen", specta(type = Option<specta_typescript::Number>))]
    pub updated_ts: Option<u64>,
}

#[derive(Debug, Deserialize)]
#[cfg_attr(feature = "typegen", derive(specta::Type), specta(inline))]
pub struct ServerInfoParams {
    /// Only the kept copy, without asking the server.
    pub cached: bool,
}

impl Handler for ServerInfoParams {
    /// Nothing when the server publishes no page, or none has been fetched.
    type Ok = Option<ServerInfoView>;

    async fn run(self, core: &Arc<Core>) -> Result<Self::Ok, RpcError> {
        let client = core.client().await?;
        let Some(server) = client.user_id().map(|user| user.server_name().to_owned()) else {
            return Err(RpcError::NotLoggedIn);
        };
        let url = format!("https://{}/.well-known/matrix/client", server.host());
        let now = u64::from(MilliSecondsSinceUnixEpoch::now().get());
        let info = current(&client, &url, now, self.cached).await;
        Ok(info.and_then(|info| view(server.as_str(), &info)))
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Kept {
    fetched_ms: u64,
    fresh_ms: u64,
    etag: Option<String>,
    /// As the server sent it: it is cleaned each time it is read.
    info: Option<Value>,
}

async fn current(client: &Client, url: &str, now: u64, cached: bool) -> Option<Value> {
    let kept = match client.state_store().get_custom_value(STORE_KEY).await {
        Ok(bytes) => bytes.and_then(|bytes| serde_json::from_slice::<Kept>(&bytes).ok()),
        Err(error) => {
            tracing::warn!("the kept server info could not be read: {error}");
            None
        }
    };
    let fresh = kept
        .as_ref()
        .is_some_and(|kept| now.saturating_sub(kept.fetched_ms) < kept.fresh_ms);
    if cached || fresh {
        return kept?.info;
    }
    let etag = kept.as_ref().and_then(|kept| kept.etag.as_deref());
    let kept = match fetch(client, url, etag).await {
        Fetched::File {
            file,
            fresh_ms,
            etag,
        } => Kept {
            fetched_ms: now,
            fresh_ms,
            etag,
            info: published(&file),
        },
        Fetched::Unchanged { fresh_ms } => Kept {
            fetched_ms: now,
            fresh_ms,
            ..kept?
        },
        Fetched::Failed => return kept?.info,
    };
    if let Ok(bytes) = serde_json::to_vec(&kept)
        && let Err(error) = client
            .state_store()
            .set_custom_value_no_read(STORE_KEY, bytes)
            .await
    {
        tracing::warn!("the server info could not be kept: {error}");
    }
    kept.info
}

enum Fetched {
    File {
        file: Value,
        fresh_ms: u64,
        etag: Option<String>,
    },
    Unchanged {
        fresh_ms: u64,
    },
    /// It can't be fetched, or isn't a JSON object.
    Failed,
}

async fn fetch(client: &Client, url: &str, etag: Option<&str>) -> Fetched {
    let request = client.http_client().get(url);
    // A browser does this itself, and would ask the server's leave to send the header.
    #[cfg(not(target_family = "wasm"))]
    let request = match etag {
        Some(etag) => request.header(http::header::IF_NONE_MATCH, etag),
        None => request,
    };
    #[cfg(target_family = "wasm")]
    let _ = etag;
    let response = match request.send().await {
        Ok(response) => response,
        Err(error) => {
            tracing::debug!("the server info was not fetched: {error}");
            return Fetched::Failed;
        }
    };
    let header = |name| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(ToOwned::to_owned)
    };
    let fresh_ms = fresh_for(header(http::header::CACHE_CONTROL).as_deref());
    if response.status() == http::StatusCode::NOT_MODIFIED {
        return Fetched::Unchanged { fresh_ms };
    }
    if !response.status().is_success() {
        return Fetched::Failed;
    }
    let etag = header(http::header::ETAG);
    match response.text().await {
        Ok(text) if text.len() <= MAX_FILE_BYTES => serde_json::from_str::<Value>(&text)
            .ok()
            .filter(Value::is_object)
            .map_or(Fetched::Failed, |file| Fetched::File {
                file,
                fresh_ms,
                etag,
            }),
        _ => Fetched::Failed,
    }
}

/// How long a `Cache-Control` header lets a copy be used.
fn fresh_for(cache_control: Option<&str>) -> u64 {
    let directives: Vec<_> = cache_control
        .unwrap_or_default()
        .split(',')
        .map(|directive| directive.trim().to_ascii_lowercase())
        .collect();
    if directives
        .iter()
        .any(|directive| directive == "no-store" || directive == "no-cache")
    {
        return MIN_FRESH_MS;
    }
    directives
        .iter()
        .find_map(|directive| directive.strip_prefix("max-age=")?.parse::<u64>().ok())
        .map_or(FRESH_MS, |seconds| {
            seconds
                .saturating_mul(1000)
                .clamp(MIN_FRESH_MS, MAX_FRESH_MS)
        })
}

fn published(file: &Value) -> Option<Value> {
    KEYS.iter()
        .filter_map(|key| file.get(key))
        .find(|info| info.is_object())
        .cloned()
}

fn view(server: &str, info: &Value) -> Option<ServerInfoView> {
    let html = info
        .get("m.text")
        .and_then(Value::as_array)
        .and_then(|texts| texts.iter().take(MAX_REPRESENTATIONS).find_map(text_html));
    let links: Vec<_> = info
        .get("links")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MAX_LINKS)
        .filter_map(link)
        .collect();
    (html.is_some() || !links.is_empty()).then(|| ServerInfoView {
        server: server.to_owned(),
        html,
        links,
        updated_ts: info.get("updated_ts").and_then(Value::as_u64),
    })
}

/// A representation echo understands, as clean HTML, unless nothing of it can be seen.
fn text_html(text: &Value) -> Option<String> {
    let body = text.get("body")?.as_str()?;
    if body.len() > MAX_BODY_BYTES || body.trim().is_empty() {
        return None;
    }
    match text.get("mimetype")?.as_str()? {
        "text/html" => {
            let html = Html::parse(body);
            for node in html.children() {
                keep_matrix_images(&node);
            }
            // Last, so nothing changes the markup after it is cleaned.
            let clean = matrix_html::display_html("", Some(&html.to_string()));
            Html::parse(&clean)
                .children()
                .any(|node| visible(&node))
                .then_some(clean)
        }
        "text/plain" => Some(matrix_html::display_html(body, None)),
        _ => None,
    }
}

fn is_media(uri: &str) -> bool {
    <&MxcUri>::from(uri).is_valid()
}

fn keep_matrix_images(node: &NodeRef) {
    if let NodeData::Element(element) = node.data()
        && &*element.name.local == "img"
    {
        element
            .attrs
            .borrow_mut()
            .retain(|attr| &*attr.name.local != "src" || is_media(&attr.value));
    }
    for child in node.children() {
        keep_matrix_images(&child);
    }
}

fn visible(node: &NodeRef) -> bool {
    match node.data() {
        NodeData::Text(text) => !text.borrow().trim().is_empty(),
        NodeData::Element(element) if &*element.name.local == "img" => element
            .attrs
            .borrow()
            .iter()
            .any(|attr| &*attr.name.local == "src"),
        _ => node.children().any(|child| visible(&child)),
    }
}

fn link(link: &Value) -> Option<ServerInfoLinkView> {
    let text = |key: &str, limit: usize| {
        let text = link.get(key)?.as_str()?.trim();
        (!text.is_empty()).then(|| text.chars().take(limit).collect::<String>())
    };
    let name = text("name", MAX_NAME_CHARS)?;
    let url = link.get("url")?.as_str()?.trim();
    let (url, destination) = destination(url)?;
    Some(ServerInfoLinkView {
        name,
        url,
        destination,
        icon: link
            .get("icon")
            .and_then(Value::as_str)
            .filter(|icon| is_media(icon))
            .map(ToOwned::to_owned),
        description: text("description", MAX_DESCRIPTION_CHARS),
    })
}

/// The address to open and where it leads, for the schemes the proposal allows.
fn destination(url: &str) -> Option<(String, String)> {
    let parsed = url::Url::parse(url).ok()?;
    let destination = match parsed.scheme() {
        "https" => match parsed.port() {
            Some(port) => format!("{}:{port}", parsed.host_str()?),
            None => parsed.host_str()?.to_owned(),
        },
        "mailto" => parsed.path().to_owned(),
        "matrix" => match MatrixUri::parse(url).ok()?.id() {
            MatrixId::Room(id) => id.to_string(),
            MatrixId::RoomAlias(alias) => alias.to_string(),
            MatrixId::User(id) => id.to_string(),
            MatrixId::Event(room, _) => room.to_string(),
            _ => return None,
        },
        _ => return None,
    };
    (!destination.is_empty()).then(|| (parsed.to_string(), destination))
}

#[cfg(test)]
mod tests {
    use matrix_sdk::test_utils::mocks::MatrixMockServer;
    use serde_json::json;
    use wiremock::matchers::{header, method, path};
    use wiremock::{Mock, ResponseTemplate};

    use super::*;

    fn html_of(texts: &Value) -> Option<String> {
        view("example.org", &json!({ "m.text": texts })).and_then(|view| view.html)
    }

    fn links_of(links: &Value) -> Vec<ServerInfoLinkView> {
        view("example.org", &json!({ "links": links })).map_or_else(Vec::new, |view| view.links)
    }

    #[test]
    fn the_final_key_is_preferred_and_a_value_that_is_no_object_is_ignored() {
        let unstable = json!({"links": [1]});
        let stable = json!({"links": [2]});
        assert_eq!(
            published(&json!({
                "org.matrix.msc4079.server_info": unstable, "m.server_info": stable
            })),
            Some(stable)
        );
        assert_eq!(
            published(&json!({
                "org.matrix.msc4079.server_info": unstable, "m.server_info": "soon"
            })),
            Some(unstable)
        );
        assert_eq!(published(&json!({"m.homeserver": {}})), None);
    }

    #[test]
    fn the_first_text_it_understands_is_shown() {
        assert_eq!(
            html_of(&json!([
                {"mimetype": "text/markdown", "body": "# Hi"},
                {"mimetype": "text/html", "body": "<h2>Hi</h2>"},
                {"mimetype": "text/plain", "body": "Hi"},
            ])),
            Some("<h2>Hi</h2>".to_owned())
        );
        let plain = html_of(&json!([{"mimetype": "text/plain", "body": "<b>*Hi*</b>"}])).unwrap();
        assert!(plain.contains("&lt;b&gt;*Hi*&lt;/b&gt;"), "{plain}");
    }

    #[test]
    fn html_with_nothing_to_see_gives_way_to_the_next_text() {
        let long = "a".repeat(MAX_BODY_BYTES + 1);
        for body in [
            "<script>alert(1)</script>",
            "<p> </p>",
            "<img src=\"https://tracker.example/pixel\">",
            long.as_str(),
        ] {
            let html = html_of(&json!([
                {"mimetype": "text/html", "body": body},
                {"mimetype": "text/plain", "body": "Hello"},
            ]))
            .unwrap();
            assert!(html.contains("Hello"), "{html}");
        }
    }

    #[test]
    fn html_is_cleaned_and_loads_images_from_matrix_only() {
        let html = html_of(&json!([{"mimetype": "text/html", "body":
            "<p onclick=\"x()\" style=\"color:red\">Hi<iframe src=\"https://a.example\"></iframe>\
             <img src=\"https://tracker.example/pixel\" alt=\"no\">\
             <img src=\"mxc://example.org/logo\" alt=\"yes\"></p>"}]))
        .unwrap();
        for gone in ["onclick", "style", "iframe", "tracker.example"] {
            assert!(!html.contains(gone), "{gone}: {html}");
        }
        assert!(html.contains("mxc://example.org/logo"), "{html}");
    }

    #[test]
    fn links_keep_the_allowed_schemes_and_say_where_they_lead() {
        let links = links_of(&json!([
            {"name": "Site", "url": "https://example.org/a", "icon": "mxc://example.org/icon",
             "description": "Ours"},
            {"name": "Port", "url": "https://example.org:8443/"},
            {"name": "bank.example", "url": "https://bank.example@evil.example/"},
            {"name": "Look-alike", "url": "https://ex\u{0430}mple.org/"},
            {"name": "Mail", "url": "mailto:admin@example.org"},
            {"name": "Room", "url": "matrix:r/support:example.org", "icon": "https://a.example/i"},
            {"name": "Insecure", "url": "http://example.org/"},
            {"name": "Script", "url": "javascript:alert(1)"},
            {"name": "File", "url": "file:///etc/passwd"},
            {"name": "Broken", "url": "matrix:nonsense"},
            {"name": " ", "url": "https://example.org/"},
            {"url": "https://example.org/"},
            "https://example.org/",
        ]));
        let shown: Vec<_> = links
            .iter()
            .map(|link| (link.name.as_str(), link.destination.as_str()))
            .collect();
        assert_eq!(
            shown,
            [
                ("Site", "example.org"),
                ("Port", "example.org:8443"),
                ("bank.example", "evil.example"),
                ("Look-alike", "xn--exmple-4nf.org"),
                ("Mail", "admin@example.org"),
                ("Room", "#support:example.org"),
            ]
        );
        assert_eq!(links[0].icon.as_deref(), Some("mxc://example.org/icon"));
        assert_eq!(links[0].description.as_deref(), Some("Ours"));
        assert_eq!(links[5].icon, None);
    }

    #[test]
    fn long_lists_and_texts_are_cut() {
        let many: Vec<_> = (0..30)
            .map(|_| json!({"name": "é".repeat(150), "url": "https://example.org/"}))
            .collect();
        let links = links_of(&json!(many));
        assert_eq!(links.len(), MAX_LINKS);
        assert_eq!(links[0].name.chars().count(), MAX_NAME_CHARS);
    }

    #[test]
    fn nothing_usable_shows_nothing() {
        for info in [
            json!({}),
            json!({"updated_ts": 1}),
            json!({"m.text": [], "links": []}),
            json!({"m.text": "Hi", "links": {}}),
        ] {
            assert_eq!(view("example.org", &info), None, "{info}");
        }
    }

    #[tokio::test]
    async fn a_kept_copy_lasts_an_hour_and_survives_a_failed_fetch_but_not_a_removed_page() {
        let server = MatrixMockServer::new().await;
        let client = server.client_builder().build().await;
        let url = format!("{}/.well-known/matrix/client", server.server().uri());
        let answer = |response: ResponseTemplate, times: u64| {
            Mock::given(method("GET"))
                .and(path("/.well-known/matrix/client"))
                .respond_with(response)
                .expect(times)
                .mount_as_scoped(server.server())
        };
        let info = json!({"links": []});
        let page = json!({ "org.matrix.msc4079.server_info": info });

        assert_eq!(current(&client, &url, 1, true).await, None);
        {
            let _once = answer(ResponseTemplate::new(200).set_body_json(&page), 1).await;
            assert_eq!(current(&client, &url, 1, false).await, Some(info.clone()));
            assert_eq!(
                current(&client, &url, FRESH_MS, false).await,
                Some(info.clone())
            );
        }
        {
            let _failed = answer(ResponseTemplate::new(500), 1).await;
            assert_eq!(
                current(&client, &url, FRESH_MS + 1, false).await,
                Some(info.clone())
            );
        }
        {
            let _broken = answer(ResponseTemplate::new(200).set_body_string("<html>"), 1).await;
            assert_eq!(
                current(&client, &url, FRESH_MS + 1, false).await,
                Some(info)
            );
        }
        let _removed = answer(ResponseTemplate::new(200).set_body_json(json!({})), 1).await;
        assert_eq!(current(&client, &url, FRESH_MS + 1, false).await, None);
        assert_eq!(current(&client, &url, FRESH_MS + 2, true).await, None);
    }

    #[test]
    fn the_server_says_how_long_its_page_keeps_within_bounds() {
        for (header, fresh_ms) in [
            (None, FRESH_MS),
            (Some("public"), FRESH_MS),
            (Some("max-age=soon"), FRESH_MS),
            (Some("public, Max-Age=600"), 600_000),
            (Some("max-age=0"), MIN_FRESH_MS),
            (Some("no-store, max-age=600"), MIN_FRESH_MS),
            (Some("max-age=99999999999999999999"), FRESH_MS),
            (Some("max-age=31536000"), MAX_FRESH_MS),
        ] {
            assert_eq!(fresh_for(header), fresh_ms, "{header:?}");
        }
    }

    #[tokio::test]
    async fn an_unchanged_page_is_kept_without_sending_it_again() {
        let server = MatrixMockServer::new().await;
        let client = server.client_builder().build().await;
        let url = format!("{}/.well-known/matrix/client", server.server().uri());
        let info = json!({"links": []});
        Mock::given(method("GET"))
            .and(path("/.well-known/matrix/client"))
            .and(header("if-none-match", "\"v1\""))
            .respond_with(ResponseTemplate::new(304).insert_header("cache-control", "max-age=120"))
            .expect(2)
            .with_priority(1)
            .mount(server.server())
            .await;
        Mock::given(method("GET"))
            .and(path("/.well-known/matrix/client"))
            .respond_with(
                ResponseTemplate::new(200)
                    .insert_header("etag", "\"v1\"")
                    .insert_header("cache-control", "max-age=60")
                    .set_body_json(json!({ "m.server_info": info })),
            )
            .expect(1)
            .mount(server.server())
            .await;

        for now in [0, 59_999, 60_000, 179_999, 180_000] {
            assert_eq!(
                current(&client, &url, now, false).await,
                Some(info.clone()),
                "{now}"
            );
        }
    }
}
