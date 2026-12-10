//! What the app remembers between runs. For now: the servers it has signed in to, and as whom.
//!
//! The list of servers is one small text in a [`KvStore`]. Each user's access token is a secret
//! of its own in a [`SecretStore`], so the list can be read, shown and repaired without ever
//! holding a token.

use platform::storage::{KvStore, Result, SecretStore, StorageError};
use serde::{Deserialize, Serialize};

/// A server someone has signed in to from here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedServer {
    /// The id the server gives itself. It stays when the address changes.
    pub id: String,
    /// Where it was reached last.
    pub address: String,
    pub name: String,
    /// Who has signed in from here, most recent first.
    #[serde(default)]
    pub users: Vec<SavedUser>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedUser {
    pub id: String,
    pub name: String,
}

/// A sign-in to keep. Deliberately without `Debug`: it holds the token.
#[derive(Clone, PartialEq, Eq)]
pub struct SignIn {
    pub server_id: String,
    pub address: String,
    pub server_name: String,
    pub user_id: String,
    pub user_name: String,
    pub token: String,
}

pub struct Store {
    values: Box<dyn KvStore>,
    secrets: Box<dyn SecretStore>,
}

/// The key of the list of servers.
const SERVERS: &str = "servers";

fn token_key(server_id: &str, user_id: &str) -> String {
    format!("token:{server_id}:{user_id}")
}

impl Store {
    pub fn new(values: Box<dyn KvStore>, secrets: Box<dyn SecretStore>) -> Self {
        Self { values, secrets }
    }

    /// The servers signed in to from here, most recent first.
    pub async fn servers(&self) -> Result<Vec<SavedServer>> {
        let Some(text) = self.values.get(SERVERS).await? else {
            return Ok(Vec::new());
        };
        // A list nobody can read is no list: the user signs in again and it is written anew.
        Ok(serde_json::from_str(&text).unwrap_or_else(|error| {
            log::warn!("the saved list of servers cannot be read and is started anew: {error}");
            Vec::new()
        }))
    }

    /// Keeps a sign-in: the token as a secret, the server and the user at the front of the list.
    // ponytail: read, change, write, with nothing held in between. Two programs signing in at
    // the same moment can lose one of the two entries (not its token). Lock the list if that
    // ever shows up.
    pub async fn remember(&self, sign_in: &SignIn) -> Result<()> {
        // The token first. Should the list then fail, nothing points at it; the other way
        // round the list would name a user who has to sign in again anyway.
        let key = token_key(&sign_in.server_id, &sign_in.user_id);
        self.secrets.set(&key, &sign_in.token).await?;

        let mut servers = self.servers().await?;
        let known = servers
            .iter()
            .position(|server| server.id == sign_in.server_id);
        let mut users = known.map_or_else(Vec::new, |at| servers.remove(at).users);
        users.retain(|user| user.id != sign_in.user_id);
        users.insert(
            0,
            SavedUser {
                id: sign_in.user_id.clone(),
                name: sign_in.user_name.clone(),
            },
        );
        servers.insert(
            0,
            SavedServer {
                id: sign_in.server_id.clone(),
                address: sign_in.address.clone(),
                name: sign_in.server_name.clone(),
                users,
            },
        );
        self.save(&servers).await
    }

    /// A kept sign-in was used again: its server and its user go to the front of the list,
    /// which is where the next start goes. Nothing is written when they are there already,
    /// or are not in the list.
    pub async fn used(&self, server_id: &str, user_id: &str) -> Result<()> {
        let mut servers = self.servers().await?;
        let server = servers.iter().position(|server| server.id == server_id);
        let found = server.and_then(|server| {
            let users = &servers[server].users;
            let user = users.iter().position(|user| user.id == user_id)?;
            Some((server, user))
        });
        let Some((server, user)) = found.filter(|found| *found != (0, 0)) else {
            return Ok(());
        };
        let mut server = servers.remove(server);
        let user = server.users.remove(user);
        server.users.insert(0, user);
        servers.insert(0, server);
        self.save(&servers).await
    }

    /// The token kept for a user, if there is one.
    pub async fn token(&self, server_id: &str, user_id: &str) -> Result<Option<String>> {
        self.secrets.get(&token_key(server_id, user_id)).await
    }

    /// Forgets a user's sign-in: the token goes, and the user leaves the list. The server stays
    /// in it, so its address does not have to be typed again.
    pub async fn forget(&self, server_id: &str, user_id: &str) -> Result<()> {
        self.secrets.delete(&token_key(server_id, user_id)).await?;
        let mut servers = self.servers().await?;
        for server in servers.iter_mut().filter(|server| server.id == server_id) {
            server.users.retain(|user| user.id != user_id);
        }
        self.save(&servers).await
    }

    async fn save(&self, servers: &[SavedServer]) -> Result<()> {
        let text = serde_json::to_string(servers)
            .map_err(|error| StorageError(format!("the list of servers: {error}")))?;
        self.values.set(SERVERS, &text).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;
    use platform::storage::MemoryStore;

    fn store() -> Store {
        Store::new(Box::new(MemoryStore::new()), Box::new(MemoryStore::new()))
    }

    fn sign_in(server: &str, user: &str, token: &str) -> SignIn {
        SignIn {
            server_id: format!("id-of-{server}"),
            address: format!("http://{server}:8096"),
            server_name: server.to_owned(),
            user_id: format!("id-of-{user}"),
            user_name: user.to_owned(),
            token: token.to_owned(),
        }
    }

    fn names(servers: &[SavedServer]) -> Vec<(String, Vec<String>)> {
        servers
            .iter()
            .map(|server| {
                let users = server.users.iter().map(|user| user.name.clone());
                (server.name.clone(), users.collect())
            })
            .collect()
    }

    #[test]
    fn nothing_is_remembered_at_first() {
        let store = store();
        assert_eq!(block_on(store.servers()), Ok(Vec::new()));
        assert_eq!(block_on(store.token("id-of-attic", "id-of-ana")), Ok(None));
    }

    #[test]
    fn the_latest_sign_in_is_first_and_nobody_is_listed_twice() {
        let store = store();
        block_on(async {
            store.remember(&sign_in("attic", "ana", "t1")).await?;
            store.remember(&sign_in("cellar", "ana", "t2")).await?;
            store.remember(&sign_in("attic", "bo", "t3")).await?;
            // Again, with a new token and from a new address.
            let mut moved = sign_in("attic", "ana", "t4");
            moved.address = "https://attic.example".to_owned();
            store.remember(&moved).await
        })
        .unwrap();

        let servers = block_on(store.servers()).unwrap();
        let name = |name: &str| name.to_owned();
        assert_eq!(
            names(&servers),
            [
                (name("attic"), vec![name("ana"), name("bo")]),
                (name("cellar"), vec![name("ana")])
            ]
        );
        assert_eq!(servers[0].address, "https://attic.example");
        let token = |server, user| block_on(store.token(server, user)).unwrap();
        assert_eq!(token("id-of-attic", "id-of-ana").as_deref(), Some("t4"));
        assert_eq!(token("id-of-attic", "id-of-bo").as_deref(), Some("t3"));
        assert_eq!(token("id-of-cellar", "id-of-ana").as_deref(), Some("t2"));
    }

    #[test]
    fn a_sign_in_used_again_goes_to_the_front() {
        let store = store();
        block_on(async {
            store
                .remember(&sign_in("attic", "ana", "t1"))
                .await
                .unwrap();
            store.remember(&sign_in("attic", "bo", "t2")).await.unwrap();
            store
                .remember(&sign_in("cellar", "ana", "t3"))
                .await
                .unwrap();
            // Ana at the attic, who signed in first of all, is back.
            store.used("id-of-attic", "id-of-ana").await.unwrap();
            let wanted = [
                ("attic".to_owned(), vec!["ana".to_owned(), "bo".to_owned()]),
                ("cellar".to_owned(), vec!["ana".to_owned()]),
            ];
            assert_eq!(names(&store.servers().await.unwrap()), wanted);
            // Again, and somebody nobody knows: nothing changes, and nothing fails.
            store.used("id-of-attic", "id-of-ana").await.unwrap();
            store.used("id-of-attic", "id-of-nobody").await.unwrap();
            store.used("id-of-nowhere", "id-of-ana").await.unwrap();
            assert_eq!(names(&store.servers().await.unwrap()), wanted);
            // The tokens are where they were.
            let token = store.token("id-of-attic", "id-of-bo").await.unwrap();
            assert_eq!(token.as_deref(), Some("t2"));
        });
    }

    #[test]
    fn tokens_are_kept_as_secrets_and_nowhere_else() {
        let store = store();
        block_on(store.remember(&sign_in("attic", "ana", "the-token"))).unwrap();
        let list = block_on(store.values.get(SERVERS)).unwrap().unwrap();
        assert!(
            list.contains("attic") && !list.contains("the-token"),
            "{list}"
        );
        let kept = block_on(store.secrets.get("token:id-of-attic:id-of-ana")).unwrap();
        assert_eq!(kept.as_deref(), Some("the-token"));
    }

    #[test]
    fn forgetting_takes_the_token_and_the_user_and_leaves_the_server() {
        let store = store();
        block_on(async {
            store.remember(&sign_in("attic", "ana", "t1")).await?;
            store.remember(&sign_in("attic", "bo", "t2")).await?;
            store.forget("id-of-attic", "id-of-ana").await?;
            // Forgetting what is not there is not an error.
            store.forget("id-of-attic", "id-of-ana").await?;
            store.forget("id-of-nowhere", "id-of-ana").await
        })
        .unwrap();

        assert_eq!(block_on(store.token("id-of-attic", "id-of-ana")), Ok(None));
        let servers = block_on(store.servers()).unwrap();
        assert_eq!(
            names(&servers),
            [("attic".to_owned(), vec!["bo".to_owned()])]
        );

        block_on(store.forget("id-of-attic", "id-of-bo")).unwrap();
        let servers = block_on(store.servers()).unwrap();
        assert_eq!(names(&servers), [("attic".to_owned(), Vec::new())]);
    }

    #[test]
    fn a_list_that_cannot_be_read_is_started_anew() {
        let store = store();
        block_on(store.values.set(SERVERS, "{ not a list")).unwrap();
        assert_eq!(block_on(store.servers()), Ok(Vec::new()));
        block_on(store.remember(&sign_in("attic", "ana", "t1"))).unwrap();
        assert_eq!(block_on(store.servers()).unwrap().len(), 1);

        // A list from a later version, with more in it than this one knows, still reads.
        let later = r#"[{"id":"x","address":"http://x","name":"X","colour":"blue"}]"#;
        block_on(store.values.set(SERVERS, later)).unwrap();
        let servers = block_on(store.servers()).unwrap();
        assert_eq!(names(&servers), [("X".to_owned(), Vec::new())]);
    }
}
