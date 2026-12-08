import {useEffect,useState} from 'react';
import {Info} from '../icons';
import * as api from '../api';
export default function AccessPointCapabilities({adapters}:{adapters:api.Adapter[]}){
 const [radios,setRadios]=useState<api.RadioCapabilities[]>([]),[error,setError]=useState('');
 const identity=adapters.map(a=>a.id+':'+a.name).join('|');
 useEffect(()=>{let alive=true;setRadios([]);setError('');api.accessPointCapabilities().then(value=>{if(alive)setRadios(value)}).catch(e=>{if(alive)setError(String(e))});return()=>{alive=false}},[identity]);
 const support=(value:boolean|null)=>value==null?"Not reported":value?"Supported":"Not supported";
 return <details className="ap-capabilities"><summary><Info size={16}/>Access point capabilities</summary>
  <p className="muted small">Set the network name and password above. Security is WPA2-Personal (AES). Windows selects the Wi-Fi Direct channel and band; this mode does not support manual selection.</p>
  {error?<p className="muted small">{error}</p>:!radios.length?<p className="muted small">Reading driver capabilities…</p>:radios.map(r=><div className="radio-capabilities" key={r.name}><strong>{adapters.find(a=>a.name===r.name)?.description||r.name}</strong><dl><dt>Wi-Fi Direct access point</dt><dd>{support(r.direct_go)}</dd><dt>5 GHz access point</dt><dd>{support(r.go_5ghz)}</dd><dt>6 GHz access point</dt><dd>{support(r.go_6ghz)}</dd><dt>WPA3 access point</dt><dd>{support(r.go_wpa3)}</dd>{r.driver_mobile_ap_clients!=null&&<><dt>Mobile AP limit reported by the driver</dt><dd>{r.driver_mobile_ap_clients} devices</dd></>}</dl></div>)}
  <p className="muted small">Windows lists 5 and 6 GHz separately. It has no separate 2.4 GHz flag; that does not mean 2.4 GHz is unsupported. Band availability depends on the adapter and Windows. Devices connect using standard Wi-Fi, a password or the QR code.</p>
 </details>;
}
