//! Pictures of items.

use crate::{Error, Jellyfin, Result};
use domain::{ImageKind, ItemId};
use url::Url;

impl Jellyfin {
    /// The server's address with `segments` added to its path.
    pub(crate) fn address(&self, segments: &[&str]) -> Result<Url> {
        let mut url = Url::parse(self.base_url())
            .map_err(|error| Error::invalid(format!("server address: {error}")))?;
        url.path_segments_mut()
            .map_err(|()| Error::invalid("the server address cannot have a path"))?
            .pop_if_empty()
            .extend(segments);
        Ok(url)
    }

    /// The address of one of an item's pictures, scaled by the server to at most `max_width`
    /// pixels wide; it never scales up.
    ///
    /// The address needs no sign-in and carries no token (`GetItemImage` in the spec has no
    /// security; tried on 12.4.0). With the tag in it the server lets the answer be cached for
    /// good: a changed picture has another tag.
    pub fn image_url(
        &self,
        item: &ItemId,
        kind: ImageKind,
        tag: &str,
        max_width: u32,
    ) -> Result<Url> {
        let kind = match kind {
            ImageKind::Primary => "Primary",
            ImageKind::Backdrop => "Backdrop",
        };
        let mut url = self.address(&["Items", &item.0, "Images", kind])?;
        url.query_pairs_mut()
            .append_pair("tag", tag)
            .append_pair("maxWidth", &max_width.to_string())
            .append_pair("quality", "90");
        Ok(url)
    }

    /// Fetches what [`Jellyfin::image_url`] names: the encoded picture, as the server sends it.
    pub async fn image(
        &self,
        item: &ItemId,
        kind: ImageKind,
        tag: &str,
        max_width: u32,
    ) -> Result<Vec<u8>> {
        let url = self.image_url(item, kind, tag, max_width)?;
        self.fetch(url).await
    }

    /// Fetches the file the server has at `url`, whole.
    pub(crate) async fn fetch(&self, url: Url) -> Result<Vec<u8>> {
        let answer = self
            .http()
            .get(url)
            .send()
            .await
            .map_err(|error| Error::Network(error.without_url().to_string()))?;
        match answer.status().as_u16() {
            200 => {}
            401 => return Err(Error::Unauthorized),
            403 => return Err(Error::Forbidden),
            404 => return Err(Error::NotFound),
            other => return Err(Error::Status(other)),
        }
        let bytes = answer
            .bytes()
            .await
            .map_err(|error| Error::Decode(error.without_url().to_string()))?;
        Ok(bytes.into())
    }
}
