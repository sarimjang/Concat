from fractions import Fraction as F
from pathlib import Path
from collections import Counter
import subprocess,json,hashlib
ROOT=Path(__file__).resolve().parent
fmt=lambda q:f'{q.numerator}/{q.denominator}'
fits=lambda q:-(2**63)<=q.numerator<2**63 and 0<q.denominator<2**63
origins=[F(0),F('0.1'),F(10),F(60),F(3600)]
literals=['0.016666666666666666','0.008333333333333333','0.004166666666666667','2.6666666666666665']
exacts=[F(1,60),F(1,120),F(1,240),F(8,3)]
# Assert literal spellings, not rational recovery from decimals.
assert [str(float(q)) for q in exacts]==literals
sources=[(f'exact_{i}',q) for i,q in enumerate(exacts)]+[(f'dec_{i}',F(q)) for i,q in enumerate(literals)]
floors=[('math',F(1,60)),('legacy_decimal',F(literals[0]))]
rows=[]; expected=[]; inputs=[]
def emit(label,S,D,x,y,f):
    floor=min(f,D);d=min(D,max(y-x,floor));s=max(S,min(x,S+D-d));end=s+d
    assert S<=s and s+d<=S+D and floor<=d<=D
    points=[]
    # Direct endpoint neighbors AND rational frame boundaries around both endpoints.
    eps=F(1,10**9)
    for e in [s,end]:
        points += [e-eps,e,e+eps]
        for fps in [60,120,240]:
            k=(e*fps).__floor__()
            for j in [k-1,k,k+1]:
                p=F(j,fps);points += [p-eps,p,p+eps]
    category='persistent_failure' if not(fits(s) and fits(d)) else ('end_only' if not(fits(end) and fits(S+D)) else 'all_fit')
    ident=f'{len(rows):04}_{label}'
    rows.append(' '.join([ident]+list(map(fmt,[S,D,x,y,f]+points))))
    expected.append(dict(id=ident,category=category,s=fmt(s),d=fmt(d),end=fmt(end),source_end_fit=fits(S+D),end_fit=fits(end),bits=''.join('1' if s<=p<end else '0' for p in points),input_fit=all(map(fits,[S,D,x,y,f])),points=list(map(fmt,points))))
    inputs.append(dict(id=ident,S=fmt(S),D=fmt(D),x=fmt(x),y=fmt(y),floor=fmt(f)))
    return s,d
for oi,S in enumerate(origins):
 for name,D in sources:
  for fn,f in floors:
   prefix=f'o{oi}_{name}_{fn}'
   for scenario,x,y in [('no_adjust',S,S+D),('floor',S+D/3,S+D/3),('cap',S-1,S+D+1),('left',S-D,S-D+D/2),('right',S+D,S+D+D/2)]:
    emit(prefix+'_'+scenario,S,D,x,y,f)
   # Repeated carry: feed prior canonical output into next request, 24 iterations.
   s,d=S,F(0)
   for k in range(24):
    x=s+d;y=x+D
    s,d=emit(prefix+f'_carry{k}',S,F(10),x,y,f)
 # All inputs i64-representable; right clamp can create nonrepresentable final start.
 for fn,f in floors:
  emit(f'o{oi}_{fn}_narrow_input_right',S,F(1),S+1,S+1,f)
# Explicit boundary contrast uses a source shorter than either floor, so d=D.
for name,D in [('exact240',F(1,240)),('dec240',F(literals[2]))]:
 emit('boundary_'+name,F(0),D,F(0),D,F(1,60))
(ROOT/'inputs.txt').write_text('\n'.join(rows)+'\n')
(ROOT/'inputs.json').write_text(json.dumps(inputs,indent=2)+'\n')
(ROOT/'oracle.json').write_text(json.dumps(expected,indent=2)+'\n')
p=subprocess.run([str(ROOT/'probe')],input='\n'.join(rows)+'\n',text=True,capture_output=True,check=True)
(ROOT/'rust.tsv').write_text(p.stdout);(ROOT/'rust.stderr').write_text(p.stderr)
actual=p.stdout.splitlines();assert len(actual)==len(expected)
counts=Counter();narrowcounts=Counter();counterexamples=[];approx=[]
for line,e,inp in zip(actual,expected,inputs):
 a=line.split('\t');assert a[0]==e['id']
 if a[1]=='checked_i128_failure':
  counts[a[1]]+=1;counterexamples.append({'input':inp,'expected':e,'actual':a});continue
 assert a[1:8]==[e['category'],e['s'],e['d'],e['end'],str(e['source_end_fit']).lower(),str(e['end_fit']).lower(),e['bits']],(a,e)
 counts[a[1]]+=1
 if e['input_fit']:narrowcounts[a[1]]+=1
 if a[1]!='all_fit' and len(counterexamples)<30:counterexamples.append({'input':inp,'result':{k:v for k,v in e.items() if k not in ['points','bits']}})
 original=F(inp['D']);converted=F(a[8]);approx.append({'id':e['id'],'source':fmt(original),'actual_core_approximate':a[8],'delta':fmt(converted-original),'same':converted==original})
(ROOT/'counterexamples.json').write_text(json.dumps(counterexamples,indent=2)+'\n')
(ROOT/'narrow-input-persistent-failures.json').write_text(json.dumps([{'input':i,'result':{k:v for k,v in e.items() if k not in ['points','bits']}} for i,e in zip(inputs,expected) if e['input_fit'] and e['category']=='persistent_failure'],indent=2)+'\n')
(ROOT/'core-approximate.json').write_text(json.dumps(approx,indent=2)+'\n')
conversions=[]
for i,q in enumerate(exacts):
 dec=F(literals[i]);binary=F(float(q))
 conversions.append({'exact':fmt(q),'decimal_literal':literals[i],'decimal_fraction':fmt(dec),'decimal_minus_exact':fmt(dec-q),'binary_f64_exact_fraction':fmt(binary),'binary_minus_exact':fmt(binary-q),'at_exact_endpoint_in_decimal_interval':0<=q<dec,'at_exact_endpoint_in_exact_interval':0<=q<q})
(ROOT/'conversions.json').write_text(json.dumps(conversions,indent=2)+'\n')
# Candidate floors are separately evaluated; enumerate actual changed outputs.
paired={};floor_diffs=[]
for e in expected:
 name=e['id'].split('_',1)[1]
 if '_math_' in name:paired[name.replace('_math_','_FLOOR_')]=e
 elif '_legacy_decimal_' in name:
  base=paired.get(name.replace('_legacy_decimal_','_FLOOR_'))
  if base and (base['s'],base['d'])!=(e['s'],e['d']):floor_diffs.append({'math':base['id'],'decimal':e['id'],'math_s':base['s'],'math_d':base['d'],'decimal_s':e['s'],'decimal_d':e['d']})
(ROOT/'floor-differences.json').write_text(json.dumps(floor_diffs,indent=2)+'\n')
summary={'cases':len(expected),'membership_checks':sum(len(e['points']) for e in expected),'categories':dict(counts),'all_input_fields_i64_categories':dict(narrowcounts),'floor_semantics_different_outputs':len(floor_diffs),'core_approximate_changes':sum(not a['same'] for a in approx),'verification':'Every successful Rust envelope and membership bit equals independently computed Python Fraction result; overflow is explicit, never wrapped.'}
(ROOT/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');print(json.dumps(summary,indent=2))
