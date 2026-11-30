pub mod app;
pub mod jobs;
pub mod logs;
pub mod projects;
pub mod settings;
pub mod tools;

use dexforge_engine::ErrorPayload;

pub type CommandResult<T> = Result<T, ErrorPayload>;
