//! `cargo xtask <command>`: codegen and build tasks.

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "xtask",
    about = "Build tasks for StarDeck, the Star Citizen Stream Deck plugin"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Emit manifest.json, the Property Inspector's tables and the device profiles.
    Generate {
        /// Where to write. Defaults to the plugin bundle.
        #[arg(long, value_name = "DIR")]
        out: Option<PathBuf>,

        /// Leave the profiles and icon copies out; a snapshot re-bless holds them to tests instead.
        #[arg(long)]
        skip_profiles: bool,
    },

    /// Draw the key tiles named in `manifest.json` into `imgs/key/`. Run `generate` first.
    PlaceholderArt,

    /// Redraw the pre-rendered annunciator frames into `imgs/ann/`.
    AnnArt,

    /// Redraw the fallback icons into `imgs/fallback/` and the state variants into `imgs/derived/`.
    AssetArt,

    /// Draw the plugin icon, category icon and Game key from the badge in `tools/brand/`.
    BrandArt,

    /// Generate, build the binary, and pack a `.streamDeckPlugin` that updates in place.
    Package {
        /// Where to write. Defaults to `dist/StarDeck.streamDeckPlugin`
        /// (or `dist/StarDeck-Linux.streamDeckPlugin` with `--linux`).
        #[arg(long, value_name = "FILE")]
        out: Option<PathBuf>,

        /// Pack the binary already in the bundle instead of building one.
        #[arg(long, conflicts_with = "build_only")]
        skip_build: bool,

        /// Build the binary into the bundle and stop, so that it can be signed before packing.
        #[arg(long)]
        build_only: bool,

        /// Build the native Linux binary and pack it with `manifest.linux.json` for OpenDeck.
        #[arg(long)]
        linux: bool,
    },

    /// Convert the deck profiles into OpenDeck-native profile JSON, one file per page and folder.
    OpenDeck {
        /// Where to write. Defaults to `dist/opendeck-profiles/<deck>/<id>.json`.
        #[arg(long, value_name = "DIR")]
        out: Option<PathBuf>,

        /// Also copy every profile into this OpenDeck device id's profile folder.
        #[arg(long, value_name = "DEVICE")]
        install: Option<String>,

        /// The OpenDeck config dir for `--install`. Defaults to `~/.config/opendeck`.
        #[arg(long, value_name = "DIR")]
        config: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Generate { out, skip_profiles } => {
            xtask::generate::run_selected(&out.unwrap_or_else(xtask::plugin_dir), !skip_profiles)
        }
        Command::PlaceholderArt => {
            xtask::art::placeholder::run(&xtask::root(), &xtask::plugin_dir())
        }
        Command::AnnArt => xtask::art::annunciator::run(&xtask::root(), &xtask::plugin_dir()),
        Command::AssetArt => asset_art(),
        Command::Package {
            out,
            skip_build,
            build_only,
            linux,
        } => xtask::package::run(out, skip_build, build_only, linux),
        Command::OpenDeck {
            out,
            install,
            config,
        } => xtask::opendeck::run(out, install, config),
        Command::BrandArt => xtask::brand_art::run(),
    }
}

fn asset_art() -> Result<()> {
    let glyphs = xtask::assets::render_glyphs(&xtask::root(), &xtask::plugin_dir())?;
    println!("rendered {glyphs} glyphs to {}", xtask::assets::GLYPH_DIR);
    let plan = xtask::assets::plan(&xtask::root(), &xtask::plugin_dir())?;
    xtask::art::action::run(&xtask::root(), &plan)
}
