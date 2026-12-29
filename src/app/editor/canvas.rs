//! The canvas: the element, the picture placed on it, handles, guides and snapping.
use crate::{app::{App, Base}, skin::{self, compose::{self, Layer}}, theme};
use egui::{pos2, vec2, Align2, Color32, FontId, Mesh, Pos2, Rect, RichText, Stroke, StrokeKind, Vec2};

/// Side of a checkerboard cell, how near a corner can be grabbed and an edge snaps, in screen points.
const CELL: f32 = 12.0;
const GRIP: f32 = 12.0;
const SNAP: f32 = 8.0;

/// Where the game holds the element.
fn anchor_of(name: &str) -> Align2 {
    if name.starts_with("mania-key") || name.starts_with("mania-note") {
        Align2::CENTER_BOTTOM
    } else if name == "spinner-metre" || name == "spinner-rpm" {
        Align2::LEFT_TOP
    } else {
        Align2::CENTER_CENTER
    }
}

impl App {
    pub(in crate::app) fn canvas(&mut self, ui: &mut egui::Ui) {
        let Some(Base { name, current, original, size, blank, absent }) = self.base.clone() else {
            ui.centered_and_justified(|ui| ui.colored_label(theme::FOG, tr!("Pick an element in the list on the left", "Выберите элемент в списке слева")));
            return;
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(&skin::files(&name)[0]).monospace().color(theme::ASH));
            if self.edits.get(&name).is_some_and(|e| e.dirty) {
                ui.label(RichText::new(tr!("not saved", "не сохранено")).small().color(theme::PINK));
            }
        });
        self.frame_strip(ui, &name, size);
        let (area, resp) = ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 8.0, theme::OBSIDIAN);
        let (w, h) = self.edits.get(&name).map_or(size, |e| (e.layer.w, e.layer.h));
        if self.zoom <= 0.0 {
            self.zoom = ((area.width() - 64.0) / w as f32).min((area.height() - 64.0) / h as f32).clamp(0.1, 8.0);
        }
        let (scroll, alt, shift) = ui.input(|i| (i.smooth_scroll_delta().y, i.modifiers.alt, i.modifiers.shift));
        let z = self.zoom;
        let canvas = Rect::from_center_size(area.center(), vec2(w as f32, h as f32) * z);
        // Checkerboard shows transparency.
        let board = canvas.intersect(area);
        for iy in 0..(board.height() / CELL).ceil() as usize {
            for ix in 0..(board.width() / CELL).ceil() as usize {
                let r = Rect::from_min_size(board.min + vec2(ix as f32, iy as f32) * CELL, Vec2::splat(CELL)).intersect(board);
                painter.rect_filled(r, 0.0, if (ix + iy) % 2 == 0 { theme::GRAPHITE } else { theme::IRON });
            }
        }
        let has_layer = self.edits.contains_key(&name);
        if blank && !has_layer {
            painter.text(canvas.center() + vec2(0.0, 18.0), Align2::CENTER_CENTER, tr!("blank", "пусто"), FontId::monospace(14.0), theme::FOG);
        } else if let Some(tex) = if has_layer { &original } else { current.as_ref().map_or(&original, |_| &current) } {
            let keep = self.edits.get(&name).is_some_and(|e| e.layer.keep_base);
            let alpha = match has_layer {
                true if keep => 1.0,
                true => 0.0,
                false if absent => 0.25,
                false => 1.0,
            };
            painter.image(tex.id(), canvas, theme::WHOLE, Color32::WHITE.gamma_multiply(alpha));
        }

        if let Some(edit) = self.edits.get_mut(&name) {
            let before = edit.clone();
            let l = &mut edit.layer;
            if resp.hovered() && scroll != 0.0 {
                l.scale = (l.scale * (scroll / 400.0).exp()).clamp(0.001, 64.0);
            }
            // Corner handles resize, anywhere else moves.
            let src = l.size_of(edit.src.dimensions());
            let corner_at = |l: &Layer, p: Pos2| {
                let half = vec2(src.0, src.1) * l.scale * z / 2.0;
                let rot = egui::emath::Rot2::from_angle(l.angle.to_radians());
                let centre = canvas.center() + vec2(l.x, l.y) * z;
                [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)]
                    .into_iter()
                    .map(|c| (centre + rot * (c * half)).distance(p))
                    .enumerate()
                    .filter(|c| c.1 <= GRIP)
                    .min_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|c| c.0)
            };
            if resp.drag_started() {
                self.grab = ui.input(|i| i.pointer.press_origin()).and_then(|p| corner_at(l, p)).map(|c| (c, *l));
            }
            if !resp.dragged() && !resp.drag_stopped() {
                self.grab = None;
            }
            let hovered_corner = self.grab.map(|g| g.0).or_else(|| resp.hover_pos().and_then(|p| corner_at(l, p)));
            if let Some(c) = hovered_corner {
                // Diagonal cursor that follows the rotation.
                let turn = (l.angle + if c % 2 == 0 { 45.0 } else { 135.0 }).rem_euclid(180.0);
                let icon = match ((turn + 22.5) / 45.0) as u32 % 4 {
                    0 => egui::CursorIcon::ResizeHorizontal,
                    1 => egui::CursorIcon::ResizeNwSe,
                    2 => egui::CursorIcon::ResizeVertical,
                    _ => egui::CursorIcon::ResizeNeSw,
                };
                ui.ctx().set_cursor_icon(icon);
            }
            if let (Some((corner, start)), Some(p)) = (self.grab, resp.interact_pointer_pos()) {
                let to = (p - canvas.center()) / z;
                *l = compose::resize(start, src, corner, (to.x, to.y), alt);
            } else if resp.dragged() {
                let d = resp.drag_delta() / z;
                l.x += d.x;
                l.y += d.y;
            }
            if self.text.is_none() && self.digits.is_none() && !ui.ctx().egui_wants_keyboard_input() {
                let step = if shift { 10.0 } else { 1.0 };
                ui.input(|i| {
                    for (key, dx, dy) in [(egui::Key::ArrowLeft, -1.0, 0.0), (egui::Key::ArrowRight, 1.0, 0.0), (egui::Key::ArrowUp, 0.0, -1.0), (egui::Key::ArrowDown, 0.0, 1.0)] {
                        if i.key_pressed(key) {
                            l.x += dx * step;
                            l.y += dy * step;
                        }
                    }
                });
            }
            // Snap centre and unrotated edges to the canvas centre and edges.
            let mut snapped = [None, None];
            if resp.drag_stopped() && self.grab.is_none() && self.snap && !alt {
                let half = vec2(src.0, src.1) * l.scale / 2.0;
                let reach = SNAP / z;
                for (axis, pos, half, limit) in [(0, &mut l.x, half.x, w as f32 / 2.0), (1, &mut l.y, half.y, h as f32 / 2.0)] {
                    let targets = [0.0, -limit + half, limit - half];
                    if let Some(t) = targets.into_iter().find(|t| (*pos - t).abs() < reach) {
                        *pos = t;
                        snapped[axis] = Some(t);
                    }
                }
            }
            if before.layer != *l {
                edit.dirty = true;
                self.pending.get_or_insert((name.clone(), Some(before)));
            }
            let l = edit.layer;
            let centre = canvas.center() + vec2(l.x, l.y) * z;
            let half = vec2(src.0, src.1) * l.scale * z / 2.0;
            let rot = egui::emath::Rot2::from_angle(l.angle.to_radians());
            let corners = [vec2(-1.0, -1.0), vec2(1.0, -1.0), vec2(1.0, 1.0), vec2(-1.0, 1.0)].map(|c| centre + rot * (c * half));
            let mut mesh = Mesh::with_texture(edit.texture.id());
            let [left, top, right, bottom] = l.crop;
            let uvs = [pos2(left, top), pos2(1.0 - right, top), pos2(1.0 - right, 1.0 - bottom), pos2(left, 1.0 - bottom)];
            for (p, uv) in corners.into_iter().zip(uvs) {
                mesh.vertices.push(egui::epaint::Vertex { pos: p, uv, color: Color32::WHITE });
            }
            mesh.indices = vec![0, 1, 2, 0, 2, 3];
            // Outside the canvas is cut off in the saved file.
            painter.with_clip_rect(canvas).add(mesh);
            if let Some(tex) = &original
                && !l.keep_base && self.ghost > 0.0
            {
                painter.image(tex.id(), canvas, theme::WHOLE, Color32::WHITE.gamma_multiply(self.ghost));
            }
            painter.add(egui::Shape::closed_line(corners.to_vec(), Stroke::new(1.5, theme::PINK)));
            let grip = ui.ctx().animate_bool_with_time(resp.id.with("grip"), resp.hovered() || resp.dragged(), theme::FAST);
            for p in corners {
                painter.circle(p, 3.0 + grip * 2.0, theme::VOID, Stroke::new(1.5, theme::PINK));
            }
        }

        painter.rect_stroke(canvas, 0.0, (1.0, theme::SLATE), egui::StrokeKind::Outside);
        if self.show_guides {
            let line = |a: Pos2, b: Pos2, c: Color32| painter.line_segment([a, b], Stroke::new(1.0, c));
            let c = canvas.center();
            line(pos2(c.x, canvas.top()), pos2(c.x, canvas.bottom()), theme::CYAN);
            line(pos2(canvas.left(), c.y), pos2(canvas.right(), c.y), theme::CYAN);
            for t in [1.0 / 3.0, 2.0 / 3.0] {
                let p = canvas.lerp_inside(vec2(t, t));
                line(pos2(p.x, canvas.top()), pos2(p.x, canvas.bottom()), theme::CYAN.gamma_multiply(0.25));
                line(pos2(canvas.left(), p.y), pos2(canvas.right(), p.y), theme::CYAN.gamma_multiply(0.25));
            }
            // The 118px visible circle inside hit circle canvases.
            if name.starts_with("hitcircle") || name.contains("circle") && name.starts_with("slider") && !name.contains("follow") || name == "approachcircle" {
                painter.circle_stroke(c, 59.0 * z, Stroke::new(1.0, theme::GOLD));
            }
            let anchor = anchor_of(&name).pos_in_rect(&canvas);
            painter.circle_filled(anchor, 4.0, theme::GOLD);
        }
        let hint = if has_layer { tr!("corners or wheel: scale · arrows: 1 px · Ctrl+wheel: zoom", "уголки и колесо — масштаб · стрелки — 1 px · Ctrl+колесо — зум") } else { tr!("drop your image here", "перетащите сюда свою картинку") };
        painter.text(area.left_bottom() + vec2(12.0, -10.0), Align2::LEFT_BOTTOM, format!("{w}×{h} · {:.0}%   {hint}", z * 100.0), FontId::monospace(12.0), theme::FOG);
        let dropping = ui.input(|i| !i.raw.hovered_files.is_empty());
        let drop = ui.ctx().animate_bool_with_time(egui::Id::unique("drop"), dropping, theme::SLOW);
        if drop > 0.0 {
            painter.rect_filled(area, 8.0, theme::VOID.gamma_multiply(0.85 * drop));
            painter.rect_stroke(area.shrink(8.0 + 8.0 * (1.0 - drop)), 8.0, (2.0, theme::PINK.gamma_multiply(drop)), StrokeKind::Inside);
            painter.text(area.center(), Align2::CENTER_CENTER, tr!("Release the file", "Отпустите файл"), FontId::new(24.0, theme::bold()), theme::PEARL.gamma_multiply(drop));
        }
        let zoom_delta = ui.input(|i| i.zoom_delta());
        if resp.hovered() && zoom_delta != 1.0 {
            self.zoom = (self.zoom * zoom_delta).clamp(0.1, 16.0);
        }
    }
}
