import {useState} from 'react';
import {Wifi} from '../icons';
import type {State} from '../api';
import {adapterStatus} from '../adapterInventory';
import AdapterNameEditor from './AdapterNameEditor';
import useUnavailableAdapters from '../useUnavailableAdapters';
import AdapterSelect from './AdapterSelect';

export default function AdapterInventory({data,selected,onSelect,running,busy,visible,onSaveName}:{data:State|null;selected:string;onSelect:(id:string)=>void;running:boolean;busy:boolean;visible:boolean;onSaveName:(id:string,name:string)=>Promise<boolean>}){
 const [editing,setEditing]=useState<string|null>(null);
 const adapters=data?.snapshot.adapters||[],current=adapters.find(a=>a.id===selected),edited=current?.id===editing?current:undefined;
 const {devices:unavailable,error}=useUnavailableAdapters(visible);
 return <section className="adapter-inventory" aria-labelledby="adapter-inventory-title">
  <div className="adapter-inventory-heading"><h3 id="adapter-inventory-title">Wi-Fi adapter</h3><span>{data?.ready?`${adapters.length+unavailable.length} detected`:'Checking…'}</span></div>
  <div className="field adapter-picker-field"><AdapterSelect data={data} selected={selected} unavailable={unavailable} disabled={running||busy||!data?.ready} form="network-settings-form" onSelect={id=>{setEditing(null);onSelect(id)}}/></div>
  {error&&<p className="muted small" role="status">{error}</p>}
  {data?.ready&&!adapters.length&&!unavailable.length&&<p className="adapter-inventory-empty">No Wi-Fi adapters detected. Connect or enable an adapter in Windows.</p>}
  {selected&&!current&&<p className="adapter-driver-reason">The saved adapter is unavailable. Reconnect it or choose another adapter.</p>}
  {current&&<ul className="adapter-hardware-list">{[current].map(a=>{
   const name=data?.config.adapter_names[a.id],status=adapterStatus(a,data);
   return <li key={a.id} className={`adapter-hardware-row adapter-${status.kind}`} data-adapter-id={a.id}>
    <Wifi size={22}/><div className="adapter-hardware-name"><strong>{name||a.description}</strong>{name&&<small>{a.description}</small>}<small>Windows: {a.name}</small></div>
    <span className={`adapter-hardware-status state-${status.kind}`}><i aria-hidden="true"/>{status.label}</span>
    <button className="text-button" type="button" aria-label={`Rename ${name||a.description}`} aria-expanded={editing===a.id} onClick={()=>setEditing(editing===a.id?null:a.id)}>{editing===a.id?'Close':'Rename'}</button>
   </li>;
  })}</ul>}
  {unavailable.map(a=><p key={a.id} className="adapter-driver-reason" data-device-id={a.id}>{a.description}: {a.reason}</p>)}
  {edited&&<AdapterNameEditor adapter={edited} name={data?.config.adapter_names[edited.id]||''} busy={busy} onSave={onSaveName}/>}
 </section>;
}
