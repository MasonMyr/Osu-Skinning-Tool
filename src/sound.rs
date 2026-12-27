//! Skin sounds: listing, playing, replacing. Replaced files are backed up like pictures.
use crate::skin::Skin;
use std::{fs, path::{Path, PathBuf}};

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

#[derive(Default)]
pub struct Player {
    output: Option<(rodio::MixerDeviceSink, rodio::Player)>,
}

impl Player {
    pub fn play(&mut self, path: &Path) -> Result<(), String> {
        if self.output.is_none() {
            let mut sink = rodio::DeviceSinkBuilder::open_default_sink().map_err(|e| trf!("No audio device: {e}", "Нет аудиоустройства: {e}"))?;
            sink.log_on_drop(false);
            let player = rodio::Player::connect_new(sink.mixer());
            self.output = Some((sink, player));
        }
        let player = &self.output.as_ref().unwrap().1;
        player.stop();
        let file = fs::File::open(path).map_err(|e| e.to_string())?;
        player.append(rodio::Decoder::try_from(file).map_err(|e| trf!("Could not read the sound: {e}", "Не удалось прочитать звук: {e}"))?);
        player.play();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replace_and_revert_sound() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-sound-{}", std::process::id()));
        let skin = Skin::create(&root, "t", crate::catalog::Template::FULL).unwrap();
        fs::write(skin.dir.join("combobreak.mp3"), "old").unwrap();
        skin.silence_sound("combobreak").unwrap();
        skin.silence_sound("combobreak").unwrap();
        assert_eq!(skin.sound("combobreak").unwrap(), skin.dir.join("combobreak.wav"));
        assert!(rodio::Decoder::try_from(fs::File::open(skin.sound("combobreak").unwrap()).unwrap()).is_ok());
        skin.revert_sound("combobreak").unwrap();
        assert_eq!(fs::read(skin.sound("combobreak").unwrap()).unwrap(), b"old");
        assert!(!skin.dir.join("combobreak.wav").exists() && !skin.sound_edited("combobreak"));
        fs::remove_dir_all(&root).unwrap();
    }
}
