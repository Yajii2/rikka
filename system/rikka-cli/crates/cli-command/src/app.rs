use std::path::PathBuf;

use clap::Subcommand;

#[derive(Debug, Subcommand)]
pub enum AppCommand {
    #[command(
        about = "Register an SDK application with the desktop",
        after_help = "Without --prefix, registers it for you; packages pass --prefix /usr or a staging folder."
    )]
    Install {
        #[arg(help = "The application's manifest (TOML)")]
        manifest: PathBuf,

        #[arg(
            long,
            help = "Install under <prefix>/share instead of your data folder"
        )]
        prefix: Option<PathBuf>,

        #[arg(
            long,
            num_args = 1..,
            allow_hyphen_values = true,
            help = "The command that starts the application, overriding the manifest's"
        )]
        command: Option<Vec<String>>,
    },

    #[command(about = "Remove an SDK application's registration")]
    Uninstall {
        #[arg(help = "The application's manifest (TOML)")]
        manifest: PathBuf,

        #[arg(
            long,
            help = "Remove it from <prefix>/share instead of your data folder"
        )]
        prefix: Option<PathBuf>,
    },

    #[command(about = "List registered SDK applications")]
    List,
}
