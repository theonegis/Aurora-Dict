//! Playback is opt-in and only called by pronunciation button handlers.
use rodio::{Decoder, OutputStream, Sink};
use std::{
    io::Cursor,
    process::{Child, Command},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
#[derive(Default)]
pub struct Audio {
    generation: AtomicU64,
    child: Mutex<Option<Child>>,
}
impl Audio {
    pub fn cancel(&self) -> u64 {
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        if let Ok(mut child) = self.child.lock() {
            if let Some(mut child) = child.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
        generation
    }
    fn current(&self, id: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == id
    }
    pub async fn play(
        self: Arc<Self>,
        id: u64,
        word: String,
        language: String,
        url: String,
    ) -> Result<(), String> {
        if !self.current(id) {
            return Ok(());
        }
        if let Ok(url) = audio_url(&url) {
            if let Ok(bytes) = download(&url).await {
                let audio = self.clone();
                let played = tokio::task::spawn_blocking(move || audio.play_bytes(id, bytes))
                    .await
                    .map_err(|e| e.to_string())?;
                if played.is_ok() || !self.current(id) {
                    return Ok(());
                }
            }
        }
        if !self.current(id) {
            return Ok(());
        }
        tokio::task::spawn_blocking(move || self.speak(id, &word, &language))
            .await
            .map_err(|e| e.to_string())?
    }
    fn play_bytes(&self, id: u64, bytes: Vec<u8>) -> Result<(), String> {
        let source = Decoder::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
        if !self.current(id) {
            return Ok(());
        }
        let (_stream, handle) = OutputStream::try_default().map_err(|e| e.to_string())?;
        let sink = Sink::try_new(&handle).map_err(|e| e.to_string())?;
        sink.append(source);
        while !sink.empty() {
            if !self.current(id) {
                sink.stop();
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }
    fn speak(&self, id: u64, word: &str, language: &str) -> Result<(), String> {
        let mut command = speech_command(word, language);
        #[cfg(target_os = "macos")]
        if let Some(voice) = mac_voice(language) {
            command.arg("-v").arg(voice);
        }
        // The word is an argument or environment value, never shell source.
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        {
            command.arg("--").arg(word);
        }
        let mut guard = self.child.lock().map_err(|_| "朗读状态不可用")?;
        if !self.current(id) {
            return Ok(());
        }
        *guard = Some(
            command
                .spawn()
                .map_err(|e| format!("系统朗读不可用：{e}"))?,
        );
        drop(guard);
        loop {
            if !self.current(id) {
                return Ok(());
            }
            let mut child = self.child.lock().map_err(|_| "朗读状态不可用")?;
            match child
                .as_mut()
                .map(|c| c.try_wait())
                .transpose()
                .map_err(|e| e.to_string())?
                .flatten()
            {
                Some(status) => {
                    child.take();
                    return if status.success() {
                        Ok(())
                    } else {
                        Err("系统朗读失败。".into())
                    };
                }
                None => {}
            }
            drop(child);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        self.cancel();
    }
}
pub fn audio_url(url: &str) -> Result<String, String> {
    let url = url
        .trim()
        .replace("http://dict.youdao.com/", "https://dict.youdao.com/");
    let parsed = reqwest::Url::parse(&url).map_err(|e| e.to_string())?;
    if parsed.scheme() != "https" || parsed.host_str().is_none() {
        return Err("不支持的音频地址".into());
    }
    Ok(parsed.to_string())
}
async fn download(url: &str) -> Result<Vec<u8>, String> {
    const LIMIT: usize = 2 * 1024 * 1024;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    if response.content_length().is_some_and(|n| n > LIMIT as u64) {
        return Err("音频文件过大".into());
    }
    let mut bytes = vec![];
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() + chunk.len() > LIMIT {
            return Err("音频文件过大".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
fn speech_command(word: &str, language: &str) -> Command {
    #[cfg(target_os = "macos")]
    {
        let _ = (word, language);
        Command::new("/usr/bin/say")
    }
    #[cfg(target_os = "linux")]
    {
        let mut c = Command::new("espeak-ng");
        c.args([
            "-v",
            if language == "en-GB" {
                "en-gb"
            } else {
                "en-us"
            },
        ]);
        let _ = word;
        c
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("powershell.exe");
        c.creation_flags(0x08000000);
        c.args(["-NoProfile","-NonInteractive","-Command","Add-Type -AssemblyName System.Speech; $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; try {$s.SelectVoiceByHints([System.Speech.Synthesis.VoiceGender]::NotSet,[System.Speech.Synthesis.VoiceAge]::NotSet,0,[System.Globalization.CultureInfo]::GetCultureInfo($env:AURORA_SPEECH_LANGUAGE))} catch {}; $s.Speak($env:AURORA_SPEECH_WORD)"]).env("AURORA_SPEECH_WORD",word).env("AURORA_SPEECH_LANGUAGE",language);
        c
    }
}
#[cfg(target_os = "macos")]
fn mac_voice(language: &str) -> Option<String> {
    use std::sync::OnceLock;
    static VOICES: OnceLock<Vec<String>> = OnceLock::new();
    let voices = VOICES.get_or_init(|| {
        Command::new("/usr/bin/say")
            .args(["-v", "?"])
            .output()
            .ok()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default()
    });
    let locale = if language == "en-GB" {
        "en_GB"
    } else {
        "en_US"
    };
    let preferred = if language == "en-GB" {
        "Daniel"
    } else {
        "Samantha"
    };
    voices
        .iter()
        .find(|s| s.starts_with(preferred) && s.contains(locale))
        .or_else(|| voices.iter().find(|s| s.contains(locale)))
        .and_then(|s| s.split_once(locale).map(|(name, _)| name.trim().to_owned()))
}
#[cfg(test)]
mod tests {
    use super::*;
    use core::prelude::v1::test;
    #[test]
    fn validates_audio_urls_without_opening_audio_device() {
        assert!(audio_url("file:///tmp/a.mp3").is_err());
        assert!(audio_url("javascript:alert(1)").is_err());
        assert!(audio_url("http://other.test/a.mp3").is_err());
        assert!(
            audio_url("http://dict.youdao.com/dictvoice?audio=good&type=1")
                .unwrap()
                .starts_with("https://dict.youdao.com/")
        );
    }
    #[test]
    fn cancels_previous_generation_without_playback() {
        let audio = Audio::default();
        let first = audio.cancel();
        assert!(audio.current(first));
        audio.cancel();
        assert!(!audio.current(first));
    }
    #[test]
    fn command_does_not_interpolate_word() {
        let command = speech_command("`touch /tmp/bad` $(echo hello)", "en-GB");
        assert!(!command
            .get_args()
            .any(|arg| arg.to_string_lossy().contains("touch /tmp/bad")));
    }
    #[test]
    fn silent_wav_decodes_without_an_output_device() {
        use rodio::Source;
        let samples = 80u32;
        let data_size = samples * 2;
        let mut bytes = vec![];
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_size).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&8000u32.to_le_bytes());
        bytes.extend_from_slice(&16000u32.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_size.to_le_bytes());
        bytes.resize(bytes.len() + data_size as usize, 0);
        let source = Decoder::new(Cursor::new(bytes)).unwrap();
        assert_eq!(source.channels(), 1);
        assert_eq!(source.sample_rate(), 8000);
        assert_eq!(source.count(), samples as usize);
    }
    #[test]
    #[ignore = "Opt-in online decoding; never creates an output stream or plays sound"]
    fn online_pronunciation_decodes_without_playback() {
        let url =
            audio_url(&std::env::var("AURORA_TEST_AUDIO_URL").expect("Set AURORA_TEST_AUDIO_URL"))
                .unwrap();
        let bytes = tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(download(&url))
            .unwrap();
        let samples = Decoder::new(Cursor::new(bytes)).unwrap().take(4096).count();
        assert!(samples > 0);
        println!("Decoded {samples} samples without playback");
    }
}
