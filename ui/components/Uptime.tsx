import {useEffect,useLayoutEffect,useRef,useState} from 'react';

export function formatUptime(seconds:number) {
 const n=Math.max(0,Math.floor(seconds));
 return [Math.floor(n/3600),Math.floor(n/60)%60,n%60].map(v=>String(v).padStart(2,'0')).join(':');
}

// Paint seconds locally between engine snapshots. No extra Windows polling;
// each authoritative uptime update resets the monotonic clock's anchor.
export default function Uptime({seconds,running,visible}:{seconds:number;running:boolean;visible:boolean}) {
 const anchor=useRef({seconds,at:performance.now()});
 const [elapsed,setElapsed]=useState(seconds);
 useLayoutEffect(()=>{
  anchor.current={seconds,at:performance.now()};
  setElapsed(seconds);
 },[seconds,running]);
 useEffect(()=>{
  if(!running||!visible)return;
  let timer:ReturnType<typeof setTimeout>;
  const update=()=>{
   const delta=Math.max(0,performance.now()-anchor.current.at);
   setElapsed(anchor.current.seconds+Math.floor(delta/1000));
   timer=setTimeout(update,1000-delta%1000);
  };
  update();
  return()=>clearTimeout(timer);
 },[seconds,running,visible]);
 return <span className="uptime-value" role="timer" aria-live="off">{running?formatUptime(elapsed):'—'}</span>;
}
