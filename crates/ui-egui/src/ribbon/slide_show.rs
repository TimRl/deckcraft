use super::{Icon, SlideApp, json};
use craft::keymap::CommandRef;
use craft::menu::ribbon::{RibbonGroup, RibbonRow};
use craft::ui::buttons::{Arrangement, Button, ToggleButton};
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, TooltipSpec};
use craft::ui::form::Field;
use craft::ui::layout_components::Stack;
use craft::ui::pickers::Select;

#[derive(Clone, Copy, PartialEq)]
enum Monitor {
    Automatic,
    Connected(usize),
    Missing,
}

fn monitors(app: &mut SlideApp, ui: &mut egui::Ui) {
    let now = craft::platform::clock::monotonic_ms();
    if app.monitor_read_at.is_none_or(|last| now - last >= 1000.0) {
        app.refresh_displays();
        app.monitor_read_at = Some(now);
    }
    let displays = &app.displays;
    let saved = app.ui.show_display_id.as_ref();
    let selected = match displays.find(app.ui.show_display, saved) {
        Some(i) => Monitor::Connected(i),
        None if saved.is_some() || app.ui.show_display.is_some() => Monitor::Missing,
        None => Monitor::Automatic,
    };
    let mut entries = vec![Entry::new(Monitor::Automatic, "Automatic")];
    for (i, screen) in displays.list.iter().enumerate() {
        let name = screen.name.as_deref().map(str::trim).filter(|n| !n.is_empty() && !n.starts_with("Monitor #"));
        let number = i + 1;
        let short = name.map_or_else(|| format!("Display {number}"), |n| format!("{number} · {n}"));
        let role = match (displays.editor == Some(i), displays.primary == Some(i)) {
            (true, _) => " · This screen",
            (false, true) => " · Main display",
            _ => "",
        };
        let label = format!("{short}{role} ({} × {})", screen.w, screen.h);
        entries.push(Entry::new(Monitor::Connected(i), label).closed_label(short));
    }
    if selected == Monitor::Missing {
        entries.push(Entry::new(Monitor::Missing, "Saved display (not connected)").disabled_reason("Reconnect the display to use it"));
    }
    let mut field = Field::new("Monitor").id_salt("slide-show-monitor").show(ui, |ui, _| {
        Select::new("Slide Show Monitor", Bind::given(selected), &entries)
            .list_width(380.0)
            .tooltip("Choose the screen that shows slides to the audience")
            .show(ui)
            .events
            .committed()
            .copied()
    });
    if let Some(choice) = field.settle(|_, value| value.take()).flatten() {
        let index = match choice {
            Monitor::Connected(i) => Some(i),
            Monitor::Automatic => None,
            Monitor::Missing => return,
        };
        let _ = app.run("show.monitor", json!({"index": index}));
    }
    if app.monitor_origins.is_some() {
        Button::command("show.identify").label("Identify Displays").tooltip("Show each display number for three seconds").show(ui);
    }
}

/// Opens the slide show's start, setup, rehearsal and playback controls.
pub(crate) fn slide_show(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    row.group(RibbonGroup::new("slideShow.start", "Start", Icon::PlayFromStart.id().into()), |ui| {
        Button::command("show.start").icon(Icon::PlayFromStart.id()).label("Play from Start").arrangement(Arrangement::Stacked).show(ui);
        Button::command("show.fromCurrent")
            .icon(Icon::PlayFromCurrent.id())
            .label("Play from Current Slide")
            .arrangement(Arrangement::Stacked)
            .show(ui);
        ToggleButton::command("show.presenter").icon(Icon::PresenterView.id()).label("Presenter View").arrangement(Arrangement::Stacked).show(ui);
        Button::command(CommandRef::with_params("app.dialog", json!({"id": "customShow"})))
            .icon(Icon::CustomShow.id())
            .label("Custom Show")
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });
    if !cfg!(target_arch = "wasm32") {
        row.group(RibbonGroup::new("slideShow.monitors", "Monitors", Icon::PresenterView.id().into()), |ui| {
            Stack::new().show(ui, |ui, _| monitors(app, ui));
        });
    }
    row.group(RibbonGroup::new("slideShow.setup", "Set Up", Icon::SetUpShow.id().into()), |ui| {
        Button::command(CommandRef::with_params("app.dialog", json!({"id": "setupShow"})))
            .icon(Icon::SetUpShow.id())
            .label("Set Up Slide Show")
            .arrangement(Arrangement::Stacked)
            .show(ui);
        ToggleButton::command("slide.hide").icon(Icon::HideSlide.id()).label("Hide Slide").arrangement(Arrangement::Stacked).show(ui);
    });
    row.group(RibbonGroup::new("slideShow.rehearse", "Rehearse", Icon::RehearseTimings.id().into()), |ui| {
        Button::command(CommandRef::with_params("show.start", json!({"rehearse": true})))
            .icon(Icon::RehearseTimings.id())
            .label("Rehearse Timings")
            .arrangement(Arrangement::Stacked)
            .show(ui);
        Button::new("Record")
            .icon(Icon::Record.id())
            .arrangement(Arrangement::Stacked)
            .enabled(false)
            .tooltip(TooltipSpec::new("Record").disabled_text("Recording narration needs audio capture (coming soon)"))
            .show(ui);
    });
    row.group(RibbonGroup::new("slideShow.options", "Show Options", Icon::SetUpShow.id().into()), |ui| {
        Stack::new().show(ui, |ui, _| {
            let timings = app.session.active().is_none_or(|d| d.doc.show.use_timings);
            let output = Checkbox::new(Bind::given(timings)).label("Use Timings").show(ui);
            if let Some(value) = output.events.committed() {
                let _ = app.run("show.setup", json!({"useTimings": value}));
            }
            let narration = app.session.active().is_none_or(|d| !d.doc.show.without_narration);
            let output = Checkbox::new(Bind::given(narration)).label("Play Narrations").show(ui);
            if let Some(value) = output.events.committed() {
                let _ = app.run("show.setup", json!({"noNarration": !value}));
            }
            let media = app.session.active().is_none_or(|d| d.doc.show.show_media_controls);
            let output = Checkbox::new(Bind::given(media)).label("Show Media Controls").show(ui);
            if let Some(value) = output.events.committed() {
                let _ = app.run("show.setup", json!({"showMediaControls": value}));
            }
        });
    });
}

/// Opens rehearsal recording and its help link.
pub(crate) fn record(app: &mut SlideApp, row: &mut RibbonRow<'_>) {
    row.group(RibbonGroup::new("record.start", "Start", Icon::Record.id().into()), |ui| {
        Button::new("Cameo")
            .icon(Icon::Cameo.id())
            .arrangement(Arrangement::Stacked)
            .enabled(false)
            .tooltip(TooltipSpec::new("Cameo").disabled_text("Camera capture is not available yet"))
            .show(ui);
        Button::command(CommandRef::with_params("show.start", json!({"rehearse": true})))
            .icon(Icon::PlayFromStart.id())
            .label("From Beginning")
            .arrangement(Arrangement::Stacked)
            .show(ui);
        let from = app.session.active().map_or(0, |d| d.selection.slide);
        Button::command(CommandRef::with_params("show.start", json!({"from": from, "rehearse": true})))
            .icon(Icon::PlayFromCurrent.id())
            .label("From Current Slide")
            .arrangement(Arrangement::Stacked)
            .show(ui);
    });
    row.group(RibbonGroup::new("record.help", "Learn More", Icon::Help.id().into()), |ui| {
        if Button::new("Learn More").icon(Icon::Help.id()).arrangement(Arrangement::Stacked).show(ui).clicked() {
            app.open_url(deckcraft_engine::links::APP_PAGE);
        }
    });
}
