//! Resolved IR over compounds, and the identities derived from it.

use super::*;
use serde_json::json;

/// Resolve `def` with no parameter values at all, a state M1 validation
/// keeps out of the public path.
fn resolve_without_values(def: &Definition) -> Result<usize, VisualError> {
    let mut ir = ResolvedIr {
        root_digest: "root".into(),
        ..Default::default()
    };
    let closure = BTreeMap::new();
    let scope = scope_of(def, &closure, Values::new());
    resolve_into(&scope, &mut ir, &mut Walk::default())?;
    Ok(ir.surfaces.len())
}

// spectra-scenario: composition-evaluation / Structural validity is insufficient
#[test]
fn an_unresolvable_surface_size_is_an_error_never_omitted() {
    let mut def = surface_def("s", "surf", 10.0);
    assert_eq!(resolve_without_values(&def), Ok(1));
    def.surfaces[0].height = DimSource::Parameter {
        parameter_id: "h".into(),
    };
    assert_eq!(
        resolve_without_values(&def).map_err(|e| e.code()),
        Err("unsupportedCapability"),
        "a surface without a size must not go missing from the IR"
    );
    let known = Values::from([("h".to_owned(), 20.0.into())]);
    let size = |values: &Values| surface_dims(values, &def.surfaces[0], "root/s");
    assert_eq!(size(&known), Ok((10.0, 20.0)));
    let refusal = size(&Values::new()).unwrap_err().to_string();
    assert!(refusal.starts_with("root/s: "), "names it: {refusal}");
}

/// The path of every occurrence `count` repeats under node `id` make.
pub(super) fn repeated(id: &str, count: usize) -> Result<Vec<String>, VisualError> {
    let limits = Limits::default();
    let read = |text: &str| crate::modules::parse_definition(text, &limits);
    let body = read(
        r#"{"schemaVersion":1,"parameters":[{"id":"i","ty":{"kind":"scalar","unit":"unitless","integerOnly":true,"min":0,"max":1e9},"default":{"kind":"scalar","value":0,"unit":"unitless"}}],"nodes":[{"kind":"parameter.ref","id":"n","version":1,"parameterId":"i"}],"outputs":[{"id":"v","node":"n","port":"value","ty":{"kind":"scalar","unit":"unitless"}}]}"#,
    )
    .map_err(VisualError::Module)?;
    let root = r#"{"schemaVersion":1,"nodes":[{"kind":"literal.scalar","id":"loose","version":1,"value":1,"unit":"px"},{"kind":"compound.repeat","id":"ID","version":1,"count":{"kind":"literalScalar","value":COUNT,"unit":"unitless"},"definitionDigest":"BODY","outputPort":"v","indexParameterId":"i","bindings":{}}],"outputs":[{"id":"o","node":"loose","port":"value","ty":{"kind":"scalar","unit":"px"}}]}"#
        .replace("ID\"", &format!("{id}\""))
        .replace("COUNT", &count.to_string())
        .replace("BODY", &body.digest());
    let root = read(&root).map_err(VisualError::Module)?;
    let ir = resolve_ir(&root, &BTreeMap::from([(body.digest(), body)]), &limits)?;
    let paths = ir
        .occurrences
        .iter()
        .filter_map(|o| o.identity.strip_suffix("/n"));
    Ok(paths.map(str::to_owned).collect())
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn repeat_identities_escape_the_repeat_id_like_every_occurrence() {
    assert_eq!(
        ["a/b", "a~1b"].map(|id| repeated(id, 2)),
        [
            Ok(vec!["a~1b/0".to_owned(), "a~1b/1".to_owned()]),
            Ok(vec!["a~01b/0".to_owned(), "a~01b/1".to_owned()]),
        ]
    );
}

/// A list of two items on `stage`, each the `picture` its own occurrence of
/// a body makes: `rect` on the surface `tile`, or the video `tile`.
fn list_of_two(picture: &str) -> (Definition, BTreeMap<String, Definition>) {
    let limits = Limits::default();
    let read = |def: serde_json::Value| {
        crate::modules::parse_definition(&def.to_string(), &limits).unwrap()
    };
    let node = |kind: &str, id: &str, fields: serde_json::Value| {
        let mut node = json!({"kind": kind, "id": id, "version": 1});
        node.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        node
    };
    let out = |node: &str| json!({"kind": "nodeOutput", "node": node, "port": "value"});
    let num =
        |value: f64, unit: &str| json!({"kind": "literalScalar", "value": value, "unit": unit});
    let surface = |id: &str| json!({"id": id, "width": {"kind": "literal", "value": 9}, "height": {"kind": "literal", "value": 9}});
    let px = num(1.0, "px");
    let one = num(1.0, "unitless");
    let time = |num: &str| json!({"num": num, "den": "1"});
    // A surface and a node may share a name.
    let video = json!({"kind": "source.video", "id": "tile", "version": 3, "resourceId": "clip", "streamIndex": 0,
        "sourceSpan": {"start": time("0"), "end": time("8")}, "moduleStart": time("0"),
        "leafTiming": {"tag": "rateRational", "rate": time("2")}, "colorInterpretation": "metadata"});
    let body = read(json!({"schemaVersion": 1, "surfaces": [surface("tile")],
        "resources": [{"id": "clip", "blobDigest": "a".repeat(64), "kind": "blob", "packing": "allowed"}],
        "parameters": [{"id": "to", "ty": {"kind": "surfaceRef"}, "default": {"kind": "unbound"}},
            {"id": "i", "ty": {"kind": "scalar", "unit": "unitless", "integerOnly": true, "min": 0, "max": 9},
                "default": {"kind": "scalar", "value": 0, "unit": "unitless"}}],
        "nodes": [video, node("surface.input", "own", json!({"surfaceId": "tile"})),
            node("parameter.ref", "onto", json!({"parameterId": "to"})),
            node("shape.rectangle", "rect", json!({"surfaceId": "tile", "inputs": {"surface": out("own"), "x": px, "y": px,
                "width": px, "height": px, "fill": {"kind": "literalColor", "rgba": [1, 0, 0, 1]}}})),
            node("picture.place", "place", json!({"inputs": {"picture": out(picture), "target": out("onto"), "positionX": px,
                "positionY": px, "pivotX": px, "pivotY": px, "scaleX": one, "scaleY": one, "rotationDeg": num(0.0, "deg")}}))],
        "outputs": [{"id": "item", "node": "place", "port": "value", "ty": {"kind": "compositionItem", "parameterId": "to"}}]}));
    let root = read(
        json!({"schemaVersion": 1, "surfaces": [surface("stage"), surface("other")],
        "nodes": [node("surface.input", "own", json!({"surfaceId": "stage"})),
            node("compound.repeat", "rep", json!({"count": num(2.0, "unitless"), "definitionDigest": body.digest(),
                "outputPort": "item", "indexParameterId": "i", "bindings": {"to": out("own")}})),
            node("composite.list", "list", json!({"surfaceId": "stage", "surface": out("own"), "items": out("rep")}))],
        "outputs": [{"id": "pic", "node": "list", "port": "value", "ty": {"kind": "picture", "surfaceId": "stage"}}]}),
    );
    let closure = BTreeMap::from([(body.digest(), body)]);
    (root, closure)
}

// spectra-scenario: composition-evaluation / Repeat item list has an explicit consumer
#[test]
fn a_list_takes_only_items_placed_on_it_from_surfaces_that_exist() {
    let (root, closure) = list_of_two("rect");
    let ir = resolve_ir(&root, &closure, &Limits::default()).unwrap();
    let scope = Scope::root(&root, &closure).unwrap();
    let from_rep = Binding::NodeOutput {
        node: "rep".into(),
        port: "value".into(),
    };
    let taken = |onto: &str, ir: &ResolvedIr| {
        let target = format!("{}/{onto}", ir.root_digest);
        placed_items(&scope, &from_rep, &target, ir)
    };
    assert_eq!(taken("stage", &ir), Some(ir.lists["list"].clone()));
    assert_eq!(ir.lists["list"].len(), 2);
    for elsewhere in ["other", "rep/0/tile", "nowhere"] {
        assert_eq!(
            taken(elsewhere, &ir),
            None,
            "placed on stage, not on {elsewhere}"
        );
    }
    for index in 0..2 {
        let mut without = ir.clone();
        let source = format!("{}/rep/{index}/tile", ir.root_digest);
        assert!(without.surfaces.remove(&source).is_some());
        assert_eq!(taken("stage", &without), None, "{source} is not there");
    }
}

// spectra-scenario: composition-evaluation / Repeat item list has an explicit consumer
#[test]
fn a_list_takes_a_video_only_from_the_occurrence_that_placed_it() {
    let (root, closure) = list_of_two("tile");
    let ir = resolve_ir(&root, &closure, &Limits::default()).unwrap();
    let scope = Scope::root(&root, &closure).unwrap();
    let from_rep = Binding::NodeOutput {
        node: "rep".into(),
        port: "value".into(),
    };
    let target = format!("{}/stage", ir.root_digest);
    let taken = |ir: &ResolvedIr| placed_items(&scope, &from_rep, &target, ir);
    let sources = |items: Vec<PlacedItem>| items.into_iter().map(|item| item.source);
    let whole = taken(&ir);
    assert_eq!(whole, Some(ir.lists["list"].clone()));
    assert!(
        sources(whole.clone().unwrap())
            .eq([0, 1].map(|at| PictureSource::Video(format!("rep/{at}/tile"))))
    );
    for index in 0..2 {
        let own = format!("rep/{index}/tile");
        let mut without = ir.clone();
        let video = without.videos.remove(&own).expect("resolved");
        assert_eq!(taken(&without), None, "{own} is not there");
        // Neither another node's occurrence nor another call's will do.
        for other in [
            format!("rep/{index}/other"),
            "rep/7/tile".to_owned(),
            "tile".to_owned(),
        ] {
            let mut moved = without.clone();
            moved.videos.insert(other.clone(), video.clone());
            assert_eq!(taken(&moved), None, "{own} is now {other}");
        }
        let mut bare = ir.clone();
        let surface = format!("{}/{own}", ir.root_digest);
        assert!(bare.surfaces.remove(&surface).is_some());
        assert_eq!(taken(&bare), whole, "{surface} is only a namesake");
    }
}

fn cache_key(occurrence: &[&str], bindings: &[(&str, &str)], clock: &str, sample: &str) -> String {
    let bindings = bindings
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    CacheKey::composition(
        "digest", occurrence, &bindings, clock, sample, 7, 100, 100, PROFILE_V3,
    )
    .fingerprint()
}

// spectra-scenario: composition-evaluation / Repeated calls and source replacement
#[test]
fn fingerprints_stay_distinct_whatever_the_fields_contain() {
    let pairs = [
        (
            "occurrence",
            cache_key(&["a", "b"], &[], "c", "s"),
            cache_key(&["a/b"], &[], "c", "s"),
        ),
        (
            "bindings",
            cache_key(&[], &[("a", "1"), ("b", "2")], "c", "s"),
            cache_key(&[], &[("a", "1,b=2")], "c", "s"),
        ),
        (
            "binding name",
            cache_key(&[], &[("a", "b=c")], "c", "s"),
            cache_key(&[], &[("a=b", "c")], "c", "s"),
        ),
        (
            "neighbouring fields",
            cache_key(&[], &[], "c\nd", "s"),
            cache_key(&[], &[], "c", "d\ns"),
        ),
    ];
    let shared: Vec<&str> = pairs
        .iter()
        .filter(|(_, left, right)| left == right)
        .map(|(what, _, _)| *what)
        .collect();
    assert!(
        shared.is_empty(),
        "same fingerprint for different {shared:?}"
    );
}

/// A root that calls [`pair_def`] once under each of `calls`, with the
/// closure to resolve it.
fn root_over_pair(calls: &[&str]) -> (Definition, BTreeMap<String, Definition>) {
    let tile = tile_def();
    let pair = pair_def(&tile.digest());
    let mut root = surface_def("stage", "rsurf", 400.0);
    for id in calls {
        root.nodes.push(call_with(id, &pair.digest(), &[]));
    }
    let closure = [tile, pair].map(|def| (def.digest(), def));
    (root, closure.into_iter().collect())
}

/// The size of every surface under each call path, in path order.
fn sizes(ir: &ResolvedIr) -> Vec<(&str, (f64, f64))> {
    let prefix = ir.root_digest.len() + 1;
    ir.surfaces
        .iter()
        .map(|(identity, size)| (&identity[prefix..], *size))
        .collect()
}

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn each_call_keeps_the_size_of_its_own_surface() {
    let (root, resolver) = root_over_pair(&["callPair"]);
    let ir = resolve_ir(&root, &resolver, &Limits::default()).unwrap();
    assert_eq!(
        sizes(&ir),
        [
            ("callPair/callA/tile", (120.0, 100.0)),
            ("callPair/callB/tile", (60.0, 100.0)),
            ("callPair/stage", (400.0, 100.0)),
            ("stage", (400.0, 400.0)),
        ]
    );
}

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn a_definition_used_twice_resolves_twice() {
    let (mut root, resolver) = root_over_pair(&["one", "two"]);
    // The root's own four: its surface, two calls and a loose colour.
    root.nodes.push(loose_colour(1.0));
    let ir = resolve_ir(&root, &resolver, &Limits::default()).unwrap();
    let widths: Vec<(&str, Option<f64>)> = ir
        .occurrences
        .iter()
        .filter(|o| o.kind == "shape.rectangle")
        .map(|o| {
            let width = fixed(&ir, &o.identity, "width");
            (o.identity.as_str(), width)
        })
        .collect();
    assert_eq!(
        widths,
        [
            ("one/callA/rect", Some(120.0)),
            ("one/callB/rect", Some(60.0)),
            ("two/callA/rect", Some(120.0)),
            ("two/callB/rect", Some(60.0)),
        ]
    );
    // Root 4, and per Pair its own 5 and 2 in each Tile; surfaces 1 + 2 + 4.
    assert_eq!((ir.occurrences.len(), ir.surfaces.len()), (22, 7));
}

fn loose_colour(red: f64) -> Node {
    Node::LiteralColor {
        id: "loose".into(),
        version: 1,
        rgba: [red, 0.0, 0.0, 1.0],
    }
}

// spectra-scenario: composition-evaluation / Structural validity is insufficient
#[test]
fn a_bad_node_is_refused_even_when_nothing_uses_it() {
    let (root, resolver) = root_over_pair(&["callPair"]);
    let with_colour = |red: f64| {
        let mut root = root.clone();
        root.nodes.push(loose_colour(red));
        resolve_ir(&root, &resolver, &Limits::default())
            .map(|ir| ir.occurrences.len())
            .map_err(|e| e.code())
    };
    assert_eq!(
        [with_colour(1.0), with_colour(2.0)],
        [Ok(12), Err("invalidValue")]
    );
}
