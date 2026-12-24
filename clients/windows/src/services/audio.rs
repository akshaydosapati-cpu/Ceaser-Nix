use std::collections::VecDeque;
use std::fmt;
use std::time::Instant;

pub type DeviceId = String;
pub const MAX_BOUNDED_CHUNKS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioChunk {
    pub sequence: u32,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub pcm_s16le: Vec<u8>,
    pub captured_at: u64,
}

impl fmt::Display for AudioChunk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "AudioChunk(sequence={}, sample_rate_hz={}, channels={}, bytes={})",
            self.sequence,
            self.sample_rate_hz,
            self.channels,
            self.pcm_s16le.len()
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioError {
    Denied,
    DeviceUnavailable,
    UnsupportedFormat,
    WorkerStopped,
    Cancelled,
    PlatformUnavailable,
}

pub trait AudioStream {
    fn next_chunk(&mut self) -> Result<Option<AudioChunk>, AudioError>;
    fn stop(&mut self) -> Result<(), AudioError>;
}

pub trait AudioCapture {
    fn start(&mut self, device: Option<DeviceId>) -> Result<Box<dyn AudioStream>, AudioError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackChunk {
    pub sequence: u32,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub pcm_s16le: Vec<u8>,
}

pub trait AudioPlayback {
    fn play(&mut self, chunk: PlaybackChunk) -> Result<(), AudioError>;
    fn stop(&mut self) -> Result<(), AudioError>;
}

#[derive(Default)]
pub struct FakeAudioCapture {
    pub chunks: VecDeque<Result<AudioChunk, AudioError>>,
    pub deny: bool,
}

impl AudioCapture for FakeAudioCapture {
    fn start(&mut self, _device: Option<DeviceId>) -> Result<Box<dyn AudioStream>, AudioError> {
        if self.deny {
            return Err(AudioError::Denied);
        }
        if self.chunks.len() > MAX_BOUNDED_CHUNKS {
            self.chunks.truncate(MAX_BOUNDED_CHUNKS);
        }
        Ok(Box::new(FakeAudioStream {
            chunks: std::mem::take(&mut self.chunks),
            stopped: false,
        }))
    }
}

struct FakeAudioStream {
    chunks: VecDeque<Result<AudioChunk, AudioError>>,
    stopped: bool,
}

impl AudioStream for FakeAudioStream {
    fn next_chunk(&mut self) -> Result<Option<AudioChunk>, AudioError> {
        if self.stopped {
            return Err(AudioError::Cancelled);
        }
        match self.chunks.pop_front() {
            None => Ok(None),
            Some(Ok(chunk)) => Ok(Some(chunk)),
            Some(Err(error)) => Err(error),
        }
    }

    fn stop(&mut self) -> Result<(), AudioError> {
        self.stopped = true;
        self.chunks.clear();
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeAudioPlayback {
    pub chunks: Vec<PlaybackChunk>,
    pub deny: bool,
}

impl AudioPlayback for FakeAudioPlayback {
    fn play(&mut self, chunk: PlaybackChunk) -> Result<(), AudioError> {
        if self.deny {
            return Err(AudioError::Denied);
        }
        self.chunks.push(chunk);
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AudioError> {
        if self.deny {
            return Err(AudioError::Denied);
        }
        self.chunks.clear();
        Ok(())
    }
}

/// A native adapter placeholder: it reports platform availability without
/// claiming microphone or speaker capability. Real device integration requires
/// an approved audio API/dependency and an integration test on Windows.
pub struct NativeAudio;

impl AudioCapture for NativeAudio {
    fn start(&mut self, _device: Option<DeviceId>) -> Result<Box<dyn AudioStream>, AudioError> {
        Err(AudioError::PlatformUnavailable)
    }
}

impl AudioPlayback for NativeAudio {
    fn play(&mut self, _chunk: PlaybackChunk) -> Result<(), AudioError> {
        Err(AudioError::PlatformUnavailable)
    }

    fn stop(&mut self) -> Result<(), AudioError> {
        Err(AudioError::PlatformUnavailable)
    }
}

pub fn monotonic_millis() -> u64 {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_capture_denies_and_delivers_bounded_chunks() {
        let mut denied = FakeAudioCapture {
            deny: true,
            ..Default::default()
        };
        assert!(matches!(denied.start(None), Err(AudioError::Denied)));

        let mut capture = FakeAudioCapture {
            chunks: VecDeque::from([Ok(AudioChunk {
                sequence: 0,
                sample_rate_hz: 16000,
                channels: 1,
                pcm_s16le: vec![0, 0],
                captured_at: 1,
            })]),
            deny: false,
        };
        let mut stream = capture.start(None).unwrap();
        assert_eq!(stream.next_chunk().unwrap().unwrap().sequence, 0);
        assert_eq!(stream.next_chunk().unwrap(), None);
        stream.stop().unwrap();
    }

    #[test]
    fn fake_playback_cancels_and_native_adapter_fails_closed() {
        let mut playback = FakeAudioPlayback::default();
        playback
            .play(PlaybackChunk {
                sequence: 0,
                sample_rate_hz: 16000,
                channels: 1,
                pcm_s16le: vec![0, 0],
            })
            .unwrap();
        assert_eq!(playback.chunks.len(), 1);
        playback.stop().unwrap();
        assert!(playback.chunks.is_empty());

        let mut native = NativeAudio;
        assert!(matches!(native.start(None), Err(AudioError::PlatformUnavailable)));
    }
}
