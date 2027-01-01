//! The elements picked together with Shift+click, for Align and Distribute (#6545).
//!
//! `selected` stays the one element the Format pane, the handles, the arrow keys and Delete act on.
//! The others ride beside it in `also`, valid only while `selected` is the element they were picked
//! with: any other way of selecting (a click, Escape, another layout) leaves them behind, and
//! [`LayoutView::keep`] drops them at the next frame, so they never come back.

use super::LayoutView;
use rustgis_engine::map::layout::Layout;

impl LayoutView {
    /// Forgets the extra picks once `selected` is not the element they were picked with.
    pub(crate) fn keep(&mut self) {
        if self.also_for != self.selected {
            self.also.clear();
            self.also_for = self.selected;
        }
    }

    /// Every element picked, the selected one first: the ones a command of the layout acts on.
    pub(crate) fn picked(&self, layout: &Layout) -> Vec<u32> {
        let Some(first) = self.selected.filter(|&id| layout.element(id).is_some()) else { return Vec::new() };
        let mut all = vec![first];
        if self.also_for == self.selected {
            for &id in &self.also {
                if !all.contains(&id) && layout.element(id).is_some() {
                    all.push(id);
                }
            }
        }
        all
    }

    /// Shift+click on element `id`: picks it with the others, or lets it go if it was picked (the
    /// next one then becomes the selected element).
    pub(crate) fn toggle(&mut self, id: u32, layout: &Layout) {
        self.keep();
        let mut all = self.picked(layout);
        match all.iter().position(|&i| i == id) {
            Some(at) => {
                all.remove(at);
            }
            None => all.push(id),
        }
        self.selected = all.first().copied();
        self.also = all.into_iter().skip(1).collect();
        self.also_for = self.selected;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RustGisApp;
    use serde_json::json;

    /// A layout of four rectangles with ids, as the page would have them.
    fn four() -> (Layout, [u32; 4]) {
        let mut app = RustGisApp::with_sample();
        app.run("layout.new", json!({"name": "P", "template": "blank"})).unwrap();
        let mut ids = [0; 4];
        for (i, id) in ids.iter_mut().enumerate() {
            let at = i as f64 * 20.0;
            let v = app.run("layout.addElement", json!({"kind": "rectangle", "x": at, "y": at, "w": 10.0, "h": 10.0})).unwrap();
            *id = v["element"].as_u64().unwrap() as u32;
        }
        (app.session.project.layouts[app.session.active_layout.unwrap()].clone(), ids)
    }

    /// Every way the picked set can change, in one table: what is picked after each step.
    #[test]
    fn shift_click_picks_and_lets_go_and_any_other_selection_forgets() {
        let (layout, [a, b, c, d]) = four();
        let mut v = LayoutView::default();
        // Nothing selected: the first Shift+click selects, the next ones add.
        assert!(v.picked(&layout).is_empty());
        v.toggle(a, &layout);
        assert_eq!((v.selected, v.picked(&layout)), (Some(a), vec![a]));
        v.toggle(b, &layout);
        v.toggle(c, &layout);
        assert_eq!((v.selected, v.picked(&layout)), (Some(a), vec![a, b, c]));
        // Again on one picked: it lets go, the selected one stays.
        v.toggle(b, &layout);
        assert_eq!(v.picked(&layout), vec![a, c]);
        // Again on the selected one: the next becomes the selected one, the Format pane follows it.
        v.toggle(a, &layout);
        assert_eq!((v.selected, v.picked(&layout)), (Some(c), vec![c]));
        // A plain selection of another element, even back to one picked before, leaves the rest behind.
        v.toggle(a, &layout);
        v.toggle(b, &layout);
        v.selected = Some(d);
        v.keep();
        assert_eq!(v.picked(&layout), vec![d]);
        v.selected = Some(c);
        v.keep();
        assert_eq!(v.picked(&layout), vec![c], "what was picked with c earlier does not come back");
        // Nothing selected: nothing picked, and no leftovers.
        v.toggle(a, &layout);
        v.selected = None;
        v.keep();
        assert!(v.picked(&layout).is_empty());
        v.selected = Some(a);
        assert_eq!(v.picked(&layout), vec![a]);
    }

    /// An element gone from the layout (deleted, or another layout shown) is not acted on.
    #[test]
    fn a_picked_element_that_is_gone_is_left_out() {
        let (mut layout, [a, b, c, _]) = four();
        let mut v = LayoutView::default();
        v.toggle(a, &layout);
        v.toggle(b, &layout);
        v.toggle(c, &layout);
        layout.elements.retain(|e| e.id != b);
        assert_eq!(v.picked(&layout), vec![a, c]);
        layout.elements.retain(|e| e.id != a);
        assert!(v.picked(&layout).is_empty(), "the selected one is gone: nothing is picked");
    }
}
