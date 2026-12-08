import type {ReactNode} from 'react';
import type {State} from '../api';
import {initialAdapter} from '../adapterInventory';
import {Usb} from '../icons';
import useUnavailableAdapters from '../useUnavailableAdapters';
import AdapterSelect from './AdapterSelect';

type Props={data:State|null;running:boolean;busy:boolean;visible:boolean;actions:ReactNode;onSelect:(id:string)=>void};
export default function OverviewAdapter({data,running,busy,visible,actions,onSelect}:Props){
 const {devices:unavailable,error}=useUnavailableAdapters(visible);
 const selected=running&&data?.snapshot.owned&&data.snapshot.active_adapter?data.snapshot.active_adapter:initialAdapter(data);
 const current=data?.snapshot.adapters.find(a=>a.id===selected);
 const missing=!!selected&&!current;
 const note=running?'Stop the network to switch adapters.':missing?'The saved adapter is unavailable. Reconnect it or choose another adapter.':data?.ready&&!data.snapshot.adapters.length?'No Wi-Fi adapters detected. Connect or enable an adapter in Windows.':'Selection is saved immediately.';
 return <section className="overview-network-controls" aria-label="Network controls">
  <div className="overview-control-row">
   <div className="field overview-adapter-field"><label htmlFor="overview-adapter"><Usb size={14}/>Wi-Fi adapter</label>
    <AdapterSelect id="overview-adapter" descriptionId="overview-adapter-note" data={data} selected={selected} unavailable={unavailable} disabled={running||busy||!data?.ready} onSelect={onSelect}/>
   </div>
   <div className="actions">{actions}</div>
  </div>
  <p id="overview-adapter-note" className="overview-adapter-note">{note}</p>
  {current&&(data?.snapshot.adapters.length||0)>1&&<p className="overview-adapter-warning">{data?.config.prepare_adapter!==false?'Switching adapters may briefly reconnect Wi-Fi and VPN. BlackoutNet restores the other adapter automatically.':'Automatic adapter preparation is off. Windows may choose a different adapter; enable preparation in Network settings if startup fails.'}</p>}
  {error&&<p className="overview-adapter-note" role="status">{error}</p>}
 </section>;
}
