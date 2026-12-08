import type {State} from '../api';
export function eventMarker(message:string){
 // Classify the event sentence, not later explanatory text such as "until stopped".
 message=message.split(/[.!?]\s+/)[0];
 if(/error|failed|could not|aborted/i.test(message))return {tag:'[!]',kind:'error'};
 if(/disconnected|stopped|removed|turned off/i.test(message))return {tag:'[-]',kind:'stop'};
 if(/connected|joined/i.test(message))return {tag:'[+]',kind:'join'};
 if(/\bIP\b|address/i.test(message))return {tag:'[IP]',kind:'info'};
 if(/started|saved|ready|\bactive\b/i.test(message))return {tag:'[OK]',kind:'ok'};
 return {tag:'[i]',kind:'info'};
}
export default function EventLog({logs,pixel=false,compact=false}:{logs:State['logs'];pixel?:boolean;compact?:boolean}){
 return <div className={`log-list ${pixel?'pixel-log':''}`}>{logs.length?logs.map((log,i)=>{const marker=eventMarker(log.message);return <div key={`${log.time}-${i}`}><time>{log.time}</time>{pixel&&<span className={`event-marker event-${marker.kind}`} aria-hidden="true">{marker.tag}</span>}<span data-tooltip={compact?log.message:undefined} tabIndex={compact?0:undefined}>{log.message}</span></div>}):<p className="muted log-empty">No events yet.</p>}</div>;
}
