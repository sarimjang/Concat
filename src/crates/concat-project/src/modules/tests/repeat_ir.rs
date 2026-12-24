//! What a repeated graph resolves to: occurrences, surfaces, values and
//! the ordered items of each `composite.list`.

use super::repeat::*;
use super::*;
use crate::visual_runtime::{
    ItemPlacement, PictureSource, ResolvedIr, ScalarSource, VisualError, affine_from_placement,
    placed_bbox, resolve_ir,
};
use serde_json::{Value, json};

fn resolve(def: &Value, below: &BTreeMap<String, Definition>) -> Result<ResolvedIr, VisualError> {
    resolve_ir(&parsed(def), below, &Limits::default())
}

/// One scalar input of one occurrence, if it is the same at every sample.
fn fixed(ir: &ResolvedIr, occurrence: &str, input: &str) -> Option<f64> {
    ir.effective_scalar(occurrence, input)?.fixed()
}

/// A placement that is the same at every sample.
pub(super) fn still(p: &ItemPlacement<ScalarSource>) -> Option<ItemPlacement> {
    Some(ItemPlacement {
        position_x: p.position_x.fixed()?,
        position_y: p.position_y.fixed()?,
        pivot_x: p.pivot_x.fixed()?,
        pivot_y: p.pivot_y.fixed()?,
        scale_x: p.scale_x.fixed()?,
        scale_y: p.scale_y.fixed()?,
        rotation_deg: p.rotation_deg.fixed()?,
    })
}

/// Each item of `list` as its placement, source, target and seven values,
/// the root digest cut off the surfaces.
fn items<'a>(ir: &'a ResolvedIr, list: &str) -> Vec<(&'a str, &'a str, &'a str, [f64; 7])> {
    let local = |surface: &'a str| {
        surface
            .strip_prefix(&format!("{}/", ir.root_digest))
            .expect("rooted")
    };
    ir.lists[list]
        .iter()
        .map(|item| {
            let PictureSource::Surface(source) = &item.source else {
                panic!("not on a declared surface: {:?}", item.source);
            };
            let p = still(&item.placement).expect("no input changes");
            let values = [
                p.position_x,
                p.position_y,
                p.pivot_x,
                p.pivot_y,
                p.scale_x,
                p.scale_y,
                p.rotation_deg,
            ];
            (
                item.place.as_str(),
                local(source),
                local(&item.target),
                values,
            )
        })
        .collect()
}

/// The size of every surface [`qualified_surfaces`] lists.
fn sizes(def: &Value, below: &BTreeMap<String, Definition>) -> BTreeMap<String, (f64, f64)> {
    let surfaces = qualified_surfaces(&parsed(def), below, &Limits::default()).unwrap();
    let size = |s: QualifiedSurface| (s.width.unwrap(), s.height.unwrap());
    surfaces.into_iter().map(|(id, s)| (id, size(s))).collect()
}

const AT_0: [f64; 7] = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0];
const AT_120: [f64; 7] = [120.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0];

// spectra-scenario: creation-modules / Repeat body targets its caller's surface
// spectra-scenario: composition-evaluation / Repeat item list has an explicit consumer
#[test]
fn two_tiles_share_the_callers_surface_through_publication_and_package() {
    let (def, below) = (parent(&body()), closure(&[&body()]));
    let ir = resolve(&def, &below).unwrap();
    assert_eq!(
        items(&ir, "list"),
        [
            ("rep/0/place", "rep/0/tile", "stage", AT_0),
            ("rep/1/place", "rep/1/tile", "stage", AT_120),
        ]
    );
    let extents: Vec<(f64, f64)> = ir.surfaces.values().copied().collect();
    assert_eq!(extents, [(100.0, 100.0), (100.0, 100.0), (240.0, 100.0)]);
    let value = |occurrence: &str, input: &str| fixed(&ir, occurrence, input);
    assert_eq!(value("rep", "count"), Some(2.0));
    assert_eq!(
        [value("rep/0/shift", "x"), value("rep/1/shift", "x")],
        [Some(0.0), Some(1.0)]
    );
    let order: Vec<&str> = ir.occurrences.iter().map(|o| o.identity.as_str()).collect();
    assert_eq!(order[..4], ["list", "rep", "rep/0/onto", "rep/0/place"]);
    assert_eq!(
        (order.len(), ir.occurrences[2].path.join("|").as_str()),
        (13, "rep|0")
    );

    let record = publish(&parsed(&def), &below, &team_rights()).unwrap();
    let limits = Limits::default();
    let package = build_package(
        &record.definition,
        &record.closure,
        &BTreeMap::new(),
        &limits,
    )
    .unwrap();
    let reopened = parse_package(&package.text, &limits).unwrap();
    assert_eq!(reopened.definition.digest(), parsed(&def).digest());
    assert_eq!(
        resolve_ir(&reopened.definition, &reopened.closure, &limits),
        Ok(ir)
    );

    assert_eq!(sizes(&def, &below), resolve(&def, &below).unwrap().surfaces);
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn the_count_may_be_zero_or_a_parameter() {
    let below = closure(&[&body()]);
    let count = |count: Value| {
        let ir = resolve(
            &with!(parent(&body()), {"nodes.rep.count" => count}),
            &below,
        )
        .unwrap();
        (ir.lists["list"].len(), ir.surfaces.len())
    };
    // `many` defaults to 3.
    assert_eq!([count(num(0.0)), count(par("many"))], [(0, 1), (3, 4)]);
}

/// `index` Tiles, each `index * 10 + 50` wide, composited on the row's own
/// surface, which is then placed on the caller's, stretched to `index + 1`
/// in y.
fn row(tile_body: &Value) -> Value {
    with!(parent(tile_body), {
        "parameters" => surface_param("target"),
        "parameters" => scalar("index", "unitless", true, [0.0, 3.0], 0.0),
        "nodes" => node!("parameter.ref", "onto", {"parameterId": "target"}),
        "nodes" => node!("scalar.mulAdd", "grow", {"inputs": {"x": par("index"), "gain": num(1.0), "offset": num(1.0)}}),
        "nodes" => place("seat", out("list"), out("onto"), px(5.0)),
        "nodes.seat.inputs.scaleY" => out("grow"),
        "nodes.rep.count" => par("index"),
        "nodes" => node!("scalar.mulAdd", "side", {"inputs": {"x": par("index"), "gain": px(10.0), "offset": px(50.0)}}),
        "nodes.rep.bindings.wide" => out("side"),
        "outputs" => output("seated", "seat", json!({"kind": "compositionItem", "parameterId": "target"})),
    })
}

// spectra-scenario: composition-evaluation / Nested recomposition
#[test]
fn nested_repeats_qualify_every_level() {
    let inner = with!(body(), {"parameters" => scalar("wide", "px", true, [1.0, 400.0], 100.0),
        "surfaces.tile.width" => json!({"kind": "parameter", "parameterId": "wide"})});
    let rows = row(&inner);
    let root = with!(parent(&rows), {"nodes.rep.outputPort" => json!("seated"),
        "-nodes.rep.bindings.gain" => Value::Null, "nodes.rep.count" => num(3.0)});
    let ir = resolve(&root, &closure(&[&inner, &rows])).unwrap();
    let seat = |scale_y: f64| [5.0, 0.0, 0.0, 0.0, 1.0, scale_y, 0.0];
    assert_eq!(
        items(&ir, "list"),
        [
            ("rep/0/seat", "rep/0/stage", "stage", seat(1.0)),
            ("rep/1/seat", "rep/1/stage", "stage", seat(2.0)),
            ("rep/2/seat", "rep/2/stage", "stage", seat(3.0)),
        ]
    );
    assert_eq!(items(&ir, "rep/0/list"), []);
    assert_eq!(
        items(&ir, "rep/2/list"),
        [
            ("rep/2/rep/0/place", "rep/2/rep/0/tile", "rep/2/stage", AT_0),
            (
                "rep/2/rep/1/place",
                "rep/2/rep/1/tile",
                "rep/2/stage",
                AT_120
            ),
        ]
    );
    let width = |surface: &str| ir.surfaces[&format!("{}/{surface}", ir.root_digest)].0;
    assert_eq!(
        ["rep/1/rep/0/tile", "rep/2/rep/1/tile"].map(width),
        [60.0, 70.0]
    );
    assert_eq!(sizes(&root, &closure(&[&inner, &rows])), ir.surfaces);
    // The row's own count is bounded by its declared 3, not by its values.
    let valid = validate_definition(
        &parsed(&root),
        &closure(&[&inner, &rows]),
        &Limits::default(),
    )
    .unwrap();
    assert_eq!(valid.expanded_occurrences, 1 + 3 * (1 + 3));
}

// spectra-scenario: composition-evaluation / Repeated calls and source replacement
#[test]
fn an_item_names_the_surface_its_picture_was_drawn_on() {
    let mut card = with!(body(), {"outputs.item.node" => json!("rect"),
        "outputs.item.ty" => json!({"kind": "picture", "surfaceId": "tile"})});
    card["parameters"] = json!([]);
    card["nodes"].as_array_mut().unwrap().truncate(2);
    let call =
        node!("compound.call", "a/b", {"definitionDigest": parsed(&card).digest(), "bindings": {}});
    let framed =
        with!(body(), {"nodes" => call, "nodes.place.inputs.picture" => port("a/b", "item")});
    let root =
        with!(parent(&framed), {"nodes.rep.id" => json!("x/y"), "nodes.list.items" => out("x/y")});
    let below = closure(&[&card, &framed]);
    let ir = resolve(&root, &below).unwrap();
    let sources: Vec<&str> = items(&ir, "list").iter().map(|item| item.1).collect();
    assert_eq!(sources, ["x~1y/0/a~1b/tile", "x~1y/1/a~1b/tile"]);
    let expanded = validate_definition(&parsed(&root), &below, &Limits::default())
        .unwrap()
        .expanded_occurrences;
    assert_eq!(
        expanded,
        1 + 2 * (1 + 1),
        "a call inside a repeat counts once per index"
    );
}

// spectra-scenario: creation-modules / Two surface parameters stay distinct
#[test]
fn an_item_lands_on_the_surface_bound_to_the_parameter_it_names() {
    for (named, target, second) in [("target", "ssurf", "osurf"), ("second", "osurf", "ssurf")] {
        let (def, body) = twin(named, target, second);
        let ir = resolve(&def, &closure(&[&body])).unwrap();
        let targets: Vec<&str> = items(&ir, "list").iter().map(|item| item.2).collect();
        assert_eq!(targets, ["stage", "stage"], "{named}");
    }
}

#[test]
fn unequal_and_negative_scales_reach_the_matrix() {
    let turned = |x: f64, y: f64| {
        let at = |input: &str| format!("nodes.place.inputs.{input}");
        let quarter = json!({"kind": "literalScalar", "value": 90.0, "unit": "deg"});
        let body = with!(body(), {&at("scaleX") => num(x), &at("scaleY") => num(y), &at("rotationDeg") => quarter,
            &at("pivotX") => px(10.0), &at("pivotY") => px(20.0)});
        let ir = resolve(&parent(&body), &closure(&[&body])).unwrap();
        still(&ir.lists["list"][1].placement).unwrap()
    };
    // Quarter turn, y down: +x goes to +y and +y to -x.
    let corner = |p: ItemPlacement| {
        let (x, y) = affine_from_placement(p).unwrap().apply(11.0, 21.0);
        [(x * 1e6).round() / 1e6, (y * 1e6).round() / 1e6]
    };
    assert_eq!(corner(turned(2.0, 3.0)), [130.0 - 3.0, 20.0 + 2.0]);
    assert_eq!(corner(turned(-2.0, 3.0)), [130.0 - 3.0, 20.0 - 2.0]);
    // Mirrored in x, the 100 x 100 Tile covers the same size.
    let covered = placed_bbox(100.0, 100.0, turned(-2.0, 3.0)).unwrap();
    let size = [covered.max_x - covered.min_x, covered.max_y - covered.min_y];
    assert_eq!(size.map(f64::round), [300.0, 200.0]);
    let bits = |m: crate::visual_runtime::Affine2| [m.a, m.b, m.c, m.d, m.e, m.f].map(f64::to_bits);
    for (scale, rotation_deg) in [(0.7, 33.3), (1.0, 0.0), (-1.3, 217.0)] {
        let m1 = Placement {
            position_x: 3.1,
            position_y: -4.7,
            pivot_x: 10.3,
            pivot_y: 20.9,
            scale,
            rotation_deg,
        };
        let pair = ItemPlacement {
            position_x: 3.1,
            position_y: -4.7,
            pivot_x: 10.3,
            pivot_y: 20.9,
            scale_x: scale,
            scale_y: scale,
            rotation_deg,
        };
        // The M1 matrix as written before there were two scales.
        let (sin, cos) = rotation_deg.to_radians().sin_cos();
        let (a, b, c, d) = (cos * scale, -sin * scale, sin * scale, cos * scale);
        let shift = [
            3.1 + 10.3 - (a * 10.3 + b * 20.9),
            -4.7 + 20.9 - (c * 10.3 + d * 20.9),
        ];
        let expected = [a, b, c, d, shift[0], shift[1]].map(f64::to_bits);
        assert_eq!(
            [
                bits(affine_from_placement(&m1).unwrap()),
                bits(affine_from_placement(pair).unwrap())
            ],
            [expected; 2]
        );
    }
}

// spectra-scenario: creation-modules / Surface-parameterised root
#[test]
fn a_surface_parameter_publishes_but_cannot_be_the_root() {
    let def = parsed(&body());
    let none = BTreeMap::new();
    let record = publish(&def, &none, &team_rights()).unwrap();
    let limits = Limits::default();
    let text = build_package(&record.definition, &none, &BTreeMap::new(), &limits)
        .unwrap()
        .text;
    let reopened = parse_package(&text, &limits).unwrap().definition;
    assert_eq!(reopened.digest(), def.digest());
    let refused = resolve_ir(&reopened, &none, &limits).unwrap_err();
    assert_eq!(refused.code(), "unsupportedCapability");
    assert!(
        refused.to_string().contains("parameter target"),
        "{refused}"
    );
}

/// 250 mulAdds, each reading the one before three times over, starting
/// from `below`'s output. The ids run against the chain.
fn chain(below: Option<&str>) -> Definition {
    let id = |at: usize| format!("m{:03}", 249 - at);
    let mut def = json!({"schemaVersion": 1, "surfaces": [surface("s", 9.0, 9.0)],
        "nodes": [], "outputs": [output("v", &id(249), json!({"kind": "scalar", "unit": "unitless"}))]});
    if let Some(digest) = below {
        set(
            &mut def,
            "nodes",
            node!("compound.call", "call", {"definitionDigest": digest, "bindings": {}}),
        );
    }
    for at in (0..250).rev() {
        let from = match (at, below) {
            (0, None) => num(0.0),
            (0, Some(_)) => port("call", "v"),
            _ => out(&id(at - 1)),
        };
        set(
            &mut def,
            "nodes",
            node!("scalar.mulAdd", &id(at), {"inputs": {"x": from, "gain": from, "offset": from}}),
        );
    }
    parsed(&def)
}

// spectra-scenario: composition-evaluation / Curve bindings and Repeat are explicit
#[test]
fn a_long_chain_of_mul_adds_resolves_once_per_node() {
    // 3^4000 paths lead to the first value, across 16 nested calls.
    let mut top = chain(None);
    let mut below = BTreeMap::new();
    for _ in 0..16 {
        let next = chain(Some(&top.digest()));
        below.insert(top.digest(), std::mem::replace(&mut top, next));
    }
    let ir = resolve_ir(&top, &below, &Limits::default()).unwrap();
    assert_eq!(
        (ir.occurrences.len(), fixed(&ir, "m000", "gain")),
        (250 * 17 + 16, Some(0.0))
    );
}
