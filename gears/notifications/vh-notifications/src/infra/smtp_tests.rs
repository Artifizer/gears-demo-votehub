use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

use super::{SmtpMailer, encoded_words, message};
use crate::config::MailConfig;
use crate::domain::mail::Mail;
use crate::domain::ports::Mailer;

fn mail() -> Mail {
    Mail {
        to: "maya@example.org".to_owned(),
        subject: "Vote now: B\u{fc}cherei\r\nBcc: all@example.org".to_owned(),
        text: "Hello,\n.\nVote!\n".to_owned(),
    }
}

/// A relay that answers `recipient` to `RCPT TO` and gives back what it was told.
async fn relay(recipient: &'static str) -> (SmtpMailer, tokio::task::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let told = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut stream = BufReader::new(stream);
        stream.write_all(b"220 ready\r\n").await.unwrap();
        let mut told = Vec::new();
        let mut in_data = false;
        loop {
            let mut line = String::new();
            if stream.read_line(&mut line).await.unwrap_or_default() == 0 {
                return told;
            }
            let answer = match line.trim_end() {
                "." => "250 taken",
                _ if in_data => "",
                "DATA" => "354 go on",
                "EHLO votehub" => "250-relay\r\n250 SIZE 1000",
                line if line.starts_with("RCPT") => recipient,
                _ => "250 ok",
            };
            in_data = !answer.starts_with("250") && (in_data || answer.starts_with("354"));
            told.push(line.trim_end().to_owned());
            if !answer.is_empty() {
                let answer = format!("{answer}\r\n");
                stream.write_all(answer.as_bytes()).await.unwrap();
            }
        }
    });
    let config = MailConfig {
        host: "127.0.0.1".to_owned(),
        port,
        from: "votes@example.org".to_owned(),
    };
    (SmtpMailer(config), told)
}

#[tokio::test]
async fn a_mail_is_handed_over() {
    let (mailer, told) = relay("250 ok").await;
    mailer.send(&mail()).await.unwrap();
    let told = told.await.unwrap();
    let start = [
        "EHLO votehub",
        "MAIL FROM:<votes@example.org>",
        "RCPT TO:<maya@example.org>",
        "DATA",
    ];
    assert_eq!(told[..4], start);
    assert_eq!(told[told.len() - 2..], [".", "QUIT"]);
    assert!(!told.iter().any(|line| line.starts_with("Bcc")));
}

#[tokio::test]
async fn a_refused_recipient_is_final_and_a_busy_relay_is_not() {
    for (answer, permanent) in [("550 no such user", true), ("451 busy", false)] {
        let (mailer, told) = relay(answer).await;
        let err = mailer.send(&mail()).await.unwrap_err();
        assert_eq!(err.permanent, permanent);
        assert!(!err.reason.contains("user"), "{}", err.reason);
        drop(mailer);
        told.await.unwrap();
    }
    let nobody = SmtpMailer(MailConfig {
        host: "127.0.0.1".to_owned(),
        port: 1,
        from: "votes@example.org".to_owned(),
    });
    assert!(!nobody.send(&mail()).await.unwrap_err().permanent);
}

#[test]
fn subject_and_text_survive_the_encoding() {
    let long = "Wahl der B\u{fc}cherei \u{2014} ".repeat(8);
    let header = encoded_words(&long);
    let mut decoded = Vec::new();
    for line in header.split("\r\n ") {
        assert!(line.len() <= 75, "{line}");
        let word = line.strip_prefix("=?utf-8?B?").unwrap();
        let word = STANDARD.decode(word.strip_suffix("?=").unwrap()).unwrap();
        decoded.push(String::from_utf8(word).unwrap());
    }
    assert_eq!(decoded.concat(), long);

    let sent = message(&mail(), "votes@example.org");
    let (_, body) = sent.split_once("\r\n\r\n").unwrap();
    let body = STANDARD.decode(body.replace("\r\n", "")).unwrap();
    assert_eq!(body, b"Hello,\r\n.\r\nVote!\r\n");
}
