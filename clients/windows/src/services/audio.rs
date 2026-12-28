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
    fn start(&mut self, device: Option<DeviceId>) -> Result<Box<dyn AudioStream>, AudioError> {
        #[cfg(windows)]
        {
            native_capture::start(device)
        }
        #[cfg(not(windows))]
        {
            let _ = device;
            Err(AudioError::PlatformUnavailable)
        }
    }
}

impl AudioPlayback for NativeAudio {
    fn play(&mut self, chunk: PlaybackChunk) -> Result<(), AudioError> {
        #[cfg(windows)]
        {
            native_playback::play(chunk)
        }
        #[cfg(not(windows))]
        {
            let _ = chunk;
            Err(AudioError::PlatformUnavailable)
        }
    }

    fn stop(&mut self) -> Result<(), AudioError> {
        #[cfg(windows)]
        {
            Ok(())
        }
        #[cfg(not(windows))]
        {
            Err(AudioError::PlatformUnavailable)
        }
    }
}

#[cfg(windows)]
mod native_playback {
    use super::*;
    use std::ffi::c_void;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    const CLSCTX_ALL: u32 = 23;
    const DEVICE_STATE_ACTIVE: u32 = 1;
    const E_DATAFLOW_RENDER: u32 = 0;
    const ROLE_CONSOLE: u32 = 0;
    const AUDCLNT_SHAREMODE_SHARED: u32 = 0;
    const CLSID_MM_DEVICE_ENUMERATOR: Guid = Guid::new(
        0xbcde0395,
        0xe52f,
        0x467c,
        [0x8e, 0x3d, 0xc4, 0x57, 0x92, 0x91, 0x69, 0x2e],
    );
    const IID_IMM_DEVICE_ENUMERATOR: Guid = Guid::new(
        0xa95664d2,
        0x9614,
        0x4f35,
        [0xa7, 0x46, 0xde, 0x8d, 0xb6, 0x36, 0x17, 0xe6],
    );
    const IID_IMM_DEVICE: Guid = Guid::new(
        0xd666063f,
        0x1587,
        0x4e43,
        [0x81, 0xf1, 0xb9, 0x48, 0xe8, 0x07, 0x36, 0x3f],
    );
    const IID_IAUDIO_CLIENT: Guid = Guid::new(
        0x1cb9ad4c,
        0xdbfa,
        0x4c32,
        [0xb1, 0x78, 0xc2, 0xf5, 0x68, 0xa7, 0x03, 0xb2],
    );
    const IID_IAUDIO_RENDER_CLIENT: Guid = Guid::new(
        0xf294acfc,
        0x3146,
        0x4483,
        [0xa7, 0xbf, 0xad, 0xdc, 0xa7, 0xc2, 0x60, 0xe2],
    );

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    impl Guid {
        const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
            Self {
                data1,
                data2,
                data3,
                data4,
            }
        }
    }

    #[repr(C)]
    struct IUnknownVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
    }

    #[repr(C)]
    struct IMMDeviceEnumeratorVtbl {
        iunknown: IUnknownVtbl,
        enum_endpoints: usize,
        get_default: unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut IMMDevice) -> i32,
    }

    #[repr(C)]
    struct IMMDeviceEnumerator {
        vtbl: *const IMMDeviceEnumeratorVtbl,
    }

    #[repr(C)]
    struct IMMDeviceVtbl {
        iunknown: IUnknownVtbl,
        activate: unsafe extern "system" fn(*mut c_void, *const Guid, u32, *mut c_void, *mut *mut c_void) -> i32,
    }

    #[repr(C)]
    struct IMMDevice {
        vtbl: *const IMMDeviceVtbl,
    }

    #[repr(C)]
    struct IAudioClientVtbl {
        iunknown: IUnknownVtbl,
        initialize: unsafe extern "system" fn(*mut c_void, u32, u32, i64, u32, *const WAVEFORMATEX, *const Guid) -> i32,
        get_buffer_size: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32,
        get_stream_latency: usize,
        get_current_padding: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32,
        is_format_supported: usize,
        get_mix_format: unsafe extern "system" fn(*mut c_void, *mut *mut WAVEFORMATEX) -> i32,
        get_device_period: usize,
        start: unsafe extern "system" fn(*mut c_void) -> i32,
        stop: unsafe extern "system" fn(*mut c_void) -> i32,
        reset: usize,
        set_event_handle: usize,
        get_service: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
    }

    #[repr(C)]
    struct IAudioClient {
        vtbl: *const IAudioClientVtbl,
    }

    #[repr(C)]
    struct IAudioRenderClientVtbl {
        iunknown: IUnknownVtbl,
        get_buffer: unsafe extern "system" fn(*mut c_void, u32, *mut *mut u8) -> i32,
        release_buffer: unsafe extern "system" fn(*mut c_void, u32, u32) -> i32,
    }

    #[repr(C)]
    struct IAudioRenderClient {
        vtbl: *const IAudioRenderClientVtbl,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct WAVEFORMATEX {
        format_tag: u16,
        channels: u16,
        samples_per_sec: u32,
        avg_bytes_per_sec: u32,
        block_align: u16,
        bits_per_sample: u16,
        cb_size: u16,
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, co_init: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            clsid: *const Guid,
            outer: *mut c_void,
            cls_context: u32,
            iid: *const Guid,
            interface: *mut *mut c_void,
        ) -> i32;
        fn CoTaskMemFree(memory: *mut c_void);
    }

    fn hresult_name(code: i32) -> String {
        format!("WASAPI error 0x{:08X}", code as u32)
    }

    fn pcm24k_to_mix(pcm: &[u8], format: &WAVEFORMATEX) -> Vec<u8> {
        let source: Vec<i16> = pcm.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        let source_rate = 24000usize;
        let output_rate = format.samples_per_sec as usize;
        if output_rate == 0 {
            return Vec::new();
        }
        let out_len = ((source.len() as u64 * output_rate as u64) / source_rate as u64) as usize;
        let channels = format.channels.max(1) as usize;
        let mut out = Vec::new();
        for i in 0..out_len {
            let pos = i as f64 * source_rate as f64 / output_rate as f64;
            let left = pos.floor() as usize;
            let right = (left + 1).min(source.len().saturating_sub(1));
            if left >= source.len() {
                break;
            }
            let fraction = pos - left as f64;
            let sample = source[left] as f64 * (1.0 - fraction) + source[right] as f64 * fraction;
            for _ in 0..channels {
                if format.bits_per_sample == 16 {
                    out.extend_from_slice(&(sample as i16).to_le_bytes());
                } else if format.bits_per_sample == 32 {
                    let value = (sample / 32767.0).clamp(-1.0, 1.0);
                    out.extend_from_slice(&value.to_le_bytes());
                } else {
                    return Vec::new();
                }
            }
        }
        out
    }

    pub fn play(chunk: PlaybackChunk) -> Result<(), AudioError> {
        validate_native_chunk(&chunk)?;
        let cancel = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("ceaser-nix-wasapi-playback".into())
            .spawn(move || {
                let result = playback_loop(&chunk, cancel);
                let _ = tx.send(result);
            })
            .map_err(|_| AudioError::WorkerStopped)?;
        worker.join().map_err(|_| AudioError::WorkerStopped)?;
        rx.recv().map_err(|_| AudioError::WorkerStopped)?
    }

    fn validate_native_chunk(chunk: &PlaybackChunk) -> Result<(), AudioError> {
        if chunk.sample_rate_hz != 24000
            || chunk.channels != 1
            || chunk.pcm_s16le.len() % 2 != 0
            || chunk.pcm_s16le.is_empty()
        {
            return Err(AudioError::UnsupportedFormat);
        }
        Ok(())
    }

    fn playback_loop(chunk: &PlaybackChunk, cancel: Arc<AtomicBool>) -> Result<(), AudioError> {
        unsafe {
            if CoInitializeEx(std::ptr::null_mut(), 0) < 0 {
                return Err(AudioError::DeviceUnavailable);
            }
        }

        let mut enumerator: *mut IMMDeviceEnumerator = std::ptr::null_mut();
        let hr = unsafe {
            CoCreateInstance(
                &CLSID_MM_DEVICE_ENUMERATOR,
                std::ptr::null_mut(),
                CLSCTX_ALL,
                &IID_IMM_DEVICE_ENUMERATOR,
                &mut enumerator as *mut *mut IMMDeviceEnumerator as *mut *mut c_void,
            )
        };
        if hr < 0 || enumerator.is_null() {
            eprintln!("WASAPI capture: enumerator creation failed: {}", hresult_name(hr));
            unsafe {
                CoUninitialize();
            }
            return Err(AudioError::DeviceUnavailable);
        }

        let mut device: *mut IMMDevice = std::ptr::null_mut();
        let hr = unsafe {
            ((*(*enumerator).vtbl).get_default)(enumerator as *mut c_void, E_DATAFLOW_RENDER, ROLE_CONSOLE, &mut device)
        };
        if hr < 0 || device.is_null() {
            eprintln!("WASAPI capture: default endpoint failed: {}", hresult_name(hr));
            unsafe {
                ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::DeviceUnavailable);
        }

        let mut raw_client: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            ((*(*device).vtbl).activate)(
                device as *mut c_void,
                &IID_IAUDIO_CLIENT,
                CLSCTX_ALL,
                std::ptr::null_mut(),
                &mut raw_client,
            )
        };
        if hr < 0 || raw_client.is_null() {
            unsafe {
                ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
                ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::DeviceUnavailable);
        }
        let client = raw_client as *mut IAudioClient;
        let mut format_ptr: *mut WAVEFORMATEX = std::ptr::null_mut();
        let mix_hr = unsafe { ((*(*client).vtbl).get_mix_format)(client as *mut c_void, &mut format_ptr) };
        if mix_hr < 0 || format_ptr.is_null() {
            unsafe {
                ((*(*client).vtbl).iunknown.release)(client as *mut c_void);
                ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
                ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::UnsupportedFormat);
        }
        let format = unsafe { *format_ptr };
        let hr = unsafe {
            ((*(*client).vtbl).initialize)(
                client as *mut c_void,
                AUDCLNT_SHAREMODE_SHARED,
                0,
                0,
                0,
                format_ptr,
                std::ptr::null(),
            )
        };
        if hr < 0 {
            unsafe {
                ((*(*client).vtbl).iunknown.release)(client as *mut c_void);
                ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
                ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::UnsupportedFormat);
        }
        unsafe {
            CoTaskMemFree(format_ptr.cast());
        }

        let mut raw_render: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            ((*(*client).vtbl).get_service)(client as *mut c_void, &IID_IAUDIO_RENDER_CLIENT, &mut raw_render)
        };
        if hr < 0 || raw_render.is_null() {
            unsafe {
                ((*(*client).vtbl).iunknown.release)(client as *mut c_void);
                ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
                ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::WorkerStopped);
        }
        let render = raw_render as *mut IAudioRenderClient;

        let mut padding = 0u32;
        let hr = unsafe { ((*(*client).vtbl).get_buffer_size)(client as *mut c_void, &mut padding) };
        if hr < 0 {
            unsafe {
                ((*(*render).vtbl).iunknown.release)(render as *mut c_void);
                ((*(*client).vtbl).iunknown.release)(client as *mut c_void);
                ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
                ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::DeviceUnavailable);
        }
        let mix_pcm = pcm24k_to_mix(&chunk.pcm_s16le, &format);
        let block_align = format.block_align.max(2) as usize;
        let frames = (mix_pcm.len() / block_align) as u32;
        let mut frame: u32 = 0;
        while frame < frames && !cancel.load(Ordering::SeqCst) {
            let mut current_padding = 0u32;
            unsafe { ((*(*client).vtbl).get_current_padding)(client as *mut c_void, &mut current_padding) };
            let mut buffer_size = 0u32;
            unsafe { ((*(*client).vtbl).get_buffer_size)(client as *mut c_void, &mut buffer_size) };
            let available = buffer_size.saturating_sub(current_padding);
            if available == 0 {
                std::thread::sleep(std::time::Duration::from_millis(5));
                continue;
            }
            let take = available.min(frames - frame);
            let mut data: *mut u8 = std::ptr::null_mut();
            let hr = unsafe { ((*(*render).vtbl).get_buffer)(render as *mut c_void, take, &mut data) };
            if hr < 0 || data.is_null() {
                return Err(AudioError::DeviceUnavailable);
            }
            let offset = frame as usize * block_align;
            let bytes = take as usize * block_align;
            if offset + bytes > mix_pcm.len() {
                break;
            }
            unsafe {
                std::ptr::copy_nonoverlapping(mix_pcm[offset..offset + bytes].as_ptr(), data, bytes);
            }
            unsafe { ((*(*render).vtbl).release_buffer)(render as *mut c_void, take, 0) };
            frame += take;
        }
        if unsafe { ((*(*client).vtbl).start)(client as *mut c_void) } < 0 {
            return Err(AudioError::DeviceUnavailable);
        }
        if cancel.load(Ordering::SeqCst) {
            unsafe {
                let _ = ((*(*client).vtbl).stop)(client as *mut c_void);
                let _ = ((*(*render).vtbl).iunknown.release)(render as *mut c_void);
                let _ = ((*(*client).vtbl).iunknown.release)(client as *mut c_void);
                let _ = ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
                let _ = ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::Cancelled);
        }
        let mut remaining = 0u32;
        loop {
            unsafe { ((*(*client).vtbl).get_current_padding)(client as *mut c_void, &mut remaining) };
            if remaining == 0 || cancel.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        unsafe {
            let _ = ((*(*client).vtbl).stop)(client as *mut c_void);
            let _ = ((*(*render).vtbl).iunknown.release)(render as *mut c_void);
            let _ = ((*(*client).vtbl).iunknown.release)(client as *mut c_void);
            let _ = ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
            let _ = ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
            CoUninitialize();
        }
        Ok(())
    }
}

#[cfg(windows)]
mod native_capture {
    use super::*;
    use std::ffi::c_void;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{self, Receiver};
    use std::thread::{self, JoinHandle};

    const CLSCTX_ALL: u32 = 23;
    const DEVICE_STATE_ACTIVE: u32 = 1;
    const E_DATAFLOW_CAPTURE: u32 = 1;
    const ROLE_CONSOLE: u32 = 0;
    const AUDCLNT_SHAREMODE_SHARED: u32 = 0;
    const AUDCLNT_STREAMFLAGS_NOPERSIST: u32 = 0x80000;
    const CLSID_MM_DEVICE_ENUMERATOR: Guid = Guid::new(
        0xbcde0395,
        0xe52f,
        0x467c,
        [0x8e, 0x3d, 0xc4, 0x57, 0x92, 0x91, 0x69, 0x2e],
    );
    const IID_IMM_DEVICE_ENUMERATOR: Guid = Guid::new(
        0xa95664d2,
        0x9614,
        0x4f35,
        [0xa7, 0x46, 0xde, 0x8d, 0xb6, 0x36, 0x17, 0xe6],
    );
    const IID_IMM_DEVICE: Guid = Guid::new(
        0xd666063f,
        0x1587,
        0x4e43,
        [0x81, 0xf1, 0xb9, 0x48, 0xe8, 0x07, 0x36, 0x3f],
    );
    const IID_IAUDIO_CLIENT: Guid = Guid::new(
        0x1cb9ad4c,
        0xdbfa,
        0x4c32,
        [0xb1, 0x78, 0xc2, 0xf5, 0x68, 0xa7, 0x03, 0xb2],
    );
    const IID_IAUDIO_CAPTURE_CLIENT: Guid = Guid::new(
        0xc8adbd64,
        0xe71e,
        0x48a0,
        [0xa4, 0xde, 0x18, 0x5c, 0x39, 0x5c, 0xd3, 0x17],
    );

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    impl Guid {
        const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
            Self {
                data1,
                data2,
                data3,
                data4,
            }
        }
    }

    #[repr(C)]
    struct IUnknownVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
    }

    #[repr(C)]
    struct IUnknown {
        vtbl: *const IUnknownVtbl,
    }

    #[repr(C)]
    struct IMMDeviceEnumeratorVtbl {
        iunknown: IUnknownVtbl,
        enum_endpoints: usize,
        get_default: unsafe extern "system" fn(*mut c_void, u32, u32, *mut *mut IMMDevice) -> i32,
        get_device: unsafe extern "system" fn(*mut c_void, *const u16, *mut *mut IMMDevice) -> i32,
    }

    #[repr(C)]
    struct IMMDeviceEnumerator {
        vtbl: *const IMMDeviceEnumeratorVtbl,
    }

    #[repr(C)]
    struct IMMDeviceVtbl {
        iunknown: IUnknownVtbl,
        activate: unsafe extern "system" fn(*mut c_void, *const Guid, u32, *mut c_void, *mut *mut c_void) -> i32,
        open_property_store: usize,
        get_id: usize,
        get_state: usize,
    }

    #[repr(C)]
    struct IMMDevice {
        vtbl: *const IMMDeviceVtbl,
    }

    #[repr(C)]
    struct IAudioClientVtbl {
        iunknown: IUnknownVtbl,
        initialize: unsafe extern "system" fn(*mut c_void, u32, u32, i64, u32, *const WAVEFORMATEX, *const Guid) -> i32,
        get_buffer_size: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32,
        get_stream_latency: usize,
        get_current_padding: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32,
        is_format_supported: usize,
        get_mix_format: unsafe extern "system" fn(*mut c_void, *mut *mut WAVEFORMATEX) -> i32,
        get_device_period: usize,
        start: unsafe extern "system" fn(*mut c_void) -> i32,
        stop: unsafe extern "system" fn(*mut c_void) -> i32,
        reset: usize,
        set_event_handle: usize,
        get_service: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
    }

    #[repr(C)]
    struct IAudioClient {
        vtbl: *const IAudioClientVtbl,
    }

    #[repr(C)]
    struct IAudioCaptureClientVtbl {
        iunknown: IUnknownVtbl,
        get_buffer: unsafe extern "system" fn(*mut c_void, *mut *mut u8, *mut u32, *mut u32, *mut i64, *mut i64) -> i32,
        get_next_packet_size: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32,
        release_buffer: unsafe extern "system" fn(*mut c_void, u32) -> i32,
    }

    #[repr(C)]
    struct IAudioCaptureClient {
        vtbl: *const IAudioCaptureClientVtbl,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct WAVEFORMATEX {
        format_tag: u16,
        channels: u16,
        samples_per_sec: u32,
        avg_bytes_per_sec: u32,
        block_align: u16,
        bits_per_sample: u16,
        cb_size: u16,
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, co_init: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            clsid: *const Guid,
            outer: *mut c_void,
            cls_context: u32,
            iid: *const Guid,
            interface: *mut *mut c_void,
        ) -> i32;
        fn CoTaskMemFree(memory: *mut c_void);
    }

    fn hresult_name(code: i32) -> String {
        format!("WASAPI error 0x{:08X}", code as u32)
    }

    fn pcm16_mono_24k(data: *const u8, frames: u32, format: &WAVEFORMATEX) -> Vec<u8> {
        let channels = format.channels.max(1) as usize;
        let mut mono = Vec::with_capacity(frames as usize);
        if format.bits_per_sample == 16 {
            let stride = channels * 2;
            for frame in 0..frames as usize {
                let mut sum = 0i32;
                for channel in 0..channels {
                    let offset = frame * stride + channel * 2;
                    let value = unsafe { std::ptr::read_unaligned(data.add(offset).cast::<i16>()) } as i32;
                    sum += value;
                }
                mono.push((sum / channels as i32) as i16);
            }
        } else if format.bits_per_sample == 32 {
            let stride = channels * 4;
            for frame in 0..frames as usize {
                let mut sum = 0f32;
                for channel in 0..channels {
                    let offset = frame * stride + channel * 4;
                    let value = unsafe { std::ptr::read_unaligned(data.add(offset).cast::<f32>()) };
                    sum += value;
                }
                let clipped = (sum / channels as f32).clamp(-1.0, 1.0);
                mono.push((clipped * 32767.0) as i16);
            }
        } else {
            return Vec::new();
        }
        let source_rate = format.samples_per_sec as usize;
        if source_rate == 24000 {
            let mut out = Vec::with_capacity(mono.len() * 2);
            for sample in mono {
                out.extend_from_slice(&sample.to_le_bytes());
            }
            return out;
        }
        if source_rate == 0 {
            return Vec::new();
        }
        let out_len = ((mono.len() as u64 * 24000) / source_rate as u64) as usize;
        let mut out = Vec::with_capacity(out_len * 2);
        for i in 0..out_len {
            let pos = i as f64 * source_rate as f64 / 24000.0;
            let left = pos.floor() as usize;
            let right = (left + 1).min(mono.len().saturating_sub(1));
            if left >= mono.len() {
                break;
            }
            let fraction = pos - left as f64;
            let sample = mono[left] as f64 * (1.0 - fraction) + mono[right] as f64 * fraction;
            out.extend_from_slice(&(sample as i16).to_le_bytes());
        }
        out
    }

    pub fn start(device: Option<DeviceId>) -> Result<Box<dyn AudioStream>, AudioError> {
        let (tx, rx) = mpsc::channel::<Result<AudioChunk, AudioError>>();
        let cancel = Arc::new(AtomicBool::new(false));
        let worker_cancel = cancel.clone();
        let worker = thread::Builder::new()
            .name("ceaser-nix-wasapi-capture".into())
            .spawn(move || capture_worker(device.as_deref(), tx, worker_cancel))
            .map_err(|_| AudioError::WorkerStopped)?;
        Ok(Box::new(NativeAudioStream {
            rx,
            cancel,
            worker: Some(worker),
        }))
    }

    fn capture_worker(device: Option<&str>, tx: mpsc::Sender<Result<AudioChunk, AudioError>>, cancel: Arc<AtomicBool>) {
        let result = capture_loop(device.map(str::to_owned), cancel.clone(), tx.clone());
        if let Err(error) = result
            && tx.send(Err(error)).is_err()
        {
            let _ = cancel.store(true, Ordering::SeqCst);
        }
    }

    fn capture_loop(
        device_id: Option<String>,
        cancel: Arc<AtomicBool>,
        tx: mpsc::Sender<Result<AudioChunk, AudioError>>,
    ) -> Result<(), AudioError> {
        unsafe {
            if CoInitializeEx(std::ptr::null_mut(), 0) < 0 {
                return Err(AudioError::DeviceUnavailable);
            }
        }

        let mut enumerator: *mut IMMDeviceEnumerator = std::ptr::null_mut();
        let hr = unsafe {
            CoCreateInstance(
                &CLSID_MM_DEVICE_ENUMERATOR,
                std::ptr::null_mut(),
                CLSCTX_ALL,
                &IID_IMM_DEVICE_ENUMERATOR,
                &mut enumerator as *mut *mut IMMDeviceEnumerator as *mut *mut c_void,
            )
        };
        if hr < 0 || enumerator.is_null() {
            eprintln!("WASAPI capture: enumerator creation failed: {}", hresult_name(hr));
            unsafe {
                CoUninitialize();
            }
            return Err(AudioError::DeviceUnavailable);
        }

        let mut device: *mut IMMDevice = std::ptr::null_mut();
        let hr = if let Some(id) = device_id {
            let mut wide: Vec<u16> = id.encode_utf16().chain(std::iter::once(0)).collect();
            unsafe { ((*(*enumerator).vtbl).get_device)(enumerator as *mut c_void, wide.as_mut_ptr(), &mut device) }
        } else {
            unsafe {
                ((*(*enumerator).vtbl).get_default)(
                    enumerator as *mut c_void,
                    E_DATAFLOW_CAPTURE,
                    ROLE_CONSOLE,
                    &mut device,
                )
            }
        };
        if hr < 0 || device.is_null() {
            unsafe {
                ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::DeviceUnavailable);
        }

        let mut audio_client_raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            ((*(*device).vtbl).activate)(
                device as *mut c_void,
                &IID_IAUDIO_CLIENT,
                CLSCTX_ALL,
                std::ptr::null_mut(),
                &mut audio_client_raw,
            )
        };
        if hr < 0 || audio_client_raw.is_null() {
            eprintln!("WASAPI capture: endpoint activation failed: {}", hresult_name(hr));
            unsafe {
                ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
                ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::DeviceUnavailable);
        }
        let audio_client = audio_client_raw as *mut IAudioClient;

        let mut format_ptr: *mut WAVEFORMATEX = std::ptr::null_mut();
        let mix_hr = unsafe { ((*(*audio_client).vtbl).get_mix_format)(audio_client as *mut c_void, &mut format_ptr) };
        if mix_hr < 0 || format_ptr.is_null() {
            unsafe {
                ((*(*audio_client).vtbl).iunknown.release)(audio_client as *mut c_void);
                ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
                ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::UnsupportedFormat);
        }
        let mix_format = unsafe { *format_ptr };
        let hr = unsafe {
            ((*(*audio_client).vtbl).initialize)(
                audio_client as *mut c_void,
                AUDCLNT_SHAREMODE_SHARED,
                0,
                0,
                0,
                format_ptr,
                std::ptr::null(),
            )
        };
        if hr < 0 {
            eprintln!("WASAPI capture: shared mix format rejected: {}", hresult_name(hr));
            unsafe {
                CoTaskMemFree(format_ptr.cast());
            }
            unsafe {
                ((*(*audio_client).vtbl).iunknown.release)(audio_client as *mut c_void);
                ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
                ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::UnsupportedFormat);
        }
        unsafe {
            CoTaskMemFree(format_ptr.cast());
        }

        let mut capture_raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            ((*(*audio_client).vtbl).get_service)(
                audio_client as *mut c_void,
                &IID_IAUDIO_CAPTURE_CLIENT,
                &mut capture_raw,
            )
        };
        if hr < 0 || capture_raw.is_null() {
            eprintln!(
                "WASAPI capture: capture client acquisition failed: {}",
                hresult_name(hr)
            );
            unsafe {
                ((*(*audio_client).vtbl).iunknown.release)(audio_client as *mut c_void);
                ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
                ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::WorkerStopped);
        }
        let capture = capture_raw as *mut IAudioCaptureClient;

        let start_hr = unsafe { ((*(*audio_client).vtbl).start)(audio_client as *mut c_void) };
        if start_hr < 0 {
            eprintln!("WASAPI capture: Start failed: {}", hresult_name(start_hr));
            unsafe {
                ((*(*capture).vtbl).iunknown.release)(capture as *mut c_void);
                ((*(*audio_client).vtbl).iunknown.release)(audio_client as *mut c_void);
                ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
                ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
                CoUninitialize();
            }
            return Err(AudioError::DeviceUnavailable);
        }

        let mut sequence = 0u32;
        while !cancel.load(Ordering::SeqCst) {
            let mut next = 0u32;
            let hr = unsafe { ((*(*capture).vtbl).get_next_packet_size)(capture as *mut c_void, &mut next) };
            if hr < 0 {
                eprintln!("WASAPI capture: GetNextPacketSize failed: {}", hresult_name(hr));
                return Err(AudioError::DeviceUnavailable);
            }
            if next == 0 {
                std::thread::sleep(std::time::Duration::from_millis(5));
                continue;
            }
            let mut data: *mut u8 = std::ptr::null_mut();
            let mut frames = 0u32;
            let mut flags = 0u32;
            let mut device_start = 0i64;
            let mut position = 0i64;
            let hr = unsafe {
                ((*(*capture).vtbl).get_buffer)(
                    capture as *mut c_void,
                    &mut data,
                    &mut frames,
                    &mut flags,
                    &mut device_start,
                    &mut position,
                )
            };
            if hr < 0 {
                eprintln!("WASAPI capture: GetBuffer failed: {}", hresult_name(hr));
                return Err(AudioError::DeviceUnavailable);
            }
            if frames > 0 && !data.is_null() {
                let pcm = pcm16_mono_24k(data, frames, &mix_format);
                if pcm.is_empty() {
                    unsafe {
                        let _ = ((*(*capture).vtbl).release_buffer)(capture as *mut c_void, frames);
                    }
                    continue;
                }
                let chunk = AudioChunk {
                    sequence,
                    sample_rate_hz: 24000,
                    channels: 1,
                    pcm_s16le: pcm,
                    captured_at: monotonic_millis(),
                };
                sequence = sequence.wrapping_add(1);
                if tx.send(Ok(chunk)).is_err() {
                    unsafe {
                        let _ = ((*(*capture).vtbl).release_buffer)(capture as *mut c_void, frames);
                    }
                    break;
                }
            }
            unsafe {
                let _ = ((*(*capture).vtbl).release_buffer)(capture as *mut c_void, frames);
            }
        }

        unsafe {
            let _ = ((*(*audio_client).vtbl).stop)(audio_client as *mut c_void);
            let _ = ((*(*capture).vtbl).iunknown.release)(capture as *mut c_void);
            let _ = ((*(*audio_client).vtbl).iunknown.release)(audio_client as *mut c_void);
            let _ = ((*(*device).vtbl).iunknown.release)(device as *mut c_void);
            let _ = ((*(*enumerator).vtbl).iunknown.release)(enumerator as *mut c_void);
            CoUninitialize();
        }
        Ok(())
    }

    pub struct NativeAudioStream {
        rx: Receiver<Result<AudioChunk, AudioError>>,
        cancel: Arc<AtomicBool>,
        worker: Option<JoinHandle<()>>,
    }

    impl AudioStream for NativeAudioStream {
        fn next_chunk(&mut self) -> Result<Option<AudioChunk>, AudioError> {
            if self.cancel.load(Ordering::SeqCst) {
                return Err(AudioError::Cancelled);
            }
            match self.rx.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(Ok(chunk)) => Ok(Some(chunk)),
                Ok(Err(error)) => Err(error),
                Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
                Err(mpsc::RecvTimeoutError::Disconnected) => Err(AudioError::WorkerStopped),
            }
        }

        fn stop(&mut self) -> Result<(), AudioError> {
            self.cancel.store(true, Ordering::SeqCst);
            if let Some(worker) = self.worker.take()
                && let Err(_) = worker.join()
            {
                return Err(AudioError::WorkerStopped);
            }
            Ok(())
        }
    }

    impl Drop for NativeAudioStream {
        fn drop(&mut self) {
            self.cancel.store(true, Ordering::SeqCst);
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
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

        #[cfg(not(windows))]
        {
            let mut native = NativeAudio;
            assert!(matches!(native.start(None), Err(AudioError::PlatformUnavailable)));
        }
    }
}
