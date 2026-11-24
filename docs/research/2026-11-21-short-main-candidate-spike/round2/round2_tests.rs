#[test]
fn round2_prototype_duplicate_history_and_disk() {
 for original in ["text","layer","video"] {
  let mut e=fixture(true);
  e.apply(Command::SetClipSpeed{clip_id:"main".into(),speed:2.0,ripple:true}).unwrap();
  let original_clip=e.project().active().clip(original).unwrap().clone();
  let mut source_id=original.to_owned();let mut ids=Vec::new();
  for iteration in 0..3 {
   let before=e.to_document(&settings());
   let source=e.project().active().clip(&source_id).unwrap().clone();
   let id=e.apply(Command::PrototypeDuplicateShort{source_id:source_id.clone()}).unwrap().created_id.unwrap();
   assert_ne!(id,source_id);assert!(!ids.contains(&id));
   let copied=e.project().active().clip(&id).unwrap().clone();
   assert_eq!(e.project().active().clip(&source_id).unwrap(),&source);
   assert_eq!(e.project().active().clip(original).unwrap(),&original_clip);
   assert_eq!(copied.duration,source.duration);assert_eq!(copied.extra,source.extra);
   assert_eq!(copied.start,source.start+source.duration);
   assert!(e.project().active().is_free(&copied.track_id,copied.start,copied.duration,&[&id]));
   let mut expected=source.clone();expected.id=id.clone();expected.start=copied.start;assert_eq!(copied,expected);
   if copied.kind==ClipKind::Video {let measured=crate::source_map::engine_clip(&copied).source_duration();assert_eq!(measured,crate::source_map::engine_clip(&source).source_duration());assert_eq!(measured,Rational::new(8333,500000));println!("OBS round2 duplicate Video engine source_duration={measured:?} exactly equals source engine coverage");}
   let after=e.to_document(&settings());
   assert!(e.undo());assert!(e.project().active().clip(&id).is_none());assert_eq!(e.to_document(&settings()),before);
   assert!(e.redo());assert_eq!(e.to_document(&settings()),after);
   println!("OBS round2 duplicate kind={original} iteration={iteration} source={source_id} id={id} start={} duration={} rate={}",copied.start,copied.duration,copied.speed);
   source_id=id.clone();ids.push(id);
  }
  e.apply(Command::RemoveClips{clip_ids:vec!["main".into()],ripple:false}).unwrap();
  let doc=e.to_document(&settings());assert_eq!(doc["version"],3);
  let path=std::env::temp_dir().join(format!("round2-{original}-after-main-removal.json"));
  std::fs::write(&path,serde_json::to_vec_pretty(&doc).unwrap()).unwrap();
  let disk=serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();let reopened=Editor::from_document(&disk).unwrap();
  assert!(reopened.project().active().clip("main").is_none());
  for id in ids {let c=reopened.project().active().clip(&id).unwrap();assert_eq!(c,e.project().active().clip(&id).unwrap());assert_eq!(c.duration,1.0/120.0);if c.kind==ClipKind::Video {assert_eq!(crate::source_map::engine_clip(c).source_duration(),crate::source_map::engine_clip(&original_clip).source_duration());}}
 }
}
#[test]
fn round2_prototype_placement_uses_short_gap_and_batch_rollback() {
 let mut e=fixture(true);e.apply(Command::SetClipSpeed{clip_id:"main".into(),speed:2.0,ripple:true}).unwrap();
 let source=e.project().active().clip("text").unwrap().clone();
 // A gap exactly as wide as the short source, too narrow for ordinary minimum.
 let mut obstacle=source.clone();obstacle.id="obstacle".into();obstacle.start=2.0*source.duration;
 e.project_mut().active_mut().clips.push(Arc::new(obstacle));
 let id=e.apply(Command::PrototypeDuplicateShort{source_id:"text".into()}).unwrap().created_id.unwrap();
 let placed=e.project().active().clip(&id).unwrap();assert_eq!(placed.start,source.duration);assert_eq!(placed.duration,source.duration);
 let before=e.to_document(&settings());
 assert!(e.apply(Command::Batch{commands:vec![Command::PrototypeDuplicateShort{source_id:id},Command::PrototypeDuplicateShort{source_id:"next".into()}]}).is_err());
 assert_eq!(e.to_document(&settings()),before);
 println!("OBS round2 exact short gap placement and failed batch state rollback passed");
}
#[test]
fn round2_unmarked_duplicate_control() {
 let mut e=fixture(false);let source=e.project().active().clip("text").unwrap().clone();let before=e.to_document(&settings());
 assert!(e.apply(Command::PrototypeDuplicateShort{source_id:"text".into()}).is_err());assert_eq!(e.to_document(&settings()),before);
 let id=e.apply(Command::AddTextClip{track_id:Some(source.track_id.clone()),above:false,start:source.start+source.duration,style:source.text.clone(),duration:Some(1.0/120.0),offset_y:Some(source.offset_y)}).unwrap().created_id.unwrap();
 e.apply(Command::MatchClip{clip_id:id.clone(),like:Box::new(source)}).unwrap();assert_eq!(e.project().active().clip(&id).unwrap().duration,MIN_CLIP_DURATION);assert_eq!(e.to_document(&settings())["version"],2);
 println!("OBS round2 unmarked special-route rejection; ordinary AddText+Match floor/v2 unchanged");
}
