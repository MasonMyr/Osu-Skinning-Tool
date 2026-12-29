//! Drives the real interface without a window: finds buttons by their text, clicks, types, drags,
//! and checks what ended up on disk. Native file dialogs are the only thing it cannot reach.
use super::*;
use crate::skin::{catalog::Template, ini};
use egui::{pos2, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape};

struct Robot {
    ctx: egui::Context,
    app: App,
    time: f64,
    root: PathBuf,
    /// Text on the screen after the last frame, bottom layer first.
    seen: Vec<(String, Rect)>,
    /// Red marks: elements that are turned off.
    off: usize,
}

fn collect(shape: &Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
    match shape {
        Shape::Vec(all) => all.iter().for_each(|s| collect(s, clip, out)),
        Shape::Text(t) => {
            let rect = t.galley.rect.translate(t.pos.to_vec2());
            if clip.contains(rect.center()) {
                out.push((t.galley.text().to_string(), rect));
            }
        }
        _ => {}
    }
}

impl Robot {
    fn new(tag: &str) -> Self {
        let root = std::env::temp_dir().join(format!("osu-skin-editor-robot-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let ctx = egui::Context::default();
        let mut app = App::new(&ctx);
        app.skins_dir = root.clone();
        let mut robot = Robot { ctx, app, time: 1.0, root, seen: Vec::new(), off: 0 };
        robot.idle();
        robot
    }

    /// A robot with an open skin made by the program itself.
    fn with_skin(tag: &str, template: Template) -> Self {
        let mut robot = Robot::new(tag);
        let skin = Skin::create(&robot.root, "mine", template);
        robot.app.open(skin);
        robot.idle();
        robot
    }

    fn frame(&mut self, mut events: Vec<Event>, modifiers: Modifiers) {
        events.insert(0, Event::ModifiersChanged(modifiers));
        self.time += 0.1;
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1360.0, 840.0))), time: Some(self.time), events, focused: true, ..Default::default() };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.frame(ui));
        out.textures_delta.clear();
        self.seen.clear();
        self.off = out.shapes.iter().filter(|s| matches!(&s.shape, Shape::Circle(c) if c.fill == theme::RED)).count();
        for s in &out.shapes {
            collect(&s.shape, s.clip_rect, &mut self.seen);
        }
    }

    /// Lets animations finish.
    fn idle(&mut self) {
        (0..8).for_each(|_| self.frame(Vec::new(), Modifiers::NONE));
    }

    fn sees(&self, text: &str) -> bool {
        self.seen.iter().any(|s| s.0.contains(text))
    }

    /// The topmost text that is exactly this.
    #[track_caller]
    fn find(&self, text: &str) -> Pos2 {
        let hit = self.seen.iter().rev().find(|s| s.0 == text);
        hit.unwrap_or_else(|| panic!("no \"{text}\" on the screen: {:?}", self.seen.iter().map(|s| &s.0).collect::<Vec<_>>())).1.center()
    }

    fn button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
    }

    fn click_at(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        self.frame(vec![Self::button(pos, true)], Modifiers::NONE);
        self.frame(vec![Self::button(pos, false)], Modifiers::NONE);
        self.idle();
    }

    #[track_caller]
    fn click(&mut self, text: &str) {
        let pos = self.find(text);
        self.click_at(pos);
    }

    fn drag(&mut self, from: Pos2, by: Vec2) {
        self.frame(vec![Event::PointerMoved(from)], Modifiers::NONE);
        self.frame(vec![Self::button(from, true)], Modifiers::NONE);
        for step in 1..=5 {
            self.frame(vec![Event::PointerMoved(from + by * (step as f32 / 5.0))], Modifiers::NONE);
        }
        self.frame(vec![Self::button(from + by, false)], Modifiers::NONE);
        self.idle();
    }

    fn wheel(&mut self, at: Pos2, by: f32) {
        self.frame(vec![Event::PointerMoved(at)], Modifiers::NONE);
        self.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, by), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::NONE }], Modifiers::NONE);
        self.idle();
    }

    /// The "Mute" button in the row of this sound.
    fn mute(&mut self, sound: &str) {
        let row = self.find(sound);
        let button = self.seen.iter().filter(|s| s.0 == "Mute").min_by(|a, b| (a.1.center().y - row.y).abs().total_cmp(&(b.1.center().y - row.y).abs())).unwrap().1.center();
        self.click_at(button);
    }

    fn write(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())], Modifiers::NONE);
        self.idle();
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }], modifiers);
        }
        self.idle();
    }

    fn undo(&mut self) {
        self.key(Key::Z, Modifiers::COMMAND);
    }

    /// Chooses an element through the search field of the list.
    #[track_caller]
    fn choose(&mut self, name: &str) {
        self.app.filter = name.into();
        self.idle();
        self.click(name);
        assert_eq!(self.app.selected.as_deref(), Some(name));
    }

    fn skin(&self) -> &Skin {
        self.app.skin.as_ref().unwrap()
    }

    fn bytes(&self, file: &str) -> Option<Vec<u8>> {
        std::fs::read(self.skin().dir.join(file)).ok()
    }

    #[track_caller]
    fn calm(&self) {
        assert!(!self.app.status.1, "an error is shown: {}", self.app.status.0);
    }
}

impl Drop for Robot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

const OSU: Template = Template { full: true, modes: [true, false, false, false] };

#[test]
fn tells_about_a_newer_version() {
    use crate::update::fake::ANSWER;
    let answer = |a: Result<Option<&str>, &str>| ANSWER.set(a.map(|v| v.map(String::from)).map_err(String::from));
    // At start: silence unless there is something new.
    for quiet in [Ok(None), Err("offline")] {
        answer(quiet);
        let r = Robot::new("quiet");
        assert!(r.sees("Check for updates") && !r.sees("latest version") && !r.sees("Could not check"));
    }
    answer(Ok(Some("9.0.0")));
    let mut r = Robot::new("news");
    assert!(r.sees("Version 9.0.0 is available"));
    // Asked for, every answer is shown.
    for (next, shown) in [(Ok(None), "You have the latest version"), (Err("offline"), "Could not check: offline"), (Ok(Some("9.0.1")), "Version 9.0.1 is available")] {
        answer(next);
        r.click("Check for updates");
        assert!(r.sees(shown), "{shown}");
    }
}

#[test]
fn creates_a_skin_from_the_start_screen() {
    let mut r = Robot::new("create");
    assert!(r.sees(concat!("OST ", env!("CARGO_PKG_VERSION"))));
    r.click("Create skin");
    assert!(r.sees("New skin"));
    // Nothing happens before a name and a mode are given.
    r.click("Create");
    assert!(r.app.skin.is_none());
    r.write("Robot skin");
    r.click("Create");
    assert!(r.app.skin.is_none(), "a mode is still missing");
    let modes = r.find("Modes");
    r.click("Minimal");
    assert_eq!(r.find("Modes"), modes, "the dialog does not jump");
    r.click("mania");
    r.click("Create");
    r.calm();
    assert_eq!(r.skin().dir, r.root.join("Robot skin"));
    assert!(r.skin().has("mania-key1") && !r.skin().has("hitcircle"));
    // The list says that other modes are absent and can add them.
    r.click("osu!");
    assert!(r.sees("cursortrail") && r.seen.iter().all(|s| s.0 != "hit100"), "only what the skin has is listed");
    r.click("Add the default ones");
    r.calm();
    assert!(r.skin().has("hitcircle"));
    // Back home the new skin is listed and opens again; the same name is refused in place.
    r.click("← Home");
    assert!(r.app.skin.is_none());
    r.click("Create skin");
    r.write("Robot skin");
    r.click("Create");
    assert!(r.app.skin.is_none() && r.app.creating.is_some());
    r.click("Cancel");
    r.click("Robot skin");
    assert!(r.app.skin.is_some());
}

#[test]
fn edits_saves_and_undoes_an_element() {
    let mut r = Robot::with_skin("edit", OSU);
    let before = r.bytes("hit100.png").unwrap();
    r.choose("hit100");
    r.click("Edit current");
    assert!(r.app.edits["hit100"].dirty && r.sees("not saved"));
    let middle = pos2(710.0, 560.0);
    r.app.snap = false;
    r.drag(middle, vec2(40.0, 0.0));
    let moved = r.app.edits["hit100"].layer;
    assert!(moved.x > 1.0 && moved.y.abs() < 0.5, "{moved:?}");
    // Arrows nudge by one pixel, the wheel resizes.
    r.key(Key::ArrowLeft, Modifiers::NONE);
    assert!((moved.x - r.app.edits["hit100"].layer.x - 1.0).abs() < 0.01);
    r.wheel(middle, 120.0);
    assert!(r.app.edits["hit100"].layer.scale > moved.scale);
    r.key(Key::S, Modifiers::COMMAND);
    r.calm();
    assert_eq!(r.app.unsaved(), 0);
    let saved = r.bytes("hit100.png").unwrap();
    assert!(saved != before && r.bytes("hit100@2x.png").is_some());
    r.click("Restore original");
    assert_eq!((r.bytes("hit100.png").unwrap(), r.bytes("hit100@2x.png")), (before.clone(), None));
    r.undo();
    assert_eq!(r.bytes("hit100.png").unwrap(), saved);
    // All the way back: the save, the wheel, the arrow, the drag, the start of editing.
    (0..8).for_each(|_| r.undo());
    assert_eq!(r.bytes("hit100.png").unwrap(), before);
    assert!(r.app.edits.is_empty() && r.app.undo.is_empty());
}

#[test]
fn blanks_deletes_and_brings_back() {
    let mut r = Robot::with_skin("delete", OSU);
    let before = r.bytes("hit50.png").unwrap();
    r.choose("hit50");
    r.click("Make blank");
    assert!(r.skin().is_blank("hit50") && r.sees("blank"));
    r.undo();
    r.click("Delete");
    assert!(!r.skin().has("hit50") && r.sees("Not in the skin. The game shows its default."));
    r.click("Bring back");
    r.calm();
    assert_eq!(r.bytes("hit50.png").unwrap(), before);
    r.undo();
    r.undo();
    assert_eq!(r.bytes("hit50.png").unwrap(), before);
}

#[test]
fn works_with_frames() {
    let mut r = Robot::with_skin("frames", OSU);
    r.choose("hit300");
    r.click("Duplicate as frame");
    r.click("Duplicate as frame");
    r.click("Duplicate as frame");
    r.calm();
    assert_eq!(r.skin().frames("hit300").len(), 3);
    // Draw on the middle one, then move it to the end.
    r.click("1");
    assert_eq!(r.app.selected.as_deref(), Some("hit300-1"));
    r.click("Add text…");
    r.click_at(r.find("Your text"));
    r.write("HEY");
    r.click("Apply");
    r.click("Save");
    let drawn = r.bytes("hit300-1@2x.png").unwrap();
    r.click("Later →");
    r.calm();
    assert_eq!(r.app.selected.as_deref(), Some("hit300-2"));
    assert_eq!(r.bytes("hit300-2@2x.png").unwrap(), drawn);
    r.click("Remove last");
    assert_eq!(r.skin().frames("hit300").len(), 2);
    r.undo();
    assert_eq!(r.skin().frames("hit300").len(), 3);
    // One from the middle: the drawn one moves up. Then the last: the one before it is chosen.
    r.click("1");
    r.click("Remove this");
    r.calm();
    assert_eq!((r.skin().frames("hit300").len(), r.app.selected.as_deref()), (2, Some("hit300-1")));
    assert_eq!(r.bytes("hit300-1@2x.png").unwrap(), drawn);
    r.click("Remove this");
    assert_eq!((r.skin().frames("hit300").len(), r.app.selected.as_deref()), (1, Some("hit300-0")));
    r.undo();
    r.undo();
    assert_eq!(r.skin().frames("hit300").len(), 3);
    r.click("Remove all");
    assert!(r.skin().frames("hit300").is_empty());
    r.undo();
    assert_eq!(r.skin().frames("hit300").len(), 3);
}

#[test]
fn draws_digits_from_the_list() {
    let mut r = Robot::with_skin("digits", OSU);
    let before = r.bytes("default-4.png").unwrap();
    r.app.filter = "default-".into();
    r.idle();
    r.click("draw from a font");
    assert!(r.sees("Digits from a font") && r.sees("Create · 10"));
    r.click("Create · 10");
    r.calm();
    assert!(r.bytes("default-4.png").unwrap() != before && r.bytes("default-4@2x.png").is_some());
    r.undo();
    assert_eq!(r.bytes("default-4.png").unwrap(), before);
}

#[test]
fn typed_percents_mean_percents() {
    let mut r = Robot::with_skin("percent", OSU);
    r.app.open_digits();
    r.idle();
    // With and without the sign, with a comma, and beyond the limits.
    for (from, typed, shown) in [("100%", "150", "150%"), ("150%", "75%", "75%"), ("75%", "62,4", "62%"), ("62%", "900", "200%")] {
        let field = r.find(from);
        r.click_at(field);
        r.write(typed);
        r.key(Key::Enter, Modifiers::NONE);
        assert!(r.sees(shown), "{typed}: {:?}", r.seen.iter().filter(|s| s.0.contains('%')).collect::<Vec<_>>());
    }
}

#[test]
fn animations_fold_in_the_list() {
    let mut r = Robot::with_skin("fold", OSU);
    let picture = RgbaImage::from_pixel(8, 8, image::Rgba([200, 0, 0, 255]));
    r.app.on_disk("hit300", ["hit300", "hit300-0", "hit300-1"].map(String::from).into(), |s| s.add_frames("hit300", "-", &[picture.clone(), picture], (8, 8))).unwrap();
    r.app.filter = "hit300".into();
    r.idle();
    // The same names are also in the search field, on the canvas and in the right column.
    let line = |r: &Robot, name: &str| r.seen.iter().find(|s| s.0 == name && s.1.left() < 340.0 && s.1.top() > 150.0).map(|s| s.1);
    let listed = |r: &Robot, name: &str| line(r, name).is_some();
    let press = |r: &mut Robot, name: &str| r.click_at(line(r, name).unwrap().center());
    assert!(listed(&r, "hit300") && !listed(&r, "hit300-0"));
    // The name selects and opens, again on the name closes.
    press(&mut r, "hit300");
    assert!(listed(&r, "hit300-0") && r.app.selected.as_deref() == Some("hit300"));
    let (parent, child) = (line(&r, "hit300").unwrap(), line(&r, "hit300-1").unwrap());
    assert!(child.left() > parent.left() && child.top() > parent.top());
    press(&mut r, "hit300-1");
    assert!(r.app.selected.as_deref() == Some("hit300-1") && listed(&r, "hit300-0"));
    press(&mut r, "hit300");
    press(&mut r, "hit300");
    assert!(!listed(&r, "hit300-0"));
    // The arrow opens without selecting anything else; a search for a frame shows it at once.
    r.app.selected = Some("hit50".into());
    r.idle();
    r.click_at(pos2(332.0, line(&r, "hit300").unwrap().center().y));
    assert!(listed(&r, "hit300-0") && r.app.selected.as_deref() == Some("hit50"));
    r.app.unfolded.clear();
    r.choose("hit300-1");
}

#[test]
fn an_animation_without_a_still_picture_is_whole() {
    let mut r = Robot::with_skin("still", OSU);
    let frame = |r: &Robot, i: u32, alpha: u8| {
        RgbaImage::from_pixel(8, 8, image::Rgba([200, 0, 0, alpha])).save(r.skin().dir.join(format!("hit300-{i}.png"))).unwrap();
    };
    std::fs::remove_file(r.skin().dir.join("hit300.png")).unwrap();
    // It fades in, which does not make it blank.
    for (i, alpha) in [(0, 0), (1, 255), (2, 255)] {
        frame(&r, i, alpha);
    }
    r.app.refresh();
    r.app.unfolded.insert("hit300".into());
    r.app.filter = "hit300".into();
    r.idle();
    assert_eq!(r.off, 1, "only the empty frame inside, not the animation");
    let name = r.seen.iter().find(|s| s.0 == "hit300" && s.1.top() > 150.0).unwrap().1.center();
    r.click_at(name);
    assert_eq!(r.app.selected.as_deref(), Some("hit300"));
    assert!(r.app.base.as_ref().unwrap().current.is_some());
    r.click("Delete");
    assert!(r.skin().frames("hit300").is_empty());
    r.undo();
    assert_eq!(r.skin().frames("hit300").len(), 3);
    // One the skin lacks shows the standard picture on the canvas too.
    r.app.filter.clear();
    r.app.delete("sliderb");
    r.app.selected = Some("sliderb".into());
    r.idle();
    let base = r.app.base.as_ref().unwrap();
    assert!(base.absent && base.original.is_some());
}

#[test]
fn opens_the_skin_in_the_game() {
    use crate::osu::{fake::{GAME, OPENED}, Game};
    let mut r = Robot::with_skin("open", OSU);
    let look = |r: &mut Robot, game| {
        GAME.set(game);
        r.time += 2.0;
        r.idle();
    };
    // Nothing is sent without the game or in the middle of a beatmap.
    for game in [Game::Missing, Game::Busy] {
        look(&mut r, game);
        r.click("Open in osu!");
        assert_eq!(OPENED.get(), 0, "{game:?}");
    }
    look(&mut r, Game::Ready);
    r.choose("hit100");
    r.click("Edit current");
    assert_eq!((r.app.unsaved(), OPENED.get()), (1, 0), "never by itself");
    r.click("Open in osu!");
    r.calm();
    assert_eq!((r.app.unsaved(), OPENED.get()), (0, 1));
    assert!(r.app.status.0.contains("turned the skin on") && r.bytes("hit100@2x.png").is_some());
    // What cannot be saved must not reach the game.
    r.app.selected = None;
    r.click("skin.ini");
    r.click("7K");
    std::fs::write(r.skin().dir.join("skin.ini"), "[General]\r\nName: theirs\r\n").unwrap();
    r.click("Open in osu!");
    assert!(r.sees("Which version do you want?") || r.app.ini_conflict);
    assert_eq!(OPENED.get(), 1);
}

#[test]
fn hovering_a_line_shows_what_the_element_is() {
    let mut r = Robot::with_skin("peek", OSU);
    r.app.filter = "hit".into();
    r.idle();
    let line = |r: &Robot, name: &str| r.seen.iter().find(|s| s.0 == name && s.1.left() < 340.0 && s.1.top() > 150.0).unwrap().1.center();
    let list = r.seen.iter().filter(|s| s.1.left() < 340.0).map(|s| s.1).collect::<Vec<_>>();
    let at = line(&r, "hitcircle");
    r.frame(vec![Event::PointerMoved(at)], Modifiers::NONE);
    assert!(!r.sees("The circle you click"), "not at once");
    r.idle();
    assert!(r.sees("The circle you click") && r.sees("In the skin") && !r.sees("Not in your skin"));
    // Nothing moves in the list and no click happened.
    assert_eq!(r.seen.iter().filter(|s| s.1.left() < 340.0).map(|s| s.1).collect::<Vec<_>>(), list);
    assert!(r.app.selected.is_none());
    // A digit is shown in its scene, not taken for a frame of something.
    r.app.filter = "score-0".into();
    r.idle();
    let at = line(&r, "score-0");
    r.frame(vec![Event::PointerMoved(at)], Modifiers::NONE);
    r.idle();
    assert!(r.app.cache.in_a_scene("score-0"));
    r.app.filter = "hit".into();
    r.idle();
    let at = line(&r, "hitcircle");
    r.frame(vec![Event::PointerMoved(at)], Modifiers::NONE);
    r.idle();
    r.frame(vec![Event::PointerMoved(pos2(900.0, 500.0))], Modifiers::NONE);
    r.frame(Vec::new(), Modifiers::NONE);
    assert!(!r.sees("The circle you click"), "gone with the pointer");
    // One the skin lacks says so.
    r.app.delete("hitcircle");
    r.idle();
    let at = line(&r, "hitcircle");
    r.frame(vec![Event::PointerMoved(at)], Modifiers::NONE);
    r.idle();
    assert!(r.sees("Not in your skin: showing the standard picture"));
    // An unsaved picture is not forgotten by the card.
    let ctx = r.ctx.clone();
    r.app.add_layer(&ctx, "hitcircle".into(), RgbaImage::new(8, 8), Layer::fit(8, 8, (8, 8)));
    r.idle();
    assert!(r.sees("Not saved: the card shows") && !r.sees("Not in your skin"));
}

#[test]
fn a_clicked_line_shows_no_card() {
    let mut r = Robot::with_skin("quiet-card", OSU);
    r.choose("hit50");
    r.idle();
    assert!(!r.sees("Shown after a hit worth 50"), "it would cover the editor");
    let at = r.seen.iter().find(|s| s.0 == "hit50" && s.1.left() < 340.0 && s.1.top() > 150.0).unwrap().1.center();
    r.frame(vec![Event::PointerMoved(pos2(900.0, 500.0))], Modifiers::NONE);
    r.frame(vec![Event::PointerMoved(at)], Modifiers::NONE);
    r.idle();
    assert!(r.sees("Shown after a hit worth 50"), "back again after the pointer left");
}

#[test]
fn nothing_is_written_while_the_game_takes_the_skin() {
    use crate::osu::{fake::{GAME, HELD, OPENED, REFUSES}, Game};
    let mut r = Robot::with_skin("held", OSU);
    GAME.set(Game::Ready);
    r.time += 2.0;
    r.idle();
    r.choose("hit100");
    r.click("Edit current");
    let before = r.bytes("hit100.png").unwrap();
    // A skin the game does not take is not saved for it.
    REFUSES.set(true);
    r.click("Open in osu!");
    assert_eq!((r.app.unsaved(), OPENED.get(), r.app.status.0.as_str()), (1, 0, "not this skin"));
    REFUSES.set(false);
    HELD.set(Some(None));
    r.click("Open in osu!");
    assert!(r.sees("osu! is taking the skin") && OPENED.get() == 1);
    let taken = r.bytes("hit100.png").unwrap();
    assert!(taken != before);
    // Neither the keys nor the pointer reach the skin now.
    r.undo();
    r.click("← Home");
    assert!(r.app.skin.is_some() && r.bytes("hit100.png").unwrap() == taken);
    HELD.with_borrow_mut(|h| h.take()).flatten().unwrap().send(Ok(())).unwrap();
    r.idle();
    assert!(!r.sees("osu! is taking the skin") && r.app.status.0.contains("turned the skin on"));
    r.undo();
    assert_eq!(r.bytes("hit100.png").unwrap(), before);
}

#[test]
fn plays_every_scene() {
    let mut r = Robot::with_skin("scenes", Template::FULL);
    r.click("Preview");
    for name in preview::scenes() {
        r.click(name);
        assert!(!r.sees("Missing from both"), "{name}: {:?}", r.seen.iter().find(|s| s.0.contains("Missing from both")));
    }
    r.click("osu!mania");
    for keys in ["1K", "7K", "10K", "18K"] {
        r.click(keys);
        assert_eq!(format!("{}K", r.app.mania_keys), keys);
    }
    r.click("Stop");
    let frozen = r.app.clock;
    r.idle();
    assert_eq!(r.app.clock, frozen);
    r.click("Play");
    r.idle();
    assert!(r.app.clock > frozen);
}

#[test]
fn edits_skin_ini() {
    let mut r = Robot::with_skin("ini", OSU);
    r.click("skin.ini");
    r.click("Reference");
    r.click_at(r.find("Search"));
    r.write("CursorExpand");
    r.click("Add");
    assert!(r.sees("in file"));
    r.click("Close");
    assert!(!r.app.ini_help);
    r.click("7K");
    r.click("Save skin.ini");
    r.calm();
    let text = String::from_utf8(r.bytes("skin.ini").unwrap()).unwrap();
    assert_eq!((ini::get(&text, "General", "CursorExpand"), ini::get(&text, "Mania", "Keys")), (Some("1"), Some("7")));
    // The default text is only written on request, and can be dropped.
    r.click("Default");
    assert!(r.app.ini_dirty && ini::get(r.app.ini.as_ref().unwrap(), "Mania", "Keys").is_none());
    r.click("Discard edits");
    assert_eq!(r.app.ini.as_ref().unwrap(), &text);
    // Typing into the editor itself.
    r.click_at(pos2(1100.0, 700.0));
    r.write("// robot");
    r.key(Key::S, Modifiers::COMMAND);
    assert!(String::from_utf8(r.bytes("skin.ini").unwrap()).unwrap().contains("// robot"));
}

#[test]
fn leaving_asks_about_unsaved_work() {
    let mut r = Robot::with_skin("leave", OSU);
    r.choose("hit0");
    r.click("Edit current");
    r.click("← Home");
    assert!(r.sees("You have unsaved changes"));
    r.click("Cancel");
    assert!(r.app.skin.is_some() && r.app.unsaved() == 1);
    r.click("← Home");
    r.click("Save all");
    r.calm();
    assert!(r.app.skin.is_none() && r.root.join("mine/hit0@2x.png").is_file());
}

#[test]
fn imports_checks_and_mutes() {
    let mut r = Robot::with_skin("import", OSU);
    // Another skin with one sound, a larger circle and only one size of it.
    let other = r.root.join("other");
    std::fs::create_dir_all(&other).unwrap();
    RgbaImage::from_pixel(200, 200, image::Rgba([9, 200, 90, 255])).save(other.join("hitcircle.png")).unwrap();
    std::fs::write(other.join("combobreak.wav"), "sound").unwrap();
    r.click("Import");
    r.click("other");
    r.click("Copy all sounds");
    r.calm();
    assert_eq!(r.bytes("combobreak.wav").unwrap(), b"sound");
    r.click("Select all shown");
    r.click("Copy selected · 1");
    r.calm();
    assert_eq!(r.skin().image("hitcircle").unwrap().0.width(), 200);
    // The check finds the missing size and makes it.
    r.click("Check");
    r.click("Create missing sizes · 1");
    r.calm();
    assert_eq!(r.skin().image("hitcircle").unwrap().0.width(), 400);
    // A sound can be muted and restored.
    r.click("Sounds");
    let list = pos2(700.0, 500.0);
    for _ in 0..40 {
        if r.seen.iter().any(|s| s.0 == "combobreak") {
            break;
        }
        r.wheel(list, -200.0);
    }
    r.mute("combobreak");
    r.calm();
    assert!(r.bytes("combobreak.wav").unwrap().starts_with(b"RIFF"));
    r.click("Restore");
    r.calm();
}

#[test]
fn a_skin_for_one_mode_shows_only_that_mode() {
    let modes = ["osu!", "taiko", "catch", "mania"];
    for (own, name) in modes.into_iter().enumerate() {
        for full in [true, false] {
            let mut chosen = [false; 4];
            chosen[own] = true;
            let mut r = Robot::with_skin(&format!("one-{own}-{full}"), Template { full, modes: chosen });
            for (i, tab) in modes.into_iter().enumerate() {
                r.click(tab);
                assert_eq!(r.sees("Add the default ones"), i != own, "{name} skin, {tab} tab, full {full}");
            }
        }
    }
}

#[test]
fn survives_random_clicking() {
    // The same clicks every time; the native dialogs and other programs are out of bounds.
    let mut r = Robot::with_skin("monkey", Template::FULL);
    let mut seed = 7u64;
    let mut dice = |n: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (seed >> 33) as usize % n
    };
    for step in 0..500 {
        if r.app.skin.is_none() {
            let skin = Skin::open(r.root.join("mine"));
            r.app.open(skin);
            r.idle();
        }
        let safe: Vec<(String, Pos2)> = r.seen.iter().filter(|s| !s.0.is_empty() && !["…", ".osk", "Edit in", "another program", "Find skins", "wiki", "Русский", "English"].iter().any(|w| s.0.contains(w)) && s.0 != "Play").map(|s| (s.0.clone(), s.1.center())).collect();
        let (label, pos) = safe[dice(safe.len())].clone();
        match dice(12) {
            0 => r.undo(),
            1 => r.key(Key::S, Modifiers::COMMAND),
            2 => r.key(Key::Escape, Modifiers::NONE),
            3 => r.wheel(pos, [-300.0, 300.0][dice(2)]),
            4 => r.drag(pos, vec2(dice(200) as f32 - 100.0, dice(200) as f32 - 100.0)),
            5 => r.write("7"),
            _ => r.click_at(pos),
        }
        assert!(!r.app.status.1 || !r.app.status.0.contains("os error"), "step {step}, {label}: {}", r.app.status.0);
        assert!(r.app.skin.as_ref().is_none_or(|s| s.dir.is_dir()));
    }
}

#[test]
fn picks_up_saves_of_another_program() {
    let mut r = Robot::with_skin("outside", OSU);
    // A harmless system tool stands in for an image editor: it starts and leaves the file alone.
    r.app.editor = Some("C:/Windows/System32/attrib.exe".into());
    let before = r.bytes("hit100.png").unwrap();
    r.choose("hit100");
    r.click("Edit in attrib");
    r.calm();
    assert_eq!(r.bytes("hit100.png").unwrap(), before, "opening changes nothing by itself");
    let file = r.skin().dir.join("hit100.png");
    let mut clock = 5;
    let mut save = |r: &mut Robot, bytes: &[u8]| {
        std::fs::write(&file, bytes).unwrap();
        clock += 5;
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(clock)).unwrap();
        r.idle();
        r.idle();
        r.calm();
    };
    let png = |width| {
        let mut out = std::io::Cursor::new(Vec::new());
        RgbaImage::from_pixel(width, 20, image::Rgba([1, 2, 3, 255])).write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    };
    // The other program saves half a file first, then all of it, then a second version.
    save(&mut r, b"half");
    save(&mut r, &png(30));
    assert_eq!(r.skin().image("hit100").unwrap().0.width(), 60, "the @2x size follows");
    save(&mut r, &png(50));
    // Each undo goes back by one save, and redo returns the drawing.
    r.undo();
    assert_eq!((r.bytes("hit100.png").unwrap(), r.skin().image("hit100").unwrap().0.width()), (png(30), 60));
    r.undo();
    r.undo();
    assert_eq!((r.bytes("hit100.png").unwrap(), r.bytes("hit100@2x.png")), (before.clone(), None));
    for _ in 0..3 {
        r.key(Key::Y, Modifiers::COMMAND);
    }
    assert_eq!(r.bytes("hit100.png").unwrap(), png(50));
    r.click("Restore original");
    r.idle();
    r.idle();
    assert_eq!((r.bytes("hit100.png").unwrap(), r.bytes("hit100@2x.png")), (before, None), "our own write is not taken for a save");
    // A program that does not start changes nothing.
    r.app.editor = Some(r.root.join("missing.exe"));
    r.idle();
    r.click("Edit in missing");
    assert!(r.app.status.1 && !r.skin().is_edited("hit100"));
}

/// Needs the network: `cargo test -- --ignored`.
#[test]
#[ignore]
fn looks_for_skins_online() {
    let mut r = Robot::new("online");
    r.click("Find skins online");
    for _ in 0..40 {
        if r.sees("get in browser") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
        r.idle();
    }
    assert!(r.sees("get in browser"), "{:?}", r.seen);
    r.click("mania");
    assert!(r.sees("The site only has osu!standard screenshots"));
    r.click("← Back");
    assert!(r.sees("Create skin"));
}

#[test]
fn undoes_sounds_and_digit_overlap() {
    let mut r = Robot::with_skin("sounds", OSU);
    let file = r.skin().dir.join("normal-hitnormal.wav");
    std::fs::write(&file, "mine").unwrap();
    r.click("Sounds");
    r.mute("normal-hitnormal");
    r.calm();
    assert!(r.bytes("normal-hitnormal.wav").unwrap().starts_with(b"RIFF"));
    r.undo();
    assert_eq!(r.bytes("normal-hitnormal.wav").unwrap(), b"mine");
    r.key(Key::Y, Modifiers::COMMAND);
    assert!(r.bytes("normal-hitnormal.wav").unwrap().starts_with(b"RIFF"));
    // Drawing digits resets the overlap; the same undo returns it.
    std::fs::write(r.skin().dir.join("skin.ini"), "[Fonts]\r\nHitCircleOverlap: 7\r\n").unwrap();
    r.app.refresh();
    r.click("Element");
    r.choose("default-3");
    r.click("All digits from a font…");
    r.click("Create · 10");
    let overlap = |r: &Robot| ini::get(r.app.ini.as_ref().unwrap(), "Fonts", "HitCircleOverlap").unwrap().to_string();
    assert_eq!((overlap(&r).as_str(), r.app.ini_dirty), ("0", true));
    r.undo();
    assert_eq!((overlap(&r).as_str(), r.app.ini_dirty), ("7", false));
}

#[test]
fn asks_when_another_program_changed_skin_ini() {
    let mut r = Robot::with_skin("conflict", OSU);
    let theirs = "[General]\r\nName: theirs\r\n";
    for (answer, name) in [("Mine", "mine"), ("The one in the file", "theirs")] {
        r.click("skin.ini");
        r.click("7K");
        std::fs::write(r.skin().dir.join("skin.ini"), theirs).unwrap();
        r.click("Save skin.ini");
        assert_eq!(r.bytes("skin.ini").unwrap(), theirs.as_bytes(), "nothing is overwritten without asking");
        r.click(answer);
        let text = String::from_utf8(r.bytes("skin.ini").unwrap()).unwrap();
        assert_eq!((ini::get(&text, "General", "Name"), r.app.ini_dirty), (Some(name), false));
        assert_eq!(r.app.ini.as_ref().unwrap(), &text);
        std::fs::write(r.skin().dir.join("skin.ini"), ini::default("mine")).unwrap();
        r.app.load_ini();
    }
}

#[test]
fn failed_undo_can_be_repeated() {
    let mut r = Robot::with_skin("retry", OSU);
    let before = r.bytes("hit50.png").unwrap();
    r.choose("hit50");
    r.click("Make blank");
    let file = r.skin().dir.join("hit50.png");
    let lock = |on: bool| {
        let mut p = std::fs::metadata(&file).unwrap().permissions();
        p.set_readonly(on);
        std::fs::set_permissions(&file, p).unwrap();
    };
    lock(true);
    r.undo();
    assert!(r.app.status.1);
    lock(false);
    r.undo();
    r.calm();
    assert_eq!(r.bytes("hit50.png").unwrap(), before);
}

#[test]
fn unsaved_work_on_neighbours_survives() {
    let mut r = Robot::with_skin("neighbours", OSU);
    let ctx = r.ctx.clone();
    let place = |r: &mut Robot, name: &str, x: f32| {
        let img = RgbaImage::from_pixel(20, 20, image::Rgba([9, 9, 200, 255]));
        r.app.add_layer(&ctx, name.into(), img, Layer { x, ..Layer::fit(20, 20, (20, 20)) });
    };
    let at = |r: &Robot, name: &str| r.app.edits.get(name).filter(|e| e.dirty).map(|e| e.layer.x);
    // Digits are one family, but only one file changes here.
    place(&mut r, "default-2", 2.0);
    r.choose("default-1");
    r.click("Make blank");
    r.calm();
    assert_eq!(at(&r, "default-2"), Some(2.0));
    // A frame taken out moves the later ones up, with what was not saved yet.
    let red = |v: u8| RgbaImage::from_pixel(8, 8, image::Rgba([v, 0, 0, 255]));
    r.app.on_disk("hit50", ["hit50", "hit50-0", "hit50-1", "hit50-2"].map(String::from).into(), |s| s.add_frames("hit50", "-", &[red(50), red(150), red(250)], (8, 8))).unwrap();
    place(&mut r, "hit50-2", 7.0);
    r.app.delete("hit50-0");
    r.calm();
    assert_eq!((at(&r, "hit50-1"), at(&r, "hit50-2")), (Some(7.0), None));
    r.undo();
    assert_eq!((at(&r, "hit50-1"), at(&r, "hit50-2")), (None, Some(7.0)));
    // Dialogs of the old skin do not follow into another one.
    r.app.open_digits();
    let next = Skin::create(&r.root, "next", OSU);
    r.app.open(next);
    assert!(r.app.digits.is_none());
}
