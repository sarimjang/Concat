#[cfg(test)] mod spike_project {
 use super::*; use crate::editor::Editor; use crate::doc::DocumentSettings; use std::sync::Arc;
 fn settings()->DocumentSettings {DocumentSettings{name:"scratch".into(),width:1920,height:1080,rate_num:120,rate_den:1,canvas:[0,0,0,255]}}
 fn close(a:f64,b:f64){assert!((a-b).abs()<1e-12,"{a:.17} != {b:.17}");}
 #[test] fn spike_injected_retime_and_ordinary_controls(){
  for (label,old,new) in [("injected_future_premise",1.0/60.0,1.0/120.0),("floor_control",1.0/30.0,1.0/60.0),("long_control",1.0,0.5)] {
   for kind in [ClipKind::Text,ClipKind::Layer,ClipKind::Video] {
    let before=Clip::blank("main","main",ClipKind::Video,"main",0.0,old);
    let mut after=before.clone(); after.duration=new; after.speed=2.0; // deliberately bypass tidy for future premise
    let map=Retime::new(&before,&after); close(map.at(old),new); close(map.at(old/2.0),new/2.0);
    let child=Clip::blank("child","upper",kind,"child",0.0,old);
    let c=map.carried(&child).expect("rate-valid carried clip");
    println!("OBS carry {label} kind={kind:?} before={old:.17} after={new:.17} start={:.17} duration={:.17} end={:.17} speed={:.17}",c.start,c.duration,c.start+c.duration,c.speed);
    close(c.duration,new.max(MIN_CLIP_DURATION)); close(c.start,0.0);
    if new<MIN_CLIP_DURATION {assert!(c.start+c.duration>new);} else {close(c.start+c.duration,new);}
    let mut editor=Editor::new(); let timeline=editor.project_mut().active_mut(); timeline.clips.push(Arc::new(child));
    carry(timeline,Some("main"),"main",&map); let via=timeline.clip("child").unwrap(); close(via.duration,c.duration); close(via.start,c.start); close(via.speed,c.speed);
   }
  }
 }
 #[test] fn spike_short_ordinary_tidy_codec_and_history(){
  for kind in [ClipKind::Text,ClipKind::Layer,ClipKind::Video] {
   let mut editor=Editor::new(); let lane=editor.project().active().tracks[0].id.clone();
   let mut raw=Clip::blank("raw",&lane,kind,"raw",0.0,1.0);
   raw.duration=1.0/120.0;
   if kind == ClipKind::Video {raw.media_id=editor.apply(Command::AddMedia{item:crate::commands::NewMedia{path:"/scratch-fixture.mp4".into(),name:"fixture".into(),duration:Some(1.0),kind:MediaKind::Video,width:Some(1920),height:Some(1080),frame_rate:Some(120.0),frame_rate_fraction:Some("120/1".into()),video_codec:Some("h264".into()),audio_codec:None,has_audio:false,audio_tracks:Vec::new(),origin:None,color_space:Default::default()}}).unwrap().created_id.unwrap();}
   let tidied=raw.clone().tidy(); close(tidied.duration,MIN_CLIP_DURATION);
   let encoded=serde_json::to_string(&raw).unwrap(); let decoded:Clip=serde_json::from_str(&encoded).unwrap(); close(decoded.duration,raw.duration);
   editor.project_mut().active_mut().clips.push(Arc::new(raw));
   let doc=editor.to_document(&settings()); let path=std::env::temp_dir().join(format!("spike-{kind:?}.json"));
   std::fs::write(&path,serde_json::to_vec(&doc).unwrap()).unwrap(); let read:serde_json::Value=serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
   let mut reopened=Editor::from_document(&read).unwrap(); let reopened_duration=reopened.project().active().clip("raw").unwrap().duration; close(reopened_duration,MIN_CLIP_DURATION);
   if kind==ClipKind::Video { let outcome=reopened.apply(Command::SetClipSpeed{clip_id:"raw".into(),speed:2.0,ripple:true}); println!("OBS reachable Video SetClipSpeed outcome={outcome:?} duration={:.17}",reopened.project().active().clip("raw").unwrap().duration); assert!(outcome.is_ok()); close(reopened.project().active().clip("raw").unwrap().duration,MIN_CLIP_DURATION); }
   println!("OBS ordinary kind={kind:?} injected_raw={:.17} serde_decode={:.17} tidy={:.17} document_reopen={reopened_duration:.17}",1.0/120.0,decoded.duration,tidied.duration);
  }
  // Reachable editor path: request short text through a real command, not direct mutation.
  let mut editor=Editor::new(); let id=editor.apply(Command::AddTextClip{track_id:None,above:true,start:0.0,style:None,duration:Some(1.0/120.0),offset_y:None}).unwrap().created_id.unwrap();
  close(editor.project().active().clip(&id).unwrap().duration,MIN_CLIP_DURATION);
  assert!(editor.undo()); assert!(editor.project().active().clip(&id).is_none()); assert!(editor.redo());
  let d=editor.project().active().clip(&id).unwrap().duration; close(d,MIN_CLIP_DURATION);
  let reopened=Editor::from_document(&editor.to_document(&settings())).unwrap();close(reopened.project().active().clip(&id).unwrap().duration,d);
  println!("OBS reachable AddTextClip requested={:.17} actual={d:.17} undo_removed=true redo_duration={d:.17} reopened_duration={d:.17}",1.0/120.0);
 }
}
