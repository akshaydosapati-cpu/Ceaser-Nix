use super::privacy::{CaptureScope, WindowIdentity};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaKind {
    Screen,
    Audio,
    Window,
    DesktopInput,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disclosure {
    pub media: Vec<MediaKind>,
    pub scope: CaptureScope,
    pub destination: String,
    pub mode: String,
    pub purpose: String,
    pub version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsentDecision {
    Granted(u64),
    Denied,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsentError {
    Unavailable,
    InvalidDisclosure,
    Revoked,
}

pub trait ConsentService {
    fn request(&mut self, disclosure: Disclosure) -> Result<ConsentDecision, ConsentError>;
    fn covers(&self, disclosure: &Disclosure) -> bool;
    fn revoke(&mut self);
}

#[derive(Default)]
pub struct DenyingConsentService {
    grants: Vec<(Disclosure, u64)>,
    next_id: u64,
    auto_grant_for_tests: bool,
}

impl DenyingConsentService {
    pub fn deny() -> Self {
        Self::default()
    }

    pub fn grant_for_tests(disclosure: Disclosure) -> (Self, u64) {
        let mut service = Self {
            auto_grant_for_tests: true,
            ..Default::default()
        };
        let id = 1;
        service.grants.push((disclosure, id));
        (service, id)
    }
}

impl ConsentService for DenyingConsentService {
    fn request(&mut self, disclosure: Disclosure) -> Result<ConsentDecision, ConsentError> {
        if disclosure.destination.trim().is_empty()
            || disclosure.media.is_empty()
            || disclosure.purpose.trim().is_empty()
        {
            return Err(ConsentError::InvalidDisclosure);
        }
        if !self.auto_grant_for_tests {
            return Ok(ConsentDecision::Denied);
        }
        self.next_id = self.next_id.wrapping_add(1);
        let id = self.next_id.max(1);
        self.grants.push((disclosure, id));
        Ok(ConsentDecision::Granted(id))
    }

    fn covers(&self, disclosure: &Disclosure) -> bool {
        self.grants.iter().any(|(grant, _)| {
            grant.destination == disclosure.destination
                && grant.scope == disclosure.scope
                && grant.media == disclosure.media
                && grant.mode == disclosure.mode
                && grant.purpose == disclosure.purpose
                && grant.version == disclosure.version
        })
    }

    fn revoke(&mut self) {
        self.grants.clear();
    }
}

pub fn window_scope(hwnd: isize) -> CaptureScope {
    CaptureScope::Target(WindowIdentity::Hwnd(hwnd))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_consent_denies_and_new_recipient_requires_request() {
        let disclosure = Disclosure {
            media: vec![MediaKind::Screen],
            scope: CaptureScope::Screen,
            destination: "local-brain".into(),
            mode: "dry-run".into(),
            purpose: "task".into(),
            version: 1,
        };
        let mut service = DenyingConsentService::deny();
        assert_eq!(service.request(disclosure.clone()).unwrap(), ConsentDecision::Denied);
        assert!(!service.covers(&disclosure));

        let (mut granted, id) = DenyingConsentService::grant_for_tests(disclosure.clone());
        assert_eq!(
            granted.request(disclosure.clone()).unwrap(),
            ConsentDecision::Granted(id)
        );
        assert!(granted.covers(&disclosure));
        granted.revoke();
        assert!(!granted.covers(&disclosure));
    }

    #[test]
    fn malformed_disclosure_is_rejected() {
        let mut service = DenyingConsentService::deny();
        assert_eq!(
            service.request(Disclosure {
                media: vec![],
                scope: CaptureScope::Screen,
                destination: "".into(),
                mode: "dry-run".into(),
                purpose: "".into(),
                version: 1,
            }),
            Err(ConsentError::InvalidDisclosure)
        );
    }
}
