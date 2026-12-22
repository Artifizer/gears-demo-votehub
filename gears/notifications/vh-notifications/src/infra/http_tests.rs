use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::HttpOutbound;
use crate::domain::ports::{Outbound, Request};

fn request(url: &str) -> Request {
    Request {
        url: url.to_owned(),
        headers: vec![("webhook-id", "1".to_owned())],
        body: r#"{"a":1}"#.to_owned(),
    }
}

/// An endpoint that answers one request with `answer`, and what it was asked.
async fn endpoint(answer: &'static str) -> (String, tokio::task::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let asked = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut read = Vec::new();
        while !read.ends_with(b"}") {
            assert_ne!(stream.read_buf(&mut read).await.unwrap(), 0);
        }
        stream.write_all(answer.as_bytes()).await.unwrap();
        String::from_utf8(read).unwrap()
    });
    (origin, asked)
}

#[tokio::test]
async fn a_trusted_endpoint_is_called_and_redirects_are_not_followed() {
    let redirect =
        "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\n\r\n";
    let (origin, asked) = endpoint(redirect).await;
    let outbound = HttpOutbound::new(vec![origin.clone()]).unwrap();
    let answer = outbound.post(request(&format!("{origin}/votes"))).await;
    assert_eq!(answer, Ok(302));
    let asked = asked.await.unwrap();
    assert!(asked.starts_with("POST /votes HTTP/1.1\r\n"), "{asked}");
    let headers = asked.to_lowercase();
    assert!(headers.contains("webhook-id: 1\r\n"));
    assert!(headers.contains("content-type: application/json\r\n"));
    assert!(asked.ends_with(r#"{"a":1}"#));
}

#[tokio::test]
async fn internal_addresses_and_names_are_not_called() {
    let outbound = HttpOutbound::new(Vec::new()).unwrap();
    for url in [
        "https://127.0.0.1:1/",
        "https://[::1]:1/",
        "https://localhost:1/",
        "http://hooks.example.com/",
    ] {
        let answer = outbound.post(request(url)).await;
        let reason = answer.unwrap_err();
        assert!(!reason.contains(url), "{reason}");
    }
}
