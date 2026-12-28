use super::audio::{AudioCapture, AudioError, AudioStream, NativeAudio, PlaybackChunk};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceEvent {
    Connecting,
    Listening,
    Transcript { text: String, final_segment: bool },
    Speaking,
    Stopped,
    Failed(VoiceError),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceError {
    Audio(AudioError),
    ConsentDenied,
    ProviderUnavailable,
    MalformedEvent,
    UnknownEvent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum V1VoiceEvent {
    Connecting,
    Listening,
    FinalTranscript(String),
    PartialTranscript(String),
    Speaking,
    Stopped,
    Unknown,
}

pub fn map_v1_event(event: V1VoiceEvent) -> Result<VoiceEvent, VoiceError> {
    match event {
        V1VoiceEvent::Connecting => Ok(VoiceEvent::Connecting),
        V1VoiceEvent::Listening => Ok(VoiceEvent::Listening),
        V1VoiceEvent::FinalTranscript(text) => Ok(VoiceEvent::Transcript {
            text,
            final_segment: true,
        }),
        V1VoiceEvent::PartialTranscript(text) => Ok(VoiceEvent::Transcript {
            text,
            final_segment: false,
        }),
        V1VoiceEvent::Speaking => Ok(VoiceEvent::Speaking),
        V1VoiceEvent::Stopped => Ok(VoiceEvent::Stopped),
        V1VoiceEvent::Unknown => Err(VoiceError::UnknownEvent),
    }
}

pub fn validate_playback(chunk: &PlaybackChunk) -> Result<(), VoiceError> {
    if chunk.sample_rate_hz != 24000
        || chunk.channels != 1
        || chunk.pcm_s16le.len() % 2 != 0
        || chunk.pcm_s16le.is_empty()
    {
        return Err(VoiceError::MalformedEvent);
    }

    pub struct NativeVoiceHandle {
        stream: Box<dyn AudioStream>,
        cancel: Arc<AtomicBool>,
    }

    impl NativeVoiceHandle {
        pub fn start(device: Option<String>) -> Result<(Self, Arc<AtomicBool>), VoiceError> {
            let cancel = Arc::new(AtomicBool::new(false));
            let mut audio = NativeAudio;
            let stream = audio.start(device).map_err(VoiceError::Audio)?;
            let handle = Self {
                stream,
                cancel: cancel.clone(),
            };
            Ok((handle, cancel))
        }

        pub fn next_chunk(&mut self) -> Result<Option<crate::services::audio::AudioChunk>, VoiceError> {
            if self.cancel.load(Ordering::SeqCst) {
                return Ok(None);
            }
            self.stream.next_chunk().map_err(VoiceError::Audio)
        }

        pub fn stop(&mut self) -> Result<(), VoiceError> {
            self.cancel.store(true, Ordering::SeqCst);
            self.stream.stop().map_err(VoiceError::Audio)
        }

        pub fn is_cancelled(&self) -> bool {
            self.cancel.load(Ordering::SeqCst)
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_verified_v1_events_and_rejects_unknown() {
        assert_eq!(
            map_v1_event(V1VoiceEvent::PartialTranscript("hel".into())).unwrap(),
            VoiceEvent::Transcript {
                text: "hel".into(),
                final_segment: false,
            }
        );
        assert_eq!(
            map_v1_event(V1VoiceEvent::FinalTranscript("hello".into())).unwrap(),
            VoiceEvent::Transcript {
                text: "hello".into(),
                final_segment: true,
            }
        );
        assert_eq!(map_v1_event(V1VoiceEvent::Unknown), Err(VoiceError::UnknownEvent));
    }

    #[test]
    fn playback_rejects_malformed_format() {
        assert_eq!(
            validate_playback(&PlaybackChunk {
                sequence: 0,
                sample_rate_hz: 0,
                channels: 1,
                pcm_s16le: vec![],
            }),
            Err(VoiceError::MalformedEvent)
        );
        assert_eq!(
            validate_playback(&PlaybackChunk {
                sequence: 1,
                sample_rate_hz: 24000,
                channels: 1,
                pcm_s16le: vec![0],
            }),
            Err(VoiceError::MalformedEvent)
        );
        assert_eq!(
            validate_playback(&PlaybackChunk {
                sequence: 2,
                sample_rate_hz: 24000,
                channels: 1,
                pcm_s16le: vec![0, 0],
            }),
            Ok(())
        );
    }
}
