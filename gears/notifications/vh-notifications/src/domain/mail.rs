//! The mails VoteHub sends (VH-NOT-002). Keycloak sends its own about accounts.

use chrono::{DateTime, Utc};
use toolkit_macros::domain_model;
use uuid::Uuid;

/// Which mail.
#[domain_model]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    /// The voting has begun.
    Invitation,
    /// The voting ends soon. Also sent to those who have voted: who took part is known to
    /// Ballot Box only (ADR-0006).
    Reminder,
    /// The results are released.
    Released,
}

impl Template {
    /// Its name in the contract and the database.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Invitation => "invitation",
            Self::Reminder => "reminder",
            Self::Released => "results_released",
        }
    }

    /// The template of a name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        [Self::Invitation, Self::Reminder, Self::Released]
            .into_iter()
            .find(|template| template.name() == name)
    }
}

/// What a mail is about.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    /// Which mail.
    pub template: Template,
    /// The election.
    pub election_id: Uuid,
    /// Its title.
    pub title: String,
    /// End of the voting.
    pub closes_at: DateTime<Utc>,
}

/// A mail to one user.
#[domain_model]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mail {
    /// Recipient address.
    pub to: String,
    /// Subject line.
    pub subject: String,
    /// Plain text.
    pub text: String,
}

/// Writes the mail, in words that fit an election, a poll and a survey, to `name` at `to`; `web_url` is the address of the web UI.
#[must_use]
pub fn compose(about: &Subject, to: &str, name: &str, web_url: &str) -> Mail {
    let Subject {
        template,
        election_id,
        title,
        closes_at,
    } = about;
    let web = web_url.trim_end_matches('/');
    let until = closes_at.format("%-d %B %Y, %H:%M UTC");
    let (subject, body) = match template {
        Template::Invitation => (
            format!("Open now: {title}"),
            format!(
                "you are invited to take part in \"{title}\". It closes on {until}.\n\n\
                 Take part: {web}/vote/{election_id}"
            ),
        ),
        Template::Reminder => (
            format!("Closes soon: {title}"),
            format!(
                "\"{title}\" closes on {until}.\n\n\
                 Take part: {web}/vote/{election_id}\n\n\
                 If you have taken part already, there is nothing left to do."
            ),
        ),
        Template::Released => (
            format!("Results: {title}"),
            format!(
                "the results of \"{title}\" are released.\n\n\
                 See them: {web}/me/results#{election_id}"
            ),
        ),
    };
    let text = format!(
        "Hello {name},\n\n{body}\n\n\
         VoteHub sends you this because you are on its voter list.\n"
    );
    Mail {
        to: to.to_owned(),
        subject,
        text,
    }
}

/// Whether `text` can stand as an address in an SMTP command.
#[must_use]
pub fn is_address(text: &str) -> bool {
    let is_plain = |c: char| c.is_ascii_graphic() && !matches!(c, '<' | '>' | ',' | ';' | '"');
    let parts: Vec<&str> = text.split('@').collect();
    text.len() <= 254
        && text.chars().all(is_plain)
        && matches!(parts.as_slice(), [local, domain] if !local.is_empty() && !domain.is_empty())
}

#[cfg(test)]
mod tests {
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    use super::{Subject, Template, compose, is_address};

    #[test]
    fn a_mail_names_the_election_and_links_to_it() {
        let election_id = Uuid::from_u128(7);
        for template in [Template::Invitation, Template::Reminder, Template::Released] {
            assert_eq!(Template::parse(template.name()), Some(template));
            let about = Subject {
                template,
                election_id,
                title: "Library board".to_owned(),
                closes_at: Utc.with_ymd_and_hms(2026, 5, 4, 16, 30, 0).unwrap(),
            };
            let mail = compose(&about, "maya@example.org", "Maya", "https://vote.example/");
            assert!(mail.subject.contains("Library board"));
            assert!(mail.text.starts_with("Hello Maya,\n"));
            let page = match template {
                Template::Released => format!("https://vote.example/me/results#{election_id}"),
                _ => format!("https://vote.example/vote/{election_id}"),
            };
            assert!(mail.text.contains(&page), "{}", mail.text);
            let has_end = mail.text.contains("4 May 2026, 16:30 UTC");
            assert_eq!(has_end, template != Template::Released);
        }
        assert_eq!(Template::parse("welcome"), None);
    }

    #[test]
    fn an_address_cannot_carry_an_smtp_command() {
        assert!(is_address("maya.chen+votes@example.org"));
        for wrong in [
            "",
            "maya",
            "maya@",
            "@example.org",
            "a@b@c",
            "a@b>\r\nDATA",
            "a b@c.d",
            "a@b,c@d",
        ] {
            assert!(!is_address(wrong), "{wrong:?}");
        }
    }
}
