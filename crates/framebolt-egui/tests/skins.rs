//! Every skin must leave the editor's behaviour alone.

use egui_kittest::{Harness, kittest::Queryable};
use framebolt_document::Tool;
use framebolt_egui::{
    app::SharedApp,
    desktop,
    panels::{
        PanelRegistry, canvas::CanvasPanel, properties::PropertiesPanel, timeline::TimelinePanel, tools::ToolsPanel,
    },
    skin,
};
use std::{cell::RefCell, rc::Rc};

/// One test, because the current skin is global to the process.
#[test]
fn switching_skins_live_keeps_controls_working() {
    let shared = Rc::new(RefCell::new(SharedApp::new()));
    let state = shared.clone();
    let mut panels = PanelRegistry::new();
    panels.register(Box::new(ToolsPanel)).expect("built-in panel");
    panels.register(Box::new(TimelinePanel::default())).expect("built-in panel");
    panels.register(Box::new(CanvasPanel::default())).expect("built-in panel");
    panels.register(Box::new(PropertiesPanel)).expect("built-in panel");
    let mut dock = desktop::create_dock_state();
    let want = Rc::new(RefCell::new(None));
    let wanted = want.clone();
    let mut started = false;
    let mut harness = Harness::builder().with_size([1440.0, 900.0]).build(move |ctx| {
        if !started {
            skin::select(ctx, 0);
            started = true;
            return;
        }
        desktop::show(ctx, None, &mut state.borrow_mut(), &mut panels, &mut dock);
        // Like the Style menu: in the middle of a frame.
        if let Some(i) = wanted.borrow_mut().take() {
            skin::switch(ctx, i);
        }
    });

    for i in [0, 1, 0, 1] {
        *want.borrow_mut() = Some(i);
        harness.run_steps(4);
        assert_eq!(skin::index(), i);
        if i == 0 {
            // Modern buttons are labelled by their icon only.
            continue;
        }
        let name = skin::NAMES[i];

        for (label, tool) in [("Ellipse (O)", Tool::Ellipse), ("Brush (B)", Tool::Brush)] {
            harness.get_by_label(label).click();
            harness.run_steps(3);
            assert!(shared.borrow().editor.tool == tool, "{name}: {label}");
        }

        let frame = shared.borrow().editor.frame;
        harness.get_by_label("Next frame (.)").click();
        harness.run_steps(3);
        assert_eq!(shared.borrow().editor.frame, frame + 1, "{name}: next frame");

        let visible = shared.borrow().editor.doc.layers[0].visible;
        harness.get_by_label("Visible").click();
        harness.run_steps(3);
        assert_eq!(shared.borrow().editor.doc.layers[0].visible, !visible, "{name}: checkbox");

        let width = shared.borrow().editor.brush_width;
        let slider = harness.get_all_by_role(egui::accesskit::Role::Slider).next().unwrap().rect();
        let target = if width < 20.0 { slider.right() - 9.0 } else { slider.left() + 9.0 };
        let y = slider.center().y;
        harness.drag_at(slider.center());
        harness.run_steps(2);
        harness.drop_at(egui::pos2(target, y));
        harness.run_steps(3);
        assert_ne!(shared.borrow().editor.brush_width, width, "{name}: slider");
    }
}
