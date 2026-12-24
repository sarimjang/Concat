use super::*;

mod draw;
mod dynamic;
mod dynamic_ir;
mod messages;
mod pictures;
mod pictures_ir;
mod repeat;
mod repeat_ir;
mod rights;
mod sample;
mod sample_errors;
mod sample_precision;
mod sample_table;
mod sample_worst;
mod schema;
#[cfg(feature = "schema")]
mod schema_file;
mod timed;
mod timed_ir;

// spectra-scenario: creation-modules / Canonical identity
#[test]
fn module_canonical_vectors() {
    let limits = Limits::default();
    // SHA-256 vectors (FIPS 180-4 examples).
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    let a = r#"{"schemaVersion":1,"parameters":[{"id":"w","ty":{"kind":"surfaceDimension","min":1,"max":4096},"default":{"kind":"scalar","value":100,"unit":"px"}}],"surfaces":[{"id":"tile","width":{"kind":"parameter","parameterId":"w"},"height":{"kind":"literal","value":100}}],"nodes":[{"kind":"surface.input","id":"surf","version":1,"surfaceId":"tile"},{"kind":"shape.rectangle","id":"rect","version":1,"surfaceId":"tile","inputs":{"surface":{"kind":"nodeOutput","node":"surf","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"parameterRef","parameterId":"w"},"height":{"kind":"literalScalar","value":100,"unit":"px"},"fill":{"kind":"literalColor","rgba":[1,0,0,1]}}}],"outputs":[{"id":"pic","node":"rect","port":"value","ty":{"kind":"picture","surfaceId":"tile"}}]}"#;
    // Same content, object key order shuffled everywhere it is legal.
    let b = r#"{"outputs":[{"ty":{"surfaceId":"tile","kind":"picture"},"port":"value","node":"rect","id":"pic"}],"nodes":[{"inputs":{"fill":{"rgba":[1,0,0,1],"kind":"literalColor"},"height":{"unit":"px","value":100,"kind":"literalScalar"},"width":{"parameterId":"w","kind":"parameterRef"},"y":{"unit":"px","value":0,"kind":"literalScalar"},"x":{"unit":"px","value":0,"kind":"literalScalar"},"surface":{"port":"value","node":"surf","kind":"nodeOutput"}},"surfaceId":"tile","version":1,"id":"rect","kind":"shape.rectangle"},{"id":"surf","version":1,"surfaceId":"tile","kind":"surface.input"}],"surfaces":[{"height":{"value":100,"kind":"literal"},"width":{"parameterId":"w","kind":"parameter"},"id":"tile"}],"parameters":[{"default":{"unit":"px","value":100,"kind":"scalar"},"ty":{"max":4096,"min":1,"kind":"surfaceDimension"},"id":"w"}],"schemaVersion":1}"#;
    let da = parse_definition(a, &limits).unwrap();
    let db = parse_definition(b, &limits).unwrap();
    assert_ne!(da.nodes, db.nodes, "node array order differs on the wire");
    assert_eq!(
        da.digest(),
        db.digest(),
        "key order must not change identity"
    );
    assert!(validate_definition(&da, &BTreeMap::new(), &limits).is_ok());

    // Ordered outputs are semantic: swapping them changes the digest.
    let mut two = da.clone();
    two.outputs = vec![
        OutputDecl {
            id: "second".to_owned(),
            node: "rect".to_owned(),
            port: "value".to_owned(),
            ty: OutputType::Picture {
                surface_id: "tile".to_owned(),
            },
        },
        OutputDecl {
            id: "first".to_owned(),
            node: "rect".to_owned(),
            port: "value".to_owned(),
            ty: OutputType::Picture {
                surface_id: "tile".to_owned(),
            },
        },
    ];
    let mut swapped = two.clone();
    swapped.outputs.reverse();
    assert_ne!(two.digest(), swapped.digest());
    // Node array order is a keyed map: reordering nodes keeps identity.
    let mut reordered = da.clone();
    reordered.nodes.reverse();
    assert_eq!(da.digest(), reordered.digest());

    // Duplicate keys refuse the whole input, at any depth.
    let dup_top = a.replace(
        "\"schemaVersion\":1",
        "\"schemaVersion\":1,\"schemaVersion\":1",
    );
    assert_eq!(
        parse_definition(&dup_top, &limits).unwrap_err().code(),
        "duplicateKey"
    );
    let dup_nested = a.replace(
        "\"id\":\"surf\",\"version\":1,\"surfaceId\":\"tile\"",
        "\"id\":\"surf\",\"version\":1,\"surfaceId\":\"tile\",\"surfaceId\":\"tile\"",
    );
    assert_eq!(
        parse_definition(&dup_nested, &limits).unwrap_err().code(),
        "duplicateKey"
    );

    // Unknown fields refuse the whole input instead of being dropped.
    let unknown = a.replace(
        "\"schemaVersion\":1",
        "\"schemaVersion\":1,\"surprise\":true",
    );
    assert!(parse_definition(&unknown, &limits).is_err());
    let unknown_node = a.replace(
        "\"kind\":\"surface.input\"",
        "\"kind\":\"surface.input\",\"extra\":1",
    );
    assert!(parse_definition(&unknown_node, &limits).is_err());

    // Unsupported versions refuse whole.
    let v2 = a.replace("\"schemaVersion\":1", "\"schemaVersion\":2");
    assert_eq!(
        parse_definition(&v2, &limits).unwrap_err().code(),
        "unsupportedVersion"
    );
    let node_v2 = a.replace(
        "\"id\":\"surf\",\"version\":1",
        "\"id\":\"surf\",\"version\":2",
    );
    assert!(parse_definition(&node_v2, &limits).is_err());

    // Non-finite numbers (1e999 overflows f64) refuse whole.
    let overflow = a.replace(
        "\"value\":100,\"unit\":\"px\"}}]",
        "\"value\":1e999,\"unit\":\"px\"}}]",
    );
    assert!(parse_definition(&overflow, &limits).is_err());

    // Serialized size limit.
    let tight = Limits {
        max_definition_bytes: 16,
        ..Default::default()
    };
    assert_eq!(
        parse_definition(a, &tight).unwrap_err().code(),
        "resourceLimit"
    );
}

// spectra-scenario: creation-modules / Parameter constraints survive composition
#[test]
fn parameter_constraints_survive_composition() {
    let limits = Limits::default();
    let base = || {
        parse_definition(
            r#"{"schemaVersion":1,"parameters":[{"id":"w","ty":{"kind":"surfaceDimension","min":1,"max":4096},"default":{"kind":"scalar","value":100,"unit":"px"}}],"surfaces":[{"id":"tile","width":{"kind":"parameter","parameterId":"w"},"height":{"kind":"literal","value":100}}],"nodes":[{"kind":"surface.input","id":"surf","version":1,"surfaceId":"tile"},{"kind":"shape.rectangle","id":"rect","version":1,"surfaceId":"tile","inputs":{"surface":{"kind":"nodeOutput","node":"surf","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"literalScalar","value":100,"unit":"px"},"height":{"kind":"literalScalar","value":100,"unit":"px"},"fill":{"kind":"literalColor","rgba":[1,0,0,1]}}}],"outputs":[{"id":"pic","node":"rect","port":"value","ty":{"kind":"picture","surfaceId":"tile"}}]}"#,
            &limits,
        )
        .unwrap()
    };
    let ok = validate_definition(&base(), &BTreeMap::new(), &limits).unwrap();
    assert_eq!(ok.closure_digests.len(), 1);

    // Width 0 and 1.5 refuse, even though only the *default* is a dimension.
    for bad in [0.0, 1.5, -3.0, 4097.0] {
        let mut def = base();
        def.surfaces[0].width = DimSource::Literal { value: bad };
        assert_eq!(
            validate_definition(&def, &BTreeMap::new(), &limits)
                .unwrap_err()
                .code(),
            "invalidValue",
            "surface width {bad} must refuse"
        );
    }
    // 100 inside the configured range is accepted.
    let mut def = base();
    def.surfaces[0].width = DimSource::Literal { value: 100.0 };
    assert!(validate_definition(&def, &BTreeMap::new(), &limits).is_ok());

    // A broader non-integral declared domain refuses even with a valid
    // default, because a binding could pass an illegal override.
    for ty in [
        ParameterType::Scalar {
            unit: Unit::Px,
            integer_only: false,
            min: Some(1.0),
            max: Some(4096.0),
        },
        ParameterType::Scalar {
            unit: Unit::Px,
            integer_only: true,
            min: Some(0.0),
            max: Some(4096.0),
        },
        ParameterType::Scalar {
            unit: Unit::Px,
            integer_only: true,
            min: Some(1.0),
            max: Some(8192.0),
        },
        ParameterType::Scalar {
            unit: Unit::Fraction,
            integer_only: true,
            min: Some(1.0),
            max: Some(100.0),
        },
    ] {
        let mut def = base();
        def.parameters[0].ty = ty;
        assert!(
            validate_definition(&def, &BTreeMap::new(), &limits).is_err(),
            "surface width parameter domain must refuse"
        );
    }
    // A default outside its own declared domain refuses.
    let mut def = base();
    def.parameters[0].default = ParamValue::Scalar {
        value: 1.5,
        unit: Unit::Px,
    };
    assert!(validate_definition(&def, &BTreeMap::new(), &limits).is_err());
    // Contradictory domains refuse.
    let mut def = base();
    def.parameters[0].ty = ParameterType::SurfaceDimension {
        min: 200.0,
        max: 100.0,
    };
    assert!(validate_definition(&def, &BTreeMap::new(), &limits).is_err());
}

// spectra-scenario: creation-modules / Canonical identity / Whole-graph refusal
#[test]
fn whole_graph_refusal_keeps_snapshot_unchanged() {
    // The rectangle example from the spec: negative width, and a fraction
    // binding where px is expected, each refuse the entire graph.
    let limits = Limits::default();
    let def = parse_definition(
        r#"{"schemaVersion":1,"parameters":[],"surfaces":[{"id":"tile","width":{"kind":"literal","value":100},"height":{"kind":"literal","value":100}}],"nodes":[{"kind":"surface.input","id":"surf","version":1,"surfaceId":"tile"},{"kind":"shape.rectangle","id":"rect","version":1,"surfaceId":"tile","inputs":{"surface":{"kind":"nodeOutput","node":"surf","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"literalScalar","value":100,"unit":"px"},"height":{"kind":"literalScalar","value":100,"unit":"px"},"fill":{"kind":"literalColor","rgba":[1,0,0,1]}}}],"outputs":[{"id":"pic","node":"rect","port":"value","ty":{"kind":"picture","surfaceId":"tile"}}]}"#,
        &limits,
    )
    .unwrap();
    let snapshot = def.clone();
    let bad_width = |v: f64, unit: Unit| {
        let mut d = def.clone();
        if let Node::ShapeRectangle { inputs, .. } = &mut d.nodes[1] {
            inputs.insert(
                "width".to_owned(),
                Binding::LiteralScalar { value: v, unit },
            );
        }
        validate_definition(&d, &BTreeMap::new(), &limits).unwrap_err()
    };
    assert_eq!(bad_width(-1.0, Unit::Px).code(), "invalidValue");
    assert_eq!(bad_width(0.5, Unit::Fraction).code(), "typeMismatch");
    assert_eq!(def, snapshot, "validation never mutates the graph");
}

fn scalar_binding(v: f64, unit: Unit) -> Binding {
    Binding::LiteralScalar { value: v, unit }
}
fn param_binding(id: &str) -> Binding {
    Binding::ParameterRef {
        parameter_id: id.to_owned(),
    }
}
fn out_binding(node: &str, port: &str) -> Binding {
    Binding::NodeOutput {
        node: node.to_owned(),
        port: port.to_owned(),
    }
}
fn placement(x: f64, y: f64) -> Placement {
    Placement {
        position_x: x,
        position_y: y,
        pivot_x: 0.0,
        pivot_y: 0.0,
        scale: 1.0,
        rotation_deg: 0.0,
    }
}
fn dim_param(id: &str, default: f64) -> Parameter {
    Parameter {
        id: id.to_owned(),
        ty: ParameterType::SurfaceDimension {
            min: 1.0,
            max: 4096.0,
        },
        default: ParamValue::Scalar {
            value: default,
            unit: Unit::Px,
        },
    }
}

fn tile_def() -> Definition {
    let mut inputs: BTreeMap<String, Binding> = BTreeMap::new();
    inputs.insert("surface".into(), out_binding("surf", "value"));
    inputs.insert("x".into(), scalar_binding(0.0, Unit::Px));
    inputs.insert("y".into(), scalar_binding(0.0, Unit::Px));
    inputs.insert("width".into(), param_binding("w"));
    inputs.insert("height".into(), param_binding("h"));
    inputs.insert("fill".into(), param_binding("c"));
    Definition {
        schema_version: SCHEMA_VERSION,
        parameters: vec![
            dim_param("w", 100.0),
            dim_param("h", 100.0),
            Parameter {
                id: "c".into(),
                ty: ParameterType::Color {},
                default: ParamValue::Color {
                    rgba: [1.0, 0.0, 0.0, 1.0],
                },
            },
        ],
        surfaces: vec![SurfaceDecl {
            id: "tile".into(),
            width: DimSource::Parameter {
                parameter_id: "w".into(),
            },
            height: DimSource::Parameter {
                parameter_id: "h".into(),
            },
        }],
        nodes: vec![
            Node::SurfaceInput {
                id: "surf".into(),
                version: 1,
                surface_id: "tile".into(),
            },
            Node::ShapeRectangle {
                id: "rect".into(),
                version: 1,
                surface_id: "tile".into(),
                inputs,
            },
        ],
        outputs: vec![OutputDecl {
            id: "pic".into(),
            node: "rect".into(),
            port: "value".into(),
            ty: OutputType::Picture {
                surface_id: "tile".into(),
            },
        }],
        resources: vec![],
    }
}

fn pair_def(tile_digest: &str, wide_second: bool) -> Definition {
    let defaults = if wide_second { 120.0 } else { 100.0 };
    let mut bindings_a: BTreeMap<String, Binding> = BTreeMap::new();
    bindings_a.insert("w".into(), param_binding("wa"));
    bindings_a.insert("h".into(), param_binding("tileH"));
    let mut bindings_b: BTreeMap<String, Binding> = BTreeMap::new();
    bindings_b.insert("w".into(), param_binding("wb"));
    bindings_b.insert("h".into(), param_binding("tileH"));
    Definition {
        schema_version: SCHEMA_VERSION,
        parameters: vec![
            dim_param("wa", 100.0),
            dim_param("wb", defaults),
            dim_param("tileH", 100.0),
        ],
        surfaces: vec![SurfaceDecl {
            id: "pair".into(),
            width: DimSource::Literal { value: 240.0 },
            height: DimSource::Literal { value: 100.0 },
        }],
        nodes: vec![
            Node::SurfaceInput {
                id: "surf".into(),
                version: 1,
                surface_id: "pair".into(),
            },
            Node::CompoundCall {
                id: "call-a".into(),
                version: 1,
                definition_digest: tile_digest.into(),
                bindings: bindings_a,
            },
            Node::CompoundCall {
                id: "call-b".into(),
                version: 1,
                definition_digest: tile_digest.into(),
                bindings: bindings_b,
            },
            Node::CompositeOrdered {
                id: "comp".into(),
                version: 1,
                surface_id: "pair".into(),
                surface: out_binding("surf", "value"),
                items: vec![
                    CompositeItem {
                        picture: out_binding("call-a", "pic"),
                        placement: placement(0.0, 0.0),
                    },
                    CompositeItem {
                        picture: out_binding("call-b", "pic"),
                        placement: placement(120.0, 0.0),
                    },
                ],
            },
        ],
        outputs: vec![OutputDecl {
            id: "pic".into(),
            node: "comp".into(),
            port: "value".into(),
            ty: OutputType::Picture {
                surface_id: "pair".into(),
            },
        }],
        resources: vec![],
    }
}

// spectra-scenario: creation-modules / Previously unshipped composition
// spectra-scenario: creation-modules / Previously unshipped composition / Explicit child placement
#[test]
fn registered_compound_authoring_and_bounded_closure() {
    let limits = Limits::default();
    let tile = tile_def();
    let tile_digest = tile.digest();
    let pair = pair_def(&tile_digest, false);
    let resolver: BTreeMap<String, Definition> =
        [(tile_digest.clone(), tile.clone())].into_iter().collect();
    let pair_v = validate_definition(&pair, &resolver, &limits).unwrap();
    assert_eq!(pair_v.closure_digests.len(), 2);
    assert_eq!(pair_v.expanded_occurrences, 3, "root + two tile calls");
    assert_eq!(pair_v.max_depth, 1);

    // Third layer: a compound around Pair, no recipe id anywhere.
    let pair_digest = pair.digest();
    let mut bindings: BTreeMap<String, Binding> = BTreeMap::new();
    bindings.insert("wa".into(), scalar_binding(100.0, Unit::Px));
    let third = Definition {
        schema_version: SCHEMA_VERSION,
        parameters: vec![],
        surfaces: vec![SurfaceDecl {
            id: "big".into(),
            width: DimSource::Literal { value: 480.0 },
            height: DimSource::Literal { value: 200.0 },
        }],
        nodes: vec![
            Node::SurfaceInput {
                id: "surf".into(),
                version: 1,
                surface_id: "big".into(),
            },
            Node::CompoundCall {
                id: "inner".into(),
                version: 1,
                definition_digest: pair_digest.clone(),
                bindings,
            },
            Node::CompositeOrdered {
                id: "comp".into(),
                version: 1,
                surface_id: "big".into(),
                surface: out_binding("surf", "value"),
                items: vec![CompositeItem {
                    picture: out_binding("inner", "pic"),
                    placement: placement(0.0, 0.0),
                }],
            },
        ],
        outputs: vec![OutputDecl {
            id: "pic".into(),
            node: "comp".into(),
            port: "value".into(),
            ty: OutputType::Picture {
                surface_id: "big".into(),
            },
        }],
        resources: vec![],
    };
    let mut resolver3 = resolver.clone();
    resolver3.insert(pair_digest.clone(), pair.clone());
    let third_v = validate_definition(&third, &resolver3, &limits).unwrap();
    assert_eq!(third_v.closure_digests.len(), 3);
    assert_eq!(third_v.expanded_occurrences, 4, "root + pair + two tiles");
    assert_eq!(third_v.max_depth, 2);

    // Missing pinned dependency refuses with its own diagnostic.
    assert_eq!(
        validate_definition(&pair, &BTreeMap::new(), &limits)
            .unwrap_err()
            .code(),
        "missingDependency"
    );

    // Space/unit/type negatives.
    let mut bad_item = pair.clone();
    if let Some(Node::CompositeOrdered { items, .. }) = bad_item
        .nodes
        .iter_mut()
        .find(|n| matches!(n, Node::CompositeOrdered { .. }))
    {
        items[0].picture = scalar_binding(3.0, Unit::Px);
    }
    assert_eq!(
        validate_definition(&bad_item, &resolver, &limits)
            .unwrap_err()
            .code(),
        "typeMismatch"
    );

    // Re-exporting a child picture as if it were the pair surface refuses.
    let mut bad_out = pair.clone();
    bad_out.outputs[0] = OutputDecl {
        id: "pic".into(),
        node: "call-a".into(),
        port: "value".into(),
        ty: OutputType::Picture {
            surface_id: "pair".into(),
        },
    };
    bad_out.outputs[0].port = "pic".into();
    assert_eq!(
        validate_definition(&bad_out, &resolver, &limits)
            .unwrap_err()
            .code(),
        "typeMismatch"
    );

    // Substitution negatives: 0, fraction unit, and a broad non-integral
    // parent domain forwarded into a surface-dimension parameter.
    let mut bad_sub = pair.clone();
    if let Some(Node::CompoundCall { bindings, .. }) =
        bad_sub.nodes.iter_mut().find(|n| n.id() == "call-a")
    {
        bindings.insert("w".into(), scalar_binding(0.0, Unit::Px));
    }
    assert!(validate_definition(&bad_sub, &resolver, &limits).is_err());
    let mut bad_unit = pair.clone();
    if let Some(Node::CompoundCall { bindings, .. }) =
        bad_unit.nodes.iter_mut().find(|n| n.id() == "call-a")
    {
        bindings.insert("w".into(), scalar_binding(0.5, Unit::Fraction));
    }
    assert_eq!(
        validate_definition(&bad_unit, &resolver, &limits)
            .unwrap_err()
            .code(),
        "invalidValue"
    );
    let mut broad = pair.clone();
    broad.parameters[0].ty = ParameterType::Scalar {
        unit: Unit::Px,
        integer_only: false,
        min: Some(1.0),
        max: Some(4096.0),
    };
    assert_eq!(
        validate_definition(&broad, &resolver, &limits)
            .unwrap_err()
            .code(),
        "typeMismatch"
    );
}

// spectra-scenario: creation-modules / Repeated definition has distinct surfaces
#[test]
fn repeated_definition_has_distinct_surfaces() {
    let limits = Limits::default();
    let tile = tile_def();
    let tile_digest = tile.digest();
    let pair = pair_def(&tile_digest, true);
    let resolver: BTreeMap<String, Definition> =
        [(tile_digest.clone(), tile)].into_iter().collect();
    let pair_digest = pair.digest();
    let surfaces = qualified_surfaces(&pair, &resolver, &limits).unwrap();
    let a = surfaces.get(&format!("{pair_digest}/call-a/tile")).unwrap();
    let b = surfaces.get(&format!("{pair_digest}/call-b/tile")).unwrap();
    assert_ne!(a.identity, b.identity, "same Tile, different call paths");
    assert_eq!(a.width, Some(100.0));
    assert_eq!(b.width, Some(120.0), "parameters substitute per call");
    let own = surfaces.get(&format!("{pair_digest}/pair")).unwrap();
    assert_eq!((own.width, own.height), (Some(240.0), Some(100.0)));
    // Deterministic: the same graph qualifies the same way again.
    assert_eq!(
        surfaces,
        qualified_surfaces(&pair, &resolver, &limits).unwrap()
    );
    // A cross-child surface connection without placement refuses: bind a
    // call's picture into a rectangle surface port of the pair surface.
    let mut bad = pair.clone();
    bad.nodes.push(Node::ShapeRectangle {
        id: "badrect".into(),
        version: 1,
        surface_id: "pair".into(),
        inputs: [
            ("surface".into(), out_binding("call-a", "pic")),
            ("x".into(), scalar_binding(0.0, Unit::Px)),
            ("y".into(), scalar_binding(0.0, Unit::Px)),
            ("width".into(), scalar_binding(10.0, Unit::Px)),
            ("height".into(), scalar_binding(10.0, Unit::Px)),
            (
                "fill".into(),
                Binding::LiteralColor {
                    rgba: [0.0, 0.0, 0.0, 1.0],
                },
            ),
        ]
        .into_iter()
        .collect(),
    });
    assert_eq!(
        validate_definition(&bad, &resolver, &limits)
            .unwrap_err()
            .code(),
        "typeMismatch"
    );
}

fn chain_def(prev_digest: &str, surface: &str, call_id: &str) -> Definition {
    Definition {
        schema_version: SCHEMA_VERSION,
        parameters: vec![],
        surfaces: vec![SurfaceDecl {
            id: surface.into(),
            width: DimSource::Literal { value: 10.0 },
            height: DimSource::Literal { value: 10.0 },
        }],
        nodes: vec![
            Node::SurfaceInput {
                id: "surf".into(),
                version: 1,
                surface_id: surface.into(),
            },
            Node::CompoundCall {
                id: call_id.into(),
                version: 1,
                definition_digest: prev_digest.into(),
                bindings: BTreeMap::new(),
            },
            Node::CompositeOrdered {
                id: "comp".into(),
                version: 1,
                surface_id: surface.into(),
                surface: out_binding("surf", "value"),
                items: vec![CompositeItem {
                    picture: out_binding(call_id, "pic"),
                    placement: placement(0.0, 0.0),
                }],
            },
        ],
        outputs: vec![OutputDecl {
            id: "pic".into(),
            node: "comp".into(),
            port: "value".into(),
            ty: OutputType::Picture {
                surface_id: surface.into(),
            },
        }],
        resources: vec![],
    }
}

fn double_def(prev_digest: &str, surface: &str) -> Definition {
    let mut d = chain_def(prev_digest, surface, "call-a");
    d.nodes.push(Node::CompoundCall {
        id: "call-b".into(),
        version: 1,
        definition_digest: prev_digest.into(),
        bindings: BTreeMap::new(),
    });
    if let Some(Node::CompositeOrdered { items, .. }) = d
        .nodes
        .iter_mut()
        .find(|n| matches!(n, Node::CompositeOrdered { .. }))
    {
        items.push(CompositeItem {
            picture: out_binding("call-b", "pic"),
            placement: placement(10.0, 0.0),
        });
    }
    d
}

// spectra-scenario: creation-modules / Expansion is not uniqueness
#[test]
fn module_dag_limits() {
    let limits = Limits::default();
    let tile = tile_def();
    let tile_digest = tile.digest();
    // Diamond: C -> B x2 -> Tile x4 occurrences, 3 unique definitions.
    let b = double_def(&tile_digest, "b");
    let b_digest = b.digest();
    let c = double_def(&b_digest, "c");
    let resolver: BTreeMap<String, Definition> = [
        (tile_digest.clone(), tile.clone()),
        (b_digest.clone(), b.clone()),
    ]
    .into_iter()
    .collect();
    let v = validate_definition(&c, &resolver, &limits).unwrap();
    assert_eq!(v.closure_digests.len(), 3, "unique definitions");
    assert_eq!(
        v.expanded_occurrences, 7,
        "1 + 2 + 4 occurrences: diamond is not a cycle"
    );
    let tight = Limits {
        max_expanded_occurrences: 6,
        ..Default::default()
    };
    assert_eq!(
        validate_definition(&c, &resolver, &tight)
            .unwrap_err()
            .code(),
        "resourceLimit"
    );

    // Bomb: 6 doubling levels, only 7 unique definitions, 127 occurrences.
    let mut defs: BTreeMap<String, Definition> = resolver.clone();
    let mut prev_digest = b_digest.clone();
    let mut last = c.clone();
    for level in 0..4 {
        let surface = format!("lvl{level}");
        let next = double_def(&prev_digest, &surface);
        prev_digest = next.digest();
        defs.insert(prev_digest.clone(), next.clone());
        last = next;
    }
    let bomb_limits = Limits {
        max_expanded_occurrences: 32,
        ..Default::default()
    };
    assert_eq!(
        validate_definition(&last, &defs, &bomb_limits)
            .unwrap_err()
            .code(),
        "resourceLimit"
    );
    // Uniqueness alone would pass: the unique count is far below the cap
    // that the default closure limit imposes.
    let unique_ok = validate_definition(&last, &defs, &limits).unwrap();
    assert!(unique_ok.closure_digests.len() < limits.max_closure_definitions);
    assert!(unique_ok.expanded_occurrences > 32);

    // Depth is its own limit, distinct from both cycle and occurrences.
    let d1 = chain_def(&tile_digest, "d1", "call");
    let d1_digest = d1.digest();
    let d2 = chain_def(&d1_digest, "d2", "call");
    let d2_digest = d2.digest();
    let d3 = chain_def(&d2_digest, "d3", "call");
    let depth_resolver: BTreeMap<String, Definition> = [
        (tile_digest.clone(), tile.clone()),
        (d1_digest.clone(), d1),
        (d2_digest.clone(), d2),
    ]
    .into_iter()
    .collect();
    let depth_limits = Limits {
        max_depth: 2,
        ..Default::default()
    };
    assert_eq!(
        validate_definition(&d3, &depth_resolver, &depth_limits)
            .unwrap_err()
            .code(),
        "resourceLimit"
    );
    assert!(validate_definition(&d3, &depth_resolver, &limits).is_ok());

    // A real back-edge is a cycle even though its "key" digest cannot be
    // a fixed point of both contents.
    let fake_b = "b".repeat(64);
    let a_def = chain_def(&fake_b, "a", "call");
    let a_digest = a_def.digest();
    let b_def = chain_def(&a_digest, "b", "call");
    let cycle_resolver: BTreeMap<String, Definition> =
        [(a_digest.clone(), a_def.clone()), (fake_b.clone(), b_def)]
            .into_iter()
            .collect();
    assert_eq!(
        validate_definition(&a_def, &cycle_resolver, &limits)
            .unwrap_err()
            .code(),
        "cycle"
    );

    // A local node cycle (composite feeding itself through another
    // composite) is a cycle, not a type error and not a pass.
    let mut cyclic = tile_def();
    cyclic.nodes.push(Node::CompositeOrdered {
        id: "comp-a".into(),
        version: 1,
        surface_id: "tile".into(),
        surface: out_binding("surf", "value"),
        items: vec![CompositeItem {
            picture: out_binding("comp-b", "value"),
            placement: placement(0.0, 0.0),
        }],
    });
    cyclic.nodes.push(Node::CompositeOrdered {
        id: "comp-b".into(),
        version: 1,
        surface_id: "tile".into(),
        surface: out_binding("surf", "value"),
        items: vec![CompositeItem {
            picture: out_binding("comp-a", "value"),
            placement: placement(0.0, 0.0),
        }],
    });
    assert_eq!(
        validate_definition(&cyclic, &BTreeMap::new(), &limits)
            .unwrap_err()
            .code(),
        "cycle"
    );
}

fn resource_tile() -> (Definition, FrozenResource) {
    let mut def = tile_def();
    let face = FrozenResource {
        descriptor: ResourceDescriptor {
            id: "font".to_owned(),
            blob_digest: sha256_hex(b"font-bytes"),
            kind: ResourceKind::FontFace,
            packing: Packing::Allowed,
            provenance_url: Some("https://example.invalid/font".to_owned()),
            face_index: Some(2),
            variations: [("wght".to_owned(), 700.0)].into_iter().collect(),
        },
        bytes: b"font-bytes".to_vec(),
    };
    def.resources = vec![face.descriptor.clone()];
    (def, face)
}

// spectra-scenario: creation-modules / Fixed resource identities and non-executable packages
#[test]
fn module_resource_ingest() {
    let limits = Limits::default();
    // Ingest copies bytes: later mutation of the source cannot change the frozen identity.
    let mut source = b"font-bytes".to_vec();
    let face = freeze_resource(
        "font",
        &source,
        ResourceKind::FontFace,
        Packing::Allowed,
        Some(2),
        [("wght".to_owned(), 700.0)].into_iter().collect(),
        Some("https://example.invalid/font".to_owned()),
        &limits,
    )
    .unwrap();
    assert_eq!(face.descriptor.blob_digest, sha256_hex(b"font-bytes"));
    assert_eq!(face.descriptor.face_index, Some(2));
    source[0] = b'X';
    assert_eq!(
        face.bytes, b"font-bytes",
        "frozen bytes are a copy, not a live path"
    );
    // Font face selection is part of identity; a blob carrying one refuses, and vice versa.
    assert!(
        freeze_resource(
            "f",
            b"x",
            ResourceKind::FontFace,
            Packing::Allowed,
            None,
            BTreeMap::new(),
            None,
            &limits
        )
        .is_err()
    );
    assert!(
        freeze_resource(
            "f",
            b"x",
            ResourceKind::Blob,
            Packing::Allowed,
            Some(0),
            BTreeMap::new(),
            None,
            &limits
        )
        .is_err()
    );
    assert!(
        freeze_resource(
            "f",
            b"x",
            ResourceKind::Blob,
            Packing::Allowed,
            None,
            [("wght".to_owned(), 1.0)].into_iter().collect(),
            None,
            &limits
        )
        .is_err()
    );
    // Size limit refuses whole.
    let tight = Limits {
        max_resource_bytes: 4,
        ..Default::default()
    };
    assert_eq!(
        freeze_resource(
            "f",
            b"12345",
            ResourceKind::Blob,
            Packing::Allowed,
            None,
            BTreeMap::new(),
            None,
            &tight
        )
        .unwrap_err()
        .code(),
        "resourceLimit"
    );

    let (def, face) = resource_tile();
    let frozen_map: BTreeMap<String, FrozenResource> =
        [(face.descriptor.blob_digest.clone(), face.clone())]
            .into_iter()
            .collect();
    let package = build_package(&def, &BTreeMap::new(), &frozen_map, &limits).unwrap();
    let parsed = parse_package(&package.text, &limits).unwrap();
    assert_eq!(
        parsed.definition.digest(),
        def.digest(),
        "package round-trip preserves the graph"
    );
    assert_eq!(
        parsed
            .resources
            .get(&face.descriptor.blob_digest)
            .unwrap()
            .bytes,
        b"font-bytes"
    );
    assert_eq!(parsed.definition.resources[0].face_index, Some(2));

    // Packing denied refuses publication packaging.
    let mut denied = face.clone();
    denied.descriptor.packing = Packing::Denied;
    let mut def_denied = def.clone();
    def_denied.resources = vec![denied.descriptor.clone()];
    let denied_map: BTreeMap<String, FrozenResource> =
        [(denied.descriptor.blob_digest.clone(), denied)]
            .into_iter()
            .collect();
    assert_eq!(
        build_package(&def_denied, &BTreeMap::new(), &denied_map, &limits)
            .unwrap_err()
            .code(),
        "scopeViolation"
    );
    // Missing frozen bytes refuse.
    assert_eq!(
        build_package(&def, &BTreeMap::new(), &BTreeMap::new(), &limits)
            .unwrap_err()
            .code(),
        "missingDependency"
    );
    // Tampered blob bytes refuse on parse (digest no longer matches).
    let tampered = package
        .text
        .replacen("666f6e742d6279746573", "666f6e742d6279746574", 1);
    assert_ne!(tampered, package.text);
    assert_eq!(
        parse_package(&tampered, &limits).unwrap_err().code(),
        "assetMismatch"
    );
    // Path traversal in a resource id refuses whole.
    let traversal = package
        .text
        .replacen("\"id\":\"font\"", "\"id\":\"../evil\"", 1);
    assert!(
        parse_package(&traversal, &limits).is_err(),
        "traversal id must refuse, got ok"
    );
    // Unsupported package version and required features refuse whole (Standalone boundary).
    let v2 = package
        .text
        .replacen("\"schemaVersion\":1", "\"schemaVersion\":2", 1);
    assert_eq!(
        parse_package(&v2, &limits).unwrap_err().code(),
        "unsupportedVersion"
    );
    let featured = package.text.replacen(
        "\"requiredFeatures\":[]",
        "\"requiredFeatures\":[\"execution\"]",
        1,
    );
    assert_ne!(featured, package.text);
    assert_eq!(
        parse_package(&featured, &limits).unwrap_err().code(),
        "unsupportedCapability"
    );
    // Duplicate keys and unknown fields refuse the package whole.
    let dup = package.text.replacen(
        "\"schemaVersion\":1",
        "\"schemaVersion\":1,\"schemaVersion\":1",
        1,
    );
    assert_eq!(
        parse_package(&dup, &limits).unwrap_err().code(),
        "duplicateKey"
    );
    let unknown = package.text.replacen(
        "\"schemaVersion\":1",
        "\"schemaVersion\":1,\"executable\":true",
        1,
    );
    assert!(parse_package(&unknown, &limits).is_err());
    // Package size limit refuses.
    let tiny = Limits {
        max_package_bytes: 32,
        ..Default::default()
    };
    assert_eq!(
        parse_package(&package.text, &tiny).unwrap_err().code(),
        "resourceLimit"
    );
    assert_eq!(
        build_package(&def, &BTreeMap::new(), &frozen_map, &tiny)
            .unwrap_err()
            .code(),
        "resourceLimit"
    );
}

// spectra-scenario: creation-modules / Validation-to-publication replacement
// spectra-scenario: creation-modules / Fixed resource identities and non-executable packages
#[test]
fn module_resource_store_and_entries() {
    let limits = Limits::default();
    let font_bytes = b"font-bytes-v1";
    let font_digest = sha256_hex(font_bytes);
    let font_desc = |face: u32, packing: Packing| ResourceDescriptor {
        id: "font".into(),
        blob_digest: font_digest.clone(),
        kind: ResourceKind::FontFace,
        packing,
        provenance_url: Some("https://example.invalid/source".into()),
        face_index: Some(face),
        variations: BTreeMap::from([("wght".into(), 700.0)]),
    };
    let mut store = ResourceStore::new();
    assert_eq!(
        store
            .ingest(font_desc(2, Packing::Allowed), font_bytes, &limits)
            .unwrap(),
        font_digest
    );
    assert!(store.verify(&font_digest));
    // Same blob, different face selection is a different identity claim:
    // silently replacing the stored descriptor would confuse the faces.
    assert_eq!(
        store
            .ingest(font_desc(3, Packing::Allowed), font_bytes, &limits)
            .unwrap_err()
            .code(),
        "assetMismatch"
    );
    assert_eq!(
        store.get(&font_digest).unwrap().descriptor.face_index,
        Some(2)
    );
    // TOCTOU: bytes changed after validation never enter the store.
    assert_eq!(
        store
            .ingest(font_desc(2, Packing::Allowed), b"changed!", &limits)
            .unwrap_err()
            .code(),
        "assetMismatch"
    );
    assert!(store.get(&sha256_hex(b"changed!")).is_none());
    // Provenance text is stored, never dereferenced; malformed text refuses.
    assert_eq!(
        store
            .get(&font_digest)
            .unwrap()
            .descriptor
            .provenance_url
            .as_deref(),
        Some("https://example.invalid/source")
    );
    let mut bad_url = font_desc(1, Packing::Allowed);
    bad_url.provenance_url = Some("not a url".into());
    assert!(store.ingest(bad_url, font_bytes, &limits).is_err());
    // A font with no face, and a blob carrying a face, both refuse.
    let mut no_face = font_desc(0, Packing::Allowed);
    no_face.face_index = None;
    no_face.blob_digest = sha256_hex(b"x");
    assert!(store.ingest(no_face, b"x", &limits).is_err());
    let mut blob_face = font_desc(0, Packing::Allowed);
    blob_face.kind = ResourceKind::Blob;
    blob_face.blob_digest = sha256_hex(b"y");
    assert!(store.ingest(blob_face, b"y", &limits).is_err());
    // Size limit refuses whole.
    let tight = Limits {
        max_resource_bytes: 4,
        ..Default::default()
    };
    assert_eq!(
        store
            .ingest(font_desc(2, Packing::Allowed), font_bytes, &tight)
            .unwrap_err()
            .code(),
        "resourceLimit"
    );
    // White-box tamper of the frozen bytes is detected by re-verification.
    store.by_digest.get_mut(&font_digest).unwrap().bytes[0] = b'X';
    assert!(!store.verify(&font_digest));

    // Package entries: regular files only, no traversal/links/executables.
    let good = vec![
        PackageEntry {
            name: "manifest.json".into(),
            kind: PackageEntryKind::Regular,
            digest: "a".repeat(64),
            size: 10,
        },
        PackageEntry {
            name: "assets/font.bin".into(),
            kind: PackageEntryKind::Regular,
            digest: "b".repeat(64),
            size: 20,
        },
    ];
    assert!(validate_package_entries(&good, &limits).is_ok());
    for bad in [
        PackageEntry {
            name: "../evil".into(),
            kind: PackageEntryKind::Regular,
            digest: "a".repeat(64),
            size: 1,
        },
        PackageEntry {
            name: "/absolute".into(),
            kind: PackageEntryKind::Regular,
            digest: "a".repeat(64),
            size: 1,
        },
        PackageEntry {
            name: "a//b".into(),
            kind: PackageEntryKind::Regular,
            digest: "a".repeat(64),
            size: 1,
        },
        PackageEntry {
            name: "link".into(),
            kind: PackageEntryKind::Symlink,
            digest: "a".repeat(64),
            size: 1,
        },
        PackageEntry {
            name: "dev".into(),
            kind: PackageEntryKind::Device,
            digest: "a".repeat(64),
            size: 1,
        },
        PackageEntry {
            name: "run.sh".into(),
            kind: PackageEntryKind::Regular,
            digest: "a".repeat(64),
            size: 1,
        },
        PackageEntry {
            name: "tool".into(),
            kind: PackageEntryKind::Executable,
            digest: "a".repeat(64),
            size: 1,
        },
    ] {
        assert!(validate_package_entries(&[bad], &limits).is_err());
    }
    let mut dup = good.clone();
    dup.push(good[0].clone());
    assert!(validate_package_entries(&dup, &limits).is_err());
}

fn tile_ops() -> Vec<EditOp> {
    let tile = tile_def();
    vec![
        EditOp::AddParameter(tile.parameters[0].clone()),
        EditOp::AddParameter(tile.parameters[1].clone()),
        EditOp::AddParameter(tile.parameters[2].clone()),
        EditOp::AddSurface(tile.surfaces[0].clone()),
        EditOp::AddNode(tile.nodes[0].clone()),
        EditOp::AddNode(tile.nodes[1].clone()),
        EditOp::AddOutput(tile.outputs[0].clone()),
    ]
}

// spectra-scenario: module-authoring / Incremental creation through an atomic batch
// spectra-scenario: module-authoring / Independent branches
// spectra-scenario: module-authoring / Generic private immutable authoring
// spectra-scenario: creation-modules / Private digest probing
#[test]
fn module_private_snapshots() {
    use crate::authority::Epoch;
    let limits = Limits::default();
    let mut ws = Workspace::new("ws-1", 7, limits.clone());
    let owner = crate::authority::Principal::Owner;
    let worker = crate::authority::Principal::Delegated("w1".into());
    let empty = ws
        .create_draft(&owner, &Definition::empty(), &BTreeMap::new())
        .unwrap();
    assert!(ws.read_draft(&empty, &owner).unwrap().is_empty());

    // One atomic batch builds the whole Tile; the empty draft is intact.
    let tile_handle = ws
        .transform(&owner, &empty, tile_ops(), &BTreeMap::new())
        .unwrap();
    let tile_digest = tile_def().digest();
    assert_eq!(tile_handle.digest, tile_digest);
    assert!(ws.read_draft(&empty, &owner).unwrap().is_empty());
    assert_eq!(ws.read_draft(&tile_handle, &owner).unwrap(), tile_def());

    // A batch leaving the rectangle unbound exposes nothing.
    let mut bad_ops = tile_ops();
    bad_ops.retain(|op| !matches!(op, EditOp::AddNode(n) if n.id() == "rect"));
    let mut incomplete = tile_def();
    incomplete.nodes.retain(|n| n.id() != "rect");
    bad_ops.push(EditOp::AddNode(Node::ShapeRectangle {
        id: "rect".into(),
        version: 1,
        surface_id: "tile".into(),
        inputs: BTreeMap::new(),
    }));
    let before = ws.draft_count();
    assert!(
        ws.transform(&owner, &empty, bad_ops, &BTreeMap::new())
            .is_err()
    );
    assert_eq!(ws.draft_count(), before);
    assert!(ws.read_draft(&empty, &owner).unwrap().is_empty());

    // Independent branches from one snapshot; the original never changes.
    let mut branch = |width: f64| {
        ws.transform(
            &owner,
            &tile_handle,
            vec![EditOp::BindInput {
                node: "rect".into(),
                input: "width".into(),
                binding: scalar_binding(width, Unit::Px),
            }],
            &BTreeMap::new(),
        )
        .unwrap()
    };
    let a = branch(42.0);
    let b = branch(43.0);
    assert_ne!(a.digest, b.digest);
    assert_eq!(ws.read_draft(&tile_handle, &owner).unwrap(), tile_def());

    // Default-deny: no read, no digest-probing oracle.
    assert_eq!(
        ws.read_draft(&tile_handle, &worker).unwrap_err().code(),
        "scopeViolation"
    );
    let probe = ws.read_by_digest(&worker, &tile_digest).unwrap_err();
    let missing = ws.read_by_digest(&worker, &"f".repeat(64)).unwrap_err();
    assert_eq!(probe, missing);
    assert_eq!(probe.code(), "notReadable");

    // Read grant reads but cannot transform or copy.
    ws.share(&tile_handle, &owner, worker.clone(), Access::Read)
        .unwrap();
    assert_eq!(ws.read_draft(&tile_handle, &worker).unwrap(), tile_def());
    assert!(
        ws.transform(&worker, &tile_handle, vec![], &BTreeMap::new())
            .is_err()
    );
    assert!(ws.copy_draft(&tile_handle, &worker, &worker).is_err());

    // Copy grant makes the recipient's own immutable snapshot; the source
    // stays put and the copy carries no further sharing by itself.
    let copier = crate::authority::Principal::Delegated("w2".into());
    ws.share(&tile_handle, &owner, copier.clone(), Access::Copy)
        .unwrap();
    let copy = ws.copy_draft(&tile_handle, &copier, &copier).unwrap();
    assert_eq!(copy.digest, tile_digest);
    assert_eq!(copy.principal, copier);
    ws.set_mutation_grant(copier.clone(), true);
    let moved = ws
        .transform(
            &copier,
            &copy,
            vec![EditOp::BindInput {
                node: "rect".into(),
                input: "width".into(),
                binding: scalar_binding(9.0, Unit::Px),
            }],
            &BTreeMap::new(),
        )
        .unwrap();
    assert_ne!(moved.digest, tile_digest);
    assert_eq!(ws.read_draft(&tile_handle, &owner).unwrap(), tile_def());

    // A forged handle (right seq, wrong digest binding) reads nothing.
    let mut forged = tile_handle.clone();
    forged.digest = "0".repeat(64);
    assert_eq!(
        ws.read_draft(&forged, &owner).unwrap_err().code(),
        "notReadable"
    );
    // An old-epoch handle is sessionChanged, not a silent retry.
    let mut stale = tile_handle.clone();
    stale.epoch = Epoch(6);
    assert_eq!(
        ws.read_draft(&stale, &owner).unwrap_err().code(),
        "sessionChanged"
    );

    // Snapshot quota refuses new drafts whole.
    let small_limits = Limits {
        max_snapshots: 2,
        ..Default::default()
    };
    let mut small = Workspace::new("ws-2", 1, small_limits);
    small
        .create_draft(&owner, &Definition::empty(), &BTreeMap::new())
        .unwrap();
    small
        .create_draft(&owner, &Definition::empty(), &BTreeMap::new())
        .unwrap();
    assert_eq!(
        small
            .create_draft(&owner, &Definition::empty(), &BTreeMap::new())
            .unwrap_err()
            .code(),
        "resourceLimit"
    );

    // TTL expiry removes drafts; the count drops and reads refuse.
    let ttl_limits = Limits {
        ttl_ticks: 10,
        ..Default::default()
    };
    let mut ttl_ws = Workspace::new("ws-3", 1, ttl_limits);
    assert_eq!(ttl_ws.draft_count(), 0);
    let h = ttl_ws
        .create_draft(&owner, &tile_def(), &BTreeMap::new())
        .unwrap();
    ttl_ws.advance_time(11);
    ttl_ws.expire_drafts();
    assert_eq!(ttl_ws.draft_count(), 0);
    assert!(ttl_ws.read_draft(&h, &owner).is_err());
}

fn target(scope: &str, label: &str, audience: Vec<crate::authority::Principal>) -> PublishTarget {
    PublishTarget {
        scope: scope.into(),
        label: label.into(),
        audience: audience.into_iter().collect(),
    }
}
fn owner() -> crate::authority::Principal {
    crate::authority::Principal::Owner
}
fn worker(id: &str) -> crate::authority::Principal {
    crate::authority::Principal::Delegated(id.into())
}

// spectra-scenario: module-authoring / Expired artifacts and mutation grant
// spectra-scenario: module-authoring / Earlier publication does not defeat task revoke
// spectra-scenario: module-authoring / Revoked delivery and saturated data capacity
#[test]
fn module_lifecycle_interleavings() {
    let limits = Limits {
        ttl_ticks: 10,
        ..Default::default()
    };
    let mut ws = Workspace::new("ws-life", 1, limits);
    let w1 = worker("w1");
    ws.set_mutation_grant(w1.clone(), true);
    let handle = ws.create_draft(&w1, &tile_def(), &BTreeMap::new()).unwrap();
    let evidence = ws.validate_draft(&w1, &handle, &BTreeMap::new()).unwrap();
    let tgt = target("team", "tile-v1", vec![owner(), w1.clone()]);
    let receipt = ws
        .publish(
            &w1,
            &handle,
            &evidence,
            &tgt,
            "pub-w1",
            None,
            &BTreeMap::new(),
        )
        .unwrap();
    assert_eq!(receipt.definition_digest, tile_def().digest());

    // Draft expires and the mutation grant is revoked: a matching retry
    // still returns the original minimal receipt from the ledger, and
    // never republishes or re-charges capacity.
    ws.advance_time(11);
    ws.expire_drafts();
    assert_eq!(ws.draft_count(), 0);
    ws.set_mutation_grant(w1.clone(), false);
    let retry = ws
        .publish(
            &w1,
            &handle,
            &evidence,
            &tgt,
            "pub-w1",
            None,
            &BTreeMap::new(),
        )
        .unwrap();
    assert_eq!(retry, receipt);
    assert_eq!(ws.published_count(), 1);
    assert_eq!(ws.operation_outcome(&w1, "pub-w1").unwrap(), receipt);
    // A different intent under the same operation id collides.
    let other = target("team", "tile-v2", vec![owner(), w1.clone()]);
    assert_eq!(
        ws.publish(
            &w1,
            &handle,
            &evidence,
            &other,
            "pub-w1",
            None,
            &BTreeMap::new()
        )
        .unwrap_err()
        .code(),
        "operationCollision"
    );

    // Cancel-before-admission: the operation can never publish later.
    let h2 = ws
        .create_draft(&owner(), &tile_def(), &BTreeMap::new())
        .unwrap();
    let ev2 = ws.validate_draft(&owner(), &h2, &BTreeMap::new()).unwrap();
    ws.cancel_operation(&owner(), "op-x");
    assert_eq!(
        ws.publish(&owner(), &h2, &ev2, &tgt, "op-x", None, &BTreeMap::new())
            .unwrap_err()
            .code(),
        "cancelled"
    );
    assert_eq!(ws.staging_count(), 0);

    // A published while B prepares: revoking the task keeps A, refuses B.
    let b_handle = ws
        .create_draft(&owner(), &tile_def(), &BTreeMap::new())
        .unwrap();
    let b_evidence = ws
        .validate_draft(&owner(), &b_handle, &BTreeMap::new())
        .unwrap();
    let b_target = target("team", "tile-b", vec![owner()]);
    let staging = ws
        .prepare_publish(
            &owner(),
            &b_handle,
            &b_evidence,
            &b_target,
            "pub-b",
            Some("task-1"),
            &BTreeMap::new(),
        )
        .unwrap();
    assert_eq!(ws.staging_count(), 1);
    ws.revoke_task("task-1");
    assert_eq!(
        ws.commit_publish(&owner(), &staging).unwrap_err().code(),
        "cancelled"
    );
    assert_eq!(ws.published_count(), 1, "B never became visible");
    assert!(
        ws.read_published(&owner(), &tile_def().digest()).is_ok(),
        "A remains"
    );
    assert_eq!(
        ws.publish(
            &owner(),
            &b_handle,
            &b_evidence,
            &b_target,
            "pub-c",
            Some("task-1"),
            &BTreeMap::new()
        )
        .unwrap_err()
        .code(),
        "cancelled"
    );

    // Staging expiry is bounded and commits nothing.
    let s2 = ws
        .prepare_publish(
            &owner(),
            &b_handle,
            &b_evidence,
            &target("team", "tile-s", vec![owner()]),
            "pub-s",
            None,
            &BTreeMap::new(),
        )
        .unwrap();
    ws.advance_time(11);
    ws.expire_drafts();
    assert_eq!(ws.staging_count(), 0);
    assert!(ws.commit_publish(&owner(), &s2).is_err());
    assert_eq!(ws.published_count(), 1);

    // Ledger capacity: full refuses new identities, never evicts the
    // retryable one.
    let cap_limits = Limits {
        max_operations: 1,
        ..Default::default()
    };
    let mut cap = Workspace::new("ws-cap", 1, cap_limits);
    let ch = cap
        .create_draft(&owner(), &tile_def(), &BTreeMap::new())
        .unwrap();
    let cev = cap.validate_draft(&owner(), &ch, &BTreeMap::new()).unwrap();
    let ct = target("team", "one", vec![owner()]);
    let crec = cap
        .publish(&owner(), &ch, &cev, &ct, "cap-1", None, &BTreeMap::new())
        .unwrap();
    assert_eq!(
        cap.publish(
            &owner(),
            &ch,
            &cev,
            &target("team", "two", vec![owner()]),
            "cap-2",
            None,
            &BTreeMap::new()
        )
        .unwrap_err()
        .code(),
        "resourceLimit"
    );
    assert_eq!(
        cap.publish(&owner(), &ch, &cev, &ct, "cap-1", None, &BTreeMap::new())
            .unwrap(),
        crec
    );

    // New epoch: old handles and old operation identities are retired,
    // published records persist in the store.
    ws.rotate_epoch(2);
    assert_eq!(
        ws.read_draft(&b_handle, &owner()).unwrap_err().code(),
        "sessionChanged"
    );
    assert_eq!(
        ws.publish(
            &owner(),
            &b_handle,
            &b_evidence,
            &b_target,
            "pub-b",
            None,
            &BTreeMap::new()
        )
        .unwrap_err()
        .code(),
        "sessionChanged"
    );
    assert!(ws.operation_outcome(&owner(), "pub-w1").is_err());
    assert!(ws.read_published(&owner(), &tile_def().digest()).is_ok());
}

// spectra-scenario: module-authoring / Changed validated graph
// spectra-scenario: module-authoring / Private dependency cannot be redistributed by a reader
// spectra-scenario: module-authoring / Unauthorized copied content
// spectra-scenario: module-authoring / Recoverable store failure
// spectra-scenario: module-authoring / Recoverable store failure / Label race
#[test]
fn module_publish_faults() {
    let mut ws = Workspace::new("ws-pub", 1, Limits::default());
    let tile = tile_def();
    let handle = ws.create_draft(&owner(), &tile, &BTreeMap::new()).unwrap();
    let evidence = ws
        .validate_draft(&owner(), &handle, &BTreeMap::new())
        .unwrap();
    let tgt = target("team", "tile", vec![owner()]);

    // Draft B cannot ride draft A's validation identity.
    let b_handle = ws
        .transform(
            &owner(),
            &handle,
            vec![EditOp::BindInput {
                node: "rect".into(),
                input: "width".into(),
                binding: scalar_binding(55.0, Unit::Px),
            }],
            &BTreeMap::new(),
        )
        .unwrap();
    assert_eq!(
        ws.publish(
            &owner(),
            &b_handle,
            &evidence,
            &tgt,
            "pub-ab",
            None,
            &BTreeMap::new()
        )
        .unwrap_err()
        .code(),
        "evidenceMismatch"
    );
    assert_eq!(ws.published_count(), 0);
    // A tampered caller-side fingerprint is equally refused: the server
    // recomputes, there is no trusted "validated" flag.
    let mut forged_evidence = evidence.clone();
    forged_evidence.registry_fingerprint = "0".repeat(64);
    assert_eq!(
        ws.publish(
            &owner(),
            &handle,
            &forged_evidence,
            &tgt,
            "pub-f",
            None,
            &BTreeMap::new()
        )
        .unwrap_err()
        .code(),
        "evidenceMismatch"
    );

    // Recoverable failure before the commit record: nothing visible,
    // staging cleaned, and the same intent may retry successfully.
    ws.set_store_fault(true);
    assert_eq!(
        ws.publish(
            &owner(),
            &handle,
            &evidence,
            &tgt,
            "pub-1",
            None,
            &BTreeMap::new()
        )
        .unwrap_err()
        .code(),
        "storeFault"
    );
    assert_eq!(ws.published_count(), 0);
    assert_eq!(ws.staging_count(), 0);
    assert_eq!(
        ws.read_published_by_label(&owner(), "team", "tile")
            .unwrap_err()
            .code(),
        "notReadable"
    );
    let receipt = ws
        .publish(
            &owner(),
            &handle,
            &evidence,
            &tgt,
            "pub-1",
            None,
            &BTreeMap::new(),
        )
        .unwrap();
    assert_eq!(receipt.definition_digest, tile.digest());

    // Label race: a different digest loses and cannot touch the winner.
    let other_tile = {
        let mut t = tile.clone();
        t.parameters[1].default = ParamValue::Scalar {
            value: 101.0,
            unit: Unit::Px,
        };
        t
    };
    let oh = ws
        .create_draft(&owner(), &other_tile, &BTreeMap::new())
        .unwrap();
    let oev = ws.validate_draft(&owner(), &oh, &BTreeMap::new()).unwrap();
    let wide = target("team", "tile", vec![owner(), worker("mallory")]);
    assert_eq!(
        ws.publish(&owner(), &oh, &oev, &wide, "pub-2", None, &BTreeMap::new())
            .unwrap_err()
            .code(),
        "labelConflict"
    );
    // Same digest + label under a new operation returns its own receipt
    // without broadening the winner's ACL.
    let again = ws
        .publish(
            &owner(),
            &handle,
            &evidence,
            &wide,
            "pub-3",
            None,
            &BTreeMap::new(),
        )
        .unwrap();
    assert_eq!(again.operation_id, "pub-3");
    let record = ws.read_published(&owner(), &tile.digest()).unwrap().clone();
    assert_eq!(record.acl.len(), 1, "ACL must not broaden on dedup");
    assert_eq!(ws.published_count(), 1);

    // Cross-ACL probing: unreadable and unknown digests answer alike.
    let probe = ws
        .read_published(&worker("mallory"), &tile.digest())
        .unwrap_err();
    let unknown = ws
        .read_published(&worker("mallory"), &"e".repeat(64))
        .unwrap_err();
    assert_eq!(probe, unknown);

    // Empty graphs cannot publish.
    let empty_handle = ws
        .create_draft(&owner(), &Definition::empty(), &BTreeMap::new())
        .unwrap();
    let empty_evidence = ws
        .validate_draft(&owner(), &empty_handle, &BTreeMap::new())
        .unwrap();
    assert_eq!(
        ws.publish(
            &owner(),
            &empty_handle,
            &empty_evidence,
            &target("team", "empty", vec![owner()]),
            "pub-empty",
            None,
            &BTreeMap::new()
        )
        .unwrap_err()
        .code(),
        "emptyGraph"
    );

    // Resources gate publication: missing, denied, then tampered bytes.
    let (rtile, face) = resource_tile();
    let digest = face.descriptor.blob_digest.clone();
    let rh = ws.create_draft(&owner(), &rtile, &BTreeMap::new()).unwrap();
    let rev = ws.validate_draft(&owner(), &rh, &BTreeMap::new()).unwrap();
    assert_eq!(
        ws.publish(
            &owner(),
            &rh,
            &rev,
            &target("team", "rtile", vec![owner()]),
            "pub-r1",
            None,
            &BTreeMap::new()
        )
        .unwrap_err()
        .code(),
        "missingDependency"
    );
    let mut denied_face = face.clone();
    denied_face.descriptor.packing = Packing::Denied;
    let mut denied_tile = rtile.clone();
    denied_tile.resources = vec![denied_face.descriptor.clone()];
    ws.resources_mut()
        .ingest(
            denied_face.descriptor.clone(),
            &denied_face.bytes,
            &Limits::default(),
        )
        .unwrap();
    let dh = ws
        .create_draft(&owner(), &denied_tile, &BTreeMap::new())
        .unwrap();
    let dev = ws.validate_draft(&owner(), &dh, &BTreeMap::new()).unwrap();
    assert_eq!(
        ws.publish(
            &owner(),
            &dh,
            &dev,
            &target("team", "rtile-denied", vec![owner()]),
            "pub-r2",
            None,
            &BTreeMap::new()
        )
        .unwrap_err()
        .code(),
        "scopeViolation"
    );
    // NOTE: the allowed descriptor for the same digest conflicts with the
    // frozen denied one; use a fresh workspace for the success path.
    let mut ws2 = Workspace::new("ws-pub2", 1, Limits::default());
    ws2.resources_mut()
        .ingest(face.descriptor.clone(), &face.bytes, &Limits::default())
        .unwrap();
    let rh2 = ws2
        .create_draft(&owner(), &rtile, &BTreeMap::new())
        .unwrap();
    let rev2 = ws2
        .validate_draft(&owner(), &rh2, &BTreeMap::new())
        .unwrap();
    ws2.resources_mut()
        .by_digest
        .get_mut(&digest)
        .unwrap()
        .bytes = b"tampered".to_vec();
    assert_eq!(
        ws2.publish(
            &owner(),
            &rh2,
            &rev2,
            &target("team", "rtile", vec![owner()]),
            "pub-r3",
            None,
            &BTreeMap::new()
        )
        .unwrap_err()
        .code(),
        "assetMismatch"
    );
    assert_eq!(ws2.published_count(), 0);

    // Redistribution: read/use is not redistribution to a new audience.
    let mut ws3 = Workspace::new("ws-pub3", 1, Limits::default());
    let w1 = worker("w1");
    ws3.set_mutation_grant(w1.clone(), true);
    let th = ws3.create_draft(&owner(), &tile, &BTreeMap::new()).unwrap();
    let tev = ws3.validate_draft(&owner(), &th, &BTreeMap::new()).unwrap();
    ws3.publish(
        &owner(),
        &th,
        &tev,
        &target("private", "tile", vec![owner(), w1.clone()]),
        "pub-tile",
        None,
        &BTreeMap::new(),
    )
    .unwrap();
    let pair = pair_def(&tile.digest(), false);
    ws3.set_dependency_rights(
        w1.clone(),
        tile.digest(),
        DependencyRights {
            can_read_use: true,
            redistribute_to: ["private".into()].into_iter().collect(),
        },
    );
    let ph = ws3.create_draft(&w1, &pair, &BTreeMap::new()).unwrap();
    let pev = ws3.validate_draft(&w1, &ph, &BTreeMap::new()).unwrap();
    assert_eq!(
        ws3.publish(
            &w1,
            &ph,
            &pev,
            &target("public", "pair", vec![owner(), w1.clone()]),
            "pub-pair",
            None,
            &BTreeMap::new()
        )
        .unwrap_err()
        .code(),
        "scopeViolation"
    );
    assert_eq!(
        ws3.read_published_by_label(&owner(), "public", "pair")
            .unwrap_err()
            .code(),
        "notReadable"
    );
    ws3.set_dependency_rights(
        w1.clone(),
        tile.digest(),
        DependencyRights {
            can_read_use: true,
            redistribute_to: ["private".into(), "public".into()].into_iter().collect(),
        },
    );
    let prec = ws3
        .publish(
            &w1,
            &ph,
            &pev,
            &target("public", "pair", vec![owner(), w1.clone()]),
            "pub-pair",
            None,
            &BTreeMap::new(),
        )
        .unwrap();
    let record = ws3
        .read_published(&owner(), &prec.definition_digest)
        .unwrap()
        .clone();
    assert!(
        record.closure.contains_key(&tile.digest()),
        "closure pinned in the record"
    );
    // Expiring private drafts never removes the published pin.
    ws3.advance_time(1000);
    ws3.expire_drafts();
    assert!(ws3.read_published(&owner(), &tile.digest()).is_ok());
}

// spectra-scenario: creation-modules / Future capability is not claimed
// spectra-scenario: module-authoring / Thin authorized schemas and delivery
#[test]
fn module_schema_budget() {
    let limits = Limits::default();
    let discovery = discovery_json(&limits);
    assert!(
        discovery.len() < MAX_DISCOVERY_BYTES,
        "discovery {} bytes",
        discovery.len()
    );
    assert!(
        discovery.len() < MAX_TOTAL_TOOLS_BYTES,
        "total tool budget untouched"
    );
    for kind in [
        "literal.scalar",
        "shape.rectangle",
        "composite.ordered",
        "compound.call",
    ] {
        assert!(discovery.contains(kind), "index names {kind} on demand");
        let schema = node_schema(kind).unwrap();
        assert!(schema.len() < MAX_DISCOVERY_BYTES);
        assert!(schema.contains(kind));
    }
    assert!(node_schema("effect.glow").is_err());

    let caps = capabilities();
    assert!(caps.structural_validation && caps.publication);
    assert!(
        !caps.evaluation
            && !caps.preview
            && !caps.render
            && !caps.project_instances
            && !caps.executor
    );

    let tile = tile_def();
    let before = tile.digest();
    let resolver = BTreeMap::new();
    assert_eq!(
        evaluate(&tile, &resolver).unwrap_err().code(),
        "unsupportedCapability"
    );
    assert_eq!(
        preview(&tile, &resolver).unwrap_err().code(),
        "unsupportedCapability"
    );
    assert_eq!(
        render(&tile, &resolver).unwrap_err().code(),
        "unsupportedCapability"
    );
    assert_eq!(
        create_project_instance(&before).unwrap_err().code(),
        "unsupportedCapability"
    );
    assert_eq!(
        tile.digest(),
        before,
        "unavailable operations change nothing"
    );

    // Registry entries are authorable but never executable in M1.
    let index = registry_index();
    assert_eq!(index.len(), 22);
    assert!(index.iter().all(|e| e.authorable && !e.executable));
    // Every kind is at version 1 but those whose first one was replaced.
    let later: Vec<(&str, u32)> = index
        .iter()
        .filter(|e| e.version != 1)
        .map(|e| (e.kind.as_str(), e.version))
        .collect();
    assert_eq!(
        later,
        [
            ("compound.timedCall", 2),
            ("source.video", 3),
            ("scalar.curve", 2),
            ("visibility.window", 2)
        ]
    );
    for (kind, version) in later {
        let schema: serde_json::Value = serde_json::from_str(&node_schema(kind).unwrap()).unwrap();
        assert_eq!(schema["properties"]["version"]["const"], version);
    }
}

#[test]
fn standalone_boundary_and_nested_package_round_trip() {
    let limits = Limits::default();
    let tile = tile_def();
    let pair = pair_def(&tile.digest(), false);
    let resolver: BTreeMap<String, Definition> = [(tile.digest(), tile)].into_iter().collect();
    let package = build_package(&pair, &resolver, &BTreeMap::new(), &limits).unwrap();
    let parsed = parse_package(&package.text, &limits).unwrap();
    assert_eq!(
        parsed.definition.digest(),
        pair.digest(),
        "reopened graph is identical"
    );
    assert!(parsed.closure.contains_key(&tile_digest_of(&pair)));
    assert!(validate_definition(&parsed.definition, &parsed.closure, &limits).is_ok());

    // A document without modules is written exactly as before this
    // kernel existed: no module keys leak into Project documents.
    let settings = crate::doc::DocumentSettings {
        name: "Boundary".into(),
        width: 1920,
        height: 1080,
        rate_num: 30,
        rate_den: 1,
        canvas: [0, 0, 0, 255],
    };
    let editor = crate::Editor::new();
    let doc = editor.to_document(&settings);
    let text = serde_json::to_string(&doc).unwrap();
    assert!(!text.contains("definitionDigest"));
    assert!(!text.contains("creation-module"));
    assert_eq!(
        crate::DOCUMENT_VERSION,
        doc["version"].as_u64().unwrap_or(0)
    );
}

fn tile_digest_of(pair: &Definition) -> String {
    pair.nodes
        .iter()
        .find_map(|n| match n {
            Node::CompoundCall {
                definition_digest, ..
            } => Some(definition_digest.clone()),
            _ => None,
        })
        .unwrap()
}

// spectra-scenario: creation-modules / Parameter constraints survive composition
#[test]
fn nested_positive_guarantee_traces_through_calls() {
    let limits = Limits::default();
    // Inner: one px parameter with a positive declared domain, re-exported.
    let inner = Definition {
        schema_version: SCHEMA_VERSION,
        parameters: vec![Parameter {
            id: "p".into(),
            ty: ParameterType::Scalar {
                unit: Unit::Px,
                integer_only: false,
                min: Some(1.0),
                max: Some(4096.0),
            },
            default: ParamValue::Scalar {
                value: 100.0,
                unit: Unit::Px,
            },
        }],
        surfaces: vec![],
        nodes: vec![Node::ParameterRef {
            id: "pref".into(),
            version: 1,
            parameter_id: "p".into(),
        }],
        outputs: vec![OutputDecl {
            id: "v".into(),
            node: "pref".into(),
            port: "value".into(),
            ty: OutputType::Scalar { unit: Unit::Px },
        }],
        resources: vec![],
    };
    let inner_digest = inner.digest();
    // Mid: forwards its own positive parameter, re-exports the call output.
    let mid = Definition {
        schema_version: SCHEMA_VERSION,
        parameters: vec![Parameter {
            id: "q".into(),
            ty: ParameterType::Scalar {
                unit: Unit::Px,
                integer_only: false,
                min: Some(2.0),
                max: Some(4096.0),
            },
            default: ParamValue::Scalar {
                value: 100.0,
                unit: Unit::Px,
            },
        }],
        surfaces: vec![],
        nodes: vec![Node::CompoundCall {
            id: "call".into(),
            version: 1,
            definition_digest: inner_digest.clone(),
            bindings: [("p".into(), param_binding("q"))].into_iter().collect(),
        }],
        outputs: vec![OutputDecl {
            id: "v".into(),
            node: "call".into(),
            port: "v".into(),
            ty: OutputType::Scalar { unit: Unit::Px },
        }],
        resources: vec![],
    };
    let mid_digest = mid.digest();
    // Outer: a rectangle width bound to Mid's output must inherit the
    // positive guarantee through both calls.
    let mut outer = tile_def();
    outer.nodes.push(Node::CompoundCall {
        id: "midcall".into(),
        version: 1,
        definition_digest: mid_digest.clone(),
        bindings: [("q".into(), scalar_binding(50.0, Unit::Px))]
            .into_iter()
            .collect(),
    });
    if let Some(Node::ShapeRectangle { inputs, .. }) = outer
        .nodes
        .iter_mut()
        .find(|n| matches!(n, Node::ShapeRectangle { .. }))
    {
        inputs.insert("width".into(), out_binding("midcall", "v"));
    }
    let resolver: BTreeMap<String, Definition> = [(inner_digest, inner), (mid_digest, mid)]
        .into_iter()
        .collect();
    assert!(
        validate_definition(&outer, &resolver, &limits).is_ok(),
        "positive guarantee must trace through nested calls"
    );
}

// spectra-scenario: module-authoring / Workspace retry cancellation and terminal identity
#[test]
fn module_commit_rechecks_grant() {
    let mut ws = Workspace::new("ws-recheck", 1, Limits::default());
    let w1 = worker("w1");
    ws.set_mutation_grant(w1.clone(), true);
    let handle = ws.create_draft(&w1, &tile_def(), &BTreeMap::new()).unwrap();
    let evidence = ws.validate_draft(&w1, &handle, &BTreeMap::new()).unwrap();
    let tgt = target("team", "lbl", vec![owner(), w1.clone()]);
    let staging = ws
        .prepare_publish(&w1, &handle, &evidence, &tgt, "c1", None, &BTreeMap::new())
        .unwrap();
    // Revoking the mutation grant between prepare and commit must refuse
    // the commit and publish nothing.
    ws.set_mutation_grant(w1.clone(), false);
    assert_eq!(
        ws.commit_publish(&w1, &staging).unwrap_err().code(),
        "scopeViolation"
    );
    assert_eq!(ws.published_count(), 0);
    assert_eq!(ws.staging_count(), 0, "refused staging is cleaned up");

    // Re-granting lets a fresh prepare+commit land normally.
    ws.set_mutation_grant(w1.clone(), true);
    let staging2 = ws
        .prepare_publish(&w1, &handle, &evidence, &tgt, "c2", None, &BTreeMap::new())
        .unwrap();
    ws.commit_publish(&w1, &staging2).unwrap();
    assert_eq!(ws.published_count(), 1);

    // Cancelling between prepare and commit is honoured at commit and
    // the staging is cleaned up, not left occupying quota.
    let staging3 = ws
        .prepare_publish(
            &w1,
            &handle,
            &evidence,
            &target("team", "lbl2", vec![owner(), w1.clone()]),
            "c3",
            None,
            &BTreeMap::new(),
        )
        .unwrap();
    ws.cancel_operation(&w1, "c3");
    assert_eq!(
        ws.commit_publish(&w1, &staging3).unwrap_err().code(),
        "cancelled"
    );
    assert_eq!(ws.staging_count(), 0);
    assert_eq!(ws.published_count(), 1);
}

// spectra-scenario: module-authoring / Exact atomic publication
#[test]
fn module_republish_same_digest_new_label() {
    let mut ws = Workspace::new("ws-repub", 1, Limits::default());
    let tile = tile_def();
    let handle = ws.create_draft(&owner(), &tile, &BTreeMap::new()).unwrap();
    let evidence = ws
        .validate_draft(&owner(), &handle, &BTreeMap::new())
        .unwrap();
    ws.publish(
        &owner(),
        &handle,
        &evidence,
        &target("team", "L1", vec![owner()]),
        "r1",
        None,
        &BTreeMap::new(),
    )
    .unwrap();
    // Same digest under a new label requesting a wider ACL: the existing
    // record (digest, ACL, label, scope) must not change.
    ws.publish(
        &owner(),
        &handle,
        &evidence,
        &target("team", "L2", vec![owner(), worker("mallory")]),
        "r2",
        None,
        &BTreeMap::new(),
    )
    .unwrap();
    let record = ws.read_published(&owner(), &tile.digest()).unwrap().clone();
    assert_eq!(record.acl, [owner()].into_iter().collect::<BTreeSet<_>>());
    assert_eq!(record.label, "L1");
    assert_eq!(record.scope, "team");
    assert_eq!(ws.published_count(), 1);
    assert_eq!(
        ws.read_published(&worker("mallory"), &tile.digest())
            .unwrap_err()
            .code(),
        "notReadable"
    );
    // The new label aliases the same record; ACL checks still apply.
    assert!(ws.read_published_by_label(&owner(), "team", "L2").is_ok());
    assert_eq!(
        ws.read_published_by_label(&worker("mallory"), "team", "L2")
            .unwrap_err()
            .code(),
        "notReadable"
    );
    assert!(ws.read_published_by_label(&owner(), "team", "L1").is_ok());
}

// spectra-scenario: creation-modules / Fixed resource identities and non-executable packages
#[test]
fn module_parse_refuses_denied_packing() {
    let limits = Limits::default();
    let (def, face) = resource_tile();
    let frozen_map: BTreeMap<String, FrozenResource> =
        [(face.descriptor.blob_digest.clone(), face.clone())]
            .into_iter()
            .collect();
    let package = build_package(&def, &BTreeMap::new(), &frozen_map, &limits).unwrap();
    assert!(parse_package(&package.text, &limits).is_ok());
    // A package whose resources declare Denied packing can never be one
    // build_package produces; parsing it whole must refuse.
    let denied = package
        .text
        .replace("\"packing\":\"allowed\"", "\"packing\":\"denied\"");
    assert_ne!(denied, package.text);
    assert_eq!(
        parse_package(&denied, &limits).unwrap_err().code(),
        "scopeViolation"
    );
}

// spectra-scenario: module-authoring / Workspace retry cancellation and terminal identity
#[test]
fn module_cancel_survives_full_ledger() {
    // Ledger capacity 1: already filled by the first publication, so the
    // cancellation of the second operation cannot be recorded in the
    // ledger. The staged commit must still be refused as cancelled.
    let limits = Limits {
        max_operations: 1,
        ..Default::default()
    };
    let mut ws = Workspace::new("ws-full-cancel", 1, limits);
    let handle = ws
        .create_draft(&owner(), &tile_def(), &BTreeMap::new())
        .unwrap();
    let evidence = ws
        .validate_draft(&owner(), &handle, &BTreeMap::new())
        .unwrap();
    ws.publish(
        &owner(),
        &handle,
        &evidence,
        &target("team", "one", vec![owner()]),
        "fill-1",
        None,
        &BTreeMap::new(),
    )
    .unwrap();
    let staging = ws
        .prepare_publish(
            &owner(),
            &handle,
            &evidence,
            &target("team", "two", vec![owner()]),
            "fill-2",
            None,
            &BTreeMap::new(),
        )
        .unwrap();
    ws.cancel_operation(&owner(), "fill-2");
    assert_eq!(
        ws.commit_publish(&owner(), &staging).unwrap_err().code(),
        "cancelled"
    );
    assert_eq!(ws.published_count(), 1);
    assert_eq!(ws.staging_count(), 0);
}

// spectra-scenario: module-authoring / Exact atomic publication
#[test]
fn module_republish_alias_boundaries() {
    let mut ws = Workspace::new("ws-alias", 1, Limits::default());
    let tile = tile_def();
    let handle = ws.create_draft(&owner(), &tile, &BTreeMap::new()).unwrap();
    let evidence = ws
        .validate_draft(&owner(), &handle, &BTreeMap::new())
        .unwrap();
    ws.publish(
        &owner(),
        &handle,
        &evidence,
        &target("team", "L1", vec![owner()]),
        "a1",
        None,
        &BTreeMap::new(),
    )
    .unwrap();
    // Cross-scope alias: record scope/ACL/label stay with the winner.
    ws.publish(
        &owner(),
        &handle,
        &evidence,
        &target("other", "L3", vec![worker("mallory")]),
        "a2",
        None,
        &BTreeMap::new(),
    )
    .unwrap();
    let record = ws.read_published(&owner(), &tile.digest()).unwrap().clone();
    assert_eq!(record.scope, "team");
    assert_eq!(record.label, "L1");
    assert_eq!(record.acl.len(), 1);
    assert!(ws.read_published_by_label(&owner(), "other", "L3").is_ok());
    assert_eq!(
        ws.read_published_by_label(&worker("mallory"), "other", "L3")
            .unwrap_err()
            .code(),
        "notReadable"
    );

    // A delegated caller who authored identical content gets a receipt
    // for the alias publish but no read access the record never granted.
    let w1 = worker("w1");
    ws.set_mutation_grant(w1.clone(), true);
    let whandle = ws.create_draft(&w1, &tile, &BTreeMap::new()).unwrap();
    let wevidence = ws.validate_draft(&w1, &whandle, &BTreeMap::new()).unwrap();
    let receipt = ws
        .publish(
            &w1,
            &whandle,
            &wevidence,
            &target("team", "L4", vec![w1.clone()]),
            "a3",
            None,
            &BTreeMap::new(),
        )
        .unwrap();
    assert_eq!(receipt.definition_digest, tile.digest());
    assert_eq!(
        ws.read_published(&w1, &tile.digest()).unwrap_err().code(),
        "notReadable",
        "alias publish must not widen or grant ACL"
    );
    assert_eq!(ws.published_count(), 1);
}

// spectra-scenario: creation-modules / Fixed resource identities and non-executable packages
#[test]
fn module_parse_cross_checks_resources() {
    let limits = Limits::default();
    let (rtile, face) = resource_tile();
    let frozen_map: BTreeMap<String, FrozenResource> =
        [(face.descriptor.blob_digest.clone(), face.clone())]
            .into_iter()
            .collect();
    // Closure resource: Pair over the resource tile.
    let pair = pair_def(&rtile.digest(), false);
    let resolver: BTreeMap<String, Definition> =
        [(rtile.digest(), rtile.clone())].into_iter().collect();
    let package = build_package(&pair, &resolver, &frozen_map, &limits).unwrap();
    assert!(parse_package(&package.text, &limits).is_ok());

    let mutate = |f: &dyn Fn(&mut serde_json::Value)| {
        let mut value: serde_json::Value = serde_json::from_str(&package.text).unwrap();
        f(&mut value);
        serde_json::to_string(&value).unwrap()
    };
    // Missing frozen entry for a closure-claimed resource refuses.
    let missing = mutate(&|v| {
        v["resources"] = serde_json::json!([]);
    });
    assert_eq!(
        parse_package(&missing, &limits).unwrap_err().code(),
        "missingDependency"
    );
    // Entry descriptor differing from the definition claim refuses.
    let mismatched = mutate(&|v| {
        v["resources"][0]["descriptor"]["faceIndex"] = serde_json::json!(9);
    });
    assert_eq!(
        parse_package(&mismatched, &limits).unwrap_err().code(),
        "assetMismatch"
    );
}

/// A definition with one `side` x `side` surface and nothing else drawn.
fn surface_def(surface_id: &str, side: f64) -> Definition {
    Definition {
        schema_version: SCHEMA_VERSION,
        parameters: vec![],
        surfaces: vec![SurfaceDecl {
            id: surface_id.into(),
            width: DimSource::Literal { value: side },
            height: DimSource::Literal { value: side },
        }],
        nodes: vec![Node::SurfaceInput {
            id: "surf".into(),
            version: 1,
            surface_id: surface_id.into(),
        }],
        outputs: vec![OutputDecl {
            id: "out".into(),
            node: "surf".into(),
            port: "value".into(),
            ty: OutputType::SurfaceRef {
                surface_id: surface_id.into(),
            },
        }],
        resources: vec![],
    }
}

// spectra-scenario: creation-modules / Repeated definition has distinct surfaces
#[test]
fn qualified_surfaces_stay_distinct_when_ids_contain_slashes() {
    // Call `a` owns surface `b/s`, call `a/b` owns surface `s`.
    let near = surface_def("b/s", 10.0);
    let far = surface_def("s", 20.0);
    let mut root = surface_def("stage", 400.0);
    for (id, child) in [("a", &near), ("a/b", &far)] {
        root.nodes.push(Node::CompoundCall {
            id: id.into(),
            version: 1,
            definition_digest: child.digest(),
            bindings: BTreeMap::new(),
        });
    }
    let resolver: BTreeMap<String, Definition> = [near, far]
        .into_iter()
        .map(|def| (def.digest(), def))
        .collect();
    let surfaces = qualified_surfaces(&root, &resolver, &Limits::default()).unwrap();
    let mut widths: Vec<f64> = surfaces.values().filter_map(|s| s.width).collect();
    widths.sort_by(f64::total_cmp);
    assert_eq!(widths, [10.0, 20.0, 400.0]);
}

// spectra-scenario: creation-modules / Canonical identity
#[test]
fn package_reopen_keeps_every_float_bit() {
    let limits = Limits::default();
    // 3/255 is a double that a fast decimal parse misses by one ulp.
    let mut tile = tile_def();
    if let Node::ShapeRectangle { inputs, .. } = &mut tile.nodes[1] {
        inputs.insert(
            "fill".into(),
            Binding::LiteralColor {
                rgba: [3.0 / 255.0, 0.0, 0.0, 1.0],
            },
        );
    }
    let tile_digest = tile.digest();
    let pair = pair_def(&tile_digest, false);
    let none = BTreeMap::new();
    let alone = build_package(&tile, &none, &BTreeMap::new(), &limits).unwrap();
    let resolver: BTreeMap<String, Definition> =
        [(tile_digest.clone(), tile)].into_iter().collect();
    let nested = build_package(&pair, &resolver, &BTreeMap::new(), &limits).unwrap();
    assert_eq!(
        (
            parse_package(&alone.text, &limits).map(|p| p.definition.digest()),
            parse_package(&nested.text, &limits).map(|p| p.closure.contains_key(&tile_digest)),
        ),
        (Ok(tile_digest.clone()), Ok(true))
    );
}

// spectra-scenario: creation-modules / Canonical identity
#[test]
fn canonical_digest_goldens_cover_every_node_kind() {
    let limits = Limits::default();
    let golden = |text: &str| {
        let def = parse_definition(text, &limits).unwrap();
        (def.canonical_bytes().len(), def.digest())
    };
    // Digests were computed by a separate implementation of the encoding,
    // so a change to the field order, tags or number format shows here.
    let tile = r#"{"schemaVersion":1,"parameters":[{"id":"w","ty":{"kind":"surfaceDimension","min":1,"max":4096},"default":{"kind":"scalar","value":100,"unit":"px"}}],"surfaces":[{"id":"tile","width":{"kind":"parameter","parameterId":"w"},"height":{"kind":"literal","value":100}}],"nodes":[{"kind":"surface.input","id":"surf","version":1,"surfaceId":"tile"},{"kind":"shape.rectangle","id":"rect","version":1,"surfaceId":"tile","inputs":{"surface":{"kind":"nodeOutput","node":"surf","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"parameterRef","parameterId":"w"},"height":{"kind":"literalScalar","value":100,"unit":"px"},"fill":{"kind":"literalColor","rgba":[1,0,0,1]}}}],"outputs":[{"id":"pic","node":"rect","port":"value","ty":{"kind":"picture","surfaceId":"tile"}}]}"#;
    let tile_digest = "82dd7fd51b0796ac0f88440c0609a80be8118468118939bbadfacd3f09df1a82";
    assert_eq!(golden(tile), (466, tile_digest.to_owned()));

    // Two calls of that Tile composited in order, plus a loose scalar.
    let pair = r#"{"schemaVersion":1,"surfaces":[{"id":"stage","width":{"kind":"literal","value":400},"height":{"kind":"literal","value":100}}],"nodes":[{"kind":"surface.input","id":"ssurf","version":1,"surfaceId":"stage"},{"kind":"compound.call","id":"callA","version":1,"definitionDigest":"TILE","bindings":{"w":{"kind":"literalScalar","value":120,"unit":"px"}}},{"kind":"compound.call","id":"callB","version":1,"definitionDigest":"TILE","bindings":{"w":{"kind":"literalScalar","value":60,"unit":"px"}}},{"kind":"composite.ordered","id":"comp","version":1,"surfaceId":"stage","surface":{"kind":"nodeOutput","node":"ssurf","port":"value"},"items":[{"picture":{"kind":"nodeOutput","node":"callA","port":"pic"},"placement":{"positionX":0,"positionY":0,"pivotX":0,"pivotY":0,"scale":1,"rotationDeg":0}},{"picture":{"kind":"nodeOutput","node":"callB","port":"pic"},"placement":{"positionX":120,"positionY":0,"pivotX":0,"pivotY":0,"scale":1,"rotationDeg":0}}]},{"kind":"literal.scalar","id":"orphan","version":1,"value":3,"unit":"unitless"}],"outputs":[{"id":"pic","node":"comp","port":"value","ty":{"kind":"picture","surfaceId":"stage"}}]}"#
        .replace("TILE", tile_digest);
    assert_eq!(
        golden(&pair),
        (
            761,
            "676ae3c8672428b3a057bc55d7a6b23a46fc4de87b65ff1151566ba03844cf56".to_owned()
        )
    );

    // The same graph with the two kinds neither golden has yet; the
    // rectangle is pinned by the Tile above.
    let rest = pair
        .replace(
            r#"{"schemaVersion":1,"#,
            r#"{"schemaVersion":1,"parameters":[{"id":"k","ty":{"kind":"scalar","unit":"px","integerOnly":false,"min":1,"max":10},"default":{"kind":"scalar","value":2,"unit":"px"}}],"#,
        )
        .replace(
            r#""nodes":["#,
            r#""nodes":[{"kind":"literal.color","id":"col","version":1,"rgba":[0.25,0.5,0.75,1]},{"kind":"parameter.ref","id":"pk","version":1,"parameterId":"k"},"#,
        );
    let kinds: BTreeSet<String> = [tile, rest.as_str()]
        .iter()
        .flat_map(|text| parse_definition(text, &limits).unwrap().nodes)
        .map(|node| node.kind_name().to_owned())
        .collect();
    assert_eq!(kinds.len(), 7, "the goldens together cover {kinds:?}");
    assert_eq!(
        golden(&rest),
        (
            913,
            "52cd354b3ddec463432c5d086830b1afcefa9df8759e1e01416c710099d1f2cf".to_owned()
        )
    );
}

// spectra-scenario: creation-modules / Canonical identity
#[test]
fn canonical_digest_golden_covers_every_declared_type() {
    let limits = Limits::default();
    // Every parameter type, default value and output type, with a bound
    // absent on either side. The digest was computed by the same separate
    // implementation as the node goldens, not taken from this one.
    let text = r#"{"schemaVersion":1,"parameters":[{"id":"side","ty":{"kind":"surfaceDimension","min":1,"max":4096},"default":{"kind":"scalar","value":64,"unit":"px"}},{"id":"tint","ty":{"kind":"color"},"default":{"kind":"color","rgba":[0.25,0.5,0.75,1]}},{"id":"turn","ty":{"kind":"scalar","unit":"deg","integerOnly":true,"min":null,"max":360},"default":{"kind":"scalar","value":-90,"unit":"deg"}},{"id":"share","ty":{"kind":"scalar","unit":"fraction","integerOnly":false,"min":0,"max":null},"default":{"kind":"scalar","value":0.5,"unit":"fraction"}}],"surfaces":[{"id":"card","width":{"kind":"parameter","parameterId":"side"},"height":{"kind":"literal","value":48}}],"nodes":[{"kind":"surface.input","id":"surf","version":1,"surfaceId":"card"},{"kind":"parameter.ref","id":"angle","version":1,"parameterId":"turn"},{"kind":"parameter.ref","id":"paint","version":1,"parameterId":"tint"},{"kind":"shape.rectangle","id":"rect","version":1,"surfaceId":"card","inputs":{"surface":{"kind":"nodeOutput","node":"surf","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"parameterRef","parameterId":"side"},"height":{"kind":"literalScalar","value":48,"unit":"px"},"fill":{"kind":"parameterRef","parameterId":"tint"}}}],"outputs":[{"id":"number","node":"angle","port":"value","ty":{"kind":"scalar","unit":"deg"}},{"id":"colour","node":"paint","port":"value","ty":{"kind":"color"}},{"id":"pic","node":"rect","port":"value","ty":{"kind":"picture","surfaceId":"card"}},{"id":"canvas","node":"surf","port":"value","ty":{"kind":"surfaceRef","surfaceId":"card"}}]}"#;
    let def = parse_definition(text, &limits).unwrap();
    assert!(validate_definition(&def, &BTreeMap::new(), &limits).is_ok());
    let kinds = (
        distinct(def.parameters.iter().map(|p| &p.ty)),
        distinct(def.parameters.iter().map(|p| &p.default)),
        distinct(def.outputs.iter().map(|o| &o.ty)),
    );
    assert_eq!(kinds, (3, 2, 4), "parameter types, values and outputs");
    assert_eq!(
        (def.canonical_bytes().len(), def.digest()),
        (
            807,
            "a837cec5e296ccdfb0cddb1ade6f70c8aaa6c1720a5cf274f83639047f397900".to_owned()
        )
    );
}

/// How many different variants of an enum `values` holds.
fn distinct<'a, T: 'a>(values: impl Iterator<Item = &'a T>) -> usize {
    values
        .map(std::mem::discriminant)
        .collect::<std::collections::HashSet<_>>()
        .len()
}
