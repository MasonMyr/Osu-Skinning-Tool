//! The running game: finding osu!stable and handing it a skin, which it unpacks over the folder of
//! the same name, turns on and reloads.
use crate::skin::{self, archive};
use std::{fs, path::{Path, PathBuf}, process::Command, sync::mpsc, thread::sleep, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HWND, LPARAM},
    System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION},
    UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible},
};

/// How long the game may take to pick the file up.
const PATIENCE: Duration = Duration::from_secs(10);
/// The game moves the file away first and unpacks it right after.
const UNPACK: Duration = Duration::from_secs(1);

/// What the game is doing, as far as its window tells.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Game {
    Missing,
    Ready,
    /// A beatmap is being played, watched or edited.
    Busy,
}

/// The name of the window is `osu!`, and `osu!  - Artist - Title [Difficulty]` while a beatmap is open.
fn state_of(title: &str) -> Game {
    if title.contains(" - ") { Game::Busy } else { Game::Ready }
}

/// osu!lazer has the same title and file name, but only stable is a Windows Forms program.
fn is_stable(title: &str, class: &str, program: &str) -> bool {
    title.starts_with("osu!") && class.starts_with("WindowsForms10.") && program.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case("osu!.exe"))
}

fn text(read: impl FnOnce(&mut [u16]) -> i32) -> String {
    let mut buffer = [0u16; 512];
    let length = read(&mut buffer).max(0) as usize;
    String::from_utf16_lossy(&buffer[..length.min(buffer.len())])
}

fn program_of(window: HWND) -> Option<String> {
    let mut id = 0;
    // SAFETY: plain calls; a window that is gone gives the id 0, which cannot be opened.
    let process = unsafe {
        GetWindowThreadProcessId(window, &mut id);
        OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id)
    };
    if process.is_null() {
        return None;
    }
    let program = text(|b| {
        let mut length = b.len() as u32;
        // SAFETY: `length` is the size of the buffer and receives the number of characters.
        if unsafe { QueryFullProcessImageNameW(process, 0, b.as_mut_ptr(), &mut length) } == 0 { 0 } else { length as i32 }
    });
    // SAFETY: the handle was opened above and is closed once.
    unsafe { CloseHandle(process) };
    Some(program)
}

struct Running {
    title: String,
    program: PathBuf,
}

/// The window of osu!stable.
fn running() -> Option<Running> {
    unsafe extern "system" fn check(window: HWND, found: LPARAM) -> i32 {
        // SAFETY: `found` is the option below, which outlives the enumeration.
        let found = unsafe { &mut *(found as *mut Option<Running>) };
        // SAFETY: the lengths are those of the buffers.
        let (title, class) = unsafe {
            if IsWindowVisible(window) == 0 {
                return 1;
            }
            (text(|b| GetWindowTextW(window, b.as_mut_ptr(), b.len() as i32)), text(|b| GetClassNameW(window, b.as_mut_ptr(), b.len() as i32)))
        };
        // The program is asked last: that is the slow part.
        if title.starts_with("osu!") {
            let program = program_of(window).unwrap_or_default();
            if is_stable(&title, &class, &program) {
                *found = Some(Running { title, program: program.into() });
                return 0;
            }
        }
        1
    }
    let mut found: Option<Running> = None;
    // SAFETY: the callback runs only during this call.
    unsafe { EnumWindows(Some(check), &raw mut found as LPARAM) };
    found
}

/// Tests must never reach a game that happens to run.
#[cfg(not(test))]
pub fn game() -> Game {
    running().map_or(Game::Missing, |g| state_of(&g.title))
}

/// Is the skin one of this game's own folders? Any other would be copied over its namesake there.
fn belongs_to(program: &Path, skin: &Path) -> bool {
    let own = program.parent().and_then(|p| fs::canonicalize(p.join("Skins")).ok());
    own.is_some() && skin.parent().and_then(|p| fs::canonicalize(p).ok()) == own
}

/// Packs the skin under the name of its folder and opens that file with the game.
fn checked(skin: &Path) -> Result<Running, String> {
    let game = running().ok_or_else(|| tr!("osu! is not running", "osu! не запущена").to_string())?;
    if state_of(&game.title) == Game::Busy {
        return Err(busy().into());
    }
    if !belongs_to(&game.program, skin) {
        return Err(tr!("This skin is not in the Skins folder of the running osu!", "Этот скин лежит не в папке Skins запущенной osu!").into());
    }
    Ok(game)
}

/// Would the running game take this skin? Asked before anything is saved for it.
#[cfg(not(test))]
pub fn accepts(skin: &Path) -> Result<(), String> {
    checked(skin).map(|_| ())
}

fn hand_over(skin: &Path) -> Result<(), String> {
    let game = checked(skin)?;
    let temp = std::env::temp_dir().join(format!("{}-{}", env!("CARGO_PKG_NAME"), std::process::id()));
    let result = deliver(&game.program, skin, &temp);
    let _ = fs::remove_dir_all(&temp);
    result
}

fn deliver(program: &Path, skin: &Path, temp: &Path) -> Result<(), String> {
    fs::create_dir_all(temp).map_err(|e| e.to_string())?;
    let osk = temp.join(format!("{}.osk", skin::name_of(skin)));
    archive::export(skin, &osk)?;
    // The running game gets the file name, and the second copy quits.
    Command::new(program).arg(&osk).current_dir(program.parent().unwrap_or(temp)).spawn().map_err(|e| format!("{}: {e}", program.display()))?;
    let start = Instant::now();
    while osk.exists() {
        if start.elapsed() > PATIENCE {
            return Err(tr!("osu! did not take the skin. Open its main menu and try again. If it runs as administrator, start OST the same way", "osu! не приняла скин. Откройте в ней главное меню и попробуйте ещё раз. Если она запущена от администратора, так же запустите и OST").into());
        }
        sleep(Duration::from_millis(50));
    }
    sleep(UNPACK);
    Ok(())
}

pub fn busy() -> &'static str {
    tr!("A beatmap is open in osu!. Leave it first, so nothing interrupts the play", "В osu! открыта карта. Сначала выйдите из неё, чтобы не прервать игру")
}

/// Hands the skin over on another thread, because the game takes a moment.
#[cfg(not(test))]
pub fn open_skin(ctx: egui::Context, skin: PathBuf) -> mpsc::Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(hand_over(&skin));
        ctx.request_repaint();
    });
    rx
}

#[cfg(test)]
pub use fake::{accepts, game, open_skin};

/// Stands in for the game in tests of the interface.
#[cfg(test)]
pub mod fake {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// The sender of an answer that is being held back, once there is one.
    type Held = Option<mpsc::Sender<Result<(), String>>>;

    thread_local! {
        pub static GAME: Cell<Game> = const { Cell::new(Game::Missing) };
        /// How many times a skin was handed over.
        pub static OPENED: Cell<usize> = const { Cell::new(0) };
        /// The game does not take this skin.
        pub static REFUSES: Cell<bool> = const { Cell::new(false) };
        /// With `Some`, the answer waits until the test sends it.
        pub static HELD: RefCell<Option<Held>> = const { RefCell::new(None) };
    }

    pub fn accepts(_: &Path) -> Result<(), String> {
        if REFUSES.get() { Err("not this skin".into()) } else { Ok(()) }
    }

    pub fn game() -> Game {
        GAME.get()
    }

    pub fn open_skin(_: egui::Context, _: PathBuf) -> mpsc::Receiver<Result<(), String>> {
        OPENED.set(OPENED.get() + 1);
        let (tx, rx) = mpsc::channel();
        HELD.with_borrow_mut(|held| match held {
            Some(waiting) => *waiting = Some(tx),
            None => tx.send(Ok(())).unwrap(),
        });
        rx
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_game_by_its_window() {
        let class = "WindowsForms10.Window.2b.app.0.bb8560_r6_ad1";
        assert!(is_stable("osu!", class, "D:\\osu!\\osu!.exe"));
        assert!(is_stable("osu!cuttingedge b20261201", class, "C:\\Games\\OSU!.EXE"));
        // osu!lazer, a browser tab and a folder window.
        assert!(!is_stable("osu!", "SDL_app", "C:\\osulazer\\current\\osu!.exe"));
        assert!(!is_stable("osu! - Chrome", "Chrome_WidgetWin_1", "C:\\chrome.exe"));
        assert!(!is_stable("osu!", "CabinetWClass", "C:\\Windows\\explorer.exe"));
        assert_eq!(state_of("osu!"), Game::Ready);
        assert_eq!(state_of("osu!  - Camellia - Exit This Earth's Atomosphere [Evolution]"), Game::Busy);
    }

    #[test]
    fn takes_only_skins_of_this_game() {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-game-{}", std::process::id()));
        for dir in ["game/Skins/mine", "elsewhere/mine"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        let program = root.join("game/osu!.exe");
        assert!(belongs_to(&program, &root.join("game/SKINS/mine")));
        assert!(!belongs_to(&program, &root.join("elsewhere/mine")));
        assert!(!belongs_to(&root.join("nowhere/osu!.exe"), &root.join("elsewhere/mine")));
        fs::remove_dir_all(&root).unwrap();
    }

    /// Turns a skin on in the running game: `SKIN=… cargo test hands_over -- --ignored`.
    #[test]
    #[ignore]
    fn hands_over_the_skin() {
        hand_over(Path::new(&std::env::var_os("SKIN").expect("SKIN"))).unwrap();
    }
}
