//! mail.tm temporary email API — monolithic example for the Rust Playground.
//!
//! Paste into https://play.rust-lang.org and add these dependencies via
//! "Tools → Add dependency": reqwest (features: blocking, json), serde (derive), serde_json.
//!
//! Reference: https://api.mail.tm/docs.jsonld (Hydra / JSON-LD API documentation)

use serde::{Deserialize, Serialize};
use std::error::Error;

const BASE: &str = "https://api.mail.tm";

// ---------------------------------------------------------------------------
// Hydra / JSON-LD models (per https://api.mail.tm/docs.jsonld)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct Domain {
    #[serde(rename = "@id")]
    id: Option<String>,
    domain: String,
    #[serde(rename = "isActive")]
    is_active: Option<bool>,
}

/// Hydra collection wrapper: {"hydra:member": [...], "hydra:totalItems": n}
#[derive(Debug, Deserialize)]
struct HydraCollection<T> {
    #[serde(rename = "hydra:member")]
    member: Vec<T>,
    #[serde(rename = "hydra:totalItems")]
    total_items: Option<u64>,
}

#[derive(Debug, Serialize)]
struct NewAccount<'a> {
    address: &'a str,
    password: &'a str,
}

/// POST /token response
#[derive(Debug, Deserialize)]
struct TokenResponse {
    token: String,
    id: String,
}

/// GET /me response (#Account)
#[derive(Debug, Deserialize)]
struct Account {
    #[serde(rename = "@id")]
    id: String,
    address: String,
    quota: u64,
    used: u64,
    #[serde(rename = "isDisabled")]
    is_disabled: bool,
    #[serde(rename = "isDeleted")]
    is_deleted: bool,
    #[serde(rename = "createdAt")]
    created_at: String,
}

/// #Message resource — `from`/`to` are arrays of {"address", "name"} objects
#[derive(Debug, Deserialize)]
struct Message {
    #[serde(rename = "@id")]
    id: String,
    msgid: Option<String>,
    subject: Option<String>,
    intro: Option<String>,
    seen: bool,
    #[serde(rename = "hasAttachments")]
    has_attachments: bool,
    size: u64,
    #[serde(rename = "createdAt")]
    created_at: String,
}

#[derive(Debug, Serialize)]
struct SeenPatch {
    seen: bool,
}

/// RFC 7807-style error body (hydra:Error / ConstraintViolationList)
#[derive(Debug, Deserialize)]
struct ApiError {
    #[serde(rename = "type")]
    error_type: Option<String>,
    title: Option<String>,
    detail: Option<String>,
    status: Option<u64>,
}

// ---------------------------------------------------------------------------
// Tiny client
// ---------------------------------------------------------------------------

struct MailTm {
    client: reqwest::blocking::Client,
    token: Option<String>,
}

impl MailTm {
    fn new() -> Self {
        MailTm {
            client: reqwest::blocking::Client::new(),
            token: None,
        }
    }

    fn authed(&self) -> reqwest::blocking::RequestBuilder {
        let mut rb = self.client.get(format!("{BASE}/me"));
        rb = rb.bearer_auth(self.token.as_deref().unwrap_or_default());
        rb
    }

    /// GET /domains — list available email domains (#Domain collection)
    fn domains(&self) -> Result<Vec<Domain>, Box<dyn Error>> {
        let coll: HydraCollection<Domain> = self
            .client
            .get(format!("{BASE}/domains"))
            .send()?
            .json()?;
        Ok(coll.member)
    }

    /// POST /accounts — create an account (#Account CreateAction)
    fn create_account(&self, address: &str, password: &str) -> Result<(), Box<dyn Error>> {
        let resp = self
            .client
            .post(format!("{BASE}/accounts"))
            .json(&NewAccount { address, password })
            .send()?;
        if !resp.status().is_success() {
            let err: ApiError = resp.json().unwrap_or(ApiError {
                error_type: None,
                title: Some("unknown".into()),
                detail: None,
                status: None,
            });
            return Err(format!(
                "create_account failed: {} — {}",
                err.title.unwrap_or_default(),
                err.detail.unwrap_or_default()
            )
            .into());
        }
        Ok(())
    }

    /// POST /token — obtain a Bearer token
    fn login(&mut self, address: &str, password: &str) -> Result<(), Box<dyn Error>> {
        let body = serde_json::json!({ "address": address, "password": password });
        let tok: TokenResponse = self
            .client
            .post(format!("{BASE}/token"))
            .json(&body)
            .send()?
            .json()?;
        self.token = Some(tok.token);
        Ok(())
    }

    /// GET /me — current account (#Account)
    fn me(&self) -> Result<Account, Box<dyn Error>> {
        Ok(self.authed().send()?.json()?)
    }

    /// GET /messages — list messages (#Message collection)
    fn messages(&self) -> Result<Vec<Message>, Box<dyn Error>> {
        let mut rb = self.client.get(format!("{BASE}/messages"));
        rb = rb.bearer_auth(self.token.as_deref().unwrap_or_default());
        let coll: HydraCollection<Message> = rb.send()?.json()?;
        Ok(coll.member)
    }

    /// Build a message URL: ids from the API are full @id paths like "/messages/<uuid>"
    fn msg_url(&self, id: &str) -> String {
        if id.starts_with('/') {
            format!("{BASE}{id}")
        } else {
            format!("{BASE}/messages/{id}")
        }
    }

    /// GET /messages/{id} — retrieve one message
    fn message(&self, id: &str) -> Result<serde_json::Value, Box<dyn Error>> {
        let mut rb = self.client.get(self.msg_url(id));
        rb = rb.bearer_auth(self.token.as_deref().unwrap_or_default());
        Ok(rb.send()?.json()?)
    }

    /// PATCH /messages/{id} — update a message (e.g. mark seen)
    fn mark_seen(&self, id: &str) -> Result<(), Box<dyn Error>> {
        let mut rb = self
            .client
            .patch(self.msg_url(id))
            .json(&SeenPatch { seen: true });
        rb = rb.bearer_auth(self.token.as_deref().unwrap_or_default());
        rb.send()?;
        Ok(())
    }

    /// GET /messages/{id}/source — raw message source (#Source)
    fn source(&self, id: &str) -> Result<String, Box<dyn Error>> {
        let mut rb = self.client.get(format!("{}/source", self.msg_url(id)));
        rb = rb.bearer_auth(self.token.as_deref().unwrap_or_default());
        Ok(rb.send()?.text()?)
    }

    /// DELETE /accounts/{id} — delete the account
    fn delete_account(&self, id: &str) -> Result<(), Box<dyn Error>> {
        let mut rb = self
            .client
            .delete(format!("{BASE}{id}")) // @id is already a path like /accounts/<uuid>
            .bearer_auth(self.token.as_deref().unwrap_or_default());
        rb.send()?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Demo: full lifecycle — domains → create account → token → me → messages
// ---------------------------------------------------------------------------

fn main() -> Result<(), Box<dyn Error>> {
    let mut api = MailTm::new();

    // 1. Pick an active domain
    let domains = api.domains()?;
    let domain = domains
        .iter()
        .find(|d| d.is_active.unwrap_or(false))
        .or(domains.first())
        .ok_or("no domains available")?;
    println!("domain: {}", domain.domain);

    // 2. Create an account (random local part so the playground run rarely collides)
    let local: String = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs()
        .to_string();
    let address = format!("playground-{local}@{}", domain.domain);
    let password = format!("pw-{local}");
    api.create_account(&address, &password)?;
    println!("created account: {address}");

    // 3. Token
    api.login(&address, &password)?;
    println!("logged in");

    // 4. Account info
    let me = api.me()?;
    println!("me: {} (quota {}/{})", me.address, me.used, me.quota);

    // 5. Inbox (empty until someone mails you — send something to {address} first)
    let msgs = api.messages()?;
    println!("{} message(s) in inbox", msgs.len());
    for m in &msgs {
        println!("  - [{}] {} — {}", if m.seen { "x" } else { " " }, m.id, m.subject.clone().unwrap_or_default());
    }

    // 6. Read / mark-seen / raw source of the newest message, if any
    if let Some(m) = msgs.first() {
        let full = api.message(&m.id)?;
        println!("full message: {full:#}");
        api.mark_seen(&m.id)?;
        let raw = api.source(&m.id)?;
        println!("raw source (first 200 chars): {}", &raw[..raw.len().min(200)]);
    }

    // 7. Clean up
    api.delete_account(&me.id)?;
    println!("account deleted");

    Ok(())
}
