use super::*;
use concat_project::authority::ScopeGrant;
use concat_project::modules::{Limits, parse_definition};

fn tile() -> Definition {
    parse_definition(
        r#"{"schemaVersion":1,"parameters":[],"surfaces":[{"id":"tile","width":{"kind":"literal","value":100},"height":{"kind":"literal","value":100}}],"nodes":[{"kind":"surface.input","id":"surf","version":1,"surfaceId":"tile"},{"kind":"shape.rectangle","id":"rect","version":1,"surfaceId":"tile","inputs":{"surface":{"kind":"nodeOutput","node":"surf","port":"value"},"x":{"kind":"literalScalar","value":0,"unit":"px"},"y":{"kind":"literalScalar","value":0,"unit":"px"},"width":{"kind":"literalScalar","value":100,"unit":"px"},"height":{"kind":"literalScalar","value":100,"unit":"px"},"fill":{"kind":"literalColor","rgba":[1,0,0,1]}}}],"outputs":[{"id":"pic","node":"rect","port":"value","ty":{"kind":"picture","surfaceId":"tile"}}]}"#,
        &Limits::default(),
    )
    .unwrap()
}

fn service() -> ModuleWorkspaceService {
    ModuleWorkspaceService::new("ws-host", 1, Limits::default())
}

#[test]
fn owner_journey_create_validate_publish_deliver() {
    let mut svc = service();
    let handle = svc.attach(Principal::Owner, ScopeGrant::owner()).unwrap();
    let draft = svc
        .create_draft(&handle, &tile(), &BTreeMap::new())
        .unwrap();
    let evidence = svc
        .validate_draft(&handle, &draft, &BTreeMap::new())
        .unwrap();
    let target = PublishTarget {
        scope: "team".into(),
        label: "tile".into(),
        audience: [Principal::Owner].into_iter().collect(),
    };
    let receipt = svc
        .publish(
            &handle,
            &draft,
            &evidence,
            &target,
            "op-1",
            None,
            &BTreeMap::new(),
        )
        .unwrap();
    assert_eq!(receipt.definition_digest, tile().digest());
    let record = svc.read_published(&handle, &tile().digest()).unwrap();
    assert_eq!(record.label, "tile");
    let delivery = svc.prepare_delivery(&handle, &tile().digest()).unwrap();
    let text = svc.deliver(&handle, &delivery).unwrap();
    let parsed = concat_project::modules::parse_package(&text, &Limits::default()).unwrap();
    assert_eq!(parsed.definition.digest(), tile().digest());
    assert_eq!(svc.deliveries_len(), 0);
}

#[test]
fn delegated_without_entry_is_refused() {
    let mut svc = service();
    // A read-mostly delegated grant with the Submit entry removed.
    let grant = ScopeGrant::over(Vec::<String>::new()).without_entries([EntryPoint::Submit]);
    let handle = svc
        .attach(Principal::Delegated("w1".into()), grant)
        .unwrap();
    assert_eq!(
        svc.create_draft(&handle, &tile(), &BTreeMap::new())
            .unwrap_err()
            .code(),
        "scopeViolation"
    );
    // And without Prepare it cannot validate either.
    let read_only = svc
        .attach(
            Principal::Delegated("w2".into()),
            ScopeGrant::over(Vec::<String>::new())
                .without_entries([EntryPoint::Submit, EntryPoint::Prepare]),
        )
        .unwrap();
    let owner_handle = svc.attach(Principal::Owner, ScopeGrant::owner()).unwrap();
    let draft = svc
        .create_draft(&owner_handle, &tile(), &BTreeMap::new())
        .unwrap();
    assert_eq!(
        svc.validate_draft(&read_only, &draft, &BTreeMap::new())
            .unwrap_err()
            .code(),
        "scopeViolation"
    );
}

#[test]
fn revoked_delivery_is_discarded() {
    let mut svc = service();
    let owner_handle = svc.attach(Principal::Owner, ScopeGrant::owner()).unwrap();
    let worker = Principal::Delegated("w1".into());
    svc.workspace_mut().set_mutation_grant(worker.clone(), true);
    let draft = svc
        .create_draft(&owner_handle, &tile(), &BTreeMap::new())
        .unwrap();
    let evidence = svc
        .validate_draft(&owner_handle, &draft, &BTreeMap::new())
        .unwrap();
    let target = PublishTarget {
        scope: "team".into(),
        label: "tile".into(),
        audience: [Principal::Owner, worker.clone()].into_iter().collect(),
    };
    svc.publish(
        &owner_handle,
        &draft,
        &evidence,
        &target,
        "op-1",
        None,
        &BTreeMap::new(),
    )
    .unwrap();

    let worker_grant = ScopeGrant::over(Vec::<String>::new())
        .with_entries([EntryPoint::Read, EntryPoint::Artifact]);
    let worker_handle = svc.attach(worker.clone(), worker_grant.clone()).unwrap();
    let delivery = svc
        .prepare_delivery(&worker_handle, &tile().digest())
        .unwrap();
    assert_eq!(svc.deliveries_len(), 1);
    // Revoke Artifact after staging: the delivery attempt must refuse
    // and discard the staged content for good.
    svc.set_grant(
        worker.clone(),
        worker_grant.without_entries([EntryPoint::Artifact]),
    );
    assert_eq!(
        svc.deliver(&worker_handle, &delivery).unwrap_err().code(),
        "scopeViolation"
    );
    assert_eq!(svc.deliveries_len(), 0);
    assert!(svc.deliver(&worker_handle, &delivery).is_err());
}

#[test]
fn handle_from_another_instance_is_session_changed() {
    let mut a = service();
    let mut b = service();
    let handle_a = a.attach(Principal::Owner, ScopeGrant::owner()).unwrap();
    let draft_a = a
        .create_draft(&handle_a, &tile(), &BTreeMap::new())
        .unwrap();
    // Same authority name and epoch by construction of the test, but a
    // different service instance: the handle must not validate there.
    assert_eq!(
        b.read_draft(&handle_a, &draft_a).unwrap_err().code(),
        "sessionChanged"
    );
}

/// Three modules, each of one number and of nothing but a call of the one
/// before it. The id of its node is what tells the text of one from another.
fn tower() -> [(&'static str, Definition); 3] {
    let limits = Limits::default();
    let made = |node: String, port: &str| {
        let id = serde_json::from_str::<serde_json::Value>(&node).unwrap()["id"].clone();
        let text = format!(
            r#"{{"schemaVersion":1,"nodes":[{node}],"outputs":[{{"id":"n","node":{id},"port":"{port}","ty":{{"kind":"scalar","unit":"px"}}}}]}}"#
        );
        parse_definition(&text, &limits).unwrap()
    };
    let call = |id: &str, below: &Definition| {
        let digest = below.digest();
        let node = format!(
            r#"{{"kind":"compound.call","id":"{id}","version":1,"definitionDigest":"{digest}","bindings":{{}}}}"#
        );
        made(node, "n")
    };
    let one = r#"{"kind":"literal.scalar","id":"only-a","version":1,"value":1,"unit":"px"}"#;
    let a = made(one.to_owned(), "value");
    let b = call("only-b", &a);
    let c = call("only-c", &b);
    [("only-a", a), ("only-b", b), ("only-c", c)]
}

/// Every publisher and audience of three modules, each calling the one
/// before: whether each is published, and with what code it is not, is what
/// the rule of dependency-rights-v1.md section 2 says, written here again; and nobody
/// is handed a module by any of the three who is not in its own audience.
/// It would pass too if only the nearest module were checked, as that one was
/// published by the same rule, and nothing is published twice here: for both
/// there are tests beside the rule itself.
// spectra-scenario: module-authoring / Private dependency cannot be redistributed by a reader
// spectra-scenario: module-authoring / Wider audience than a dependency allows
#[test]
fn no_choice_of_publishers_and_audiences_passes_a_module_on() {
    let everyone = [
        Principal::Owner,
        Principal::Delegated("w1".into()),
        Principal::Delegated("w2".into()),
    ];
    let tower = tower();
    let digests = tower.each_ref().map(|(_, def)| def.digest());
    // Who publishes, and one bit for each of the audience.
    let choices: Vec<(usize, u8)> = (0..3)
        .flat_map(|who| (0..8).map(move |to| (who, to)))
        .collect();
    let begun = std::time::Instant::now();
    let (mut tried, mut published) = (0, 0);
    for of_a in &choices {
        for of_b in &choices {
            for of_c in &choices {
                let mut svc = service();
                let handles = everyone.each_ref().map(|who| {
                    svc.workspace_mut().set_mutation_grant(who.clone(), true);
                    svc.attach(who.clone(), ScopeGrant::owner()).unwrap()
                });
                // The publisher and audience of each that was published.
                let mut records: [Option<(usize, u8)>; 3] = [None; 3];
                for (level, &(who, to)) in [of_a, of_b, of_c].into_iter().enumerate() {
                    let below = 0..level;
                    let attached = below.clone().filter(|at| records[*at].is_none());
                    let attached: BTreeMap<String, Definition> = attached
                        .map(|at| (digests[at].clone(), tower[at].1.clone()))
                        .collect();
                    let members = everyone.iter().enumerate();
                    let audience = members.filter(|(at, _)| to >> at & 1 == 1);
                    let target = PublishTarget {
                        scope: "team".into(),
                        label: tower[level].0.into(),
                        audience: audience.map(|(_, member)| member.clone()).collect(),
                    };
                    let handle = &handles[who];
                    let made = svc
                        .create_draft(handle, &tower[level].1, &attached)
                        .and_then(|draft| {
                            let evidence = svc.validate_draft(handle, &draft, &attached)?;
                            svc.publish(
                                handle,
                                &draft,
                                &evidence,
                                &target,
                                tower[level].0,
                                None,
                                &attached,
                            )
                        });
                    let made = made.map(|_| ()).map_err(|e| e.code());

                    // Down to the first that is published, which holds all
                    // that is below it.
                    let first = below.clone().rev().find_map(|at| records[at]);
                    let hidden = first.is_some_and(|(_, acl)| outside(acl, who));
                    let own = below.map(|at| records[at]).all(|record| {
                        record.is_some_and(|(publisher, acl)| {
                            publisher == who && !outside(acl, who) && to & !acl == 0
                        })
                    });
                    let expected = match (hidden, own) {
                        (true, _) => Err("missingDependency"),
                        (false, false) => Err("scopeViolation"),
                        (false, true) => Ok(()),
                    };
                    assert_eq!(made, expected, "{level} of {of_a:?} {of_b:?} {of_c:?}");
                    if made.is_ok() {
                        records[level] = Some((who, to));
                    }
                    tried += 1;
                    published += usize::from(made.is_ok());
                }
                for (who, handle) in handles.iter().enumerate() {
                    for (level, digest) in digests.iter().enumerate() {
                        let read = svc.read_published(handle, digest);
                        let allowed = records[level].is_some_and(|(_, acl)| !outside(acl, who));
                        assert_eq!(read.is_ok(), allowed);
                        let staged = svc.prepare_delivery(handle, digest);
                        assert_eq!(staged.is_ok(), allowed);
                        let (Ok(record), Ok(staged)) = (read, staged) else {
                            continue;
                        };
                        let text = svc.deliver(handle, &staged).unwrap();
                        for (at, (id, _)) in tower.iter().enumerate() {
                            let held = record.definition_digest == digests[at]
                                || record.closure.contains_key(&digests[at]);
                            assert_eq!(held, at <= level);
                            assert_eq!(text.contains(id), held);
                            assert!(
                                !held || records[at].is_some_and(|(_, acl)| !outside(acl, who)),
                                "{who} got {at} in {level} of {of_a:?} {of_b:?} {of_c:?}"
                            );
                        }
                    }
                }
            }
        }
    }
    assert_eq!(tried, 3 * 24 * 24 * 24);
    eprintln!("{published} of {tried} published in {:?}", begun.elapsed());
}

/// Whether `acl` leaves `who` out.
fn outside(acl: u8, who: usize) -> bool {
    acl >> who & 1 == 0
}
