use axum::Json;
use axum::extract::Path;
use serde::Serialize;
use uuid::Uuid;

use crate::asset_key::AssetKey;
use crate::error::AppError;
use crate::immich::dto::AssetFace;
use crate::immich::{ImmichClient, ImmichError};
use crate::routes::auth::AuthCtx;

#[derive(Debug, Clone, Serialize)]
pub struct FaceBox {
    pub source_w: u32,
    pub source_h: u32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Debug, Clone, Serialize)]
pub struct LabelledFace {
    #[serde(flatten)]
    pub area: FaceBox,
    pub face_id: String,
    pub person_id: Option<Uuid>,
    pub label: String,
    pub named: bool,
    pub hidden: bool,
}

pub async fn list(
    ctx: AuthCtx,
    Path(id): Path<AssetKey>,
) -> Result<Json<Vec<LabelledFace>>, AppError> {
    Ok(Json(labelled_faces(&ctx.immich, id.source()).await?))
}

pub(crate) async fn labelled_faces(
    immich: &ImmichClient,
    asset: Uuid,
) -> Result<Vec<LabelledFace>, AppError> {
    match immich.asset_faces(asset).await {
        Ok(faces) => Ok(labelled(&faces)),
        Err(ImmichError::NotFound) => Ok(Vec::new()),
        Err(err) => Err(err.into()),
    }
}

fn labelled(faces: &[AssetFace]) -> Vec<LabelledFace> {
    let mut unnamed = 0usize;
    let mut out = Vec::with_capacity(faces.len());
    for face in faces {
        if face.id.is_empty() {
            continue;
        }
        let Some(area) = normalize(face) else {
            continue;
        };
        let hidden = face.person.as_ref().is_some_and(|p| p.is_hidden);
        let name = face
            .person
            .as_ref()
            .map(|p| p.name.trim())
            .filter(|name| !hidden && !name.is_empty());
        let named = name.is_some();
        let label = match name {
            Some(name) => name.to_owned(),
            None if hidden => String::new(),
            None => {
                unnamed += 1;
                format!("Person {unnamed}")
            }
        };
        out.push(LabelledFace {
            area,
            face_id: face.id.clone(),
            person_id: face.person.as_ref().map(|p| p.id),
            label,
            named,
            hidden,
        });
    }
    out
}

pub(crate) fn normalize(face: &AssetFace) -> Option<FaceBox> {
    if face.image_width == 0 || face.image_height == 0 {
        return None;
    }
    let sw = f64::from(face.image_width);
    let sh = f64::from(face.image_height);
    let x0 = (face.bounding_box_x1.min(face.bounding_box_x2) as f64 / sw).clamp(0.0, 1.0);
    let x1 = (face.bounding_box_x1.max(face.bounding_box_x2) as f64 / sw).clamp(0.0, 1.0);
    let y0 = (face.bounding_box_y1.min(face.bounding_box_y2) as f64 / sh).clamp(0.0, 1.0);
    let y1 = (face.bounding_box_y1.max(face.bounding_box_y2) as f64 / sh).clamp(0.0, 1.0);
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some(FaceBox {
        source_w: face.image_width,
        source_h: face.image_height,
        x: x0 as f32,
        y: y0 as f32,
        w: (x1 - x0) as f32,
        h: (y1 - y0) as f32,
    })
}

#[cfg(test)]
mod tests {
    use super::labelled;
    use crate::immich::dto::AssetFace;

    fn face(id: &str, person: serde_json::Value) -> AssetFace {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "imageWidth": 100,
            "imageHeight": 100,
            "boundingBoxX1": 10,
            "boundingBoxY1": 10,
            "boundingBoxX2": 20,
            "boundingBoxY2": 20,
            "person": person,
        }))
        .unwrap()
    }

    fn person(id: u8, name: &str, hidden: bool) -> serde_json::Value {
        serde_json::json!({
            "id": format!("00000000-0000-0000-0000-0000000000{id:02}"),
            "name": name,
            "isHidden": hidden,
        })
    }

    #[test]
    fn named_people_keep_their_name_and_the_rest_are_numbered() {
        let faces = [
            face("a", serde_json::Value::Null),
            face("b", person(1, "Ingrid", false)),
            face("c", person(2, "  ", false)),
            face("d", person(3, "", false)),
        ];
        let labels: Vec<(String, String, bool)> = labelled(&faces)
            .into_iter()
            .map(|f| (f.face_id, f.label, f.named))
            .collect();
        assert_eq!(
            labels,
            [
                ("a".into(), "Person 1".into(), false),
                ("b".into(), "Ingrid".into(), true),
                ("c".into(), "Person 2".into(), false),
                ("d".into(), "Person 3".into(), false),
            ]
        );
    }

    #[test]
    fn hidden_people_stay_listed_but_are_not_numbered_or_named() {
        let mut unsized_face = face("u", serde_json::Value::Null);
        unsized_face.image_width = 0;
        let faces = [
            face("h", person(1, "", true)),
            unsized_face,
            face("n", person(2, "", false)),
            face("s", person(3, "Secret", true)),
        ];
        let out: Vec<(String, String, bool, bool)> = labelled(&faces)
            .into_iter()
            .map(|f| (f.face_id, f.label, f.named, f.hidden))
            .collect();
        assert_eq!(
            out,
            [
                ("h".into(), String::new(), false, true),
                ("n".into(), "Person 1".into(), false, false),
                ("s".into(), String::new(), false, true),
            ]
        );
    }

    #[test]
    fn faces_without_an_id_are_skipped_before_numbering() {
        let faces = [
            face("", serde_json::Value::Null),
            face("b", person(1, "", false)),
        ];
        let out = labelled(&faces);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].face_id, "b");
        assert_eq!(out[0].label, "Person 1");
        assert_eq!(
            out[0].person_id.map(|id| id.to_string()),
            Some("00000000-0000-0000-0000-000000000001".into())
        );
    }
}
