import {useEffect,useState} from 'react';
import type {Adapter} from '../api';

export default function AdapterNameEditor({adapter,name,busy,onSave}:{adapter:Adapter;name:string;busy:boolean;onSave:(id:string,name:string)=>Promise<boolean>}) {
 const [mode,setMode]=useState(name?'custom':'hardware'),[draft,setDraft]=useState(name);
 useEffect(()=>{setMode(name?'custom':'hardware');setDraft(name)},[adapter.id,name]);
 const changed=mode==='hardware'?!!name:draft.trim()!==name;
 return <div className="adapter-name-editor"><h3>Adapter display name</h3><p className="muted small">{adapter.description}</p>
  <form aria-label={"Adapter name"} onSubmit={async e=>{e.preventDefault();await onSave(adapter.id,mode==='hardware'?'':draft)}}>
   <label className="field">Display name<select aria-label={"Display name"} value={mode} disabled={busy} onChange={e=>setMode(e.target.value)}><option value="hardware">Hardware name</option><option value="custom">Custom name</option></select></label>
   {mode==='custom'&&<label className="field">Custom name<input value={draft} maxLength={48} required disabled={busy} placeholder={"For example, home USB Wi-Fi"} onChange={e=>setDraft(e.target.value)}/></label>}
   <div className="network-form-footer"><span>This name is used only in BlackoutNet. You can change it while the network is running.</span><button className="button" disabled={busy||!changed||(mode==='custom'&&!draft.trim())}>Save name</button></div>
  </form>
 </div>;
}
