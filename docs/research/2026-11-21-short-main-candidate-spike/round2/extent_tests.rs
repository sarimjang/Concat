// Prototype global-span adapter: actual frame n has local n/fps and
// effective shader time n/fps + quantise(effect_time_offset, fps).
fn ceil(q:Rational)->i64 {let n=q.numerator();let d=q.denominator();n.div_euclid(d)+i64::from(n.rem_euclid(d)!=0)}
fn module_extent(spans:&[(Rational,Rational)],rate:FrameRate,origin:f64)->i64 {
 let offset=quantise(origin,rate);
 spans.iter().filter_map(|&(s,e)|{assert!(e>s);let first=ceil((s-offset)*rate.fps()).max(0);let last=ceil((e-offset)*rate.fps())-1;(last>=first).then_some(last+1)}).max().unwrap_or(0)
}
#[test] fn candidate_lattice_oracle(){
 for fps in [30,120] {let rate=FrameRate::new(Rational::new(fps,1));
 for (label,spans,origin,ordinary) in [
 ("sole",vec![(Rational::ZERO,Rational::new(1,120))],0.0,false),
 ("between",vec![(Rational::new(1,1000),Rational::new(2,1000))],0.0,false),
 ("terminal",vec![(Rational::new(103,100),Rational::new(104,100))],0.0,true),
 ("exact_end",vec![(Rational::ZERO,Rational::new(1,30))],0.0,false),
 ("nonzero_origin",vec![(Rational::new(2,100),Rational::new(5,100))],0.02,false),
 ] {
 let eligible:Vec<i64>=(0..400).filter(|&n|{let t=rate.time_of_frame(n)+quantise(origin,rate);spans.iter().any(|&(s,e)|s<=t&&t<e)}).collect();
 let expected=eligible.last().map_or(0,|n|n+1);let module=module_extent(&spans,rate,origin);assert_eq!(module,expected);
 let ordinary_clips=if ordinary {vec![ExportClip{start:0.0,duration:1.0}]} else {vec![]};let (_,legacy)=timeline_extent(&ordinary_clips,rate,origin);let count=legacy.max(module);let endpoint=rate.time_of_frame(count);
 assert_eq!(count,legacy.max(expected));println!("OBS lattice label={label} fps={fps} origin={origin} eligible={eligible:?} legacy={legacy} module={module} combined={count} endpoint={}/{}",endpoint.numerator(),endpoint.denominator());
 }
 // Dense independent membership oracle over short rational intervals and origins.
 for origin in [0.0,0.02,-0.02] {for start in 0..80 {for length in 1..8 {let spans=[(Rational::new(start,240),Rational::new(start+length,240))];let expected=(0..200).filter(|&n|{let t=rate.time_of_frame(n)+quantise(origin,rate);spans[0].0<=t&&t<spans[0].1}).last().map_or(0,|n|n+1);assert_eq!(module_extent(&spans,rate,origin),expected);}}}
 }
 println!("OBS lattice oracle 3360 dense cases plus 10 named cases passed");
}
