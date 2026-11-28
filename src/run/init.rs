use crate::style;

pub fn init() {
    crate::run::load_global_config();
    if !crate::run::env_flag("MSWEA_SILENT_STARTUP", false) {
        println!(
            "This is {} version {}.\nCheck the {} at {}\nLoading global config from '{}'",
            style::bold_green("mini-swe-agent"),
            style::bold_green(crate::VERSION),
            style::bold_red("v2 migration guide"),
            style::bold_red("https://klieret.short.gy/mini-v2-migration"),
            style::bold_green(crate::run::global_config_file().display())
        );
    }
    if crate::run::env_flag("MSWEA_QUIET", false) {
        let _ = tracing_subscriber::fmt()
            .with_env_filter("error")
            .try_init();
    } else {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "info".into()),
            )
            .with_target(false)
            .without_time()
            .try_init();
    }
}

pub fn report_error(error: &dyn std::error::Error) {
    eprintln!("{} {error}", style::bold_red("✖"));
    if let Some(source) = error.source() {
        eprintln!("  {}", style::dim(format!("caused by: {source}")));
    }
}
