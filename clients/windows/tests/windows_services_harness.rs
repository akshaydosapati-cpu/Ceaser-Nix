//! Standalone opt-in harness for Developer 2 native service interfaces.
//! It exercises only fake services unless CEASER_NIX_NATIVE_TEST=1 is set.

use ceaser_nix_windows::services::audio::{AudioCapture, AudioPlayback, FakeAudioCapture, NativeAudio, PlaybackChunk};
use ceaser_nix_windows::services::credentials::{CredentialStore, Secret, WindowsProtectedCredentialStore};

#[test]
fn standalone_native_service_harness_is_safe_by_default() {
    let mut capture = FakeAudioCapture::default();
    assert!(capture.start(None).is_ok());

    if std::env::var_os("CEASER_NIX_NATIVE_TEST").is_none() {
        println!("native harness disabled; set CEASER_NIX_NATIVE_TEST=1 only with approval");
        return;
    }

    #[cfg(windows)]
    {
        match ceaser_nix_windows::win::monitor::Monitor::start() {
            Ok(monitor) => {
                drop(monitor);
                println!("native input monitor installed and dropped");
            }
            Err(error) => println!("native input monitor unavailable: {error}"),
        }

        let root = std::env::temp_dir().join(format!(
            "ceaser-nix-native-harness-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis()
        ));
        let mut store = WindowsProtectedCredentialStore::for_directory(root.join("credentials")).unwrap();
        store
            .write("dummy-native-harness", Secret::new(b"dummy-secret"))
            .unwrap();
        assert_eq!(
            store.read("dummy-native-harness").unwrap().unwrap().expose(),
            b"dummy-secret"
        );
        store.delete("dummy-native-harness").unwrap();
        let _ = std::fs::remove_dir_all(root);

        let mut audio = NativeAudio;
        let tone = vec![0u8; 24000 * 2 / 100];
        audio
            .play(PlaybackChunk {
                sequence: 0,
                sample_rate_hz: 24000,
                channels: 1,
                pcm_s16le: tone,
            })
            .unwrap();

        let mut stream = match audio.start(None) {
            Ok(stream) => stream,
            Err(error) => {
                println!("native microphone unavailable: {error:?}");
                return;
            }
        };
        let mut observed = false;
        for _ in 0..20 {
            match stream.next_chunk() {
                Ok(Some(_)) => {
                    observed = true;
                    break;
                }
                Ok(None) => {}
                Err(error) => {
                    println!("native microphone unavailable: {error:?}");
                    break;
                }
            }
        }
        stream.stop().unwrap();
        if observed {
            println!("native microphone capture observed PCM");
        }
    }

    #[cfg(not(windows))]
    println!("native harness has no Windows implementation on this host");
}
