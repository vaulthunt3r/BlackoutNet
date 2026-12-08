import {useState} from 'react';
import type {State} from '../api';
type Props={recovery:NonNullable<State['settings_recovery']>;disabled:boolean;run:(input:Record<string,unknown>)=>Promise<Record<string,unknown>|null>;onRecovered:()=>void};
export default function SettingsRecovery({recovery,disabled,run,onRecovered}:Props){
 const [reset,setReset]=useState(false);
 const restore=async(name:string)=>{if(await run({kind:'recover_settings',name}))onRecovered()};
 return <section className="panel settings-recovery" aria-label="Settings recovery">
  <h2>Restore your settings</h2><p>Saved settings could not be read. Your original file is preserved. Network startup is disabled until you choose a recovery option.</p>
  <p className="muted recovery-error">{recovery.error}</p>
  <div className="actions">
   {recovery.backup_available&&<button className="button primary" disabled={disabled} onClick={()=>restore('backup')}>Restore previous settings</button>}
   {recovery.password_reset_available&&<button className="button" disabled={disabled} onClick={()=>restore('password')}>Keep settings, generate new password</button>}
   <button className="button" disabled={disabled} onClick={()=>setReset(true)}>Reset settings…</button>
  </div>
  {reset&&<div className="recovery-confirm"><p>This resets the network name, password and preferences. A separate copy of the original file will be kept.</p><div className="actions"><button className="button" disabled={disabled} onClick={()=>restore('defaults')}>Confirm reset</button><button className="button" disabled={disabled} onClick={()=>setReset(false)}>Cancel</button></div></div>}
  <p className="muted small">Recovery preserves the original file and the existing backup. Review network settings before starting.</p>
 </section>;
}
