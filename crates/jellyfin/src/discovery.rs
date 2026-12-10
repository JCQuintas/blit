//! Finding servers on the local network. A server answers a question sent to everybody on
//! UDP port 7359 with its address, its id and its name. None of this is in the OpenAPI
//! specification: the answer is as the test server (12.4.0) gave it. Sending and listening
//! are for whoever has sockets; here is what is said.

/// The port servers listen on for the question.
pub const DISCOVERY_PORT: u16 = 7359;
/// What is asked. A server answers whoever sends it.
pub const DISCOVERY_QUESTION: &[u8] = b"who is JellyfinServer?";

/// The longest name kept, in characters: it is shown on one line.
const NAME: usize = 32;
/// The longest address taken for one, in bytes.
const ADDRESS: usize = 200;

/// A server that answered the question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NearbyServer {
    /// The server's own id: one server gives the same however it is reached.
    pub id: String,
    /// Where it says it is to be reached: `http://` or `https://` and what follows.
    pub address: String,
    pub name: String,
}

impl NearbyServer {
    /// Reads an answer. Anybody on the network can send one, so less is believed than is
    /// said: the address has to be one a server can have, nothing may carry what is not
    /// text, and the name is cut to what a line shows. `None` for everything else.
    pub fn read(answer: &[u8]) -> Option<Self> {
        let answer: serde_json::Value = serde_json::from_slice(answer).ok()?;
        let said = |part: &str| answer.get(part).and_then(|said| said.as_str());
        let (address, id) = (said("Address")?.trim(), said("Id")?);
        let web = address.starts_with("http://") || address.starts_with("https://");
        let text = |said: &str| !said.is_empty() && !said.chars().any(char::is_control);
        if !web || address.len() > ADDRESS || !text(address) || !text(id) {
            return None;
        }
        let name: String = said("Name")?
            .chars()
            .filter(|sign| !sign.is_control())
            .take(NAME)
            .collect();
        let name = name.trim();
        (!name.is_empty()).then(|| Self {
            id: id.to_owned(),
            address: address.to_owned(),
            name: name.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(address: &str, name: &str) -> Option<NearbyServer> {
        let answer = serde_json::json!({ "Address": address, "Id": "an-id", "Name": name });
        NearbyServer::read(answer.to_string().as_bytes())
    }

    #[test]
    fn the_test_servers_own_answer_is_read() {
        // As it came on 2026-12-10, with the address changed to one of no network.
        let answer = br#"{"Address":"http://192.0.2.7:8096","Id":"bd9c0d97a0454183a10837b4de223618","Name":"d7a1bc824820","EndpointAddress":null}"#;
        assert_eq!(
            NearbyServer::read(answer),
            Some(NearbyServer {
                id: "bd9c0d97a0454183a10837b4de223618".into(),
                address: "http://192.0.2.7:8096".into(),
                name: "d7a1bc824820".into(),
            })
        );
    }

    #[test]
    fn what_is_not_a_servers_answer_is_not_believed() {
        assert_eq!(NearbyServer::read(b"who is JellyfinServer?"), None);
        assert_eq!(
            NearbyServer::read(br#"{"Address":7,"Id":"x","Name":"y"}"#),
            None
        );
        assert_eq!(NearbyServer::read(br#"{"Address":"http://a.b"}"#), None);
        // Only what a server is reached by.
        assert_eq!(read("file:///etc/passwd", "Home"), None);
        assert_eq!(read("javascript:alert(1)", "Home"), None);
        assert_eq!(read("http://a.b\nhttp://c.d", "Home"), None);
        assert_eq!(read(&format!("http://{}", "a".repeat(200)), "Home"), None);
        assert_eq!(read("http://a.b", " \n "), None);
        assert!(read("https://a.b/jellyfin", "Home").is_some());
    }

    #[test]
    fn a_name_is_cut_to_a_line_of_text() {
        let found = read(
            " http://a.b ",
            &format!("Li\u{7}ving\n room {}", "x".repeat(60)),
        );
        let found = found.unwrap();
        assert_eq!(found.address, "http://a.b");
        assert!(found.name.starts_with("Living room xxx"), "{}", found.name);
        assert_eq!(found.name.chars().count(), 32);
    }
}
