use std::ffi::c_int;

use libheif_sys as lh;

const DIMG: u32 = u32::from_be_bytes(*b"dimg");
const TMAP: u32 = u32::from_be_bytes(*b"tmap");
const MAX_TRANSFORMS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::decode) enum Transform {
    RotateCcw(u16),
    MirrorLeftRight,
    MirrorTopBottom,
}

pub(in crate::decode) struct Items<'a> {
    ctx: *mut lh::heif_context,
    _data: &'a [u8],
}

impl Drop for Items<'_> {
    fn drop(&mut self) {
        unsafe { lh::heif_context_free(self.ctx) }
    }
}

pub(in crate::decode) struct ToneMap {
    pub base: lh::heif_item_id,
    pub gain_map: lh::heif_item_id,
    pub metadata: Vec<u8>,
}

impl<'a> Items<'a> {
    pub fn read(data: &'a [u8]) -> Option<Self> {
        crate::libheif::libheif();
        let ctx = unsafe { lh::heif_context_alloc() };
        if ctx.is_null() {
            return None;
        }
        let items = Self { ctx, _data: data };
        let err = unsafe {
            lh::heif_context_read_from_memory_without_copy(
                ctx,
                data.as_ptr().cast(),
                data.len(),
                std::ptr::null(),
            )
        };
        (err.code == lh::heif_error_code_heif_error_Ok).then_some(items)
    }

    fn ids(&self) -> Vec<lh::heif_item_id> {
        let count = unsafe { lh::heif_context_get_number_of_items(self.ctx) };
        let Ok(len) = usize::try_from(count) else {
            return Vec::new();
        };
        let mut ids = vec![0; len];
        let found =
            unsafe { lh::heif_context_get_list_of_item_IDs(self.ctx, ids.as_mut_ptr(), count) };
        ids.truncate(usize::try_from(found).unwrap_or(0));
        ids
    }

    pub fn primary(&self) -> Option<lh::heif_item_id> {
        let mut id = 0;
        let err = unsafe { lh::heif_context_get_primary_image_ID(self.ctx, &raw mut id) };
        (err.code == lh::heif_error_code_heif_error_Ok).then_some(id)
    }

    fn data(&self, id: lh::heif_item_id) -> Option<Vec<u8>> {
        let mut compression = lh::heif_metadata_compression_heif_metadata_compression_off;
        let mut data: *mut u8 = std::ptr::null_mut();
        let mut size = 0usize;
        let err = unsafe {
            lh::heif_item_get_item_data(
                self.ctx,
                id,
                &raw mut compression,
                &raw mut data,
                &raw mut size,
            )
        };
        if err.code != lh::heif_error_code_heif_error_Ok || data.is_null() {
            return None;
        }
        let copy = unsafe { std::slice::from_raw_parts(data, size) }.to_vec();
        unsafe { lh::heif_release_item_data(self.ctx, &raw mut data) };
        (compression == lh::heif_metadata_compression_heif_metadata_compression_off).then_some(copy)
    }

    fn references(&self, from: lh::heif_item_id, kind: u32) -> Vec<lh::heif_item_id> {
        (0..)
            .map_while(|index: c_int| {
                let mut found = 0u32;
                let mut ids: *mut lh::heif_item_id = std::ptr::null_mut();
                let n = unsafe {
                    lh::heif_context_get_item_references(
                        self.ctx,
                        from,
                        index,
                        &raw mut found,
                        &raw mut ids,
                    )
                };
                if n == 0 || ids.is_null() {
                    return None;
                }
                let list = unsafe { std::slice::from_raw_parts(ids, n) }.to_vec();
                unsafe { lh::heif_release_item_references(self.ctx, &raw mut ids) };
                Some((found, list))
            })
            .find(|(found, _)| *found == kind)
            .map(|(_, list)| list)
            .unwrap_or_default()
    }

    fn tone_map_items(&self) -> Option<[lh::heif_item_id; 3]> {
        let tmap = self
            .ids()
            .into_iter()
            .find(|&id| unsafe { lh::heif_item_get_item_type(self.ctx, id) } == TMAP)?;
        let [base, gain_map] = self.references(tmap, DIMG)[..] else {
            return None;
        };
        Some([tmap, base, gain_map])
    }

    pub fn tone_map(&self) -> Option<ToneMap> {
        let [tmap, base, gain_map] = self.tone_map_items()?;
        Some(ToneMap {
            base,
            gain_map,
            metadata: self.data(tmap)?,
        })
    }

    pub fn tone_maps_primary(&self) -> bool {
        self.tone_map_items()
            .is_some_and(|[_, base, _]| Some(base) == self.primary())
    }

    pub fn transforms(&self, id: lh::heif_item_id) -> Vec<Transform> {
        let mut props = [0 as lh::heif_property_id; MAX_TRANSFORMS];
        let n = unsafe {
            lh::heif_item_get_transformation_properties(
                self.ctx,
                id,
                props.as_mut_ptr(),
                MAX_TRANSFORMS as c_int,
            )
        };
        let n = usize::try_from(n).unwrap_or(0).min(MAX_TRANSFORMS);
        props[..n]
            .iter()
            .filter_map(|&prop| self.transform(id, prop))
            .collect()
    }

    fn transform(&self, id: lh::heif_item_id, prop: lh::heif_property_id) -> Option<Transform> {
        let kind = unsafe { lh::heif_item_get_property_type(self.ctx, id, prop) };
        match kind {
            lh::heif_item_property_type_heif_item_property_type_transform_rotation => {
                let ccw = unsafe {
                    lh::heif_item_get_property_transform_rotation_ccw(self.ctx, id, prop)
                };
                u16::try_from(ccw)
                    .ok()
                    .filter(|turn| turn % 360 != 0)
                    .map(Transform::RotateCcw)
            }
            lh::heif_item_property_type_heif_item_property_type_transform_mirror => {
                match unsafe { lh::heif_item_get_property_transform_mirror(self.ctx, id, prop) } {
                    lh::heif_transform_mirror_direction_heif_transform_mirror_direction_vertical => {
                        Some(Transform::MirrorLeftRight)
                    }
                    lh::heif_transform_mirror_direction_heif_transform_mirror_direction_horizontal => {
                        Some(Transform::MirrorTopBottom)
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }
}
