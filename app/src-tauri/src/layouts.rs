//! Layouts de zona publicados na rota (`layouts` no `route.json`).

use serde::{Deserialize, Deserializer};
use std::collections::HashMap;

const HOST: &str = "https://raw.githubusercontent.com";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutImage {
    pub url: String,
    pub credit: String,
    pub outdated: bool,
}

/// Imagens já validadas e com a URL montada, por id de área.
#[derive(Debug, Clone)]
pub struct Layouts {
    areas: HashMap<String, Vec<LayoutImage>>,
}

impl Layouts {
    pub fn images(&self, key: &str) -> Option<Vec<LayoutImage>> {
        self.areas.get(key).cloned()
    }
}

#[derive(Deserialize)]
struct RawLayouts {
    sources: HashMap<String, RawSource>,
    areas: HashMap<String, RawArea>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawSource {
    repo: String,
    commit: String,
    base_path: String,
    credit: String,
    outdated: bool,
}

#[derive(Deserialize)]
struct RawArea {
    source: String,
    images: Vec<String>,
}

/// O mapa é um extra: um `layouts` ruim não pode invalidar a rota, então é descartado inteiro.
pub fn lenient<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Layouts>, D::Error> {
    let Some(value) = Option::<serde_json::Value>::deserialize(d)? else { return Ok(None) };
    Ok(convert(value).map_err(|e| eprintln!("layouts ignorado: {e}")).ok())
}

fn convert(value: serde_json::Value) -> Result<Layouts, String> {
    let raw = RawLayouts::deserialize(value).map_err(|e| e.to_string())?;
    // Todas as fontes são validadas, mesmo as que nenhuma área usa.
    let mut bases = HashMap::new();
    for (id, s) in &raw.sources {
        let repo = encode_path(&s.repo)?;
        if repo.split('/').count() != 2 {
            return Err(format!("repo inválido: {}", s.repo));
        }
        if s.commit.len() != 40 || !s.commit.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(format!("commit inválido: {}", s.commit));
        }
        let base = format!("{HOST}/{repo}/{}/{}", s.commit, encode_path(&s.base_path)?);
        bases.insert(id, (base, s));
    }
    let mut areas = HashMap::new();
    for (key, area) in raw.areas {
        let (base, source) = bases.get(&area.source).ok_or_else(|| format!("fonte inexistente: {}", area.source))?;
        if area.images.is_empty() {
            return Err(format!("{key} sem imagens"));
        }
        let images = area
            .images
            .iter()
            .map(|path| {
                Ok(LayoutImage {
                    url: format!("{base}/{}", encode_path(path)?),
                    credit: source.credit.clone(),
                    outdated: source.outdated,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        areas.insert(key, images);
    }
    Ok(Layouts { areas })
}

/// Percent-encoding por segmento, recusando os que mudariam o caminho da URL.
fn encode_path(path: &str) -> Result<String, String> {
    let segments = path.split('/').map(|segment| {
        if matches!(segment, "" | "." | "..") {
            return Err(format!("caminho inválido: {path}"));
        }
        Ok(segment
            .bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => char::from(b).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect::<String>())
    });
    Ok(segments.collect::<Result<Vec<_>, _>>()?.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::validate_pair;
    use crate::route::{load_embedded, parse_route};
    use serde_json::{Value, json};

    const SAMPLE_ROUTE: &str = include_str!("../tests/fixtures/route-sample.json");
    const SAMPLE_AREAS: &str = include_str!("../tests/fixtures/areas-sample.json");

    fn with_layouts(layouts: Value) -> String {
        let mut route: Value = serde_json::from_str(SAMPLE_ROUTE).unwrap();
        route["layouts"] = layouts;
        route.to_string()
    }

    fn valid() -> Value {
        json!({
            "sources": { "s": { "repo": "a/b", "commit": "0123456789abcdef0123456789abcdef01234567",
                "basePath": "base", "credit": "crédito", "license": "MIT", "outdated": false } },
            "areas": { "G1_1": { "source": "s", "images": ["x.png"] } }
        })
    }

    fn malformed() -> Vec<Value> {
        let mut cases = vec![json!("x"), json!([])];
        let mut change = |pointer: &str, value: Value| {
            let mut l = valid();
            *l.pointer_mut(pointer).unwrap() = value;
            cases.push(l);
        };
        change("/areas/G1_1/images", json!(1));
        change("/areas/G1_1/images", json!([1]));
        change("/areas/G1_1/images", json!([]));
        change("/areas/G1_1/source", json!("outra"));
        change("/sources/s/commit", json!("0123456"));
        change("/sources/s/commit", json!("g123456789abcdef0123456789abcdef01234567"));
        for repo in ["../x", "a", "a/b/c"] {
            change("/sources/s/repo", json!(repo));
        }
        for image in ["../x.png", "a/../x.png", "a/./x.png", "/x.png", "a//x.png"] {
            change("/areas/G1_1/images", json!([image]));
        }
        change("/sources/s/basePath", json!("../x"));
        let mut no_outdated = valid();
        no_outdated["sources"]["s"].as_object_mut().unwrap().remove("outdated");
        cases.push(no_outdated);
        cases
    }

    #[test]
    fn absent_or_null_is_none() {
        assert!(parse_route(SAMPLE_ROUTE).unwrap().layouts.is_none());
        assert!(parse_route(&with_layouts(Value::Null)).unwrap().layouts.is_none());
    }

    #[test]
    fn malformed_is_dropped_whole_and_route_survives() {
        assert!(parse_route(&with_layouts(valid())).unwrap().layouts.is_some());
        for case in malformed() {
            let route = parse_route(&with_layouts(case.clone())).unwrap_or_else(|e| panic!("{case}: {e}"));
            assert_eq!(route.visits().len(), 5, "{case}");
            assert!(route.layouts.is_none(), "{case}");
        }
    }

    #[test]
    fn malformed_layouts_keep_the_pair_valid() {
        for case in malformed() {
            assert!(validate_pair(&with_layouts(case.clone()), SAMPLE_AREAS).is_ok(), "{case}");
        }
    }

    #[test]
    fn unknown_fields_are_ignored() {
        let mut layouts = valid();
        layouts["novo"] = json!(1);
        layouts["sources"]["s"]["novo"] = json!(true);
        assert!(parse_route(&with_layouts(layouts)).unwrap().layouts.is_some());
    }

    #[test]
    fn url_is_encoded_per_segment() {
        let (route, _) = load_embedded();
        assert_eq!(
            route.layout_images("G1_3")[0].url,
            "https://raw.githubusercontent.com/Lailloken/Exile-UI/299465000cdca442856a623f04b2c362aa9005e0/zones%202/g1_3%201.jpg"
        );
        let url = &route.layout_images("G2_2")[0].url;
        assert!(url.ends_with("/assets/Layout%20Images/poe2/G2_2%20Traitor%27s%20Passage/Traitors_Passage_1.png"), "{url}");

        let mut layouts = valid();
        layouts["areas"]["G1_1"]["images"] = json!(["%#?é.png"]);
        let route = parse_route(&with_layouts(layouts)).unwrap();
        assert_eq!(
            route.layout_images("G1_1"),
            vec![LayoutImage {
                url: "https://raw.githubusercontent.com/a/b/0123456789abcdef0123456789abcdef01234567/base/%25%23%3F%C3%A9.png".to_string(),
                credit: "crédito".to_string(),
                outdated: false,
            }]
        );
    }

    #[test]
    fn variants_resolve_through_the_visit() {
        let (route, _) = load_embedded();
        for (variant, main) in [("G2_3a", "G2_3"), ("G2_3s", "G2_3"), ("G4_8b", "G4_8a"), ("G4_11_1b", "G4_11_1a")] {
            assert!(!route.layout_images(main).is_empty(), "{main}");
            assert_eq!(route.layout_images(variant), route.layout_images(main), "{variant}");
        }
        assert_eq!(route.layout_images("G2_12").len(), 2);
        for id in ["G1_1", "G2_6", "G4_5_1", "G5_1", "Nada"] {
            assert!(route.layout_images(id).is_empty(), "{id}");
        }

        // A chave só existe numa variante da visita.
        let mut route_json: Value = serde_json::from_str(&with_layouts(valid())).unwrap();
        route_json["acts"][0]["zones"][0]["altAreaIds"] = json!(["G1_1b", "G1_1c"]);
        let mut layouts = valid();
        layouts["areas"] = json!({ "G1_1c": { "source": "s", "images": ["x.png"] } });
        route_json["layouts"] = layouts;
        let route = parse_route(&route_json.to_string()).unwrap();
        assert_eq!(route.layout_images("G1_1").len(), 1);
        assert_eq!(route.layout_images("G1_1b"), route.layout_images("G1_1c"));
    }

    #[test]
    fn embedded_covers_acts_1_to_4() {
        let (route, _) = load_embedded();
        for (act, v) in route.visits() {
            if act > 4 || ["G1_1", "G2_6", "G4_5_1"].contains(&v.area_id.as_str()) {
                continue;
            }
            let images = route.layout_images(&v.area_id);
            assert!(!images.is_empty(), "{}", v.area_id);
            for image in images {
                assert!(image.outdated && !image.credit.is_empty(), "{}", v.area_id);
            }
        }
    }
}
