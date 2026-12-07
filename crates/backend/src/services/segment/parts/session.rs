use std::sync::Arc;
use std::time::Instant;

use ml::catalog::{FACE_PHRASE, PARTS, PERSON_PHRASE, Part, PartRegion};
use ml::runtime::SessionConfig;
use ml::{
    CropBox, Instances, ModelError, PhraseTable, RuntimeMode, SAM3_INSTANCE_GATE, Sam3Decoder,
    Sam3Encoder, Sam3Maps, UnitBox, union,
};

use crate::services::blob_store::content_hash;
use crate::services::embedding_cache::EmbeddingKey;
use crate::services::model_store::ModelPaths;
use crate::services::part_mask::{
    Composite, FACE_CROP_SCALE, FACE_REGION_SCALE, MAX_FACES, PERSON_DILATE, PartMaskError,
    PartScope, clip_to_box, dilate, inside_box, inside_region, largest_faces, mask_box, weighted,
    widen,
};
use crate::services::person_mask::at_face;
use crate::services::segment::{SegmentServiceError, inference};

use super::cache::RecentCache;

const MAX_ENCODINGS: usize = MAX_FACES + 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Region {
    Frame,
    Crop(CropBox),
}

pub(crate) struct Scene<'a> {
    key: String,
    rgb8: &'a [u8],
    width: u32,
    height: u32,
}

impl<'a> Scene<'a> {
    pub(crate) fn new(key: &EmbeddingKey, rgb8: &'a [u8]) -> Self {
        Self {
            key: format!(
                "{}/{}/{}/{}x{}/{}",
                key.server_epoch,
                key.owner,
                key.asset_id,
                key.width,
                key.height,
                content_hash(rgb8)
            ),
            rgb8,
            width: key.width,
            height: key.height,
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct PartsStats {
    pub encoded: usize,
    pub reused: usize,
    pub decoded: usize,
    pub faces: usize,
}

pub(crate) struct PartsSession {
    catalog_id: String,
    install: String,
    encoder: Sam3Encoder,
    decoder: Sam3Decoder,
    phrases: PhraseTable,
    scene: Option<String>,
    encodings: RecentCache<Region, Arc<Sam3Maps>>,
    stats: PartsStats,
    pub used_at: Instant,
}

impl PartsSession {
    pub(crate) fn open(
        catalog_id: &str,
        install: &str,
        name: &'static str,
        paths: &ModelPaths,
    ) -> Result<Self, SegmentServiceError> {
        let [decoder_path, phrases_path] = paths.extra.as_slice() else {
            return Err(SegmentServiceError::ModelMissing("parts"));
        };
        let phrases = PhraseTable::read(phrases_path).map_err(|e| open_failed(catalog_id, e))?;
        let wanted = PARTS
            .iter()
            .map(|p| p.phrase)
            .chain([PERSON_PHRASE, FACE_PHRASE]);
        if let Some(missing) = wanted.into_iter().find(|p| phrases.get(p).is_none()) {
            return Err(SegmentServiceError::Inference(format!(
                "the phrase table has no {missing}"
            )));
        }
        let config = SessionConfig::default();
        let encoder = Sam3Encoder::open(&paths.model, RuntimeMode::Gpu, &config)
            .map_err(|e| session_error(catalog_id, name, e))?;
        let decoder = Sam3Decoder::open(decoder_path, RuntimeMode::Gpu, &config)
            .map_err(|e| session_error(catalog_id, name, e))?;
        Ok(Self {
            catalog_id: catalog_id.to_owned(),
            install: install.to_owned(),
            encoder,
            decoder,
            phrases,
            scene: None,
            encodings: RecentCache::new(MAX_ENCODINGS),
            stats: PartsStats::default(),
            used_at: Instant::now(),
        })
    }

    pub(crate) fn catalog_id(&self) -> &str {
        &self.catalog_id
    }

    pub(crate) fn install(&self) -> &str {
        &self.install
    }

    pub(crate) fn mask(
        &mut self,
        scene: &Scene,
        part: &Part,
        scope: &PartScope,
    ) -> Result<(Vec<f32>, PartsStats), SegmentServiceError> {
        self.used_at = Instant::now();
        self.stats = PartsStats::default();
        if self.scene.as_deref() != Some(scene.key.as_str()) {
            self.encodings.clear();
            self.scene = Some(scene.key.clone());
        }
        let values = match (part.region, scope) {
            (PartRegion::Body, _) => self.body_part(scene, part, scope)?,
            (PartRegion::Face, PartScope::Person { face }) => {
                self.person_face_part(scene, part, *face)?
            }
            (PartRegion::Face, PartScope::Everyone { faces }) => {
                self.everyone_face_part(scene, part, faces)?
            }
        };
        self.used_at = Instant::now();
        Ok((values, self.stats))
    }

    fn body_part(
        &mut self,
        scene: &Scene,
        part: &Part,
        scope: &PartScope,
    ) -> Result<Vec<f32>, SegmentServiceError> {
        let frame = self.encoding(Region::Frame, scene)?;
        let found = self.decode(&frame, part.phrase)?;
        let kept: Vec<Vec<f32>> = match scope {
            PartScope::Everyone { .. } => found.planes.clone(),
            PartScope::Person { face } => {
                let people = self.decode(&frame, PERSON_PHRASE)?;
                let person = at_face(&people.planes, people.side, people.plane_box(*face))?;
                let near_person = dilate(&person, people.side, PERSON_DILATE);
                inside_region(&found.planes, &person)
                    .into_iter()
                    .map(|plane| weighted(plane, &near_person))
                    .collect()
            }
        };
        let plane = union(&kept).ok_or_else(|| PartMaskError::nothing(part))?;
        Ok(found.to_source(&plane).values)
    }

    fn person_face_part(
        &mut self,
        scene: &Scene,
        part: &Part,
        face: UnitBox,
    ) -> Result<Vec<f32>, SegmentServiceError> {
        self.stats.faces = 1;
        let mut composite = Composite::new(scene.width, scene.height, None);
        self.refine_face(scene, part, face, &mut composite)?;
        Ok(composite
            .finish()
            .ok_or_else(|| PartMaskError::nothing(part))?)
    }

    fn everyone_face_part(
        &mut self,
        scene: &Scene,
        part: &Part,
        known: &[UnitBox],
    ) -> Result<Vec<f32>, SegmentServiceError> {
        let frame = self.encoding(Region::Frame, scene)?;
        let found = self.decode(&frame, part.phrase)?;
        let coarse = union(&found.planes).map(|plane| found.to_source(&plane).values);
        let faces = if known.is_empty() {
            self.detected_faces(&frame)?
        } else {
            largest_faces(known.to_vec(), MAX_FACES)
        };
        self.stats.faces = faces.len();
        let mut composite = Composite::new(scene.width, scene.height, coarse);
        for face in faces {
            self.refine_face(scene, part, face, &mut composite)?;
        }
        Ok(composite
            .finish()
            .ok_or_else(|| PartMaskError::nothing(part))?)
    }

    fn refine_face(
        &mut self,
        scene: &Scene,
        part: &Part,
        face: UnitBox,
        composite: &mut Composite,
    ) -> Result<(), SegmentServiceError> {
        let Some(crop) = CropBox::around(face, FACE_CROP_SCALE, scene.width, scene.height) else {
            return Ok(());
        };
        let maps = self.encoding(Region::Crop(crop), scene)?;
        let found = self.decode(&maps, part.phrase)?;
        let near_face = widen(face, FACE_REGION_SCALE);
        let area = found.plane_box(crop.local(near_face, scene.width, scene.height));
        let kept: Vec<Vec<f32>> = inside_box(&found.planes, found.side, area)
            .into_iter()
            .map(|plane| clip_to_box(plane, found.side, area))
            .collect();
        if let Some(local) = union(&kept) {
            composite.refine(crop, &found.to_source(&local).values, near_face);
        }
        Ok(())
    }

    fn detected_faces(&mut self, frame: &Sam3Maps) -> Result<Vec<UnitBox>, SegmentServiceError> {
        let found = self.decode(frame, FACE_PHRASE)?;
        let boxes = found
            .planes
            .iter()
            .filter_map(|plane| mask_box(plane, found.side))
            .collect();
        Ok(largest_faces(boxes, MAX_FACES))
    }

    fn encoding(
        &mut self,
        region: Region,
        scene: &Scene,
    ) -> Result<Arc<Sam3Maps>, SegmentServiceError> {
        if let Some(maps) = self.encodings.get(&region) {
            self.stats.reused += 1;
            return Ok(maps);
        }
        let encoded = match region {
            Region::Frame => self.encoder.encode(scene.rgb8, scene.width, scene.height),
            Region::Crop(crop) => {
                self.encoder
                    .encode(&crop.rgb8(scene.rgb8, scene.width), crop.side, crop.side)
            }
        };
        let maps = Arc::new(encoded.map_err(inference)?);
        self.stats.encoded += 1;
        self.encodings.insert(region, maps.clone());
        Ok(maps)
    }

    fn decode(&mut self, maps: &Sam3Maps, text: &str) -> Result<Instances, SegmentServiceError> {
        let phrase = self.phrases.get(text).ok_or_else(|| {
            SegmentServiceError::Inference(format!("the phrase table has no {text}"))
        })?;
        self.stats.decoded += 1;
        self.decoder
            .decode(maps, phrase, SAM3_INSTANCE_GATE)
            .map_err(inference)
    }
}

fn session_error(catalog_id: &str, name: &'static str, err: ModelError) -> SegmentServiceError {
    if let ModelError::GpuUnavailable(cause) = &err {
        tracing::warn!(model = catalog_id, %cause, "parts model could not start on the GPU");
        return SegmentServiceError::NeedsGpu(name);
    }
    open_failed(catalog_id, err)
}

fn open_failed(catalog_id: &str, err: ModelError) -> SegmentServiceError {
    tracing::error!(model = catalog_id, error = %err, "parts model could not be opened");
    inference(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phrase_table(texts: &[&str]) -> Vec<u8> {
        let mut out = (texts.len() as u32).to_le_bytes().to_vec();
        for text in texts {
            out.extend((text.len() as u16).to_le_bytes());
            out.extend(text.as_bytes());
            out.extend([1u8; ml::sam3::PROMPT_TOKENS]);
            out.extend(vec![
                0u8;
                ml::sam3::PROMPT_TOKENS * ml::sam3::FEATURE_DIM * 4
            ]);
        }
        out
    }

    fn paths(dir: &std::path::Path, phrases: &[u8]) -> ModelPaths {
        let model = dir.join("encoder.onnx");
        let decoder = dir.join("decoder.onnx");
        let table = dir.join("phrases.bin");
        std::fs::write(&model, b"not an onnx graph").unwrap();
        std::fs::write(&decoder, b"not an onnx graph").unwrap();
        std::fs::write(&table, phrases).unwrap();
        ModelPaths {
            model,
            extra: vec![decoder, table],
        }
    }

    fn open_error(paths: &ModelPaths) -> SegmentServiceError {
        match PartsSession::open("sam3_parts", "install-1", "SAM 3", paths) {
            Ok(_) => panic!("a fake model opened"),
            Err(err) => err,
        }
    }

    #[test]
    fn only_a_missing_gpu_reads_as_needs_gpu() {
        let gpu = session_error(
            "sam3_parts",
            "SAM 3",
            ModelError::GpuUnavailable("none".into()),
        );
        assert!(
            matches!(gpu, SegmentServiceError::NeedsGpu("SAM 3")),
            "{gpu}"
        );
        for other in [
            ModelError::Ort("protobuf".into()),
            ModelError::Model("shape".into()),
            ModelError::Input("size".into()),
        ] {
            let err = session_error("sam3_parts", "SAM 3", other);
            assert!(matches!(err, SegmentServiceError::Inference(_)), "{err}");
        }
    }

    #[test]
    fn a_phrase_table_without_a_menu_phrase_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let err = open_error(&paths(dir.path(), &phrase_table(&["face", "person"])));
        assert_eq!(
            err.to_string(),
            "inference: the phrase table has no facial skin"
        );
        let err = open_error(&paths(dir.path(), b"garbage"));
        assert!(matches!(err, SegmentServiceError::Inference(_)), "{err}");
    }

    fn real_fixture(name: &str) -> Option<std::path::PathBuf> {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../ml/tests/fixtures")
            .join(name);
        path.exists().then_some(path)
    }

    fn read_ppm(path: &std::path::Path) -> (Vec<u8>, u32, u32) {
        let bytes = std::fs::read(path).unwrap();
        let text = String::from_utf8_lossy(&bytes[..32]).into_owned();
        let fields: Vec<&str> = text.split_ascii_whitespace().take(4).collect();
        let header = fields.iter().map(|f| f.len() + 1).sum::<usize>();
        let width: u32 = fields[1].parse().unwrap();
        let height: u32 = fields[2].parse().unwrap();
        (bytes[header..].to_vec(), width, height)
    }

    fn real_session() -> Option<PartsSession> {
        let names = [
            "sam3_image_encoder_fp16.onnx",
            "sam3_decoder.onnx",
            "sam3_presets.bin",
        ];
        let found: Vec<std::path::PathBuf> = names.iter().filter_map(|n| real_fixture(n)).collect();
        let [model, decoder, phrases] = found.as_slice() else {
            eprintln!("skipping: SAM 3 fixtures missing");
            return None;
        };
        let paths = ModelPaths {
            model: model.clone(),
            extra: vec![decoder.clone(), phrases.clone()],
        };
        match PartsSession::open("sam3_parts", "install-1", "SAM 3", &paths) {
            Ok(session) => Some(session),
            Err(err) => {
                eprintln!("skipping: {err}");
                None
            }
        }
    }

    fn centre_x(mask: &[f32], width: usize) -> f32 {
        let hot: Vec<usize> = (0..mask.len())
            .filter(|i| mask[*i] > 0.5)
            .map(|i| i % width)
            .collect();
        hot.iter().sum::<usize>() as f32 / hot.len().max(1) as f32 / width as f32
    }

    #[test]
    fn real_parts_follow_the_scope_and_reuse_the_encodings() {
        let Some(couple) = real_fixture("sam3_couple.ppm") else {
            eprintln!("skipping: sam3_couple.ppm missing");
            return;
        };
        let Some(mut session) = real_session() else {
            return;
        };
        let (rgb, width, height) = read_ppm(&couple);
        let key = EmbeddingKey {
            server_epoch: 1,
            owner: uuid::Uuid::nil(),
            asset_id: "11111111-1111-1111-1111-111111111111".parse().unwrap(),
            width,
            height,
        };
        let scene = Scene::new(&key, &rgb);
        let part = |id: &str| ml::catalog::part(id).unwrap();
        let everyone = PartScope::Everyone { faces: Vec::new() };

        let (eyes, stats) = session.mask(&scene, part("eyes"), &everyone).unwrap();
        assert_eq!(stats.faces, 2, "{stats:?}");
        assert_eq!(stats.encoded, 3, "{stats:?}");
        assert!(eyes.iter().any(|v| *v > 0.5));

        let (_, again) = session.mask(&scene, part("lips"), &everyone).unwrap();
        assert_eq!(again.encoded, 0, "{again:?}");

        let frame = session.encoding(Region::Frame, &scene).unwrap();
        let faces = session.decode(&frame, FACE_PHRASE).unwrap();
        let mut boxes: Vec<UnitBox> = faces
            .planes
            .iter()
            .filter_map(|p| mask_box(p, faces.side))
            .collect();
        boxes.sort_by(|a, b| a.x0.total_cmp(&b.x0));
        let [left, right] = boxes.as_slice() else {
            panic!("expected two faces, got {boxes:?}");
        };

        let middle = |b: &UnitBox| (b.x0 + b.x1) / 2.0;
        for (face, other) in [(left, right), (right, left)] {
            let scope = PartScope::Person { face: *face };
            let (hair, _) = session.mask(&scene, part("hair"), &scope).unwrap();
            let x = centre_x(&hair, width as usize);
            let own = (x - middle(face)).abs();
            let theirs = (x - middle(other)).abs();
            assert!(own < theirs, "hair centre {x} for {face:?}");
            let (eyes, _) = session.mask(&scene, part("eyes"), &scope).unwrap();
            let x = centre_x(&eyes, width as usize);
            assert!(
                (face.x0..face.x1).contains(&x),
                "eyes centre {x} for {face:?}"
            );
            let (skin, _) = session.mask(&scene, part("skin"), &scope).unwrap();
            let own_skin = hot_share(&skin, width as usize, face);
            let their_skin = hot_share(&skin, width as usize, other);
            assert!(
                own_skin > 0.1,
                "own face skin share {own_skin} for {face:?}"
            );
            assert!(
                their_skin < 0.02,
                "neighbour skin share {their_skin} for {face:?}"
            );
        }
    }

    fn hot_share(mask: &[f32], width: usize, area: &UnitBox) -> f32 {
        let height = mask.len() / width;
        let hot: Vec<usize> = (0..mask.len()).filter(|i| mask[*i] > 0.5).collect();
        let inside = hot
            .iter()
            .filter(|i| {
                let x = (**i % width) as f32 / width as f32;
                let y = (**i / width) as f32 / height as f32;
                (area.x0..area.x1).contains(&x) && (area.y0..area.y1).contains(&y)
            })
            .count();
        inside as f32 / hot.len().max(1) as f32
    }

    #[test]
    fn a_missing_extra_file_is_a_missing_model() {
        let dir = tempfile::tempdir().unwrap();
        let mut short = paths(dir.path(), b"");
        short.extra.pop();
        assert!(matches!(
            open_error(&short),
            SegmentServiceError::ModelMissing("parts")
        ));
    }
}
