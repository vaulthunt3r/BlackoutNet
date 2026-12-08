import {Battery,WifiOff,Info} from '../icons';
import type {State,AutomationMode} from '../api';

export default function AutomationSettings({data,busy,onChange,onPrepare,onNotifications}:{data:State|null;busy:boolean;onChange:(key:'battery_action'|'offline_action',mode:AutomationMode)=>void;onPrepare:()=>void;onNotifications:()=>void}) {
 const automatic=data?.config.battery_action==='auto'||data?.config.offline_action==='auto';
 return <><h2>When to start the network</h2><p className="muted">Choose an action for each event. Changes are saved immediately.</p>
  {[{key:'battery_action' as const,label:"When switching to battery",detail:"When the charger is disconnected, even if internet access is still available.",Icon:Battery},{key:'offline_action' as const,label:"When internet is lost",detail:"When previously available internet access is lost for more than 30 seconds.",Icon:WifiOff}].map(({key,label,detail,Icon})=><label key={key} className="setting-row automation-rule"><Icon size={18} aria-hidden="true"/><span><strong>{label}</strong><small>{detail}</small></span><select aria-label={label} value={data?.config[key]||'off'} disabled={busy} onChange={e=>onChange(key,e.target.value as AutomationMode)}><option value="off">Off</option><option value="ask">Ask to start</option><option value="auto">Start automatically</option></select></label>)}
  <div className="automation-explanation"><p><strong>Ask to start</strong> — show a suggestion with a Start button.</p><p><strong>Start automatically</strong> — start the network and report the result. Notifications and sound follow your <button type="button" className="text-button" onClick={onNotifications}>notification settings</button>.</p></div>
  <div className="hint"><Info size={18}/><span>Rules work while BlackoutNet is open or in the system tray. A running network stays active. After a manual stop, the same event will not start it again.</span></div>
  <p className="muted small automation-help">Automatic startup applies to the next event. Windows may ask for network permissions when you enable it and again when you reopen the app.</p>
  {automatic&&!data?.engine&&<div className="automation-retry"><p className="muted small">Allow background network control to enable automatic startup.</p><button className="button" disabled={busy} onClick={onPrepare}>Allow network control</button></div>}
 </>;
}
