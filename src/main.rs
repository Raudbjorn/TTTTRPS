use std::io;
use std::time::Duration;

use crossterm::{
    event::{DisableMouseCapture, EnableMouseCapture},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use tokio::sync::mpsc;

use ttttrps::config::AppConfig;
use ttttrps::tui::app::AppState;
use ttttrps::tui::services::Services;

/// Restore terminal state — called from panic hook and normal exit.
fn restore_terminal() {
    let _ = disable_raw_mode();
    let _ = execute!(io::stdout(), DisableMouseCapture, LeaveAlternateScreen);
}

/// Install a panic hook that restores the terminal before printing the panic.
fn install_panic_hook() {
    let original_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        restore_terminal();
        original_hook(panic_info);
    }));
}

#[tokio::main]
async fn main() {
    // 1. Logging FIRST — captures everything from this point on.
    //    File-only (no stdout) so it's safe before and during raw mode.
    let _log_guard = ttttrps::core::logging::init_tui();
    log::info!("TTTTRPS v{} starting", ttttrps::VERSION);

    // 2. Panic hook — restores terminal if we panic after entering raw mode.
    //    Safe to install after logging: restore_terminal() is a no-op when not in raw mode,
    //    and any panic during logging init would crash before we reach raw mode anyway.
    install_panic_hook();

    // 3. Load configuration
    let config = AppConfig::load();
    log::info!("Config loaded (mouse={}, tick={}ms)", config.tui.mouse_enabled, config.tui.tick_rate_ms);

    // 4. Create event channel
    let (event_tx, event_rx) = mpsc::unbounded_channel();

    // 5. Initialize backend services
    let services = match Services::init(&config, event_tx.clone()).await {
        Ok(s) => s,
        Err(e) => {
            log::error!("Failed to initialize services: {e}");
            eprintln!("Fatal: failed to initialize services: {e}");
            std::process::exit(1);
        }
    };
    log::info!("All services initialized");

    // 6. Setup terminal
    if let Err(e) = enable_raw_mode() {
        log::error!("Failed to enable raw mode: {e}");
        eprintln!("Failed to enable raw mode: {e}");
        std::process::exit(1);
    }
    let mut stdout = io::stdout();
    if let Err(e) = execute!(stdout, EnterAlternateScreen) {
        restore_terminal();
        log::error!("Failed to enter alternate screen: {e}");
        eprintln!("Failed to enter alternate screen: {e}");
        std::process::exit(1);
    }
    if config.tui.mouse_enabled {
        execute!(stdout, EnableMouseCapture).ok();
        log::info!("Mouse capture enabled");
    }
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = match Terminal::new(backend) {
        Ok(t) => t,
        Err(e) => {
            restore_terminal();
            log::error!("Failed to create terminal: {e}");
            eprintln!("Failed to create terminal: {e}");
            std::process::exit(1);
        }
    };

    // 7. Run the event loop
    let mut app = AppState::new(event_rx, event_tx, services, config.tui.mouse_enabled);
    let tick_rate = Duration::from_millis(config.tui.tick_rate_ms);

    let result = app.run(&mut terminal, tick_rate).await;

    // 8. Restore terminal
    restore_terminal();
    terminal.show_cursor().ok();

    if let Err(e) = result {
        log::error!("Application error: {e}");
        eprintln!("Error: {e}");
        std::process::exit(1);
    }

    log::info!("TTTTRPS shut down cleanly");
}
