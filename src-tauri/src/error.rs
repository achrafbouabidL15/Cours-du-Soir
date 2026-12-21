use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("db_error: {0}")]
    Db(#[from] rusqlite::Error),

    #[error("validation_error: {0}")]
    Validation(String),

    #[error("not_found: {0}")]
    NotFound(String),

    #[error("state_error: {0}")]
    InvalidState(String),

    #[error("io_error: {0}")]
    Io(#[from] std::io::Error),
}

pub type AppResult<T> = Result<T, AppError>;

impl From<AppError> for String {
    fn from(err: AppError) -> Self {
        err.to_string()
    }
}
