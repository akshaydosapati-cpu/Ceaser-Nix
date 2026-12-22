use super::consent::{ConsentDecision, ConsentRequest, ConsentService};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrivacyDestination {
    ScreenCapture,
    LiveProvider,
    InputSink,
}

#[derive(Debug, Default)]
pub struct PrivacyService {
    consent: ConsentService,
}

impl PrivacyService {
    pub fn authorize(
        &mut self,
        media: &'static str,
        scope: &'static str,
        recipient: String,
        destination: PrivacyDestination,
    ) -> bool {
        let purpose = match destination {
            PrivacyDestination::ScreenCapture => "capture",
            PrivacyDestination::LiveProvider => "live-provider",
            PrivacyDestination::InputSink => "input",
        };
        self.consent.request(ConsentRequest {
            media,
            scope,
            recipient,
            purpose,
        }) == ConsentDecision::Granted
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn default_and_unknown_states_deny_all_real_sinks() {
        let mut privacy = PrivacyService::default();
        assert!(!privacy.authorize(
            "screen",
            "full-screen",
            "brain".into(),
            PrivacyDestination::ScreenCapture,
        ));
        assert!(!privacy.authorize("microphone", "live", "unknown".into(), PrivacyDestination::LiveProvider,));
        assert!(!privacy.authorize("input", "target", "unknown".into(), PrivacyDestination::InputSink,));
    }

    #[test]
    fn revoked_expired_and_malformed_grants_deny() {
        let request = ConsentRequest {
            media: "screen",
            scope: "full-screen",
            recipient: "brain".into(),
            purpose: "capture",
        };
        let mut service = ConsentService::default();
        let grant = ConsentService::test_fixture(request.clone(), Duration::from_secs(30));
        service.install_test_fixture(grant);
        assert_eq!(service.request(request.clone()), ConsentDecision::Granted);
        service.revoke();
        assert_eq!(service.request(request.clone()), ConsentDecision::Denied);

        let expired = ConsentService::test_fixture(request.clone(), Duration::ZERO);
        service.install_test_fixture(expired);
        assert_eq!(service.request(request), ConsentDecision::Denied);
        assert_eq!(
            service.request(ConsentRequest {
                media: "screen",
                scope: "other",
                recipient: "brain".into(),
                purpose: "capture",
            }),
            ConsentDecision::Denied,
        );
    }

    #[test]
    fn repeated_calls_and_default_grants_remain_denied() {
        let mut privacy = PrivacyService::default();
        let mut call = || {
            privacy.authorize(
                "screen",
                "full-screen",
                "brain".into(),
                PrivacyDestination::ScreenCapture,
            )
        };
        assert!(!call());
        assert!(!call());

        let mut consent = ConsentService::default();
        assert_eq!(
            consent.request(ConsentRequest {
                media: "none",
                scope: "none",
                recipient: String::new(),
                purpose: "none",
            }),
            ConsentDecision::Denied,
        );
        consent.revoke();
        consent.revoke();
        assert_eq!(
            consent.request(ConsentRequest {
                media: "none",
                scope: "none",
                recipient: String::new(),
                purpose: "none",
            }),
            ConsentDecision::Denied,
        );
    }
}
