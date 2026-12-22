//! [`Mailer`] on an SMTP relay of the deployment (RFC 5321), without TLS or a login:
//! Mailpit in the desktop launcher, a local relay elsewhere.

use std::fmt::Write as _;
use std::time::Duration;

use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chrono::Utc;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use uuid::Uuid;

use crate::config::MailConfig;
use crate::domain::mail::Mail;
use crate::domain::ports::{MailError, Mailer};

/// For the whole conversation.
const TIMEOUT: Duration = Duration::from_secs(20);
/// Longest reply that is read.
const REPLY_MAX: u64 = 8 * 1024;
/// Characters per line of a base64 body (RFC 2045).
const LINE: usize = 76;
/// Bytes of a subject per encoded word, which may have 75 characters (RFC 2047).
const WORD: usize = 45;

/// See the module.
pub struct SmtpMailer(pub MailConfig);

fn unreachable(err: &std::io::Error) -> MailError {
    MailError {
        reason: format!("mail relay: {}", err.kind()),
        permanent: false,
    }
}

/// Reads a reply and checks its code, which may span lines (`250-…`, then `250 …`).
async fn expect<R: AsyncBufRead + Unpin>(relay: &mut R, wanted: u16) -> Result<(), MailError> {
    let mut reply = relay.take(REPLY_MAX);
    loop {
        let mut line = String::new();
        let read = reply.read_line(&mut line).await;
        if read.map_err(|err| unreachable(&err))? == 0 {
            return Err(MailError {
                reason: "mail relay: hung up".to_owned(),
                permanent: false,
            });
        }
        let code = line.get(..3).and_then(|code| code.parse::<u16>().ok());
        if line.as_bytes().get(3) == Some(&b'-') {
            continue;
        }
        if code == Some(wanted) {
            return Ok(());
        }
        // The code only: the text may repeat the address. 5xx: do not try again.
        let code = code.unwrap_or_default();
        return Err(MailError {
            reason: format!("mail relay: refused with {code}"),
            permanent: (500..600).contains(&code),
        });
    }
}

/// The message with its headers. Subject and text are encoded, so nothing in them can end
/// a header or the message.
fn message(mail: &Mail, from: &str) -> String {
    let domain = from.split_once('@').map_or("votehub", |(_, domain)| domain);
    let mut text = format!(
        "From: VoteHub <{from}>\r\n\
         To: <{to}>\r\n\
         Subject: {subject}\r\n\
         Date: {date}\r\n\
         Message-ID: <{id}@{domain}>\r\n\
         Auto-Submitted: auto-generated\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\
         Content-Transfer-Encoding: base64\r\n\r\n",
        to = mail.to,
        subject = encoded_words(&mail.subject),
        date = Utc::now().to_rfc2822(),
        id = Uuid::new_v4(),
    );
    let mut body = STANDARD.encode(mail.text.replace('\n', "\r\n"));
    while !body.is_empty() {
        let rest = body.split_off(body.len().min(LINE));
        text.push_str(&body);
        text.push_str("\r\n");
        body = rest;
    }
    text
}

/// A header text as encoded words, one per line, none of them splitting a character.
fn encoded_words(text: &str) -> String {
    let mut words = vec![String::new()];
    for c in text.chars() {
        if words
            .last()
            .is_some_and(|word| word.len() + c.len_utf8() > WORD)
        {
            words.push(String::new());
        }
        if let Some(word) = words.last_mut() {
            word.push(c);
        }
    }
    let mut header = String::new();
    for (index, word) in words.iter().enumerate() {
        let gap = if index == 0 { "" } else { "\r\n " };
        // Writing to a string does not fail.
        write!(header, "{gap}=?utf-8?B?{}?=", STANDARD.encode(word)).ok();
    }
    header
}

impl SmtpMailer {
    async fn converse(&self, mail: &Mail) -> Result<(), MailError> {
        let config = &self.0;
        let stream = TcpStream::connect((config.host.as_str(), config.port))
            .await
            .map_err(|err| unreachable(&err))?;
        let mut relay = BufReader::new(stream);
        expect(&mut relay, 220).await?;
        for (command, wanted) in [
            ("EHLO votehub\r\n".to_owned(), 250),
            (format!("MAIL FROM:<{}>\r\n", config.from), 250),
            (format!("RCPT TO:<{}>\r\n", mail.to), 250),
            ("DATA\r\n".to_owned(), 354),
            // No line of the message starts with a dot.
            (format!("{}.\r\n", message(mail, &config.from)), 250),
        ] {
            let sent = relay.get_mut().write_all(command.as_bytes()).await;
            sent.map_err(|err| unreachable(&err))?;
            expect(&mut relay, wanted).await?;
        }
        // The mail is taken over; a relay that hangs up now changes nothing.
        relay.get_mut().write_all(b"QUIT\r\n").await.ok();
        Ok(())
    }
}

#[async_trait]
impl Mailer for SmtpMailer {
    async fn send(&self, mail: &Mail) -> Result<(), MailError> {
        tokio::time::timeout(TIMEOUT, self.converse(mail))
            .await
            .unwrap_or_else(|_| {
                Err(MailError {
                    reason: "mail relay: no answer in time".to_owned(),
                    permanent: false,
                })
            })
    }
}

#[cfg(test)]
#[path = "smtp_tests.rs"]
mod smtp_tests;
