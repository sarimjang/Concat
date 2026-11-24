mod time;
use time::Rational;
use std::{io::{self, BufRead},cmp::Ordering};
#[derive(Clone,Copy)] struct Q(i128,i128);
fn gcd(mut a:i128,mut b:i128)->i128 {while b!=0 {let r=a%b;a=b;b=r;} a}
impl Q {
 fn new(n:i128,d:i128)->Option<Self>{if d<=0{return None} let g=gcd(n.checked_abs()?,d);Some(Q(n.checked_div(g)?,d.checked_div(g)?))}
 fn parse(s:&str)->Self{let (a,b)=s.split_once('/').unwrap();Self::new(a.parse().unwrap(),b.parse().unwrap()).unwrap()}
 fn add(self,b:Self)->Option<Self>{let g=gcd(self.1,b.1);let u=b.1.checked_div(g)?;let v=self.1.checked_div(g)?;Self::new(self.0.checked_mul(u)?.checked_add(b.0.checked_mul(v)?)?,self.1.checked_mul(u)?)}
 fn sub(self,b:Self)->Option<Self>{self.add(Q(b.0.checked_neg()?,b.1))}
 fn cmp(self,b:Self)->Option<Ordering>{let g=gcd(self.1,b.1);Some(self.0.checked_mul(b.1.checked_div(g)?)?.cmp(&b.0.checked_mul(self.1.checked_div(g)?)?))}
 fn min(self,b:Self)->Option<Self>{Some(if self.cmp(b)?==Ordering::Greater{b}else{self})}
 fn max(self,b:Self)->Option<Self>{Some(if self.cmp(b)?==Ordering::Less{b}else{self})}
 fn narrow(self)->bool{Rational::checked_new(self.0,self.1).is_some()}
 fn text(self)->String{format!("{}/{}",self.0,self.1)}
}
fn run(a:&[&str])->Option<String>{let v:Vec<Q>=a[1..6].iter().map(|s|Q::parse(s)).collect();let (s0,d0,x,y,floor)=(v[0],v[1],v[2],v[3],v[4]);let f=floor.min(d0)?;let d=d0.min(y.sub(x)?.max(f)?)?;let source_end=s0.add(d0)?;let s=s0.max(x.min(source_end.sub(d)?)?)?;let end=s.add(d)?;let category=if !s.narrow()||!d.narrow(){"persistent_failure"}else if !end.narrow()||!source_end.narrow(){"end_only"}else{"all_fit"};let mut bits=String::new();for p in &a[6..]{let p=Q::parse(p);bits.push(if p.cmp(s)?!=Ordering::Less && p.cmp(end)?==Ordering::Less{'1'}else{'0'});}
 let approx=Rational::approximate(d0.0 as f64/d0.1 as f64).map(|r|format!("{}/{}",r.numerator(),r.denominator())).unwrap_or("NONE".into());
 Some(format!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",a[0],category,s.text(),d.text(),end.text(),source_end.narrow(),end.narrow(),bits,approx))}
fn main(){for line in io::stdin().lock().lines(){let l=line.unwrap();let a:Vec<_>=l.split_whitespace().collect();match run(&a){Some(s)=>println!("{s}"),None=>println!("{}\tchecked_i128_failure",a[0])}}}
