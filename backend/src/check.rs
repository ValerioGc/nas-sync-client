//! Step-by-step check of the link to the NAS, and the network lookups it shares with the client.

use crate::error::ClientError;
use serde::Serialize;
use std::{
    io,
    net::{IpAddr, SocketAddr},
    time::Duration,
};
use tokio::net::{lookup_host, TcpStream};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Step {
    Address,
    Gateway,
    Pairing,
    Engine,
    Port,
    Link,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Passed,
    Failed,
    Skipped,
}

/// Result of a step, with a technical detail that is not translated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Check {
    pub step: Step,
    pub outcome: Outcome,
    pub error: Option<ClientError>,
    pub detail: String,
}

impl Check {
    pub fn passed(step: Step, detail: impl Into<String>) -> Self {
        Self {
            step,
            outcome: Outcome::Passed,
            error: None,
            detail: detail.into(),
        }
    }

    pub fn failed(step: Step, error: ClientError, detail: impl Into<String>) -> Self {
        Self {
            step,
            outcome: Outcome::Failed,
            error: Some(error),
            detail: detail.into(),
        }
    }

    pub fn skipped(step: Step) -> Self {
        Self {
            step,
            outcome: Outcome::Skipped,
            error: None,
            detail: String::new(),
        }
    }

    pub fn of(step: Step, result: Result<(), ClientError>, detail: impl Into<String>) -> Self {
        match result {
            Ok(()) => Self::passed(step, detail),
            Err(error) => Self::failed(step, error, detail),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    pub checks: Vec<Check>,
    /// Whether a sync is active. The NAS keeps the sync port closed without one.
    pub active: bool,
    pub log: String,
}

fn link_local(address: &SocketAddr) -> bool {
    matches!(address.ip(), IpAddr::V6(ip) if ip.is_unicast_link_local())
}

/// The addresses of `host` from the resolver of the system, in a stable order. Link-local ones
/// are left out while there is another.
pub async fn resolve(host: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    let mut addresses: Vec<SocketAddr> =
        tokio::time::timeout(CONNECT_TIMEOUT, lookup_host((host, port)))
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??
            .collect();
    addresses.sort_unstable();
    addresses.dedup();
    if addresses.iter().any(|address| !link_local(address)) {
        addresses.retain(|address| !link_local(address));
    }
    if addresses.is_empty() {
        return Err(io::Error::from(io::ErrorKind::NotFound));
    }
    Ok(addresses)
}

/// Opens a connection to the first address that answers, and says why when none does.
pub async fn reach(addresses: &[SocketAddr]) -> Result<SocketAddr, String> {
    let mut reasons = Vec::new();
    for address in addresses {
        match tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(address)).await {
            Ok(Ok(_)) => return Ok(*address),
            Ok(Err(error)) => reasons.push(format!("{address}: {error}")),
            Err(_) => reasons.push(format!("{address}: no answer")),
        }
    }
    Err(reasons.join(", "))
}

#[cfg(test)]
#[path = "../tests/check/mod.rs"]
mod tests;
