use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{context}: {source}")]
    Io {
        context: String,
        source: std::io::Error,
    },
    #[error("cannot open the database {path}: {source}")]
    OpenDatabase {
        path: PathBuf,
        source: duckdb::Error,
    },
    #[error("{0}")]
    DuckDb(#[from] duckdb::Error),
    #[error("{path} is not valid JSON: {source}. {advice}")]
    InvalidJsonFile {
        path: PathBuf,
        source: serde_json::Error,
        /// What to do: restore the newest backup, named with its time, or correct the file.
        advice: String,
    },
    #[error(
        "the foreign keys between {0} point at each other in a circle; remove one of them with SQL"
    )]
    KeyCycle(String),
    #[error("{0}")]
    UnsupportedFile(String),
    #[error("{0}")]
    Match(String),
    #[error("{0:?} gives no usable table name; use letters or digits")]
    InvalidTableName(String),
    #[error(
        "the sheet {0} has no rows under its header row; matchduck reads a sheet whose table starts in cell A1 \
         with a header row, so a title or empty rows above the table aren't supported"
    )]
    EmptySheet(String),
    #[error("unknown command {0}")]
    UnknownCommand(String),
    #[error("invalid arguments for {command}: {source}")]
    InvalidArguments {
        command: String,
        source: serde_json::Error,
    },
    #[error("could not serialize the response: {0}")]
    Serialize(serde_json::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// For `map_err`: wraps an I/O error with what was being done.
    pub(crate) fn io(context: impl Into<String>) -> impl FnOnce(std::io::Error) -> Error {
        let context = context.into();
        move |source| Error::Io { context, source }
    }
}
