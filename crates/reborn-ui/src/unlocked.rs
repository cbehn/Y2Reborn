//! Time-locked surprise drops: the `Unlocked` archive menu and the full-screen
//! GTA VI-style chapter reveal card (`Screen::DropReveal`).
//!
//! Strictly spoiler-free: locked drops never reach `reborn-ui`, so this module
//! only ever sees `m.platform.homelab.gifts.drops` (already-unlocked items).
use crate::{
    canvas::Canvas,
    components,
    screens::screen_title,
    text::{self, Face},
    theme::{alpha, color, fade, HEIGHT, WIDTH},
    Item, Ui,
};
use reborn_core::{
    platform::UnlockedDrop, Action, AppModel, Effect, PlatformTask, PlaylistRequest, Screen,
};
use reborn_graphics::{Quad, Tex};
use std::cell::Cell;

const VICE_PINK: u32 = 0xFF5E_A8FF;
const VICE_CYAN: u32 = 0x47E4_FFFF;
const NIGHT_TOP: u32 = 0x1008_1CFF;
const NIGHT_MID: u32 = 0x1F10_34FF;
const NIGHT_BOT: u32 = 0x0A14_26FF;

const UNLOCKED_ROW_H: f32 = 58.;
const UNLOCKED_ROWS: usize = 5;
const NOTE_MAX_LINES: usize = 4;

/// Transient UI state for the `Unlocked` menu and `Screen::DropReveal`.
#[derive(Debug, Default)]
pub struct View {
    pub scroll: Cell<usize>,
    pub has_banner: Cell<bool>,
    pub auto_reveal: Cell<bool>,
}

/// Ordered action buttons displayed on a drop's reveal card: `(label, action_key)`.
pub fn reveal_buttons(drop: &UnlockedDrop) -> Vec<(&'static str, &'static str)> {
    let mut buttons = Vec::with_capacity(3);
    if !drop.playlist_path.is_empty() {
        buttons.push(("Open Playlist", "gift_play"));
    }
    if !drop.skin_id.is_empty() {
        buttons.push(("Apply Skin", "gift_skin"));
    }
    buttons.push(("Dismiss", "gift_dismiss"));
    buttons
}

impl Ui {
    /// Open the `Unlocked` archive menu and refresh unlocked drops.
    pub fn open_unlocked(&mut self, m: &mut AppModel) -> Effect {
        Self::go(m, Screen::Unlocked, "");
        Effect::Platform(PlatformTask::HomeLabGiftsCheck)
    }

    /// Open a drop's full-screen GTA VI chapter reveal card.
    pub fn open_drop_reveal(&mut self, m: &mut AppModel, drop_id: &str, auto: bool) {
        self.unlocked.scroll.set(0);
        self.unlocked.auto_reveal.set(auto);
        Self::go(m, Screen::DropReveal, drop_id);
        m.navigation.focus = 0;
    }

    /// List rows for `Screen::Unlocked` (unlocked drops only).
    pub(crate) fn unlocked_rows(&self, m: &AppModel) -> Vec<Item> {
        let drops = &m.platform.homelab.gifts.drops;
        if drops.is_empty() {
            return vec![];
        }
        drops
            .iter()
            .map(|d| {
                let kind_label = match d.kind.as_str() {
                    "skin" => "Skin",
                    "playlist" => "Playlist",
                    _ => "Chapter",
                };
                let sub = if !d.subtitle.is_empty() && !d.unlocked_label.is_empty() {
                    format!("{} · {} · {}", d.subtitle, kind_label, d.unlocked_label)
                } else if !d.unlocked_label.is_empty() {
                    format!("{kind_label} · {}", d.unlocked_label)
                } else {
                    kind_label.to_string()
                };
                Item::new(&d.title, format!("gift_drop:{}", d.drop_id)).with_secondary(sub)
            })
            .collect()
    }

    /// Handle wheel, skip, Select, and Back input on `Screen::DropReveal`.
    pub(crate) fn unlocked_action(&mut self, m: &mut AppModel, action: Action) -> Option<Effect> {
        if m.screen != Screen::DropReveal || m.navigation.modal.is_some() {
            return None;
        }
        let drop_id = m.navigation.filter.clone();
        let drop = m.platform.homelab.gifts.by_id(&drop_id).cloned();
        let Some(drop) = drop else {
            return matches!(action, Action::Select | Action::Back).then(|| {
                Self::back(m);
                Effect::None
            });
        };
        let buttons = reveal_buttons(&drop);
        let max_btn = buttons.len().saturating_sub(1);
        let note_lines = wrapped_note(&drop.liner_note);
        let max_scroll = note_lines.len().saturating_sub(NOTE_MAX_LINES);

        match action {
            Action::WheelClockwise(_) => {
                m.navigation.focus = (m.navigation.focus + 1).min(max_btn);
                Some(Effect::None)
            }
            Action::WheelCounterClockwise(_) => {
                m.navigation.focus = m.navigation.focus.saturating_sub(1);
                Some(Effect::None)
            }
            Action::NextTrack => {
                let cur = self.unlocked.scroll.get();
                self.unlocked.scroll.set((cur + 1).min(max_scroll));
                Some(Effect::None)
            }
            Action::PreviousTrack => {
                let cur = self.unlocked.scroll.get();
                self.unlocked.scroll.set(cur.saturating_sub(1));
                Some(Effect::None)
            }
            Action::Back => Some(self.dismiss_reveal(m, &drop)),
            Action::Select => {
                let (_, key) = buttons[m.navigation.focus.min(max_btn)];
                let was_unseen = !drop.seen;
                if was_unseen {
                    m.platform.homelab.gifts.mark_seen_local(&drop.drop_id);
                }
                match key {
                    "gift_play" => {
                        let path = drop.playlist_path.clone();
                        self.playlists.loading = !self.playlists.loaded;
                        Self::go(m, Screen::Playlist, path);
                        Some(if was_unseen {
                            Effect::GiftsMarkSeen(drop.drop_id)
                        } else {
                            Effect::Playlist(Box::new(PlaylistRequest::Refresh))
                        })
                    }
                    "gift_skin" => {
                        let skin_id = drop.skin_id.clone();
                        Self::back(m);
                        Some(Effect::GiftsApplySkin {
                            skin_id,
                            mark_seen: was_unseen.then_some(drop.drop_id),
                        })
                    }
                    _ => Some(self.finish_dismiss_reveal(m, drop.drop_id, was_unseen)),
                }
            }
            _ => None,
        }
    }

    fn dismiss_reveal(&mut self, m: &mut AppModel, drop: &UnlockedDrop) -> Effect {
        let was_unseen = !drop.seen;
        if was_unseen {
            m.platform.homelab.gifts.mark_seen_local(&drop.drop_id);
        }
        self.finish_dismiss_reveal(m, drop.drop_id.clone(), was_unseen)
    }

    fn finish_dismiss_reveal(&mut self, m: &mut AppModel, drop_id: String, was_unseen: bool) -> Effect {
        if self.unlocked.auto_reveal.get() {
            if let Some(next_id) = m
                .platform
                .homelab
                .gifts
                .first_unseen()
                .map(|d| d.drop_id.clone())
            {
                self.unlocked.scroll.set(0);
                m.navigation.filter = next_id;
                m.navigation.focus = 0;
                return if was_unseen {
                    Effect::GiftsMarkSeen(drop_id)
                } else {
                    Effect::None
                };
            }
        }
        self.unlocked.auto_reveal.set(false);
        self.unlocked.has_banner.set(false);
        Self::back(m);
        if was_unseen {
            Effect::GiftsMarkSeen(drop_id)
        } else {
            Effect::None
        }
    }
}

fn wrapped_note(note: &str) -> Vec<String> {
    if note.trim().is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    for para in note.split('\n') {
        let trimmed = para.trim();
        if trimmed.is_empty() {
            if !lines.is_empty() {
                lines.push(String::new());
            }
            continue;
        }
        lines.extend(text::wrap(Face::R15, trimmed, 412., 16));
    }
    lines
}

/// Draw the `Screen::Unlocked` archive menu using the active system theme.
pub(crate) fn draw_unlocked(
    c: &mut Canvas,
    ui: &Ui,
    m: &AppModel,
    interactive: bool,
) {
    c.rect(0., 0., WIDTH, HEIGHT, color::BG);
    components::status_bar(c, ui, m, &screen_title(m), true);

    let rows = ui.unlocked_rows(m);
    if rows.is_empty() {
        c.text_center(240., 164., "Nothing Unlocked Yet", Face::S20, color::TEXT);
        c.text_center(
            240.,
            196.,
            "Revealed chapters and skins appear here.",
            Face::R13,
            color::MUTED,
        );
        return;
    }

    let focus = m.navigation.focus.min(rows.len().saturating_sub(1));
    let first = components::list_window(m, focus, UNLOCKED_ROWS);
    let drops = &m.platform.homelab.gifts.drops;

    for (i, row) in rows.iter().enumerate().skip(first).take(UNLOCKED_ROWS) {
        let y = 44. + (i - first) as f32 * UNLOCKED_ROW_H;
        let selected = interactive && i == focus;
        let is_new = drops.get(i).is_some_and(|d| !d.seen);
        if selected {
            components::focus_row(c, 12., y + 2., WIDTH - 28., UNLOCKED_ROW_H - 6.);
        } else if i > first && !(interactive && i - 1 == focus) {
            c.rect(22., y + 1., WIDTH - 44., 1., color::RULE);
        }
        // Vertical chapter stripe.
        c.rrect(22., y + 12., 4., UNLOCKED_ROW_H - 26., 2., color::ACCENT);
        let title_w = if is_new { 352. } else { 404. };
        let title_face = if selected { Face::S15 } else { Face::R15 };
        c.text_mid(
            36.,
            y + 21.,
            title_w,
            &text::fit(title_face, &row.label, title_w),
            title_face,
            color::TEXT,
        );
        if !row.secondary.is_empty() {
            c.text_mid(
                36.,
                y + 40.,
                396.,
                &text::fit(Face::R11, &row.secondary, 396.),
                Face::R11,
                color::MUTED,
            );
        }
        if is_new {
            c.rrect(404., y + 17., 42., 20., 6., color::ACCENT);
            c.text_center(
                425.,
                y + 27. + Face::S10.mid_offset(),
                "NEW",
                Face::S10,
                color::ON_ACCENT,
            );
        }
    }
    components::scroll_rail(
        c,
        48.,
        UNLOCKED_ROWS as f32 * UNLOCKED_ROW_H - 12.,
        first,
        rows.len(),
        UNLOCKED_ROWS,
        color::ACCENT,
    );
    c.text_center(
        240.,
        346.,
        "Select · Replay Reveal & Note     Back · Home",
        Face::R11,
        color::MUTED,
    );
}

/// Draw the full-screen GTA VI chapter reveal card (`Screen::DropReveal`).
pub(crate) fn draw_reveal(
    c: &mut Canvas,
    ui: &Ui,
    m: &AppModel,
    interactive: bool,
) {
    let drop = m.platform.homelab.gifts.by_id(&m.navigation.filter);
    let accent = drop.map_or(VICE_PINK, UnlockedDrop::accent_rgba);

    // 1. Deep Vice-night backdrop (or decoded banner image if loaded).
    c.rect(0., 0., WIDTH, HEIGHT, NIGHT_TOP);
    if ui.unlocked.has_banner.get() {
        c.draw.push(Quad {
            tex: Tex::Video,
            ..Quad::rect(0., 0., WIDTH, HEIGHT, 0xFFFF_FFFF)
        });
        // Dark gradient scrim over bottom two-thirds for crisp legibility.
        c.rect(0., 0., WIDTH, 118., alpha(NIGHT_TOP, 0x55));
        c.fade_from_bottom(0., 64., WIDTH, HEIGHT - 64., alpha(NIGHT_BOT, 0xEE));
    } else {
        // Stylized geometric Vice City sunset backdrop.
        c.rect(0., 0., WIDTH, 126., NIGHT_TOP);
        c.rect(0., 126., WIDTH, 120., NIGHT_MID);
        c.rect(0., 246., WIDTH, 114., NIGHT_BOT);
        c.glow(240., 118., 220., 110., alpha(accent, 0x48));
        c.glow(92., 64., 130., 70., alpha(VICE_CYAN, 0x26));
        c.glow(404., 280., 150., 80., alpha(accent, 0x22));
        // Diagonal radio-inspired horizon stripes.
        c.rect(0., 112., WIDTH, 2., alpha(accent, 0x88));
        c.rect(0., 118., WIDTH, 1., alpha(VICE_CYAN, 0x66));
    }

    // Dual neon edge frame bars.
    c.rect(0., 0., WIDTH, 4., accent);
    c.rect(0., 4., WIDTH, 2., VICE_CYAN);

    let Some(drop) = drop else {
        c.text_center(240., 170., "Chapter Unavailable", Face::S20, color::TEXT);
        c.text_center(240., 204., "Press Back to continue.", Face::R13, color::MUTED);
        return;
    };

    // 2. Eyebrow & metadata badge.
    let eyebrow = if !drop.seen {
        match drop.kind.as_str() {
            "skin" => "NEW SKIN UNLOCKED",
            "playlist" => "NEW PLAYLIST UNLOCKED",
            _ => "NEW CHAPTER UNLOCKED",
        }
    } else {
        match drop.kind.as_str() {
            "skin" => "UNLOCKED SKIN",
            "playlist" => "UNLOCKED PLAYLIST",
            _ => "UNLOCKED CHAPTER",
        }
    };
    c.rrect(26., 22., 184., 22., 6., alpha(accent, 0x33));
    c.rrect_outline(26., 22., 184., 22., 6., 1., alpha(accent, 0xCC));
    c.text_center_tracked(
        118.,
        33. + Face::S10.mid_offset(),
        eyebrow,
        Face::S10,
        color::TEXT,
        1.0,
    );

    if !drop.unlocked_label.is_empty() {
        c.text_right(
            454.,
            33. + Face::R11.mid_offset(),
            &drop.unlocked_label,
            Face::R11,
            fade(VICE_CYAN, 0.9),
        );
    }

    // 3. Chapter subtitle + bold title.
    let mut title_y = 66.;
    if !drop.subtitle.is_empty() {
        c.text_tracked(
            28.,
            62. + Face::S10.mid_offset(),
            &drop.subtitle.to_uppercase(),
            Face::S10,
            VICE_CYAN,
            1.6,
        );
        title_y = 84.;
    }
    let title_lines = text::wrap(Face::S25, &drop.title, 424., 2);
    for (i, line) in title_lines.iter().enumerate() {
        c.text(
            28.,
            title_y + i as f32 * 30. + Face::S25.mid_offset(),
            line,
            Face::S25,
            color::TEXT,
        );
    }

    // Short summary chips (track count / skin name).
    let chip_y = title_y + title_lines.len().max(1) as f32 * 30. + 8.;
    let mut chip_x = 28.;
    if drop.track_count > 0 {
        let label = format!(
            "{} {}",
            drop.track_count,
            if drop.track_count == 1 { "track" } else { "tracks" }
        );
        let w = (label.len() as f32 * 7.2 + 22.).max(68.);
        c.rrect(chip_x, chip_y, w, 21., 5., alpha(0x0000_00FF, 0x66));
        c.rrect_outline(chip_x, chip_y, w, 21., 5., 1., alpha(VICE_CYAN, 0x77));
        c.text_center(chip_x + w / 2., chip_y + 10.5 + Face::R11.mid_offset(), &label, Face::R11, VICE_CYAN);
        chip_x += w + 8.;
    }
    if !drop.skin_name.is_empty() {
        let label = text::fit(Face::R11, &format!("Skin: {}", drop.skin_name), 220.);
        let w = (label.chars().count() as f32 * 6.8 + 20.).min(230.);
        c.rrect(chip_x, chip_y, w, 21., 5., alpha(0x0000_00FF, 0x66));
        c.rrect_outline(chip_x, chip_y, w, 21., 5., 1., alpha(accent, 0x88));
        c.text_center(chip_x + w / 2., chip_y + 10.5 + Face::R11.mid_offset(), &label, Face::R11, color::TEXT);
    }

    // 4. Personal liner note (scrollable with Prev/Next; hidden when empty).
    let note_lines = wrapped_note(&drop.liner_note);
    if !note_lines.is_empty() {
        let note_top = (chip_y + 34.).max(166.);
        let max_scroll = note_lines.len().saturating_sub(NOTE_MAX_LINES);
        let scroll = ui.unlocked.scroll_clamped(max_scroll);
        c.rrect(24., note_top - 6., 432., 102., 10., alpha(0x0804_12FF, 0x88));
        c.rrect_outline(24., note_top - 6., 432., 102., 10., 1., alpha(color::TEXT, 0x22));
        for (i, line) in note_lines.iter().skip(scroll).take(NOTE_MAX_LINES).enumerate() {
            c.text(
                36.,
                note_top + 14. + i as f32 * 22.,
                line,
                Face::R15,
                fade(color::TEXT, 0.94),
            );
        }
        if max_scroll > 0 {
            c.text_right(
                446.,
                note_top + 88.,
                "Prev / Next · Read Note",
                Face::R11,
                alpha(VICE_CYAN, 0xB8),
            );
        }
    }

    // 5. Action pills across bottom.
    let buttons = reveal_buttons(drop);
    let focus = m.navigation.focus.min(buttons.len().saturating_sub(1));
    let count = buttons.len() as f32;
    let gap = 12.;
    let total_w = 432.;
    let btn_w = (total_w - gap * (count - 1.)) / count;
    let btn_y = 294.;
    let btn_h = 36.;

    for (i, (label, _)) in buttons.iter().enumerate() {
        let bx = 24. + i as f32 * (btn_w + gap);
        let selected = interactive && i == focus;
        if selected {
            c.rrect(bx, btn_y, btn_w, btn_h, 9., accent);
            c.mark_focus(c.draw.len().saturating_sub(1));
            c.text_center(
                bx + btn_w / 2.,
                btn_y + btn_h / 2. + Face::S13.mid_offset(),
                label,
                Face::S13,
                0x1008_1CFF,
            );
        } else {
            c.rrect(bx, btn_y, btn_w, btn_h, 9., alpha(0xFFFFFF_FF, 0x16));
            c.rrect_outline(bx, btn_y, btn_w, btn_h, 9., 1., alpha(color::TEXT, 0x38));
            c.text_center(
                bx + btn_w / 2.,
                btn_y + btn_h / 2. + Face::S13.mid_offset(),
                label,
                Face::S13,
                color::TEXT,
            );
        }
    }

    c.text_center(
        240.,
        347.,
        "Wheel · Choose     Select · Confirm     Back · Dismiss",
        Face::R11,
        color::MUTED,
    );
}

impl View {
    fn scroll_clamped(&self, max_scroll: usize) -> usize {
        let cur = self.scroll.get().min(max_scroll);
        self.scroll.set(cur);
        cur
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reborn_core::platform::UnlockedDrop;

    fn sample_drop(id: &str, seen: bool, has_playlist: bool, has_skin: bool) -> UnlockedDrop {
        UnlockedDrop {
            drop_id: id.into(),
            revision: 1,
            kind: "chapter".into(),
            title: format!("Title {id}"),
            subtitle: "Chapter 01".into(),
            liner_note: "Merry Christmas! Enjoy this chapter.".into(),
            banner_path: String::new(),
            accent_hex: "#FF5EA8".into(),
            unlocked_at_epoch: 1_798_185_600,
            unlocked_label: "2026-12-25".into(),
            seen,
            track_count: usize::from(has_playlist) * 4,
            playlist_path: if has_playlist {
                format!("/media/sd/Gift/Playlists/{id}.m3u8")
            } else {
                String::new()
            },
            skin_id: if has_skin { "gta-vi".into() } else { String::new() },
            skin_name: if has_skin { "GTA VI".into() } else { String::new() },
        }
    }

    #[test]
    fn home_hides_unlocked_until_a_drop_exists_and_shows_new_badge() {
        let mut ui = Ui::default();
        let mut m = AppModel::default();
        assert!(!ui.rows(&m, &[]).iter().any(|r| r.key == "unlocked"));

        m.platform.homelab.gifts.drops.push(sample_drop("ch01", false, true, true));
        let rows = ui.rows(&m, &[]);
        assert!(rows.iter().any(|r| r.key == "unlocked" && r.label == "Unlocked"));
        let quads = ui.draw(&m, &[], false);
        assert!(quads.iter().any(|q| q.color == VICE_PINK));

        // Selecting Unlocked opens Screen::Unlocked and dispatches check.
        let idx = rows.iter().position(|r| r.key == "unlocked").unwrap();
        m.navigation.focus = idx;
        let eff = ui.action(&mut m, &[], Action::Select);
        assert_eq!(m.screen, Screen::Unlocked);
        assert_eq!(eff, Effect::Platform(PlatformTask::HomeLabGiftsCheck));
    }

    #[test]
    fn reveal_card_buttons_chain_unseen_drops_and_apply_skin() {
        let mut ui = Ui::default();
        let mut m = AppModel::default();
        m.platform.homelab.gifts.drops = vec![
            sample_drop("ch01", false, true, true),
            sample_drop("ch02", false, false, true),
        ];

        ui.open_drop_reveal(&mut m, "ch01", true);
        assert_eq!(m.screen, Screen::DropReveal);
        let btns = reveal_buttons(&m.platform.homelab.gifts.drops[0]);
        assert_eq!(btns.len(), 3);

        // Move focus to Dismiss (index 2) and select: marks ch01 seen and advances to ch02.
        ui.action(&mut m, &[], Action::WheelClockwise(1));
        ui.action(&mut m, &[], Action::WheelClockwise(1));
        let eff = ui.action(&mut m, &[], Action::Select);
        assert_eq!(eff, Effect::GiftsMarkSeen("ch01".into()));
        assert!(m.platform.homelab.gifts.drops[0].seen);
        assert_eq!(m.screen, Screen::DropReveal);
        assert_eq!(m.navigation.filter, "ch02");

        // On ch02 (skin + dismiss), focus index 0 is Apply Skin.
        let eff2 = ui.action(&mut m, &[], Action::Select);
        assert_eq!(
            eff2,
            Effect::GiftsApplySkin {
                skin_id: "gta-vi".into(),
                mark_seen: Some("ch02".into()),
            }
        );
        assert!(m.platform.homelab.gifts.drops[1].seen);
        assert_eq!(m.platform.homelab.gifts.unseen_count(), 0);
    }

    #[test]
    fn reveal_wheel_focus_survives_normalize() {
        let mut ui = Ui::default();
        let mut m = AppModel::default();
        m.platform.homelab.gifts.drops.push(sample_drop("ch01", false, true, true));
        ui.open_drop_reveal(&mut m, "ch01", false);
        assert_eq!(m.navigation.focus, 0);

        ui.action(&mut m, &[], Action::WheelClockwise(1));
        ui.normalize(&mut m, &[]);
        assert_eq!(m.navigation.focus, 1);

        ui.action(&mut m, &[], Action::WheelClockwise(1));
        ui.normalize(&mut m, &[]);
        assert_eq!(m.navigation.focus, 2);

        // Clamps at last button instead of jumping beyond Dismiss.
        ui.action(&mut m, &[], Action::WheelClockwise(5));
        ui.normalize(&mut m, &[]);
        assert_eq!(m.navigation.focus, 2);

        ui.action(&mut m, &[], Action::WheelCounterClockwise(1));
        ui.normalize(&mut m, &[]);
        assert_eq!(m.navigation.focus, 1);
    }

    #[test]
    fn reveal_renders_and_preserves_single_focus() {
        let mut ui = Ui::default();
        let mut m = AppModel::default();
        m.platform.homelab.gifts.drops.push(sample_drop("ch01", false, true, true));
        ui.open_drop_reveal(&mut m, "ch01", false);
        let quads = ui.draw(&m, &[], false);
        assert_eq!(crate::focus_target_count(&quads), 1);

        // Boot transition image fades smoothly without focus targets on first frame.
        let first = crate::boot_transition_image(quads, 1.0);
        assert_eq!(crate::focus_target_count(&first), 0);
    }

    #[test]
    fn unlocked_menu_follows_active_skin_while_reveal_stays_custom() {
        struct NoFiles;
        impl crate::skin::Files for NoFiles {
            fn read(&self, _: &str, _: u64) -> Result<Vec<u8>, String> {
                Err("unused".into())
            }
            fn picture(&self, _: &str, _: u32, _: u32) -> Result<(u32, u32, Vec<u8>), String> {
                Err("unused".into())
            }
        }

        let list_manifest = r##"{
            "format": 1,
            "name": "Test Day",
            "palette": { "bg": "#FCE8D8", "text": "#291A42", "muted": "#593D7A", "accent": "#D64284" },
            "screens": {
                "list": [
                    { "type": "rect", "x": 0, "y": 0, "w": 480, "h": 360, "color": "bg" }
                ]
            }
        }"##;
        let palette_only_manifest = r##"{
            "format": 1,
            "name": "Test Palette Only",
            "palette": { "bg": "#FCE8D8", "text": "#291A42", "muted": "#593D7A", "accent": "#D64284" }
        }"##;

        let list_skin = std::rc::Rc::new(
            crate::skin::compile("test-day", list_manifest, &NoFiles).expect("compile list skin"),
        );
        let pal_skin = std::rc::Rc::new(
            crate::skin::compile("test-pal", palette_only_manifest, &NoFiles)
                .expect("compile palette skin"),
        );

        let mut ui = Ui::default();
        let mut m = AppModel::default();
        m.platform.homelab.gifts.drops.push(sample_drop("ch01", false, true, true));

        // Skin with `list` layout: Screen::Unlocked uses skin's bg (#FCE8D8).
        ui.skin = Some(list_skin);
        m.screen = Screen::Unlocked;
        let quads = ui.draw(&m, &[], false);
        assert!(quads.iter().any(|q| q.color == 0xFCE8_D8FF));
        assert!(!quads.iter().any(|q| q.color == color::BG));

        // Palette-only skin: Screen::Unlocked still remaps bg to skin's palette.
        ui.skin = Some(pal_skin);
        let pal_quads = ui.draw(&m, &[], false);
        assert!(pal_quads.iter().any(|q| q.color == 0xFCE8_D8FF));
        assert!(!pal_quads.iter().any(|q| q.color == color::BG));

        // Screen::DropReveal keeps its custom NIGHT_TOP backdrop.
        ui.open_drop_reveal(&mut m, "ch01", false);
        let reveal_quads = ui.draw(&m, &[], false);
        assert!(reveal_quads.iter().any(|q| q.color == NIGHT_TOP));
    }

    #[test]
    fn reveal_hides_liner_note_box_when_note_is_empty() {
        let mut ui = Ui::default();
        let mut m = AppModel::default();
        let mut with_note = sample_drop("with_note", false, true, false);
        with_note.liner_note = "A short note.".into();
        let mut empty_note = sample_drop("empty_note", false, true, false);
        empty_note.liner_note = "   \n  ".into();
        m.platform.homelab.gifts.drops.push(with_note);
        m.platform.homelab.gifts.drops.push(empty_note);

        let panel_color = alpha(0x0804_12FF, 0x88);

        ui.open_drop_reveal(&mut m, "with_note", false);
        let q_with = ui.draw(&m, &[], false);
        assert!(q_with.iter().any(|q| q.color == panel_color));

        ui.open_drop_reveal(&mut m, "empty_note", false);
        let q_empty = ui.draw(&m, &[], false);
        assert!(!q_empty.iter().any(|q| q.color == panel_color));
    }
}
