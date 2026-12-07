use ml::{BakeParams, Instances, ModelKind, bake};

use super::{MaskResult, SegmentService, SegmentServiceError, mask_result, unit_bytes};
use crate::services::person_mask::{
    INSTANCE_GATE, PersonMaskError, PersonTarget, at_face, everyone, person_ids,
};

impl SegmentService {
    pub async fn ready_for_people(&self) -> Result<String, SegmentServiceError> {
        let catalog_id = self.ready(ModelKind::Semantic).await?;
        person_ids(&catalog_id).ok_or(SegmentServiceError::PeopleUnsupported)?;
        Ok(catalog_id)
    }

    pub async fn generate_people(
        &self,
        catalog_id: String,
        rgb8: Vec<u8>,
        width: u32,
        height: u32,
        params: BakeParams,
        target: PersonTarget,
    ) -> Result<MaskResult, SegmentServiceError> {
        let ids = person_ids(&catalog_id).ok_or(SegmentServiceError::PeopleUnsupported)?;
        let run = self
            .run_segmenter(
                ModelKind::Semantic,
                catalog_id,
                rgb8,
                (width, height),
                move |segmenter, rgb8| {
                    segmenter.run_instances(rgb8, width, height, ids, INSTANCE_GATE)
                },
                move |instances: Instances, guide| {
                    let values = instances.to_source(&pick(&instances, target)?).values;
                    let bytes = bake(&values, guide, width as usize, height as usize, params);
                    Ok((bytes, unit_bytes(&values)))
                },
            )
            .await?;
        Ok(mask_result(run, width, height))
    }
}

fn pick(instances: &Instances, target: PersonTarget) -> Result<Vec<f32>, PersonMaskError> {
    match target {
        PersonTarget::Everyone => everyone(&instances.planes),
        PersonTarget::Face(area) => {
            at_face(&instances.planes, instances.side, instances.plane_box(area))
        }
    }
}
