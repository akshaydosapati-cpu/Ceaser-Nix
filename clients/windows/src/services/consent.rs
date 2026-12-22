use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsentDecision {
    Granted,
    Denied,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsentRequest {
    pub media: &'static str,
    pub scope: &'static str,
    pub recipient: String,
    pub purpose: &'static str,
}

#[derive(Debug, Clone)]
pub struct ConsentGrant {
    request: ConsentRequest,
    expires: Instant,
    revoked: bool,
}

impl Default for ConsentGrant {
    fn default() -> Self {
        ConsentGrant {
            request: ConsentRequest {
                media: "none",
                scope: "none",
                recipient: String::new(),
                purpose: "none",
            },
            expires: Instant::now(),
            revoked: true,
        }
    }
}

#[derive(Debug, Default)]
pub struct ConsentService {
    active: Option<ConsentGrant>,
}

impl ConsentService {
    pub fn request(&mut self, request: ConsentRequest) -> ConsentDecision {
        let grant = self.active.as_ref();
        match grant {
            Some(grant) if !grant.revoked && Instant::now() < grant.expires && grant.request == request => {
                ConsentDecision::Granted
            }
            _ => ConsentDecision::Denied,
        }
    }

    pub fn revoke(&mut self) {
        if let Some(grant) = self.active.as_mut() {
            grant.revoked = true;
        }
    }

    #[cfg(test)]
    pub(crate) fn test_fixture(request: ConsentRequest, ttl: Duration) -> ConsentGrant {
        ConsentGrant {
            request,
            expires: Instant::now() + ttl,
            revoked: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn install_test_fixture(&mut self, grant: ConsentGrant) {
        self.active = Some(grant);
    }
}
