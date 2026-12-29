//! Skin sounds: listing, playing, replacing. Replaced files are backed up like pictures.
use crate::skin::Skin;
use std::{fs, io::Cursor, path::{Path, PathBuf}, time::{Duration, Instant}};

pub const EXTENSIONS: [&str; 3] = ["wav", "mp3", "ogg"];

/// Names from the osu! wiki; any other audio file in the skin is listed too.
pub const KNOWN: &[(&str, &str)] = &[
    ("Hitsounds", "normal-hitnormal normal-hitwhistle normal-hitfinish normal-hitclap normal-slidertick normal-sliderslide normal-sliderwhistle soft-hitnormal soft-hitwhistle soft-hitfinish soft-hitclap soft-slidertick soft-sliderslide soft-sliderwhistle drum-hitnormal drum-hitwhistle drum-hitfinish drum-hitclap drum-slidertick drum-sliderslide drum-sliderwhistle"),
    ("taiko", "taiko-normal-hitnormal taiko-normal-hitwhistle taiko-normal-hitfinish taiko-normal-hitclap taiko-soft-hitnormal taiko-soft-hitwhistle taiko-soft-hitfinish taiko-soft-hitclap"),
    ("Gameplay", "combobreak failsound sectionpass sectionfail applause spinnerspin spinnerbonus count1s count2s count3s gos readys"),
    ("Menu", "menuclick menuhit menuback click-short click-short-confirm"),
];

/// A valid WAV file with no samples: the usual way to silence a sound.
fn silence() -> Vec<u8> {
    let mut wav = b"RIFF$\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
    wav.extend(44100u32.to_le_bytes());
    wav.extend(88200u32.to_le_bytes());
    wav.extend(b"\x02\0\x10\0data\0\0\0\0");
    wav
}

impl Skin {
    pub fn sound(&self, name: &str) -> Option<PathBuf> {
        EXTENSIONS.iter().map(|e| self.dir.join(format!("{name}.{e}"))).find(|p| p.is_file())
    }

    /// Audio files of the skin, without extension.
    pub fn sounds(&self) -> Vec<String> {
        let entries = fs::read_dir(&self.dir).into_iter().flatten().flatten();
        entries
            .filter_map(|e| {
                let p = e.path();
                let ext = p.extension()?.to_str()?.to_lowercase();
                EXTENSIONS.contains(&ext.as_str()).then_some(())?;
                Some(p.file_stem()?.to_str()?.to_string())
            })
            .collect()
    }

    pub fn sound_edited(&self, name: &str) -> bool {
        self.meta(name, "sound").is_file()
    }

    fn write_sound(&self, name: &str, ext: &str, bytes: &[u8]) -> Result<(), String> {
        let files = EXTENSIONS.map(|e| format!("{name}.{e}"));
        self.record(name, "sound", "", &files)?;
        // The game picks one extension, so the others have to go.
        for file in &files {
            let path = self.dir.join(file);
            if path.is_file() {
                fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
        let path = self.dir.join(format!("{name}.{ext}"));
        fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn replace_sound(&self, name: &str, from: &Path) -> Result<(), String> {
        let ext = from.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if !EXTENSIONS.contains(&ext.as_str()) {
            return Err(tr!("A wav, mp3 or ogg file is required", "Нужен файл wav, mp3 или ogg").into());
        }
        let bytes = fs::read(from).map_err(|e| format!("{}: {e}", from.display()))?;
        self.write_sound(name, &ext, &bytes)
    }

    pub fn silence_sound(&self, name: &str) -> Result<(), String> {
        self.write_sound(name, "wav", &silence())
    }

    pub fn revert_sound(&self, name: &str) -> Result<(), String> {
        if !self.sound_edited(name) {
            return Ok(());
        }
        self.restore(&EXTENSIONS.map(|e| format!("{name}.{e}")), &self.meta(name, "sound"))
    }
}

/// Works on a copy in memory, so a sound that plays can still be replaced or deleted.
fn decoder(path: &Path) -> Result<rodio::Decoder<Cursor<Vec<u8>>>, String> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let len = bytes.len() as u64;
    rodio::Decoder::builder().with_data(Cursor::new(bytes)).with_byte_len(len).with_seekable(true).build().map_err(|e| trf!("Could not read the sound: {e}", "Не удалось прочитать звук: {e}"))
}

/// Nothing to hear: an empty file, no samples or only zeroes. Skins mute sounds in all these ways.
pub fn silent(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|m| m.len() == 0) || decoder(path).is_ok_and(|mut d| d.all(|sample| sample.abs() < 1e-4))
}

#[link(name = "winmm")]
unsafe extern "system" {
    fn PlaySoundW(name: *const u16, module: *const std::ffi::c_void, flags: u32) -> i32;
}

/// Windows reads .wav files with old codecs (GSM 6.10, ADPCM) that some skins have and rodio does not
/// know. Without a path it stops what plays. Returns whether it worked.
fn play_by_windows(path: Option<&Path>, flags: u32) -> bool {
    use std::os::windows::ffi::OsStrExt;
    const NO_DEFAULT_FILE: u32 = 0x2 | 0x20000;
    let name: Option<Vec<u16>> = path.map(|p| p.as_os_str().encode_wide().chain([0]).collect());
    // SAFETY: the name ends with a zero and lives until the call returns; Windows copies it.
    unsafe { PlaySoundW(name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()), std::ptr::null(), NO_DEFAULT_FILE | flags) != 0 }
}

const ASYNC: u32 = 0x1;

/// How long a .wav plays, by the bytes per second in its header. Windows does not tell when it is done.
fn wav_length(bytes: &[u8]) -> Duration {
    let rate = bytes.get(28..32).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    Duration::from_secs_f64(bytes.len() as f64 / rate.max(1) as f64)
}

#[derive(Default)]
pub struct Player {
    output: Option<(rodio::MixerDeviceSink, rodio::Player)>,
    /// The file that plays and, when Windows plays it, the moment it ends.
    current: Option<(PathBuf, Option<Instant>)>,
}

impl Player {
    pub fn stop(&mut self) {
        if self.current.take().is_some() {
            play_by_windows(None, 0);
            if let Some((_, player)) = &self.output {
                player.stop();
            }
        }
    }

    /// The file that plays right now.
    pub fn playing(&mut self) -> Option<&Path> {
        let done = match &self.current {
            Some((_, Some(end))) => Instant::now() >= *end,
            Some((_, None)) => self.output.as_ref().is_none_or(|o| o.1.empty()),
            None => false,
        };
        if done {
            self.current = None;
        }
        self.current.as_ref().map(|c| c.0.as_path())
    }

    pub fn play(&mut self, path: &Path) -> Result<(), String> {
        self.stop();
        let sound = match decoder(path) {
            Ok(sound) => sound,
            Err(e) if !play_by_windows(Some(path), ASYNC) => return Err(e),
            Err(_) => {
                let length = fs::read(path).map(|b| wav_length(&b)).unwrap_or_default();
                self.current = Some((path.to_path_buf(), Some(Instant::now() + length)));
                return Ok(());
            }
        };
        if self.output.is_none() {
            let mut sink = rodio::DeviceSinkBuilder::open_default_sink().map_err(|e| trf!("No audio device: {e}", "Нет аудиоустройства: {e}"))?;
            sink.log_on_drop(false);
            let player = rodio::Player::connect_new(sink.mixer());
            self.output = Some((sink, player));
        }
        let player = &self.output.as_ref().unwrap().1;
        player.append(sound);
        player.play();
        self.current = Some((path.to_path_buf(), None));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs an audio device: `cargo test -- --ignored`.
    #[test]
    #[ignore]
    fn plays_and_stops() {
        let path = std::env::temp_dir().join(format!("osu-skin-editor-play-{}.wav", std::process::id()));
        // One quiet second at 44100 Hz, 16 bit.
        let data = [30u8, 0].repeat(44100);
        fs::write(&path, [&b"RIFF"[..], &(36 + data.len() as u32).to_le_bytes(), &silence()[8..40], &(data.len() as u32).to_le_bytes(), &data].concat()).unwrap();
        assert_eq!(wav_length(&fs::read(&path).unwrap()).as_millis(), 1000);
        let mut player = Player::default();
        player.play(&path).unwrap();
        assert_eq!(player.playing(), Some(path.as_path()));
        // The file is free while it plays.
        fs::remove_file(&path).unwrap();
        fs::write(&path, "new").unwrap();
        player.stop();
        assert_eq!(player.playing(), None);
        fs::write(&path, [&b"RIFF"[..], &(36 + data.len() as u32).to_le_bytes(), &silence()[8..40], &(data.len() as u32).to_le_bytes(), &data].concat()).unwrap();
        player.play(&path).unwrap();
        std::thread::sleep(Duration::from_millis(1600));
        assert_eq!(player.playing(), None, "it ends by itself");
        fs::remove_file(&path).unwrap();
    }

    #[test]
    fn replace_and_revert_sound() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-sound-{}", std::process::id()));
        let skin = Skin::create(&root, "t", crate::skin::catalog::Template::FULL).unwrap();
        fs::write(skin.dir.join("combobreak.mp3"), "old").unwrap();
        skin.silence_sound("combobreak").unwrap();
        skin.silence_sound("combobreak").unwrap();
        assert_eq!(skin.sound("combobreak").unwrap(), skin.dir.join("combobreak.wav"));
        assert!(rodio::Decoder::try_from(fs::File::open(skin.sound("combobreak").unwrap()).unwrap()).is_ok());
        // Muted by us, empty, full of zeroes, and one that can be heard.
        let wav = |sample: u8| [&b"RIFF"[..], &44u32.to_le_bytes(), &silence()[8..40], &8u32.to_le_bytes(), &[sample; 8]].concat();
        for (name, bytes, muted) in [("empty.wav", vec![], true), ("zero.wav", wav(0), true), ("loud.wav", wav(50), false)] {
            fs::write(root.join(name), bytes).unwrap();
            assert_eq!(silent(&root.join(name)), muted, "{name}");
        }
        assert!(silent(&skin.sound("combobreak").unwrap()));
        skin.revert_sound("combobreak").unwrap();
        assert_eq!(fs::read(skin.sound("combobreak").unwrap()).unwrap(), b"old");
        assert!(!skin.dir.join("combobreak.wav").exists() && !skin.sound_edited("combobreak"));
        fs::remove_dir_all(&root).unwrap();
    }
}
