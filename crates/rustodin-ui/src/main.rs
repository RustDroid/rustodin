//! Starts the graphical interface.

// Without this, Windows opens a console window next to the program.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

use eframe::egui::{IconData, ViewportBuilder};
use eframe::{NativeOptions, Renderer};
use rustodin_core::Lang;
use rustodin_ui::{ICON, Rustodin};

fn main() -> ExitCode {
    // The window refuses to close during a write. This covers the terminal that
    // started it and the end of the desktop session.
    let held = || eprintln!("Rustodin: {}", Lang::from_environment().t("log.held"));
    if let Err(error) = rustodin_app::protect_writes(held) {
        eprintln!("Rustodin: {error}");
    }
    let mut result = Ok(());
    for renderer in renderers() {
        result = eframe::run_native(
            "Rustodin",
            options(*renderer),
            Box::new(|cc| Ok(Box::new(Rustodin::for_user(&cc.egui_ctx)))),
        );
        match &result {
            Ok(()) => return ExitCode::SUCCESS,
            Err(error) => eprintln!("Rustodin ({renderer}): {error}"),
        }
    }
    if let Err(error) = result {
        // There is no console on Windows and no window to show this in.
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Rustodin")
            .set_description(error.to_string())
            .show();
    }
    ExitCode::FAILURE
}

/// Ways to draw the window, the preferred one first.
///
/// Windows always has DirectX 12, in software if there is no graphics driver.
/// Its OpenGL depends on the driver: on some computers it is slow or missing.
#[cfg(windows)]
fn renderers() -> &'static [Renderer] {
    if std::env::var("RUSTODIN_RENDERER").is_ok_and(|name| name == "opengl") {
        &[Renderer::Glow, Renderer::Wgpu]
    } else {
        &[Renderer::Wgpu, Renderer::Glow]
    }
}

#[cfg(not(windows))]
const fn renderers() -> &'static [Renderer] {
    &[Renderer::Glow]
}

fn options(renderer: Renderer) -> NativeOptions {
    let icon = eframe::icon_data::from_png_bytes(ICON).unwrap_or_else(|_| IconData::default());
    NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Rustodin")
            // Matches the .desktop file, so that Linux shows the right icon.
            .with_app_id("rustodin")
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([860.0, 600.0])
            .with_icon(icon),
        renderer,
        #[cfg(windows)]
        wgpu_options: directx(),
        ..NativeOptions::default()
    }
}

#[cfg(windows)]
fn directx() -> eframe::egui_wgpu::WgpuConfiguration {
    use eframe::egui_wgpu::{SurfaceConfig, WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};

    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.instance_descriptor.backends = eframe::wgpu::Backends::DX12;
    // Waking up the graphics card of a notebook takes longer than drawing this.
    setup.power_preference = eframe::wgpu::PowerPreference::LowPower;
    WgpuConfiguration {
        surface: SurfaceConfig::LOW_LATENCY,
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..WgpuConfiguration::default()
    }
}
