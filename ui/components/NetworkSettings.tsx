import PasswordField from './PasswordField';
import AdapterInventory from './AdapterInventory';
import {initialAdapter} from '../adapterInventory';
import AccessPointCapabilities from './AccessPointCapabilities';
import type {State} from '../api';
type Props={data:State|null;running:boolean;busy:boolean;visible:boolean;ssid:string;setSsid:(v:string)=>void;password:string;setPassword:(v:string)=>void;adapter:string;setAdapter:(v:string)=>void;revision:number;onSaved:()=>void;run:(input:Record<string,unknown>)=>Promise<Record<string,unknown>|null>;onError:(v:string)=>void;onToast:(v:string)=>void};
export default function NetworkSettings(p:Props){
 const {data,running,busy}=p;
 const selectedId=p.adapter||initialAdapter(data);
 const selected=data?.snapshot.adapters.find(a=>a.id===selectedId);
 const dirty=!!data&&(p.ssid!==data.config.ssid||!!p.password||selectedId!==initialAdapter(data));
 return <><h2 id="network-settings-title">Wi-Fi network settings</h2><p className="muted">{running?"Stop the network before changing these settings.":"The password is encrypted for your Windows account."}</p>
  <AdapterInventory data={data} selected={selectedId} onSelect={p.setAdapter} running={running} busy={busy} visible={p.visible} onSaveName={async(id,name)=>{if(await p.run({kind:'adapter_name',adapter:id,name})){p.onToast('Adapter name saved');return true}return false}}/>
  <form data-shortcut-save id="network-settings-form" aria-labelledby="network-settings-title" onSubmit={async e=>{e.preventDefault();if(await p.run({kind:'save_network',ssid:p.ssid,password:p.password,adapter:selectedId})){p.setPassword('');p.onSaved();p.onToast("Network settings saved")}}}>
   <div className="form-grid"><label className="field">Network name<input value={p.ssid} disabled={running||busy} onChange={e=>p.setSsid(e.target.value)} required/></label><PasswordField draft={p.password} onChange={p.setPassword} disabled={running||busy} visible={p.visible} revision={p.revision} onError={p.onError}/></div>
   <div className="network-form-footer"><span role="status">{dirty?'Unsaved changes — save before starting the network.':'Saves the adapter, network name and password.'}</span><button type="submit" className="button primary" disabled={running||busy||!selected}>Save network settings</button></div>
  </form>
  <label className="setting-row"><span><strong>Prepare the selected adapter automatically</strong><small>When Windows assigns the hotspot to another adapter, temporarily reconnect Wi-Fi to switch it. Wi-Fi and VPN may disconnect briefly. Other adapters are restored automatically. Applies to manual and automatic starts.</small></span><input type="checkbox" role="switch" checked={data?.config.prepare_adapter!==false} disabled={running||busy} onChange={e=>p.run({kind:'preferences',prepare_adapter:e.target.checked})}/><span className="switch" aria-hidden="true"/></label>
  {selected&&selected.capable!==true&&<AccessPointCapabilities adapters={[selected]}/>}
 </>;
}
