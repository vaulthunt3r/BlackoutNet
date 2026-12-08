import type {Adapter,State} from './api';

export function initialAdapter(data:State|null){
 if(!data)return '';
 if(data.config.adapter_selected)return data.config.adapter;
 if(data.snapshot.state===2&&data.snapshot.owned&&data.snapshot.active_adapter)return data.snapshot.active_adapter;
 if(data.config.network_mode==='hosted')return hostedCandidate(data.snapshot.adapters).adapter?.id||'';
 const modern=data.snapshot.adapters.filter(a=>a.capable!==true);
 return modern.length===1?modern[0].id:data.snapshot.adapters.length===1?data.snapshot.adapters[0].id:'';
}

// Keep the legacy candidate rules consistent with network::start_guard. This is
// a display/save hint; the native engine always checks again before starting.
export function hostedCandidate(adapters:Adapter[]){
 if(adapters.some(a=>a.capable==null))return {adapter:undefined,reason:'Windows has not reported Hosted Network support for every adapter.'};
 const supported=adapters.filter(a=>a.capable);
 if(!supported.length)return {adapter:undefined,reason:'No detected adapter supports Hosted Network.'};
 if(supported.length>1)return {adapter:undefined,reason:'More than one adapter supports Hosted Network. This mode currently requires exactly one compatible adapter.'};
 if(supported[0].connected)return {adapter:undefined,reason:'The compatible adapter is connected to another Wi-Fi network. BlackoutNet will not interrupt that connection.'};
 return {adapter:supported[0],reason:''};
}
export function adapterStatus(a:Adapter,data:State|null){
 const live=data?.snapshot.state===2&&data.snapshot.owned;
 if(live&&data.snapshot.active_adapter===a.id)return {label:'Used by BlackoutNet',kind:'active'};
 if(live&&data.snapshot.mode==='hosted'&&data.config.adapter===a.id&&a.capable===true)return {label:'Configured for BlackoutNet',kind:'active'};
 if(!a.radio_on)return /\boff\b/i.test(a.radio)?{label:'Wi-Fi radio off',kind:'off'}:{label:'Radio status unavailable',kind:'unknown'};
 return a.connected?{label:'Connected to Wi-Fi',kind:'connected'}:{label:'Available',kind:'available'};
}
