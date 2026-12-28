use ceaser_nix_client_core::safety::{Decision, InputArbiter, UserEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    UserButton,
    EscapeTwice,
    PhysicalTakeover,
    DeviceLost,
    ConsentRevoked,
    ServiceFailure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterruptEvent {
    Continue,
    ReleaseHeldInput,
    Stop(StopReason),
}

#[derive(Debug, Clone, Default)]
pub struct InterruptService {
    arbiter: InputArbiter,
    stopped: bool,
    reason: Option<StopReason>,
}

impl InterruptService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn observe(&mut self, event: UserEvent, agent_busy: bool) -> InterruptEvent {
        if self.stopped {
            return InterruptEvent::Stop(self.reason.unwrap_or(StopReason::ServiceFailure));
        }
        match self.arbiter.observe(event, agent_busy) {
            Decision::Ignore => InterruptEvent::Continue,
            Decision::Interrupt => InterruptEvent::ReleaseHeldInput,
            Decision::KillAll => {
                self.stop(StopReason::EscapeTwice);
                InterruptEvent::Stop(StopReason::EscapeTwice)
            }
        }
    }

    pub fn stop(&mut self, reason: StopReason) -> bool {
        if self.stopped {
            return false;
        }
        self.stopped = true;
        self.reason = Some(reason);
        true
    }

    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    pub fn reason(&self) -> Option<StopReason> {
        self.reason
    }

    pub fn monitor_lost(&mut self) -> InterruptEvent {
        self.stop(StopReason::DeviceLost);
        InterruptEvent::Stop(StopReason::DeviceLost)
    }
}

#[derive(Debug, Clone, Default)]
pub struct EmergencyStop {
    stopped: bool,
}

impl EmergencyStop {
    pub fn trigger(&mut self) -> bool {
        if self.stopped {
            false
        } else {
            self.stopped = true;
            true
        }
    }

    pub fn reset(&mut self) {
        self.stopped = false;
    }

    pub fn stopped(&self) -> bool {
        self.stopped
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceaser_nix_client_core::safety::{EVENT_TAG, UserEventKind};

    fn event(kind: UserEventKind, tag: i64, t: f64) -> UserEvent {
        UserEvent { kind, tag, t }
    }

    #[test]
    fn escape_twice_stops_and_later_events_remain_stopped() {
        let mut service = InterruptService::new();
        let escape = |t| event(UserEventKind::KeyDown { escape: true }, 0, t);
        let first = service.observe(escape(0.0), true);
        assert_eq!(first, InterruptEvent::ReleaseHeldInput);
        assert!(service.stop(StopReason::EscapeTwice));
        assert!(service.is_stopped());
        assert_eq!(
            service.observe(escape(0.5), true),
            InterruptEvent::Stop(StopReason::EscapeTwice)
        );
    }

    #[test]
    fn tagged_agent_input_is_ignored_and_physical_input_releases() {
        let mut service = InterruptService::new();
        assert_eq!(
            service.observe(event(UserEventKind::MouseDown, EVENT_TAG, 1.0), true),
            InterruptEvent::Continue
        );
        assert_eq!(
            service.observe(event(UserEventKind::MouseDown, 0, 1.1), true),
            InterruptEvent::ReleaseHeldInput
        );
    }

    #[test]
    fn emergency_stop_is_idempotent_and_monitor_loss_is_fail_closed() {
        let mut emergency = EmergencyStop::default();
        assert!(emergency.trigger());
        assert!(!emergency.trigger());
        assert!(emergency.stopped());

        let mut interrupts = InterruptService::new();
        assert_eq!(interrupts.monitor_lost(), InterruptEvent::Stop(StopReason::DeviceLost));
        assert!(interrupts.is_stopped());
    }
}
