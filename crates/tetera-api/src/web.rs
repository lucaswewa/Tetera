//! The built app, served on the API's own origin (P4.01b, ADR-0036): `/` and `/index.html`
//! answer its page, `/assets/{*path}` the files its build made. Its build puts every file but
//! the page under `assets/`, so these three routes are all it needs, and none can hide a Thing.
//!
//! GET and HEAD only; nothing lists a folder. A path that could leave the folder is refused
//! before the disk is asked: a part that is empty or begins with a dot, as `..` does, a
//! backslash, or anything percent-encoded, as Vite's names never are. What is left is resolved,
//! links and all, and must still be inside the folder. Each refusal is a 404, as a file that
//! isn't there is.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use teta_wot::http::axum::Router;
use teta_wot::http::axum::extract::State;
use teta_wot::http::axum::http::{HeaderValue, StatusCode, Uri, header};
use teta_wot::http::axum::response::{IntoResponse, Response};
use teta_wot::http::axum::routing::get;
use tetera_core::{Error, Result};

/// The app's page, in its folder.
pub const INDEX: &str = "index.html";

/// The folder of the build's other files, in the app's folder.
pub const ASSETS: &str = "assets";

/// The page's caching: asked again each time, so a new build is seen at once.
const NO_CACHE: &str = "no-cache";

/// The assets' caching: kept for a year, as each name holds a hash of what it holds.
const IMMUTABLE: &str = "max-age=31536000, immutable";

/// The built app's folder, checked: it exists, and holds `index.html`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebRoot(PathBuf);

impl WebRoot {
    /// The app in `folder`; refused, with why, unless the folder holds `index.html`.
    pub fn new(folder: &Path) -> Result<Self> {
        let resolved = folder.canonicalize().map_err(|e| {
            Error::invalid_argument(format!("the app's folder {}: {e}", folder.display()))
        })?;
        if !resolved.join(INDEX).is_file() {
            return Err(Error::invalid_argument(format!(
                "the app's folder {} holds no {INDEX}: build the app first (`npm run build` in `web/`)",
                folder.display()
            )));
        }
        Ok(Self(resolved))
    }

    /// The folder, resolved.
    pub fn path(&self) -> &Path {
        &self.0
    }
}

/// The routes, for `ThingServerBuilder::merge`.
pub(crate) fn routes(root: WebRoot) -> Router {
    Router::new()
        .route("/", get(page))
        .route("/index.html", get(page))
        .route("/assets/{*path}", get(asset))
        .with_state(Arc::new(root))
}

async fn page(State(root): State<Arc<WebRoot>>) -> Response {
    serve(root.0.join(INDEX), NO_CACHE).await
}

/// The path is read from the request's own URI, not from axum's capture, which has decoded
/// it: an encoded slash or dot must be seen as it was sent.
async fn asset(State(root): State<Arc<WebRoot>>, uri: Uri) -> Response {
    let Some(file) = uri
        .path()
        .strip_prefix("/assets/")
        .and_then(|asked| inside(&root, asked))
    else {
        return not_found();
    };
    serve(file, IMMUTABLE).await
}

/// The file `asked` names under the assets' folder, if each of its parts is plain and it
/// resolves inside the app's folder.
fn inside(root: &WebRoot, asked: &str) -> Option<PathBuf> {
    if !plain(asked) {
        return None;
    }
    let file = root.0.join(ASSETS).join(asked).canonicalize().ok()?;
    file.starts_with(&root.0).then_some(file)
}

/// Whether `asked` is a path of plain parts: none empty, none beginning with a dot, and
/// nothing encoded or escaped.
fn plain(asked: &str) -> bool {
    !asked.contains(['%', '\\'])
        && asked
            .split('/')
            .all(|part| !part.is_empty() && !part.starts_with('.'))
}

/// File `path`, with its type and `cache`; a 404 if it isn't a file.
async fn serve(path: PathBuf, cache: &'static str) -> Response {
    if !tokio::fs::metadata(&path).await.is_ok_and(|m| m.is_file()) {
        return not_found();
    }
    match tokio::fs::read(&path).await {
        Ok(body) => (
            [
                (
                    header::CONTENT_TYPE,
                    HeaderValue::from_static(type_of(&path)),
                ),
                (header::CACHE_CONTROL, HeaderValue::from_static(cache)),
                (
                    header::X_CONTENT_TYPE_OPTIONS,
                    HeaderValue::from_static("nosniff"),
                ),
            ],
            body,
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

fn not_found() -> Response {
    (StatusCode::NOT_FOUND, "not found").into_response()
}

/// The content type of file `path`, by its extension.
fn type_of(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "wasm" => "application/wasm",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::Scratch;
    use teta_wot::http::axum::http::Method;
    use teta_wot::server::ThingServer;
    use teta_wot::testing::TestClient;

    /// An app's folder in `scratch`: its page, a script and a font, and a secret beside the
    /// folder that no path may reach.
    fn app(scratch: &Scratch) -> PathBuf {
        let dist = scratch.0.join("dist");
        std::fs::create_dir_all(dist.join("assets/fonts")).unwrap();
        std::fs::write(dist.join(INDEX), "<!doctype html><title>Tetera</title>").unwrap();
        std::fs::write(dist.join("assets/index-abc123.js"), "export {}").unwrap();
        std::fs::write(dist.join("assets/fonts/a-1.woff2"), [0u8, 1, 2]).unwrap();
        std::fs::write(dist.join(".packages.json"), "[]").unwrap();
        std::fs::write(scratch.0.join("secret.txt"), "secret").unwrap();
        dist
    }

    async fn client(dist: &Path) -> TestClient {
        let server = ThingServer::builder()
            .merge(routes(WebRoot::new(dist).unwrap()))
            .build()
            .unwrap();
        TestClient::start(server).await.unwrap()
    }

    #[tokio::test]
    async fn the_page_and_an_asset_are_served_with_their_types_and_caching() {
        let scratch = Scratch::new();
        let client = client(&app(&scratch)).await;
        for path in ["/", "/index.html"] {
            let page = client.get(path).await;
            assert_eq!(page.status, StatusCode::OK, "{path}");
            assert_eq!(page.text(), "<!doctype html><title>Tetera</title>");
            assert_eq!(
                page.header("content-type"),
                Some("text/html; charset=utf-8")
            );
            assert_eq!(page.header("cache-control"), Some(NO_CACHE));
        }
        let script = client.get("/assets/index-abc123.js").await;
        assert_eq!(script.status, StatusCode::OK);
        assert_eq!(script.text(), "export {}");
        assert_eq!(
            script.header("content-type"),
            Some("text/javascript; charset=utf-8")
        );
        assert_eq!(script.header("cache-control"), Some(IMMUTABLE));
        assert_eq!(script.header("x-content-type-options"), Some("nosniff"));
        let font = client.get("/assets/fonts/a-1.woff2").await;
        assert_eq!(font.header("content-type"), Some("font/woff2"));
        assert_eq!(&font.body[..], [0, 1, 2]);
    }

    #[tokio::test]
    async fn head_answers_the_headers_without_the_body_and_nothing_else_is_allowed() {
        let scratch = Scratch::new();
        let client = client(&app(&scratch)).await;
        let head = client
            .request(Method::HEAD, "/assets/index-abc123.js", &[], None)
            .await;
        assert_eq!(head.status, StatusCode::OK);
        assert!(head.body.is_empty());
        assert_eq!(head.header("cache-control"), Some(IMMUTABLE));
        assert_eq!(
            head.header("content-type"),
            Some("text/javascript; charset=utf-8")
        );
        for method in [Method::POST, Method::PUT, Method::DELETE] {
            let refused = client
                .request(method.clone(), "/assets/index-abc123.js", &[], None)
                .await;
            assert_eq!(refused.status, StatusCode::METHOD_NOT_ALLOWED, "{method}");
        }
    }

    #[tokio::test]
    async fn each_path_that_could_leave_the_folder_is_refused() {
        let scratch = Scratch::new();
        let dist = app(&scratch);
        // A link out of the folder, to the secret beside it.
        std::os::unix::fs::symlink(scratch.0.join("secret.txt"), dist.join("assets/out.txt"))
            .unwrap();
        // A link inside it is followed.
        std::os::unix::fs::symlink(
            dist.join("assets/index-abc123.js"),
            dist.join("assets/in.js"),
        )
        .unwrap();
        let client = client(&dist).await;
        for path in [
            "/assets/../../secret.txt",
            "/assets/../index.html",
            "/assets/./index-abc123.js",
            "/assets/%2e%2e/%2e%2e/secret.txt",
            "/assets/%2E%2E%2F%2E%2E%2Fsecret.txt",
            "/assets/..%2f..%2fsecret.txt",
            "/assets/fonts%2Fa-1.woff2",
            "/assets//etc/passwd",
            "/assets/fonts//a-1.woff2",
            "/assets/out.txt",
            "/assets/.hidden",
            "/assets/fonts",
            "/assets/missing.js",
            "/.packages.json",
            "/secret.txt",
        ] {
            let refused = client.get(path).await;
            assert_eq!(refused.status, StatusCode::NOT_FOUND, "{path}");
            assert_ne!(refused.text(), "secret", "{path}");
        }
        assert_eq!(client.get("/assets/in.js").await.text(), "export {}");
        // A backslash can't be sent in a URI, so it is checked where the path is.
        assert!(!plain("..\\..\\secret.txt"));
        assert!(!plain("fonts\\a-1.woff2"));
        assert!(plain("fonts/a-1.woff2"));
    }

    #[test]
    fn a_folder_without_its_page_is_refused_and_says_why() {
        let scratch = Scratch::new();
        let dist = scratch.0.join("empty");
        let missing = WebRoot::new(&dist).unwrap_err().to_string();
        assert!(missing.contains("the app's folder"), "{missing}");
        std::fs::create_dir_all(&dist).unwrap();
        let empty = WebRoot::new(&dist).unwrap_err().to_string();
        assert!(empty.contains("holds no index.html"), "{empty}");
        let built = app(&scratch);
        assert_eq!(
            WebRoot::new(&built).unwrap().path(),
            built.canonicalize().unwrap()
        );
    }

    #[test]
    fn each_type_comes_from_the_extension() {
        for (name, kind) in [
            ("a.html", "text/html; charset=utf-8"),
            ("a.js", "text/javascript; charset=utf-8"),
            ("a.mjs", "text/javascript; charset=utf-8"),
            ("a.css", "text/css; charset=utf-8"),
            ("a.json", "application/json"),
            ("a.js.map", "application/json"),
            ("a.svg", "image/svg+xml"),
            ("a.png", "image/png"),
            ("a.jpg", "image/jpeg"),
            ("a.jpeg", "image/jpeg"),
            ("a.webp", "image/webp"),
            ("a.ico", "image/x-icon"),
            ("a.woff2", "font/woff2"),
            ("a.woff", "font/woff"),
            ("a.wasm", "application/wasm"),
            ("a.txt", "text/plain; charset=utf-8"),
            ("a", "application/octet-stream"),
            ("a.unknown", "application/octet-stream"),
        ] {
            assert_eq!(type_of(Path::new(name)), kind, "{name}");
        }
    }
}
