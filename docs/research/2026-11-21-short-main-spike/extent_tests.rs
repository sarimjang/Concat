#[test] fn spike_extent_cases() {
 for (label, spans, fps, origin, frames) in [
 ("sole_short_30",vec![(0.0,1.0/120.0)],30,0.0,0),
 ("sole_short_120",vec![(0.0,1.0/120.0)],120,0.0,1),
 ("mixed_terminal_offgrid_30",vec![(0.0,1.0),(1.01,1.0/120.0)],30,0.0,30),
 ("mixed_terminal_offgrid_120",vec![(0.0,1.0),(1.01,1.0/120.0)],120,0.0,122),
 ("exact_end_30",vec![(0.0,1.0)],30,0.0,30),
 ("nonzero_origin_30",vec![(0.02,1.0/30.0)],30,0.02,1),
 ("nonzero_origin_120",vec![(0.02,1.0/120.0)],120,0.02,4),
 ] {
 let rate=FrameRate::new(Rational::new(fps,1)); let clips:Vec<_>=spans.iter().map(|&(start,duration)|ExportClip{start,duration}).collect();
 let (end,n)=timeline_extent(&clips,rate,origin);
 println!("OBS extent {label} spans={spans:?} fps={fps} origin={origin:.17} end={}/{} seconds={:.17} frames={n}",end.numerator(),end.denominator(),end.as_f64()); assert_eq!(n,frames,"{label}");
 }
}
