use raw_pipeline::edits::LensEdits;

use crate::immich::dto::AssetDetail;
use crate::lens_profile;
use crate::services::render::{RenderIdentity, RenderService};

pub async fn refit_lens(
    render: &RenderService,
    identity: RenderIdentity,
    asset: &AssetDetail,
    lens: LensEdits,
) -> LensEdits {
    let frame = render.cached_frame(identity, asset.id.source()).await;
    let raw = frame.as_deref().and_then(lens_profile::raw_shot);
    let capture = lens_profile::capture(asset.exif_info.as_ref(), raw.as_ref());
    lens_profile::reproject_lens(lens, Some(&capture))
}
