import {useId,useLayoutEffect,useMemo,useRef,useState} from 'react';
import type {State} from '../api';
import {Activity} from '../icons';
type Sample=State['points'][number];
const rate=(n:number)=>n>=1e6?`${(n/1e6).toFixed(1)} MB/s`:n>=1000?`${(n/1000).toFixed(1)} KB/s`:`${Math.round(n)} B/s`;
// Mean rates in time buckets; no interpolation across missing samples and no stacked RX/TX.
export function pixelBuckets(points:Sample[],range:number,count:number){
 const end=points.at(-1)?.time??0,start=end-range;
 const bins=Array.from({length:count},()=>({rx:0,tx:0,n:0}));
 for(const p of points){if(p.time<start||p.time>end||!Number.isFinite(p.time))continue;const i=Math.min(count-1,Math.floor((p.time-start)/range*count));if(i<0)continue;const bin=bins[i];bin.rx+=Number.isFinite(p.rx)?Math.max(0,p.rx):0;bin.tx+=Number.isFinite(p.tx)?Math.max(0,p.tx):0;bin.n++}
 return bins.map((b,i)=>({rx:b.n?b.rx/b.n:0,tx:b.n?b.tx/b.n:0,n:b.n,ago:Math.max(0,Math.round(range-(i+.5)*range/count))}));
}
export default function PixelTraffic({points,range,current}:{points:Sample[];range:number;current:State['rate']|undefined}){
 const ref=useRef<HTMLDivElement>(null),readout=useId();const [width,setWidth]=useState(600),[rx,setRx]=useState(true),[tx,setTx]=useState(true),[selected,setSelected]=useState<number|null>(null);
 useLayoutEffect(()=>{const el=ref.current;if(!el)return;const observer=new ResizeObserver(([e])=>setWidth(e.contentRect.width));observer.observe(el);return()=>observer.disconnect()},[]);
 const w=Math.max(220,Math.floor(width)),left=62,right=10,top=10,rows=22,step=6,height=rows*step,count=Math.max(8,Math.min(90,Math.floor((w-left-right)/12))),pitch=(w-left-right)/count;
 const bins=useMemo(()=>pixelBuckets(points,range,count),[points,range,count]);
 const hasData=points.filter(p=>p.time>=(points.at(-1)?.time??0)-range).length>=2;
 const max=Math.max(1000,...bins.flatMap(b=>[rx?b.rx:0,tx?b.tx:0]));
 const tiles=(key:'rx'|'tx')=>bins.map((b,i)=>{const levels=b[key]>0?Math.max(1,Math.round(b[key]/max*rows)):0;const x=Math.round(left+i*pitch+(key==='tx'?5:0));return Array.from({length:levels},(_,r)=>`M${x} ${top+height-(r+1)*step}h4v4h-4z`).join('')}).join('');
 const active=selected===null?null:bins[Math.min(selected,bins.length-1)];
 return <div className="pixel-traffic" ref={ref}>
  {!hasData?<div className="chart-empty pixel-chart-empty"><Activity size={24}/><span>Waiting for traffic samples…</span></div>:<svg className="pixel-chart" data-tooltip="Network traffic: separate RX and TX columns. Use the arrow keys to inspect samples." viewBox={`0 0 ${w} ${height+42}`} role="group" tabIndex={0} aria-label="Network traffic. Left and right arrows inspect samples." aria-describedby={readout} onKeyDown={e=>{if(e.key==='ArrowLeft'||e.key==='ArrowRight'){e.preventDefault();setSelected(i=>Math.max(0,Math.min(count-1,(i??count-1)+(e.key==='ArrowLeft'?-1:1))))}else if(e.key==='Escape')setSelected(null)}} onPointerMove={e=>{const bounds=e.currentTarget.getBoundingClientRect();setSelected(Math.max(0,Math.min(count-1,Math.floor(((e.clientX-bounds.left)*w/bounds.width-left)/pitch))))}} onPointerLeave={()=>setSelected(null)} onBlur={()=>setSelected(null)}>
   {[0,.5,1].map(t=><g key={t}><line x1={left} x2={w-right} y1={top+height*(1-t)} y2={top+height*(1-t)}/><text x={left-9} y={top+height*(1-t)+4} textAnchor="end">{rate(max*t)}</text></g>)}
   {active&&<rect className="pixel-sample-focus" x={left+Math.min(selected!,count-1)*pitch-1} y={top} width={pitch} height={height}/>}
   {rx&&<path className="pixel-rx" shapeRendering="crispEdges" d={tiles('rx')}/>}{tx&&<path className="pixel-tx" shapeRendering="crispEdges" d={tiles('tx')}/>}
   <text x={left} y={height+35}>−{range/60} min</text><text x={w-right} y={height+35} textAnchor="end">Now</text>
  </svg>}
  <div className="pixel-chart-controls"><label className="pixel-series rx-series"><input type="checkbox" checked={rx} onChange={e=>setRx(e.target.checked)}/><span aria-hidden="true">{rx?'[■]':'[ ]'}</span>RX <strong>{current?rate(current[0]):'—'}</strong></label><label className="pixel-series tx-series"><input type="checkbox" checked={tx} onChange={e=>setTx(e.target.checked)}/><span aria-hidden="true">{tx?'[■]':'[ ]'}</span>TX <strong>{current?rate(current[1]):'—'}</strong></label></div>
  <div className="pixel-chart-readout" id={readout} aria-live="polite">{active?(active.n?`${active.ago}s ago · RX ${rate(active.rx)} · TX ${rate(active.tx)} · ${active.n>1?'interval mean':'sample'}`:`${active.ago}s ago · No sample`):!rx&&!tx?'Both series are hidden.':hasData?'Hover or use ← → to inspect samples.':'The graph appears when adapter counters are available.'}</div>
 </div>;
}
