import {useEffect,useRef,useState} from 'react';
import {Eye,EyeOff} from '../icons';
import {settingsPassword} from '../api';
import {generatePassword} from '../password';

export default function PasswordField({draft,onChange,disabled,visible,revision,onError}:{draft:string;onChange:(value:string)=>void;disabled:boolean;visible:boolean;revision:number;onError:(error:string)=>void}) {
 const [editing,setEditing]=useState(!!draft),[revealed,setRevealed]=useState(false),[saved,setSaved]=useState(''),[loading,setLoading]=useState(false);
 const request=useRef(0);
 useEffect(()=>{setEditing(!!draft);setRevealed(false);setSaved('');request.current++},[revision]);
 useEffect(()=>{if(!visible){request.current++;setRevealed(false);setSaved('');setLoading(false)}},[visible]);
 useEffect(()=>()=>{request.current++},[]);
 const show=async()=>{
  if(revealed){request.current++;setRevealed(false);setSaved('');return}
  if(editing){setRevealed(true);return}
  const id=++request.current;setLoading(true);
  try{const value=await settingsPassword();if(id===request.current){setSaved(value);setRevealed(true)}}catch(e){if(id===request.current)onError(String(e))}finally{if(id===request.current)setLoading(false)}
 };
 const edit=()=>{request.current++;setSaved('');setRevealed(false);setEditing(true);onChange('')};
 return <div className="field password-field">
  <label htmlFor="network-password">{editing?"New password":"Network password"}</label>
  <div className="password-input"><input id="network-password" type={revealed?'text':'password'} autoComplete="new-password" spellCheck={false} value={editing?draft:revealed?saved:'••••••••••••'} readOnly={!editing} minLength={editing?8:undefined} maxLength={editing?63:undefined} required={editing} disabled={editing&&disabled} onChange={e=>onChange(e.target.value)} aria-describedby="password-help"/><button className="icon-button" type="button" disabled={loading||(editing&&!draft)} aria-label={revealed?(editing?"Hide new password":"Hide saved password"):(editing?"Show new password":"Show saved password")} onClick={show}>{revealed?<EyeOff size={16}/>:<Eye size={16}/>}</button></div>
  <div className="password-generator">
   <button type="button" className="text-button" disabled={disabled} onClick={()=>{try{request.current++;setSaved('');onChange(generatePassword());setEditing(true);setRevealed(true)}catch{onError("Could not generate a password. Enter one manually.")}}}>Generate password</button>
   {editing?<button type="button" className="text-button" disabled={disabled} onClick={()=>{request.current++;onChange('');setEditing(false);setRevealed(false);setSaved('')}}>Cancel change</button>:<button type="button" className="text-button" disabled={disabled} onClick={edit}>Change password</button>}
  </div>
  <small id="password-help">{editing?"The new password takes effect after saving the network settings.":revision?"Password saved. You can reveal it or set a new one.":"A password is set. You can reveal it or set a new one."}</small>
 </div>;
}
