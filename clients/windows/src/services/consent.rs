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
    grants: Vec<(Disclosure, u64, u64)>,
    now_ms: u64,
}

impl DenyingConsentService {
    pub fn deny() -> Self {
        Self::default()
    }

    #[cfg(test)]
    pub fn grant_for_tests(disclosure: Disclosure) -> (Self, u64) {
        let mut service = Self::default();
        let id = 1;
        service.grants.push((disclosure, id, u64::MAX));
        (service, id)
    }

    #[cfg(test)]
    pub fn grant_for_tests_until(disclosure: Disclosure, expires_at_ms: u64) -> (Self, u64) {
        let mut service = Self::default();
        let id = 1;
        service.grants.push((disclosure, id, expires_at_ms));
        (service, id)
    }

    #[cfg(test)]
    pub fn set_now_for_tests(&mut self, now_ms: u64) {
        self.now_ms = now_ms;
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
        Ok(ConsentDecision::Denied)
    }

    fn covers(&self, disclosure: &Disclosure) -> bool {
        self.grants.iter().any(|(grant, _, expires_at_ms)| {
            self.now_ms < *expires_at_ms
                && grant.destination == disclosure.destination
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

    fn disclosure() -> Disclosure {
        Disclosure {
            media: vec![MediaKind::Screen],
            scope: CaptureScope::Screen,
            destination: "local-brain".into(),
            mode: "dry-run".into(),
            purpose: "task".into(),
            version: 1,
        }
    }

    #[test]
    fn default_consent_denies_and_revoke_is_persistent() {
        let mut service = DenyingConsentService::deny();
        let disclosure = disclosure();
        assert_eq!(service.request(disclosure.clone()).unwrap(), ConsentDecision::Denied);
        assert_eq!(service.request(disclosure.clone()).unwrap(), ConsentDecision::Denied);
        assert!(!service.covers(&disclosure));

        let (mut granted, id) = DenyingConsentService::grant_for_tests(disclosure.clone());
        assert_eq!(id, 1);
        assert_eq!(granted.request(disclosure.clone()).unwrap(), ConsentDecision::Denied);
        assert!(granted.covers(&disclosure));
        granted.revoke();
        assert!(!granted.covers(&disclosure));
        assert_eq!(granted.request(disclosure).unwrap(), ConsentDecision::Denied);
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

    #[test]
    fn test_grant_expiry_is_fail_closed() {
        let disclosure = disclosure();
        let (mut service, id) = DenyingConsentService::grant_for_tests_until(disclosure.clone(), 10);
        assert_eq!(id, 1);
        service.set_now_for_tests(9);
        assert!(service.covers(&disclosure));
        service.set_now_for_tests(10);
        assert!(!service.covers(&disclosure));
        service.revoke();
        assert!(!service.covers(&disclosure));
    }
}
