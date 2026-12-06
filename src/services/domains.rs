use laravel::cache;
use laravel::http::client::{self, reqwest::Url};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

const BOOTSTRAP_URL: &str = "https://data.iana.org/rdap/dns.json";
const MAX_LOOKUPS: usize = 4;

#[derive(Serialize, Deserialize)]
struct Bootstrap {
    services: Vec<(Vec<String>, Vec<String>)>,
}

#[derive(Deserialize)]
struct Domain {
    #[serde(default)]
    events: Vec<Event>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Event {
    event_action: String,
    event_date: String,
}

pub enum DomainExpiry {
    Expires(Timestamp),
    NotApplicable,
}

pub async fn domain_expiry(url: &str) -> Result<DomainExpiry, String> {
    let url = Url::parse(url).map_err(|error| format!("Invalid URL: {error}"))?;
    let Some(host) = url.domain() else {
        return Ok(DomainExpiry::NotApplicable);
    };

    let host = host.trim_end_matches('.').to_lowercase();
    let labels: Vec<&str> = host.split('.').collect();
    let Some(tld) = labels.last().filter(|_| labels.len() >= 2) else {
        return Ok(DomainExpiry::NotApplicable);
    };

    let server = rdap_server(tld)
        .await?
        .ok_or_else(|| format!("No RDAP server is known for .{tld}"))?;

    for start in (0..labels.len() - 1).take(MAX_LOOKUPS) {
        let address = format!("{server}domain/{}", labels[start..].join("."));
        let exists = client::head(&address)
            .header("connection", "close")
            .accept("application/rdap+json, application/json")
            .timeout(15.seconds())
            .await
            .map_err(|error| format!("Could not reach {server}: {error}"))?;

        if exists.status() == 404 {
            continue;
        }

        if !exists.successful() {
            return Err(format!("{server} answered {}", exists.status()));
        }

        let response = client::get(&address)
            .accept("application/rdap+json, application/json")
            .ensure_successful()
            .timeout(15.seconds())
            .await
            .map_err(|error| format!("Could not reach {server}: {error}"))?;

        let domain: Domain = response
            .json()
            .map_err(|error| format!("Unreadable RDAP answer: {error}"))?;

        let event = domain
            .events
            .iter()
            .find(|event| event.event_action == "expiration")
            .ok_or_else(|| format!("The .{tld} registry does not publish expiry dates"))?;

        return event
            .event_date
            .parse()
            .map(DomainExpiry::Expires)
            .map_err(|error| format!("Unreadable expiry date {}: {error}", event.event_date));
    }

    Err(format!("{host} was not found in the .{tld} registry"))
}

async fn rdap_server(tld: &str) -> Result<Option<String>, String> {
    let bootstrap: Bootstrap = cache::remember("rdap:bootstrap", 24.hours(), async || {
        Ok(client::get(BOOTSTRAP_URL)
            .ensure_successful()
            .timeout(15.seconds())
            .await?
            .json()?)
    })
    .await
    .map_err(|error| format!("Could not load the RDAP server list: {error}"))?;

    let server = bootstrap
        .services
        .into_iter()
        .find(|(tlds, _)| tlds.iter().any(|candidate| candidate == tld))
        .and_then(|(_, servers)| servers.into_iter().find(|server| server.starts_with("https://")))
        .map(|server| {
            if server.ends_with('/') {
                server
            } else {
                format!("{server}/")
            }
        });

    Ok(server)
}
