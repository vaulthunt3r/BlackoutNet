import {useEffect,useRef,useState} from 'react';
import * as api from '../api';
import {defaults,fromEvent,label,normalize,same,shortcuts,validateAll,validation,type ShortcutPreferences} from '../shortcuts';
import '../shortcuts.css';

export default function ShortcutSettings({saved,onSaved}:{saved?:ShortcutPreferences;onSaved:()=>void}){
 const signature=JSON.stringify(saved),[draft,setDraft]=useState(()=>normalize(saved)),[recording,setRecording]=useState<string|null>(null),[error,setError]=useState(''),[message,setMessage]=useState(''),[saving,setSaving]=useState(false),[status,setStatus]=useState<api.ShortcutStatus|null>(null);
 const savingRef=useRef(false);
 const recordedGlobal=useRef<(binding:api.ShortcutStatus['active'])=>void>(()=>{});
 recordedGlobal.current=binding=>{
  if(!recording||!binding)return;
  const duplicate=shortcuts.find(other=>other.id!==recording&&same(draft[other.id],binding));
  if(duplicate){setError(`This combination is already assigned to ${duplicate.label}.`);return;}
  setDraft(p=>({...p,[recording]:binding}));setRecording(null);setError('');
 };
 useEffect(()=>{let alive=true,cleanup=()=>{};api.onRecordedGlobal(b=>recordedGlobal.current(b)).then(fn=>{if(alive)cleanup=fn;else fn()});return()=>{alive=false;cleanup();void api.shortcutRecording(false)}},[]);
 useEffect(()=>{api.shortcutRecording(!!recording).catch(e=>{setError(String(e));setRecording(null)})},[recording]);
 useEffect(()=>{setDraft(normalize(saved));setRecording(null)},[signature]);
 useEffect(()=>{let live=true;api.shortcutStatus().then(s=>{if(live)setStatus(s)}).catch(e=>{if(live)setError(String(e))});return()=>{live=false}},[signature]);
 const dirty=JSON.stringify(draft)!==JSON.stringify(normalize(saved));
 const set=(id:string,value:ShortcutPreferences[string])=>{setDraft(p=>({...p,[id]:value}));setError('');setMessage('')};
 const save=async()=>{
  if(savingRef.current||recording||!dirty)return;
  const problem=validateAll(draft);if(problem){setError(problem);return;}
  savingRef.current=true;setSaving(true);setError('');
  try{await api.setShortcuts(draft);setStatus(await api.shortcutStatus());setMessage('Keyboard shortcuts saved.');onSaved()}
  catch(e){setError(String(e));setStatus(await api.shortcutStatus().catch(()=>null))}
  finally{savingRef.current=false;setSaving(false)}
 };
 return <form className="shortcut-settings" data-shortcut-save onSubmit={e=>{e.preventDefault();void save()}}>
  <h2>Keyboard shortcuts</h2><p className="muted">Click a combination, then press your keys. Save to apply. Letter keys work in the same positions with English and Russian layouts.</p>
  <p className="muted small">Esc closes a dialog or the tray panel and cancels key recording. Tab keeps normal keyboard navigation.</p>
  {['window','global'].map(scope=><section key={scope} className="shortcut-group" aria-label={scope==='window'?'In the app window':'Global shortcut'}><h3>{scope==='window'?'In the app window':'From any application'}</h3>
   {shortcuts.filter(d=>d.scope===scope).map(def=><div className="shortcut-row" key={def.id}><span><strong>{def.label}</strong><small>{def.detail}</small></span><div className="shortcut-actions">
    <button type="button" className={`button shortcut-record ${recording===def.id?'recording':''}`} disabled={saving} aria-label={`Set shortcut for ${def.label}`} data-shortcut-capture={recording===def.id?'true':undefined} onClick={()=>{setRecording(def.id);setError('');setMessage('')}} onBlur={()=>setRecording(null)} onKeyDown={e=>{
     if(recording!==def.id)return;e.stopPropagation();
     if(e.key==='Tab'){setRecording(null);return;}e.preventDefault();
     if(e.key==='Escape'){setRecording(null);return;}
     if(e.repeat||e.nativeEvent.isComposing||e.key==='Control'||e.key==='Alt'||e.key==='Shift'||e.key==='Meta')return;
     if(e.metaKey||e.getModifierState('AltGraph')){setError('Use Ctrl, Alt or Shift. Windows and AltGr combinations are not supported.');return;}
     const binding=fromEvent(e.nativeEvent),problem=validation(binding,scope==='global');
     if(problem){setError(problem);return;}
     const duplicate=shortcuts.find(other=>other.id!==def.id&&same(draft[other.id],binding));
     if(duplicate){setError(`This combination is already assigned to ${duplicate.label}.`);return;}
     set(def.id,binding);setRecording(null);
    }}><kbd>{recording===def.id?'Press keys…':label(draft[def.id])}</kbd></button>
    <button type="button" className="button ghost" disabled={saving||!draft[def.id]} aria-label={`Disable shortcut for ${def.label}`} onClick={()=>set(def.id,null)}>Disable</button>
   </div></div>)}
  </section>)}
  {api.native&&status?.active&&<p className="muted small">Global shortcut active: <kbd>{label(status.active)}</kbd></p>}
  {!api.native&&<p className="muted small">Global registration is available in the desktop app. The browser preview does not register Windows shortcuts.</p>}
  {(error||status?.error)&&<p className="inline-error" role="alert">{error||status?.error}</p>}
  {message&&<p role="status">{message}</p>}
  <div className="shortcut-footer"><button type="button" className="button" disabled={saving} onClick={()=>{setDraft(defaults());setRecording(null);setError('');setMessage('')}}>Restore defaults</button><span className="muted small">{dirty?'Unsaved changes':'All changes saved'}</span><button type="submit" className="button primary" disabled={saving||!dirty||!!recording}>{saving?'Saving…':'Save keyboard shortcuts'}</button></div>
 </form>;
}
