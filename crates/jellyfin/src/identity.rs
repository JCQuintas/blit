//! How the client introduces itself to a server.

/// Shown in the server's device list and used to tell sessions apart. `device_id` must be stable
/// for an installation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientIdentity {
    pub client: String,
    pub device: String,
    pub device_id: String,
    pub version: String,
}

impl ClientIdentity {
    /// The value of the `Authorization` header.
    ///
    /// The OpenAPI spec only calls it an "API key header parameter". The format comes from the
    /// server's parser, `Jellyfin.Server.Implementations/Security/AuthorizationContext.cs` at
    /// v12.4: scheme `MediaBrowser`, then comma-separated `Key="value"` pairs with the keys
    /// `Client`, `Device`, `DeviceId`, `Version` and `Token`. The server URL-decodes each value,
    /// so they are URL-encoded here; that also keeps quotes and commas from breaking the pairs.
    pub(crate) fn authorization(&self, token: Option<&str>) -> String {
        let mut value = format!(
            "MediaBrowser Client=\"{}\", Device=\"{}\", DeviceId=\"{}\", Version=\"{}\"",
            encode(&self.client),
            encode(&self.device),
            encode(&self.device_id),
            encode(&self.version),
        );
        if let Some(token) = token {
            value.push_str(&format!(", Token=\"{}\"", encode(token)));
        }
        value
    }
}

fn encode(value: &str) -> String {
    url::form_urlencoded::byte_serialize(value.as_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity(device: &str) -> ClientIdentity {
        ClientIdentity {
            client: "Blitfin".into(),
            device: device.into(),
            device_id: "abc-123".into(),
            version: "0.1.0".into(),
        }
    }

    #[test]
    fn plain_values_without_and_with_a_token() {
        assert_eq!(
            identity("laptop").authorization(None),
            r#"MediaBrowser Client="Blitfin", Device="laptop", DeviceId="abc-123", Version="0.1.0""#
        );
        assert_eq!(
            identity("laptop").authorization(Some("t0k3n")),
            r#"MediaBrowser Client="Blitfin", Device="laptop", DeviceId="abc-123", Version="0.1.0", Token="t0k3n""#
        );
    }

    #[test]
    fn values_that_would_break_the_header_are_encoded() {
        let header = identity(r#"José's "Mac", 2+2"#).authorization(None);
        assert!(
            header.contains(r#"Device="Jos%C3%A9%27s+%22Mac%22%2C+2%2B2""#),
            "{header}"
        );
        assert!(header.is_ascii());
        // Still exactly four quoted pairs.
        assert_eq!(header.matches('"').count(), 8);
        assert_eq!(header.matches(", ").count(), 3);
    }
}
