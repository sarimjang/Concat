#[cfg(test)] mod candidate_tests {
 use super::*; use crate::editor::Editor; use crate::doc::DocumentSettings; use std::sync::Arc;
 include!("/private/tmp/concat-candidate-spike.2z85kp/round2_tests.rs");
 fn close(a:f64,b:f64){assert!((a-b).abs()<1e-12,"{a} != {b}");}
 fn settings()->DocumentSettings {DocumentSettings{name:"prototype".into(),width:1920,height:1080,rate_num:120,rate_den:1,canvas:[0,0,0,255]}}
 fn fixture(marked:bool)->Editor {
 let mut e=Editor::new();
 let media=e.apply(Command::AddMedia{item:NewMedia{path:"/metadata-only.mp4".into(),name:"fixture".into(),duration:Some(1.0),kind:MediaKind::Video,width:Some(1920),height:Some(1080),frame_rate:Some(120.0),frame_rate_fraction:Some("120/1".into()),video_codec:None,audio_codec:None,has_audio:false,audio_tracks:vec![],origin:None,color_space:Default::default()}}).unwrap().created_id.unwrap();
 let lane=e.project().active().tracks[0].id.clone();
 let upper=e.apply(Command::AddTrack{bottom:false}).unwrap().created_id.unwrap();
 assert_ne!(lane,upper);
 let t=e.project_mut().active_mut();t.clips.clear();t.linkage=true;
 for (id,kind,track,start) in [("main",ClipKind::Video,lane.clone(),0.0),("next",ClipKind::Video,lane,1.0/60.0),("text",ClipKind::Text,upper.clone(),0.0),("layer",ClipKind::Layer,upper.clone(),0.0),("video",ClipKind::Video,upper,0.0)] {
 let mut c=Clip::blank(id,&track,kind,id,start,1.0/60.0);if kind==ClipKind::Video {c.media_id=media.clone();}
 if marked && id=="main" {c.extra.insert("prototypeMain".into(),serde_json::json!(true));c.extra.insert("prototypeTimingPolicy".into(),serde_json::json!("short-carry-v1"));} t.clips.push(Arc::new(c)); }
 e
 }
 fn check(e:&Editor,d:f64,rate:f64){let t=e.project().active();for id in ["main","text","layer","video"] {let c=t.clip(id).unwrap(); close(c.duration,d);close(c.start,0.0);assert!(c.duration>0.0 && c.start+c.duration<=d+1e-12);close(c.clone().tidy().duration,d);if c.kind==ClipKind::Video {close(c.speed,rate);close(c.duration*c.speed,1.0/60.0);let consumed=crate::source_map::engine_clip(c).source_duration();println!("OBS round2 engine source_duration id={id} exact={consumed:?}");let micros=match rate as i64 { 1=>16667, 2=>16666, 4=>16668, _=>panic!("unexpected fixture rate") };assert_eq!(consumed,Rational::new(micros,1_000_000));}println!("OBS candidate id={id} start={} duration={} speed={} source_duration={}",c.start,c.duration,c.speed,c.duration*c.speed);}close(t.clip("next").unwrap().start,d);}
 #[test] fn candidate_real_speed_history_disk_removal(){
 let mut e=fixture(true);e.apply(Command::SetClipSpeed{clip_id:"main".into(),speed:2.0,ripple:true}).unwrap();check(&e,1.0/120.0,2.0);
 assert!(e.undo());check(&e,1.0/60.0,1.0);assert!(e.redo());check(&e,1.0/120.0,2.0);
 e.apply(Command::SetClipSpeed{clip_id:"main".into(),speed:4.0,ripple:true}).unwrap();check(&e,1.0/240.0,4.0);
 let doc=e.to_document(&settings());assert_eq!(doc["version"],3);let path=std::env::temp_dir().join("candidate-document.json");std::fs::write(&path,serde_json::to_vec_pretty(&doc).unwrap()).unwrap();let disk:serde_json::Value=serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();let mut reopened=Editor::from_document(&disk).unwrap();check(&reopened,1.0/240.0,4.0);
 reopened.apply(Command::RemoveClips{clip_ids:vec!["main".into()],ripple:false}).unwrap();let doc=reopened.to_document(&settings());assert_eq!(doc["version"],3);assert_eq!(doc["prototypeRequires"],"short-carry-v1");std::fs::write(&path,serde_json::to_vec(&doc).unwrap()).unwrap();let disk:serde_json::Value=serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();let e=Editor::from_document(&disk).unwrap();assert!(e.project().active().clip("main").is_none());for id in ["text","layer","video"]{close(e.project().active().clip(id).unwrap().duration,1.0/240.0);}println!("OBS main removed: v3 retained and children reopened short");
 }
 #[test] fn candidate_duplicate_characterization(){
 let mut e=fixture(true);e.apply(Command::SetClipSpeed{clip_id:"main".into(),speed:2.0,ripple:true}).unwrap();
 // Exact drawn-Text command sequence from studio/menus.rs::place_copy, not the UI itself.
 let source=e.project().active().clip("text").unwrap().clone();let id=e.apply(Command::AddTextClip{track_id:Some(source.track_id.clone()),above:false,start:source.start+source.duration,style:source.text.clone(),duration:Some(source.duration),offset_y:Some(source.offset_y)}).unwrap().created_id.unwrap();
 e.apply(Command::MatchClip{clip_id:id.clone(),like:Box::new(source)}).unwrap();let c=e.project().active().clip(&id).unwrap();println!("OBS duplicate Text AddTextClip+MatchClip duration={} marker={:?}",c.duration,c.extra.get("prototypeTimingPolicy"));close(c.duration,MIN_CLIP_DURATION);assert!(c.extra.contains_key("prototypeTimingPolicy"));
 assert!(e.undo());assert!(e.redo());let opened=Editor::from_document(&e.to_document(&settings())).unwrap();close(opened.project().active().clip(&id).unwrap().duration,MIN_CLIP_DURATION);
 }
 #[test] fn candidate_ordinary_and_rejections(){
 let mut e=fixture(false);e.apply(Command::SetClipSpeed{clip_id:"main".into(),speed:2.0,ripple:true}).unwrap();let t=e.project().active();for id in ["main","text","layer","video"]{close(t.clip(id).unwrap().duration,MIN_CLIP_DURATION);}assert_eq!(e.to_document(&settings())["version"],2);
 let mut e=fixture(true);let before=e.to_document(&settings());assert!(e.apply(Command::SetClipSpeed{clip_id:"main".into(),speed:MAX_SPEED*2.0,ripple:true}).is_err());assert_eq!(e.to_document(&settings()),before);
 let mut invalid=before.clone();invalid["version"]=serde_json::json!(4);assert!(Editor::from_document(&invalid).is_none());
 for (field,value) in [("prototypeTimingPolicy",serde_json::json!("unknown")),("duration",serde_json::json!(0)),("duration",serde_json::json!(-1))] {let mut bad=before.clone();bad["clips"][0][field]=value;assert!(Editor::from_document(&bad).is_none());}
 let mut bad=before.clone();bad["version"]=serde_json::json!(2);assert!(Editor::from_document(&bad).is_none());
 let main=e.project().active().clip("main").unwrap();let mut after=main.clone();after.duration=1.0/120.0;let map=Retime::new(main,&after);let mut child=e.project().active().clip("video").unwrap().clone();child.speed=MAX_SPEED;assert!(map.carried(&child).is_none());println!("OBS ordinary floor/v2 unchanged; invalid marker/version/duration/speed rejected; out-of-range carried rate remains explicit None");
 }
}
