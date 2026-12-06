use refix_message::WriteError;
use std::fmt;

/// Why the session did not send a message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SendError {
    /// The session is not logged on.
    NotLoggedOn,
    /// The message cannot be written.
    Write(WriteError),
}

impl fmt::Display for SendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SendError::NotLoggedOn => write!(f, "the session is not logged on"),
            SendError::Write(error) => write!(f, "the message cannot be written: {error}"),
        }
    }
}

impl std::error::Error for SendError {}

impl From<WriteError> for SendError {
    fn from(error: WriteError) -> Self {
        SendError::Write(error)
    }
}

/// Why the session did not reject a message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RejectError {
    /// The session is not logged on.
    NotLoggedOn,
    /// The header of the message cannot be read.
    UnreadableHeader,
}

impl fmt::Display for RejectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RejectError::NotLoggedOn => write!(f, "the session is not logged on"),
            RejectError::UnreadableHeader => write!(f, "the header of the message cannot be read"),
        }
    }
}

impl std::error::Error for RejectError {}
