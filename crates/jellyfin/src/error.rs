use std::fmt;

/// What can go wrong when talking to a server, in terms the UI can act on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The server rejected the credentials or the token (HTTP 401).
    Unauthorized,
    /// The user is known but may not do this (HTTP 403).
    Forbidden,
    NotFound,
    /// Any other HTTP status the request did not expect.
    Status(u16),
    /// The request got no answer: no route, refused, timed out, TLS failure.
    Network(String),
    /// The server answered with something this client could not read.
    Decode(String),
    /// The server has no way to deliver the item that this player could play.
    NoCompatibleStream,
    /// A call that needs a signed-in user was made without one.
    NotSignedIn,
    /// An input was unusable, or the answer lacked something it must have.
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unauthorized => f.write_str("the server rejected the credentials"),
            Self::Forbidden => f.write_str("the server does not allow this"),
            Self::NotFound => f.write_str("not found on the server"),
            Self::Status(status) => write!(f, "the server answered with HTTP {status}"),
            Self::Network(detail) => write!(f, "could not reach the server: {detail}"),
            Self::Decode(detail) => write!(f, "could not read the server's answer: {detail}"),
            Self::NoCompatibleStream => {
                f.write_str("the server cannot deliver this in a playable form")
            }
            Self::NotSignedIn => f.write_str("not signed in"),
            Self::Invalid(detail) => write!(f, "invalid: {detail}"),
        }
    }
}

impl std::error::Error for Error {}

impl Error {
    pub(crate) fn invalid(detail: impl Into<String>) -> Self {
        Self::Invalid(detail.into())
    }
}

/// The generated client declares no error responses (see tools/codegen), so every non-2xx
/// status arrives as an unexpected response and is sorted out here.
impl From<jellyfin_api::Error<()>> for Error {
    fn from(error: jellyfin_api::Error<()>) -> Self {
        use jellyfin_api::Error as Api;
        if let Some(status) = error.status() {
            return match status.as_u16() {
                401 => Self::Unauthorized,
                403 => Self::Forbidden,
                404 => Self::NotFound,
                other => Self::Status(other),
            };
        }
        // What went wrong with a request names the address it went to, query and all, which
        // is no word for a screen or a log: taken out of it.
        match error {
            Api::InvalidResponsePayload(_, detail) => Self::Decode(detail.to_string()),
            Api::ResponseBodyError(detail) => Self::Decode(detail.without_url().to_string()),
            Api::InvalidRequest(detail) | Api::Custom(detail) => Self::Invalid(detail),
            Api::CommunicationError(detail) | Api::InvalidUpgrade(detail) => {
                Self::Network(detail.without_url().to_string())
            }
            other => Self::Network(other.to_string()),
        }
    }
}
