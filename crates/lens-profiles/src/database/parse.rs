use roxmltree::{Document, Node};

use super::Database;
use crate::model::{
    Calibration, Camera, Distortion, FocalRange, Lens, Localized, Mount, Tca, Vignetting,
};

const DEFAULT_ASPECT: f32 = 1.5;

type Parsed<T> = Result<T, String>;

pub(super) fn document(document: &Document, file: &str, database: &mut Database) {
    for node in document.root_element().children().filter(Node::is_element) {
        let parsed = match node.tag_name().name() {
            "mount" => mount(node).map(|found| database.mounts.push(found)),
            "camera" => camera(node).map(|found| database.cameras.push(found)),
            "lens" => lens(node).map(|found| database.lenses.push(found)),
            _ => Ok(()),
        };
        if let Err(problem) = parsed {
            let line = document.text_pos_at(node.range().start).row;
            database.skipped.push(format!("{file}:{line}: {problem}"));
        }
    }
}

fn mount(node: Node) -> Parsed<Mount> {
    Ok(Mount {
        name: required_text(node, "name")?.to_string(),
        compat: texts(node, "compat").map(str::to_string).collect(),
    })
}

fn camera(node: Node) -> Parsed<Camera> {
    Ok(Camera {
        maker: localized(node, "maker")?,
        model: localized(node, "model")?,
        mount: required_text(node, "mount")?.to_string(),
        crop: positive(required_text(node, "cropfactor")?)?,
    })
}

fn lens(node: Node) -> Parsed<Lens> {
    let mut lens = Lens {
        maker: localized(node, "maker")?,
        model: localized(node, "model")?,
        mounts: texts(node, "mount").map(str::to_string).collect(),
        focal: children(node, "focal").next().map(range).transpose()?,
        aperture: children(node, "aperture")
            .next()
            .map(|found| range(found).map(|range| range.min))
            .transpose()?,
        crop: positive(required_text(node, "cropfactor")?)?,
        aspect: texts(node, "aspect-ratio")
            .next()
            .map(aspect)
            .transpose()?
            .unwrap_or(DEFAULT_ASPECT),
        distortion: Vec::new(),
        tca: Vec::new(),
        vignetting: Vec::new(),
    };
    let entries = children(node, "calibration")
        .flat_map(|calibration| calibration.children())
        .filter(Node::is_element);
    for entry in entries {
        match entry.tag_name().name() {
            "distortion" => lens.distortion.push(distortion(entry)?),
            "tca" => lens.tca.push(tca(entry)?),
            "vignetting" => lens.vignetting.push(vignetting(entry)?),
            _ => {}
        }
    }
    Ok(lens)
}

fn distortion(node: Node) -> Parsed<Calibration<Distortion>> {
    let model = match required_attribute(node, "model")? {
        "poly3" => Distortion::Poly3 {
            k1: coefficient(node, "k1", 0.0)?,
        },
        "poly5" => Distortion::Poly5 {
            k1: coefficient(node, "k1", 0.0)?,
            k2: coefficient(node, "k2", 0.0)?,
        },
        "ptlens" => Distortion::Ptlens {
            a: coefficient(node, "a", 0.0)?,
            b: coefficient(node, "b", 0.0)?,
            c: coefficient(node, "c", 0.0)?,
        },
        other => return Err(format!("unknown distortion model `{other}`")),
    };
    Ok(Calibration {
        focal: positive(required_attribute(node, "focal")?)?,
        model,
    })
}

fn tca(node: Node) -> Parsed<Calibration<Tca>> {
    let channel = |suffix: char| -> Parsed<[f32; 3]> {
        Ok([
            coefficient(node, &format!("v{suffix}"), 1.0)?,
            coefficient(node, &format!("c{suffix}"), 0.0)?,
            coefficient(node, &format!("b{suffix}"), 0.0)?,
        ])
    };
    let model = match required_attribute(node, "model")? {
        "linear" => Tca::Linear {
            kr: coefficient(node, "kr", 1.0)?,
            kb: coefficient(node, "kb", 1.0)?,
        },
        "poly3" => Tca::Poly3 {
            red: channel('r')?,
            blue: channel('b')?,
        },
        other => return Err(format!("unknown tca model `{other}`")),
    };
    Ok(Calibration {
        focal: positive(required_attribute(node, "focal")?)?,
        model,
    })
}

fn vignetting(node: Node) -> Parsed<Vignetting> {
    match required_attribute(node, "model")? {
        "pa" => Ok(Vignetting {
            focal: positive(required_attribute(node, "focal")?)?,
            aperture: positive(required_attribute(node, "aperture")?)?,
            distance: positive(required_attribute(node, "distance")?)?,
            k: [
                coefficient(node, "k1", 0.0)?,
                coefficient(node, "k2", 0.0)?,
                coefficient(node, "k3", 0.0)?,
            ],
        }),
        other => Err(format!("unknown vignetting model `{other}`")),
    }
}

fn localized(node: Node, tag: &str) -> Parsed<Localized> {
    let mut primary = None;
    let mut translations = Vec::new();
    for child in children(node, tag) {
        let Some(value) = text(child) else {
            continue;
        };
        match child.attribute("lang") {
            Some(lang) => translations.push((lang.to_string(), value.to_string())),
            None => {
                primary.get_or_insert_with(|| value.to_string());
            }
        }
    }
    let primary = primary
        .or_else(|| translations.first().map(|(_, value)| value.clone()))
        .ok_or_else(|| format!("missing <{tag}>"))?;
    Ok(Localized {
        primary,
        translations,
    })
}

fn range(node: Node) -> Parsed<FocalRange> {
    let value = |name: &str| node.attribute(name).map(positive).transpose();
    let exact = value("value")?;
    let min = exact
        .or(value("min")?)
        .ok_or_else(|| format!("<{}> without min or value", node.tag_name().name()))?;
    let max = exact.or(value("max")?).unwrap_or(min);
    Ok(FocalRange { min, max })
}

fn aspect(text: &str) -> Parsed<f32> {
    match text.split_once(':') {
        Some((width, height)) => Ok(positive(width)? / positive(height)?),
        None => positive(text),
    }
}

fn children<'a, 'input>(
    node: Node<'a, 'input>,
    tag: &str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children().filter(move |child| child.has_tag_name(tag))
}

fn text<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    node.text().map(str::trim).filter(|text| !text.is_empty())
}

fn texts<'a>(node: Node<'a, '_>, tag: &str) -> impl Iterator<Item = &'a str> {
    children(node, tag).filter_map(text)
}

fn required_text<'a>(node: Node<'a, '_>, tag: &str) -> Parsed<&'a str> {
    texts(node, tag)
        .next()
        .ok_or_else(|| format!("missing <{tag}>"))
}

fn required_attribute<'a>(node: Node<'a, '_>, name: &str) -> Parsed<&'a str> {
    node.attribute(name).ok_or_else(|| {
        format!(
            "<{}> without the `{name}` attribute",
            node.tag_name().name()
        )
    })
}

fn coefficient(node: Node, name: &str, missing: f32) -> Parsed<f32> {
    node.attribute(name).map_or(Ok(missing), number)
}

fn number(text: &str) -> Parsed<f32> {
    text.trim()
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("`{text}` is not a number"))
}

fn positive(text: &str) -> Parsed<f32> {
    let value = number(text)?;
    if value > 0.0 {
        Ok(value)
    } else {
        Err(format!("`{text}` is not positive"))
    }
}
