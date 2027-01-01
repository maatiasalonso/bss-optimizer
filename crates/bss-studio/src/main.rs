use bss_studio::app::{LaunchOptions, StudioApp, StudioTab};
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{px, size, AppContext as _, TaskExt as _, WindowBounds, WindowOptions};

fn parse_launch_options() -> LaunchOptions {
    let mut opts = LaunchOptions::default();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--demo" | "--auto-demo" => opts.auto_demo = true,
            "--light" => opts.light_mode = true,
            "--zen" => opts.zen_mode = true,
            "--advanced" => opts.show_advanced = true,
            "--tab" => {
                if let Some(tab) = args.next() {
                    if tab.eq_ignore_ascii_case("benchmarks") {
                        opts.initial_tab = StudioTab::BenchmarkExplorer;
                    }
                }
            }
            "--preset" => {
                if let Some(raw_idx) = args.next() {
                    if let Ok(idx) = raw_idx.parse::<usize>() {
                        opts.preset_index = Some(idx);
                    }
                }
            }
            _ => {}
        }
    }

    opts
}

fn main() {
    let launch_opts = parse_launch_options();
    let initial_mode = if launch_opts.light_mode {
        ThemeMode::Light
    } else {
        ThemeMode::Dark
    };

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            Theme::change(initial_mode, None, cx);

            let window_options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(gpui_kit::Bounds::centered(
                    None,
                    size(px(1440.0), px(900.0)),
                    cx,
                ))),
                titlebar: Some(gpui_kit::TitlebarOptions {
                    title: Some("BSS Studio — Mexico City ECOBICI Districting Optimizer".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };

            gpui_kit::open_window(window_options, cx, move |window, cx| {
                window.activate_window();
                cx.new(|cx| StudioApp::new(window, cx, launch_opts))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
