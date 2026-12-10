use crate::{ClientIdentity, Error, Result, items};
use domain::Library;
use jellyfin_api::types;
use reqwest::header::{AUTHORIZATION, HeaderMap, HeaderValue};
use std::fmt;
use url::Url;
use uuid::Uuid;

/// What a server says about itself before anyone signs in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServerInfo {
    pub id: String,
    pub name: String,
    pub version: String,
    /// False while the server still shows its first-run wizard.
    pub setup_complete: bool,
}

/// A signed-in user on one server. This is what gets stored between runs; `access_token` is a
/// secret and belongs in the platform's secret store.
#[derive(Clone, PartialEq, Eq)]
pub struct Session {
    pub user_id: String,
    pub user_name: String,
    pub server_id: String,
    pub access_token: String,
}

impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Session")
            .field("user_id", &self.user_id)
            .field("user_name", &self.user_name)
            .field("server_id", &self.server_id)
            .field("access_token", &"<redacted>")
            .finish()
    }
}

/// A sign-in that waits to be let in by somebody who is signed in already: they type `code`
/// into a client of theirs ("Quick Connect"). The rest is this device's own side of it, and
/// stays here.
#[derive(Clone, PartialEq, Eq)]
pub struct CodeSignIn {
    /// What the user reads off this device and types on the other.
    pub code: String,
    secret: String,
}

impl fmt::Debug for CodeSignIn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CodeSignIn")
            .field("code", &self.code)
            .field("secret", &"<redacted>")
            .finish()
    }
}

/// A connection to one Jellyfin server, with or without a signed-in user.
pub struct Jellyfin {
    base_url: String,
    pub(crate) identity: ClientIdentity,
    session: Option<Session>,
    pub(crate) api: jellyfin_api::Client,
}

impl Jellyfin {
    /// `base_url` is what the user typed: scheme, host, optional port and optional path prefix
    /// for servers behind a reverse proxy.
    pub fn new(base_url: &str, identity: ClientIdentity) -> Result<Self> {
        let parsed = Url::parse(base_url)
            .map_err(|error| Error::invalid(format!("server address: {error}")))?;
        if !matches!(parsed.scheme(), "http" | "https") {
            return Err(Error::invalid(
                "server address must start with http:// or https://",
            ));
        }
        // The generated client appends paths like `/System/Info/Public` to this.
        let base_url = parsed.as_str().trim_end_matches('/').to_owned();
        let api = build_api(&base_url, &identity, None)?;
        Ok(Self {
            base_url,
            identity,
            session: None,
            api,
        })
    }

    /// For requests the generated client has no call for, such as pictures. It sends the same
    /// identity and token.
    pub(crate) fn http(&self) -> &reqwest::Client {
        jellyfin_api::ClientInfo::client(&self.api)
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    pub async fn server_info(&self) -> Result<ServerInfo> {
        let info = self.api.get_public_system_info().send().await?.into_inner();
        Ok(ServerInfo {
            id: info
                .id
                .ok_or_else(|| Error::invalid("the server did not say who it is"))?,
            name: info.server_name.unwrap_or_default(),
            version: info.version.unwrap_or_default(),
            setup_complete: info.startup_wizard_completed.unwrap_or(false),
        })
    }

    /// Signs in with a name and password. On success every later call carries the new token.
    pub async fn sign_in(&mut self, username: &str, password: &str) -> Result<&Session> {
        let body = types::AuthenticateUserByName {
            username: Some(username.to_owned()),
            pw: Some(password.to_owned()),
        };
        let answer = self
            .api
            .authenticate_user_by_name()
            .body(body)
            .send()
            .await?
            .into_inner();
        self.signed_in(answer)
    }

    /// Asks the server for a code to sign in with. Nobody is signed in by it until somebody
    /// who is has typed it into their client; [`Jellyfin::sign_in_with_code`] finds out. A
    /// server that has this switched off answers `Unauthorized`.
    pub async fn sign_in_code(&self) -> Result<CodeSignIn> {
        let answer = self.api.initiate_quick_connect().send().await?.into_inner();
        let given = |part: Option<String>| {
            part.filter(|part| !part.is_empty())
                .ok_or_else(|| Error::invalid("the server gave no code to sign in with"))
        };
        Ok(CodeSignIn {
            code: given(answer.code)?,
            secret: given(answer.secret)?,
        })
    }

    /// Asks whether the code has been let in, and signs in if it has: every later call then
    /// carries the new token. `None` while nobody has typed the code. A code the server no
    /// longer knows, as after some minutes, is `NotFound`.
    pub async fn sign_in_with_code(&mut self, waiting: &CodeSignIn) -> Result<Option<&Session>> {
        let state = self
            .api
            .get_quick_connect_state()
            .secret(waiting.secret.clone())
            .send()
            .await?
            .into_inner();
        if state.authenticated != Some(true) {
            return Ok(None);
        }
        let secret = waiting
            .secret
            .parse()
            .map_err(|_| Error::invalid("the server's side of the code is empty"))?;
        let answer = self
            .api
            .authenticate_with_quick_connect()
            .body(types::QuickConnectDto { secret })
            .send()
            .await?
            .into_inner();
        self.signed_in(answer).map(Some)
    }

    /// Takes the session out of the server's answer to a sign-in.
    fn signed_in(&mut self, answer: types::AuthenticationResult) -> Result<&Session> {
        let user = answer
            .user
            .ok_or_else(|| Error::invalid("sign-in answer without a user"))?;
        self.resume(Session {
            user_id: user
                .id
                .ok_or_else(|| Error::invalid("sign-in answer without a user id"))?
                .simple()
                .to_string(),
            user_name: user.name.unwrap_or_default(),
            server_id: answer.server_id.unwrap_or_default(),
            access_token: answer
                .access_token
                .ok_or_else(|| Error::invalid("sign-in answer without a token"))?,
        })
    }

    /// Continues with a session saved earlier. Nothing is sent; [`Jellyfin::check_session`] tells
    /// whether the server still accepts it.
    pub fn resume(&mut self, session: Session) -> Result<&Session> {
        self.api = build_api(&self.base_url, &self.identity, Some(&session.access_token))?;
        Ok(self.session.insert(session))
    }

    /// Tells the server that this sign-in is over, which makes it forget the token. Nothing
    /// that needs a signed-in user works on this client afterwards.
    pub async fn sign_out(&self) -> Result<()> {
        self.user_id()?;
        self.api.report_session_ended().send().await?;
        Ok(())
    }

    /// Asks the server whether the current token is still good. `Err(Unauthorized)` means it is not.
    pub async fn check_session(&self) -> Result<()> {
        self.user_id()?;
        self.api.get_current_user().send().await?;
        Ok(())
    }

    /// The libraries the signed-in user can see.
    pub async fn libraries(&self) -> Result<Vec<Library>> {
        let views = self
            .api
            .get_user_views()
            .user_id(self.user_id()?)
            .send()
            .await?
            .into_inner();
        Ok(views.items.into_iter().filter_map(items::library).collect())
    }

    /// The `Authorization` header value for the current state: with the token once signed in.
    pub(crate) fn authorization(&self) -> String {
        self.identity.authorization(
            self.session
                .as_ref()
                .map(|session| session.access_token.as_str()),
        )
    }

    pub(crate) fn user_id(&self) -> Result<Uuid> {
        let session = self.session.as_ref().ok_or(Error::NotSignedIn)?;
        Uuid::parse_str(&session.user_id).map_err(|_| Error::invalid("stored user id"))
    }
}

fn build_api(
    base_url: &str,
    identity: &ClientIdentity,
    token: Option<&str>,
) -> Result<jellyfin_api::Client> {
    let mut authorization = HeaderValue::from_str(&identity.authorization(token))
        .map_err(|_| Error::invalid("client identity or token is not valid in a header"))?;
    authorization.set_sensitive(true);
    let mut headers = HeaderMap::new();
    headers.insert(AUTHORIZATION, authorization);
    let http = reqwest::Client::builder()
        .default_headers(headers)
        .build()
        .map_err(|error| Error::Network(error.to_string()))?;
    Ok(jellyfin_api::Client::new_with_client(base_url, http))
}
