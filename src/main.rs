mod ansi;
mod app;
mod diagnostics;
mod explorer;
mod highlighter;
mod project;
mod runner;
mod settings;
mod tab;
mod terminal;
mod theme;
mod widgets;

fn main() -> eframe::Result<()> {
    // ariadne only emits colour codes when it detects a terminal. Reports are
    // rendered into a buffer and coloured by the IDE itself, so force them on.
    std::env::remove_var("NO_COLOR");
    std::env::set_var("CLICOLOR_FORCE", "1");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 900.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("AT# IDE"),
        ..Default::default()
    };

    eframe::run_native(
        "atsharp-ide",
        options,
        Box::new(|cc| {
            theme::apply(&cc.egui_ctx);
            Ok(Box::<app::App>::default())
        }),
    )
}
