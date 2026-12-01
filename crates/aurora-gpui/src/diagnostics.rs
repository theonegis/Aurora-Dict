//! Opt-in renderer diagnostics for native startup and virtual-display testing.
//! Application content and network requests are outside this logger's targets.
use std::io::Write;
struct RendererLogger;
static LOGGER: RendererLogger = RendererLogger;
impl log::Log for RendererLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info
            && (metadata.target().starts_with("gpui::")
                || metadata.target().starts_with("blade_graphics::")
                || metadata.target() == "aurora_gpui::startup")
    }
    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            let _ = writeln!(
                std::io::stderr().lock(),
                "[{} {}] {}",
                record.level(),
                record.target(),
                record.args()
            );
        }
    }
    fn flush(&self) {}
}
pub fn init() {
    if std::env::var_os("AURORA_DIAGNOSTICS").as_deref() == Some(std::ffi::OsStr::new("1")) {
        if log::set_logger(&LOGGER).is_ok() {
            log::set_max_level(log::LevelFilter::Info);
        }
    }
}

pub fn event(message: &str) {
    log::info!(target: "aurora_gpui::startup", "{message}");
}
