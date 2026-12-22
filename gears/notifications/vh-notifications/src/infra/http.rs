//! [`Outbound`]: calls webhook endpoints directly.
//!
//! The platform's outbound gateway (OAGW) cannot be linked into the server yet (PG-01), so
//! the gear keeps to the public internet itself: names are resolved here and only public
//! addresses are connected to, redirects are not followed and no proxy is used.

use std::net::SocketAddr;
use std::time::Duration;

use async_trait::async_trait;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use reqwest::header::CONTENT_TYPE;
use reqwest::redirect::Policy;
use reqwest::{Client, Url};

use crate::domain::address::is_public;
use crate::domain::ports::{Outbound, Request};
use crate::domain::rules::is_trusted;

/// How long an endpoint may take to answer (VH-INT-002).
const TIMEOUT: Duration = Duration::from_secs(10);
const USER_AGENT: &str = "VoteHub-Webhooks/1";

/// See the module.
pub struct HttpOutbound {
    public: Client,
    trusted: Client,
    trusted_origins: Vec<String>,
}

/// Resolves names to public addresses only.
struct PublicOnly;

impl Resolve for PublicOnly {
    fn resolve(&self, name: Name) -> Resolving {
        Box::pin(async move {
            let found = tokio::net::lookup_host((name.as_str(), 0)).await?;
            let public: Vec<SocketAddr> = found.filter(|found| is_public(found.ip())).collect();
            if public.is_empty() {
                return Err("the name has no public address".into());
            }
            Ok(Box::new(public.into_iter()) as Addrs)
        })
    }
}

impl HttpOutbound {
    /// A client for public endpoints and the `trusted_origins` of the operator.
    ///
    /// # Errors
    /// No TLS on this system.
    pub fn new(trusted_origins: Vec<String>) -> anyhow::Result<Self> {
        let client = || {
            Client::builder()
                .no_proxy()
                .redirect(Policy::none())
                .timeout(TIMEOUT)
                .user_agent(USER_AGENT)
        };
        Ok(Self {
            public: client().https_only(true).dns_resolver(PublicOnly).build()?,
            trusted: client().build()?,
            trusted_origins,
        })
    }

    /// The client that may call `url`. A literal address passes no resolver, so it is
    /// checked here; it was when the webhook was stored, too.
    fn client(&self, url: &Url) -> Result<&Client, String> {
        if is_trusted(url, &self.trusted_origins) {
            return Ok(&self.trusted);
        }
        let host = url.host_str().unwrap_or_default();
        let literal = host.trim_matches(['[', ']']).parse();
        if literal.is_ok_and(|address| !is_public(address)) {
            return Err("not an address of the public internet".to_owned());
        }
        Ok(&self.public)
    }
}

/// Why there was no answer, without the URL: it may carry a token.
fn reason(err: &reqwest::Error) -> String {
    if err.is_timeout() {
        "no answer in time"
    } else if err.is_connect() {
        "no connection"
    } else {
        "the request failed"
    }
    .to_owned()
}

#[async_trait]
impl Outbound for HttpOutbound {
    async fn post(&self, request: Request) -> Result<u16, String> {
        let url = Url::parse(&request.url).map_err(|_| "not a URL".to_owned())?;
        let mut call = self
            .client(&url)?
            .post(url)
            .header(CONTENT_TYPE, "application/json");
        for (name, value) in request.headers {
            call = call.header(name, value);
        }
        let answer = call.body(request.body).send().await;
        // The body of the answer is never read.
        answer
            .map(|answer| answer.status().as_u16())
            .map_err(|err| reason(&err))
    }
}

#[cfg(test)]
#[path = "http_tests.rs"]
mod http_tests;
