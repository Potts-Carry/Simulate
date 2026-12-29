//! Files that the browser keeps for the page between visits (Cache API).

use js_sys::{Array, Uint8Array};
use sim_navdata::TileTransport;
use sim_navdata::browser::BrowserTransport;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Cache, Request, Response};

/// The files that are kept under one name.
///
/// A browser may refuse to keep anything, for example in a private window. Then every file is
/// fetched again, and nothing else changes.
pub struct KeptFiles(Option<Cache>);

impl KeptFiles {
    /// Opens the files that are kept under `name`.
    pub async fn open(name: &str) -> Self {
        Self(Self::cache(name).await)
    }

    async fn cache(name: &str) -> Option<Cache> {
        let caches = web_sys::window()?.caches().ok()?;
        let cache = JsFuture::from(caches.open(name)).await.ok()?;
        cache.dyn_into().ok()
    }

    /// What `read` makes of the file at `url`: of the kept one, or else of a new one, which is then
    /// kept.
    ///
    /// Only a file that `read` takes is kept, so that a wrong answer of a server does not stay.
    ///
    /// # Errors
    ///
    /// Says why there is no file, or why `read` does not take the new one.
    pub async fn read<T>(
        &self,
        url: &str,
        read: impl Fn(Vec<u8>) -> Result<T, String>,
    ) -> Result<T, String> {
        if let Some(kept) = self.kept(url).await
            && let Ok(file) = read(kept)
        {
            return Ok(file);
        }
        let bytes = fetch(url).await?;
        let copy = self.0.as_ref().map(|_| Uint8Array::from(bytes.as_slice()));
        let file = read(bytes)?;
        if let Some((cache, copy)) = self.0.as_ref().zip(copy)
            && let Ok(answer) = Response::new_with_opt_buffer_source(Some(&copy))
        {
            // Without room for it the file is fetched again next time.
            JsFuture::from(cache.put_with_str(url, &answer)).await.ok();
        }
        Ok(file)
    }

    async fn kept(&self, url: &str) -> Option<Vec<u8>> {
        let cache = self.0.as_ref()?;
        let found = JsFuture::from(cache.match_with_str(url)).await.ok()?;
        let answer: Response = found.dyn_into().ok()?;
        let buffer = JsFuture::from(answer.array_buffer().ok()?).await.ok()?;
        Some(Uint8Array::new(&buffer).to_vec())
    }

    /// Drops every file but those at `urls`.
    pub async fn keep_only(&self, urls: &[String]) {
        let Some(cache) = &self.0 else { return };
        let Ok(requests) = JsFuture::from(cache.keys()).await else {
            return;
        };
        for request in Array::from(&requests) {
            if let Ok(request) = request.dyn_into::<Request>()
                && !urls.contains(&request.url())
            {
                JsFuture::from(cache.delete_with_request(&request))
                    .await
                    .ok();
            }
        }
    }
}

/// Gets the file at `url` from its server.
///
/// # Errors
///
/// Says why there is none.
pub async fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let answer = BrowserTransport
        .get(url)
        .await
        .map_err(|err| format!("no answer from {url}: {err}"))?;
    if answer.status != 200 {
        return Err(format!("HTTP {} from {url}", answer.status));
    }
    Ok(answer.body)
}
