import type {State,UnavailableAdapter} from '../api';

type Props={data:State|null;selected:string;unavailable:UnavailableAdapter[];disabled:boolean;onSelect:(id:string)=>void;id?:string;descriptionId?:string;form?:string};
export default function AdapterSelect({data,selected,unavailable,disabled,onSelect,id,descriptionId,form}:Props){
 const adapters=data?.snapshot.adapters||[],current=adapters.find(a=>a.id===selected);
 const name=current?(data?.config.adapter_names[current.id]?`${data.config.adapter_names[current.id]} — ${current.description}`:current.description):undefined;
 return <select id={id} className="adapter-picker" data-tooltip={name} aria-label="Wi-Fi adapter" aria-describedby={descriptionId} value={selected} disabled={disabled} form={form} required onChange={e=>onSelect(e.target.value)}>
  <option value="" disabled>{data?.ready?'Choose an adapter':'Checking adapters…'}</option>
  {selected&&!current&&<option value={selected} disabled>Saved adapter — unavailable</option>}
  {adapters.map(a=><option key={a.id} value={a.id}>{data?.config.adapter_names[a.id]?`${data.config.adapter_names[a.id]} — ${a.description}`:a.description}</option>)}
  {unavailable.filter(a=>a.id!==selected).map(a=><option key={a.id} value={a.id} disabled>{a.description} — {a.driver==='WinUSB'?'WinUSB, Wi-Fi driver required':'Wi-Fi driver unavailable'}</option>)}
 </select>;
}
