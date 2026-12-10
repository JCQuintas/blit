//! Small pictures of moments of a video, which a server makes for the libraries told to
//! (Jellyfin's name for it is trickplay). They come on sheets of several.

use crate::{Jellyfin, Result, items::parse_id};
use domain::{ItemId, Thumbnails};
use jellyfin_api::types;
use std::{collections::HashMap, time::Duration};

/// Wide enough for a picture shown 160 points wide on a screen of two pixels to the point.
const WANTED_WIDTH: u32 = 320;

fn thumbnails(info: &types::TrickplayInfoDto) -> Option<Thumbnails> {
    let number = |value: Option<i32>| {
        let value = value.and_then(|value| u32::try_from(value).ok());
        value.filter(|value| *value > 0)
    };
    Some(Thumbnails {
        every: Duration::from_millis(number(info.interval)?.into()),
        count: number(info.thumbnail_count)?,
        width: number(info.width)?,
        height: number(info.height)?,
        columns: number(info.tile_width)?,
        rows: number(info.tile_height)?,
    })
}

/// Of the sizes a server has, the narrowest that is wide enough, or else the widest.
fn pick(mut sizes: Vec<Thumbnails>) -> Option<Thumbnails> {
    sizes.sort_by_key(|size| size.width);
    let enough = sizes.iter().find(|size| size.width >= WANTED_WIDTH);
    enough.or(sizes.last()).copied()
}

impl Jellyfin {
    /// The small pictures the server has of `item`, in one size, by the media source they
    /// are of. Empty where it made none: a library has to ask for them
    /// (`EnableTrickplayImageExtraction` in its options).
    pub async fn thumbnails(&self, item: &ItemId) -> Result<HashMap<String, Thumbnails>> {
        // One item asked for by itself has them without being asked; a listing does not.
        let dto = self
            .api
            .get_item()
            .item_id(parse_id(item)?)
            .user_id(self.user_id()?)
            .send()
            .await?
            .into_inner();
        let by_source = dto.trickplay.unwrap_or_default().into_iter();
        Ok(by_source
            .filter_map(|(source, sizes)| {
                let sizes = sizes?.values().filter_map(thumbnails).collect();
                Some((source, pick(sizes)?))
            })
            .collect())
    }

    /// One sheet of them, counted from 0, as the JPEG the server keeps: always a whole sheet,
    /// with the places past the last picture left black. `width` is that of the size
    /// [`Jellyfin::thumbnails`] gave for `media_source`. Unlike an item's other pictures
    /// these need the sign-in (`GetTrickplayTileImage` in the spec; tried on 12.4.0).
    pub async fn thumbnail_sheet(
        &self,
        item: &ItemId,
        media_source: &str,
        width: u32,
        sheet: u32,
    ) -> Result<Vec<u8>> {
        let (width, file) = (width.to_string(), format!("{sheet}.jpg"));
        let mut url = self.address(&["Videos", &item.0, "Trickplay", &width, &file])?;
        url.query_pairs_mut()
            .append_pair("mediaSourceId", media_source);
        self.fetch(url).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_asked_for_is_the_narrowest_that_is_wide_enough() {
        let info = |width: i32| types::TrickplayInfoDto {
            bandwidth: Some(500),
            height: Some(width * 9 / 16),
            interval: Some(10_000),
            thumbnail_count: Some(36),
            tile_height: Some(10),
            tile_width: Some(10),
            width: Some(width),
        };
        let picked = |widths: &[i32]| {
            let sizes = widths.iter().filter_map(|width| thumbnails(&info(*width)));
            pick(sizes.collect()).map(|size| size.width)
        };
        assert_eq!(picked(&[640, 160, 320]), Some(320));
        assert_eq!(picked(&[160, 480, 1280]), Some(480));
        assert_eq!(picked(&[240, 160]), Some(240));
        assert_eq!(picked(&[]), None);
        // What cannot be a size is not one.
        assert_eq!(picked(&[0, -320]), None);
        assert_eq!(
            thumbnails(&info(320)),
            Some(Thumbnails {
                every: Duration::from_secs(10),
                count: 36,
                width: 320,
                height: 180,
                columns: 10,
                rows: 10,
            })
        );
    }
}
