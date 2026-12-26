use std::path::PathBuf;

const HELP: &str = "gpui-pass [--store DIRECTORY] [--gpg /absolute/path/to/gpg] [--demo | --loading-demo | --onboarding-demo]

Browse and create encrypted entries in a pass store. Defaults to PASSWORD_STORE_DIR or ~/.password-store.
--demo uses fictional entries in memory and never opens a password store.
--loading-demo holds the UI on its loading spinner without opening a password store.
--onboarding-demo previews setup with fictional selectable GPG keys; it does not write files or invoke GnuPG.";

pub(super) struct Options {
    pub(super) store: Option<PathBuf>,
    pub(super) gpg: PathBuf,
    pub(super) demo: bool,
    pub(super) loading_demo: bool,
    pub(super) onboarding_demo: bool,
}

impl Options {
    pub(super) fn parse() -> Result<Option<Self>, String> {
        let mut options = Self {
            store: None,
            gpg: PathBuf::from("/usr/bin/gpg"),
            demo: false,
            loading_demo: false,
            onboarding_demo: false,
        };
        let mut args = std::env::args_os().skip(1);
        while let Some(arg) = args.next() {
            match arg.to_str() {
                Some("--demo") => options.demo = true,
                Some("--loading-demo") => options.loading_demo = true,
                Some("--onboarding-demo") => options.onboarding_demo = true,
                Some("--store") => {
                    options.store = Some(args.next().ok_or("--store requires a directory")?.into())
                }
                Some("--gpg") => {
                    options.gpg = args
                        .next()
                        .ok_or("--gpg requires an absolute executable path")?
                        .into()
                }
                Some("--help" | "-h") => {
                    println!("{HELP}");
                    return Ok(None);
                }
                _ => return Err("Unknown argument. Use --help for usage.".into()),
            }
        }
        if options.demo && (options.store.is_some() || options.onboarding_demo) {
            return Err("Use --demo, --store, or --onboarding-demo separately.".into());
        }
        if options.loading_demo
            && (options.demo || options.store.is_some() || options.onboarding_demo)
        {
            return Err("--loading-demo cannot be combined with another mode.".into());
        }
        Ok(Some(options))
    }
}
