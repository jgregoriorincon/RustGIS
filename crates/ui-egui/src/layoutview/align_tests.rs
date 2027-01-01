//! Align and Distribute from the layout view: Shift+click picks elements, and the Format pane's
//! buttons and the element's menu act on them (#6545).

use super::*;
use egui::{Event, Modifiers, PointerButton, Pos2, Rect, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use std::cell::Cell;
use std::rc::Rc;

/// A blank layout of rectangles at the given (x, y, w, h), with their ids.
fn blank(app: &mut RustGisApp, at: &[(f64, f64, f64, f64)]) -> (usize, Vec<u32>) {
    app.run("layout.new", json!({"name": "Align", "template": "blank"})).unwrap();
    let ids = at
        .iter()
        .map(|&(x, y, w, h)| {
            let v = app.run("layout.addElement", json!({"kind": "rectangle", "x": x, "y": y, "w": w, "h": h})).unwrap();
            v["element"].as_u64().unwrap() as u32
        })
        .collect();
    (app.session.active_layout.unwrap(), ids)
}

fn xs(h: &egui_kittest::Harness<'_, RustGisApp>, li: usize, ids: &[u32]) -> Vec<f64> {
    ids.iter().map(|&i| h.state().session.project.layouts[li].element(i).unwrap().x).collect()
}

/// The Format pane's Align and Distribute buttons act on the picked elements: the page when one is
/// selected, the others when several are, and Distribute waits for three.
#[test]
fn the_align_buttons_act_on_the_picked_elements() {
    let mut app = RustGisApp::with_sample();
    let (li, ids) = blank(&mut app, &[(10.0, 0.0, 10.0, 10.0), (50.0, 20.0, 20.0, 10.0), (90.0, 40.0, 10.0, 10.0)]);
    let mut h = egui_kittest::Harness::builder().with_size(vec2(700.0, 260.0)).build_ui_state(
        move |ui, app: &mut RustGisApp| {
            let layout = app.session.project.layouts[li].clone();
            if let Some(id) = app.layout.selected {
                super::element_actions(app, ui, &layout, li, id);
            }
        },
        app,
    );
    let layout = h.state().session.project.layouts[li].clone();
    // One element: its Align row goes to the page; Distribute is greyed.
    h.state_mut().layout.selected = Some(ids[1]);
    h.run_steps(2);
    assert!(h.get_by_label("Distribute Horizontally").accesskit_node().is_disabled(), "one element isn't distributed");
    h.get_by_label("Align Left").click();
    h.run_steps(2);
    assert_eq!(xs(&h, li, &ids), [10.0, 0.0, 90.0], "alone, it went to the page's left edge");
    h.state_mut().run("edit.undo", json!({})).unwrap();

    // Two picked: the first is not distributed, but lined up with the other.
    h.state_mut().layout.selected = Some(ids[0]);
    h.state_mut().layout.toggle(ids[1], &layout);
    h.run_steps(2);
    assert!(h.get_by_label("Distribute Horizontally").accesskit_node().is_disabled(), "two aren't distributed");
    let undo = h.state().session.undo_depth();
    h.get_by_label("Align Right").click();
    h.run_steps(2);
    assert_eq!(xs(&h, li, &ids), [60.0, 50.0, 90.0], "the two lined up on their right edges (70), the third left alone");
    assert_eq!(h.state().session.undo_depth(), undo + 1, "one undo step");
    h.state_mut().run("edit.undo", json!({})).unwrap();

    // Three picked: Distribute spaces them.
    h.state_mut().layout.toggle(ids[2], &layout);
    h.run_steps(2);
    assert!(!h.get_by_label("Distribute Horizontally").accesskit_node().is_disabled());
    h.get_by_label("Distribute Horizontally").click();
    h.run_steps(2);
    // Widths 10, 20, 10 across 10..100: two gaps of 25.
    assert_eq!(xs(&h, li, &ids), [10.0, 45.0, 90.0]);
}

/// Shift+click on the page picks a second element beside the first, and a plain click goes back
/// to one; a right-click on a picked element keeps them all.
#[test]
fn shift_click_picks_a_second_element_on_the_page() {
    let mut app = RustGisApp::with_sample();
    let (li, ids) = blank(&mut app, &[(10.0, 10.0, 30.0, 20.0), (80.0, 60.0, 30.0, 20.0)]);
    let layout = app.session.project.layouts[li].clone();
    let area = Rc::new(Cell::new(Rect::NOTHING));
    let shown = area.clone();
    let mut fonts = false;
    let mut h = egui_kittest::Harness::builder().with_size(vec2(1000.0, 760.0)).build_ui_state(
        move |ui, app: &mut RustGisApp| {
            if !fonts {
                crate::theme::install_fonts(ui.ctx(), &[], None);
                fonts = true;
                return;
            }
            shown.set(ui.available_rect_before_wrap());
            super::show(app, ui);
        },
        app,
    );
    h.run_steps(3);
    let (page, s) = page_rect(&h.state().layout, area.get(), &layout);
    let centre = |i: usize| {
        let e = layout.element(ids[i]).unwrap();
        to_screen(page, s, (e.x + e.w / 2.0, e.y + e.h / 2.0))
    };
    let click = |h: &mut egui_kittest::Harness<'_, RustGisApp>, pos: Pos2, mods: Modifiers, button: PointerButton| {
        h.event_modifiers(Event::PointerMoved(pos), mods);
        h.step();
        h.event_modifiers(Event::PointerButton { pos, button, pressed: true, modifiers: mods }, mods);
        h.step();
        h.event_modifiers(Event::PointerButton { pos, button, pressed: false, modifiers: mods }, mods);
        h.run_steps(3);
    };
    let picked = |h: &egui_kittest::Harness<'_, RustGisApp>| {
        let l = &h.state().session.project.layouts[li];
        h.state().layout.picked(l)
    };
    click(&mut h, centre(0), Modifiers::NONE, PointerButton::Primary);
    assert_eq!(picked(&h), vec![ids[0]]);
    click(&mut h, centre(1), Modifiers::SHIFT, PointerButton::Primary);
    assert_eq!(picked(&h), vec![ids[0], ids[1]], "Shift+click added the second");
    // A right-click on a picked element keeps them (the menu is for both).
    click(&mut h, centre(1), Modifiers::NONE, PointerButton::Secondary);
    assert_eq!(picked(&h), vec![ids[0], ids[1]]);
    h.event(Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
    // A plain click on the second goes back to it alone.
    click(&mut h, centre(1), Modifiers::NONE, PointerButton::Primary);
    assert_eq!(picked(&h), vec![ids[1]]);
    // Shift+click on empty page leaves the picks as they are.
    click(&mut h, centre(0), Modifiers::SHIFT, PointerButton::Primary);
    let bare = to_screen(page, s, (layout.width - 1.0, layout.height - 1.0));
    click(&mut h, bare, Modifiers::SHIFT, PointerButton::Primary);
    assert_eq!(picked(&h), vec![ids[1], ids[0]]);
}
