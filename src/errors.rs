use std::process::ExitStatus;

#[derive(Debug, thiserror::Error)]
pub enum RavenError {
    #[error("required command was not found: {0}")]
    MissingCommand(String),
    #[error("command `{command}` failed with {status}: {message}")]
    CommandFailed {
        command: String,
        status: String,
        message: String,
    },
    #[error("invalid local package: {0}")]
    InvalidLocalPackage(String),
    #[error("configuration error: {0}")]
    Configuration(String),
    #[error("localization error: {0}")]
    Localization(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub fn command_failure(command: &str, status: ExitStatus, stderr: &str) -> RavenError {
    RavenError::CommandFailed {
        command: command.to_owned(),
        status: status.code().map_or_else(
            || "terminated by signal".to_owned(),
            |code| code.to_string(),
        ),
        message: stderr.trim().to_owned(),
    }
}
