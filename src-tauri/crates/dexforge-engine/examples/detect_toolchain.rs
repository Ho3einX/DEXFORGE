use std::time::Duration;

use dexforge_engine::storage::settings::ToolchainSettings;
use dexforge_engine::tools::{detect_toolchain, Environment, SearchContext};
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() {
    let managed = std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("dexforge-tools"));
    let context = SearchContext::build(
        &ToolchainSettings::default(),
        &managed,
        &Environment::from_process(),
    );
    match detect_toolchain(
        &context,
        Duration::from_secs(60),
        &CancellationToken::new(),
        |_, _, id| {
            eprintln!("checking {id}");
        },
    )
    .await
    {
        Ok(report) => println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        ),
        Err(error) => {
            eprintln!("detection failed: {error}");
            std::process::exit(1);
        }
    }
}
