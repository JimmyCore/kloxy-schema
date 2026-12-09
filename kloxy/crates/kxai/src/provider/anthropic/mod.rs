//! Anthropic Messages API over raw HTTP (there is no official Rust SDK).

mod reply;
mod request;
mod stream;
#[cfg(test)]
mod tests;

use super::http::{self, Resp};
use super::{run_stream, Backend, Delta, LlmError};
use crate::chat::{ChatReply, ChatRequest};
use crate::config::ProviderKind;
use reply::parse;
use request::body;
use serde_json::json;
use stream::Stream;

const API_VERSION: &str = "2026-10-21";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
/// Page fetch in the basic version (models without dynamic filtering)
const WEB_FETCH_BETA: &str = "web-fetch-2025-09-10";
const KIND: ProviderKind = ProviderKind::Anthropic;

pub(crate) struct Anthropic {
    pub base: String,
    pub key: String,
}

/// Variants of a request that an account or model may reject; on a
/// rejection the request is repeated without it or in the simpler form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Variant {
    /// server-side fallback on rejection
    pub fallbacks: bool,
    /// web search/fetch in the basic version (without dynamic filtering)
    pub basic_web: bool,
}

impl Variant {
    fn first(req: &ChatRequest) -> Self {
        // The server-side fallback is the default; Haiku has none, and
        // dynamic filtering of web search is only offered by the large models.
        let haiku = req.model.contains("haiku");
        Variant { fallbacks: !haiku, basic_web: haiku }
    }

    /// Next attempt after an error, or None.
    fn retry(self, req: &ChatRequest, e: &LlmError) -> Option<Self> {
        if e.status != 400 {
            return None;
        }
        let m = e.message.to_lowercase();
        if self.fallbacks && m.contains("fallback") {
            return Some(Variant { fallbacks: false, ..self });
        }
        if req.web.any() && !self.basic_web && (m.contains("web_search") || m.contains("web_fetch") || m.contains("tools.")) {
            return Some(Variant { basic_web: true, ..self });
        }
        None
    }
}

impl Backend for Anthropic {
    fn complete(&self, req: &ChatRequest) -> Result<ChatReply, LlmError> {
        let mut v = Variant::first(req);
        loop {
            match self.post(req, v) {
                Err(e) => match v.retry(req, &e) {
                    Some(n) => v = n,
                    None => return Err(e),
                },
                r => return r,
            }
        }
    }

    fn stream(&self, req: &ChatRequest, on_delta: &mut dyn FnMut(Delta)) -> Result<ChatReply, LlmError> {
        let mut v = Variant::first(req);
        // HTTP errors come before the stream, so a retry has not sent anything to `on_delta` yet
        loop {
            match self.post_stream(req, v, &mut *on_delta) {
                Err(e) => match v.retry(req, &e) {
                    Some(n) => v = n,
                    None => return Err(e),
                },
                r => return r,
            }
        }
    }

    fn list_models(&self) -> Result<Vec<String>, LlmError> {
        let r = http::get(&format!("{}/models?limit=100", self.base), &[("x-api-key", &self.key), ("anthropic-version", API_VERSION)])?;
        if r.status != 200 {
            return Err(http::error_of(&r));
        }
        Ok(http::model_ids(&r.json))
    }
}

impl Anthropic {
    fn headers(&self, req: &ChatRequest, v: Variant) -> Vec<(String, String)> {
        let mut headers = vec![("x-api-key".to_string(), self.key.clone()), ("anthropic-version".to_string(), API_VERSION.to_string())];
        let mut betas = Vec::new();
        if v.fallbacks {
            betas.push(FALLBACK_BETA);
        }
        if v.basic_web && req.web.fetch {
            betas.push(WEB_FETCH_BETA);
        }
        if !betas.is_empty() {
            headers.push(("anthropic-beta".into(), betas.join(",")));
        }
        headers
    }

    fn post_stream(&self, req: &ChatRequest, v: Variant, on_delta: &mut dyn FnMut(Delta)) -> Result<ChatReply, LlmError> {
        let mut b = body(req, v);
        b["stream"] = json!(true);
        let h = self.headers(req, v);
        let h: Vec<(&str, &str)> = h.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        run_stream(&format!("{}/messages", self.base), &h, &b, Stream::default(), parse, on_delta)
    }

    fn post(&self, req: &ChatRequest, v: Variant) -> Result<ChatReply, LlmError> {
        let h = self.headers(req, v);
        let headers: Vec<(&str, &str)> = h.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        let r: Resp = http::post(&format!("{}/messages", self.base), &headers, &body(req, v))?;
        if r.status != 200 {
            return Err(http::error_of(&r));
        }
        Ok(parse(&r.json))
    }
}
