use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("config error: {0}")]
    Config(#[from] ConfigError),
    #[error("serial error: {0}")]
    Serial(#[from] SerialError),
    #[error("protocol error: {0}")]
    Protocol(#[from] ProtocolError),
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("state machine error: {0}")]
    StateMachine(#[from] StateMachineError),
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("missing env var: {0}")]
    MissingEnv(&'static str),
    #[error("invalid env var: {0}")]
    InvalidEnv(&'static str),
}

#[derive(Debug, Error)]
pub enum SerialError {
    #[error("serial io error: {0}")]
    Io(String),
}

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("invalid packet: {0}")]
    InvalidPacket(String),
}

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("temporary failure: {0}")]
    Temporary(String),
    #[error("permanent failure: {0}")]
    Permanent(String),
}

#[derive(Debug, Error)]
pub enum StateMachineError {
    #[error("invalid state transition: {0}")]
    InvalidTransition(String),
}
