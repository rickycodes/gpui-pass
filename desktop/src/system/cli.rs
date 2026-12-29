use crate::i18n;
use std::path::PathBuf;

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
                    options.store = Some(
                        args.next()
                            .ok_or_else(|| i18n::text("cli-store-required"))?
                            .into(),
                    )
                }
                Some("--gpg") => {
                    options.gpg = args
                        .next()
                        .ok_or_else(|| i18n::text("cli-gpg-required"))?
                        .into()
                }
                Some("--icon-license") => {
                    print!("{}", include_str!("../../../assets/lucide/LICENSE"));
                    return Ok(None);
                }
                Some("--font-licenses") => {
                    println!(
                        "{}\n{}\n{}",
                        include_str!("../../../assets/fonts/SpaceGrotesk-OFL.txt"),
                        include_str!("../../../assets/fonts/SofiaSansExtraCondensed-OFL.txt"),
                        include_str!("../../../assets/fonts/JetBrainsMono-OFL.txt")
                    );
                    return Ok(None);
                }
                Some("--help" | "-h") => {
                    println!("{}", i18n::label("cli-help"));
                    return Ok(None);
                }
                _ => return Err(i18n::text("cli-unknown-argument")),
            }
        }
        if options.demo && (options.store.is_some() || options.onboarding_demo) {
            return Err(i18n::text("cli-demo-conflict"));
        }
        if options.loading_demo
            && (options.demo || options.store.is_some() || options.onboarding_demo)
        {
            return Err(i18n::text("cli-loading-conflict"));
        }
        Ok(Some(options))
    }
}
