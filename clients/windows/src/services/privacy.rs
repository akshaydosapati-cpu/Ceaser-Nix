#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowIdentity {
    Hwnd(isize),
    Process { pid: u32, start_time: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureScope {
    Screen,
    Target(WindowIdentity),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivacyGrant {
    pub id: u64,
    pub scope: CaptureScope,
    pub destination: String,
    pub expires_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrivacyError {
    ExcludedTarget,
    StaleGrant,
    BlockedDestination,
    Unavailable,
    Revoked,
}

pub trait PrivacyService {
    fn authorize_capture(&mut self, scope: CaptureScope, destination: &str) -> Result<PrivacyGrant, PrivacyError>;
    fn revoke(&mut self, grant: &PrivacyGrant);
    fn is_authorized(&self, grant: &PrivacyGrant, now_ms: u64) -> bool;
}

#[derive(Default)]
pub struct InMemoryPrivacyService {
    grants: Vec<PrivacyGrant>,
    next_id: u64,
    denied_destinations: Vec<String>,
    excluded_targets: Vec<WindowIdentity>,
}

impl InMemoryPrivacyService {
    pub fn deny_destination(&mut self, destination: impl Into<String>) {
        self.denied_destinations.push(destination.into());
    }

    pub fn exclude_window(&mut self, identity: WindowIdentity) {
        self.excluded_targets.push(identity);
    }
}

impl PrivacyService for InMemoryPrivacyService {
    fn authorize_capture(&mut self, scope: CaptureScope, destination: &str) -> Result<PrivacyGrant, PrivacyError> {
        if destination.trim().is_empty() || self.denied_destinations.iter().any(|item| item == destination) {
            return Err(PrivacyError::BlockedDestination);
        }
        if let CaptureScope::Target(identity) = &scope
            && self.excluded_targets.iter().any(|item| item == identity)
        {
            return Err(PrivacyError::ExcludedTarget);
        }
        self.next_id = self.next_id.wrapping_add(1);
        let grant = PrivacyGrant {
            id: self.next_id,
            scope,
            destination: destination.to_string(),
            expires_at_ms: u64::MAX,
        };
        self.grants.push(grant.clone());
        Ok(grant)
    }

    fn revoke(&mut self, grant: &PrivacyGrant) {
        self.grants.retain(|item| item.id != grant.id);
    }

    fn is_authorized(&self, grant: &PrivacyGrant, now_ms: u64) -> bool {
        now_ms < grant.expires_at_ms && self.grants.iter().any(|item| item == grant)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destination_change_and_revoke_require_a_new_grant() {
        let mut privacy = InMemoryPrivacyService::default();
        let grant = privacy.authorize_capture(CaptureScope::Screen, "local-brain").unwrap();
        assert!(privacy.is_authorized(&grant, 1));
        privacy.revoke(&grant);
        assert!(!privacy.is_authorized(&grant, 1));

        privacy.deny_destination("remote-provider");
        assert_eq!(
            privacy.authorize_capture(CaptureScope::Screen, "remote-provider"),
            Err(PrivacyError::BlockedDestination)
        );
    }
}
