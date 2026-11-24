// Throwaway representation probe, not production module arithmetic.
#[path="time.rs"] mod time;
use time::Rational;
fn add_checked(a:Rational,b:Rational)->Option<Rational>{
 let n=i128::from(a.numerator()).checked_mul(i128::from(b.denominator()))?.checked_add(i128::from(b.numerator()).checked_mul(i128::from(a.denominator()))?)?;
 let d=i128::from(a.denominator()).checked_mul(i128::from(b.denominator()))?;
 Rational::checked_new(n,d)
}
#[test]
fn decimal_derived_windows(){
 let mut cases=0;let mut rejected=0;
 for divisor in [60_i64,120,240] {
  let value=1.0/(divisor as f64);let text=value.to_string();
  let decimal=Rational::parse(&text).expect("duration itself representable");
  let exact=Rational::new(1,divisor);
  for start in [0_i64,1,10,20,60,3600,14400] {
   let s=Rational::from_int(start);let got=add_checked(s,decimal);let control=add_checked(s,exact);
   assert!(control.is_some()); cases+=1;if got.is_none(){rejected+=1;}
   println!("OBS start={start} divisor={divisor} decimal={text} duration={decimal:?} decimal_end={got:?} frame_rational_end={control:?}");
  }
 }
 assert!(rejected>0,"characterization must expose representability limits");
 println!("SUMMARY windows={cases} decimal_rejected={rejected} exact_controls_passed={cases}");
}
#[test]
fn imported_curve_duration_windows(){
 let f=8.0_f64/3.0;let text=f.to_string();let duration=Rational::parse(&text).unwrap();
 for start in [0,3600,7200,14400] {
  let got=add_checked(Rational::from_int(start),duration);
  let control=add_checked(Rational::from_int(start),Rational::new(8,3));
  assert!(control.is_some());
  println!("OBS rate_derived start={start} decimal={text} duration={duration:?} end={got:?} exact_control={control:?}");
 }
}
