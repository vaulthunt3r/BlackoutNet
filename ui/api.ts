import { invoke, isTauri } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import {normalize,validateAll,type Binding,type ShortcutPreferences} from './shortcuts';
export type NetworkMode='hosted'|'wifi_direct';
export interface RadioCapabilities {name:string;direct_go:boolean|null;go_5ghz:boolean|null;go_6ghz:boolean|null;go_wpa3:boolean|null;driver_mobile_ap_clients:number|null}
export type AutomationMode='off'|'ask'|'auto';
export interface NotificationPreferences {enabled:boolean;network_started:boolean;network_stopped:boolean;connected:boolean;disconnected:boolean;adapter:boolean;sound:boolean}
export interface Adapter {id:string;name:string;description:string;connected:boolean;capable:boolean|null;radio_on:boolean;radio:string}
export interface UnavailableAdapter {id:string;description:string;windows_name:string;driver:string;reason:string}
export async function unavailableAdapters():Promise<UnavailableAdapter[]>{return native?invoke('unavailable_wifi_adapters'):[];}
export interface Peer {hardware_address?:string|null;mac:string;authenticated:boolean;ip:string|null}
export interface State {
 network_status?:'running'|'stopped'|'starting'|'stopping'|'unknown'|'failed';
 status_detail?:string|null;last_confirmed_age_seconds?:number|null;
 settings_recovery?:{error:string;backup_available:boolean;password_reset_available:boolean}|null;
 autostart_status?:{enabled:boolean;registered:boolean;needs_repair:boolean;error:string|null};
 stability?:{id:string;started:string;finished:string|null;active:boolean;directory:string;report:string|null;warning:string|null}|null;
 stability_error?:string|null;
 snapshot:{mode:NetworkMode;active_adapter:string|null;state:number;ssid:string;ip:string|null;interface_id:string|null;frequency:number;owned:boolean;dhcp_service:boolean;adapters:Adapter[];peers:Peer[];error:string|null};
 config:{shortcuts?:ShortcutPreferences;prepare_adapter?:boolean;network_mode:NetworkMode;offline_action:AutomationMode;battery_action:AutomationMode;notifications:NotificationPreferences;minimize_to_tray:boolean;sidebar_collapsed:boolean;ssid:string;adapter:string;adapter_selected?:boolean;nicknames:Record<string,string>;adapter_names:Record<string,string>;suggest_offline:boolean;suggest_battery:boolean;reduced_motion:boolean;theme:string;pixel_palette:string};
 environment:{online:boolean|null;battery:boolean|null;percent:number|null};
 startup?:{steps:{label:string;status:"waiting"|"active"|"done"|"skipped"|"failed";detail:string}[];finished:boolean;error:string|null}|null;phase?:string|null;busy:boolean;engine:boolean;error:string|null;ready:boolean;rate:[number,number]|null;total:[number,number];points:{time:number;rx:number;tx:number}[];
 logs:{time:string;message:string}[];suggestion:{id:number;reason:string}|null;suggestions_paused_for:number;autostart:boolean;uptime:number;guard:string|null;
}
export const native=isTauri();
export interface InstallationInfo {mode:'installed'|'portable';data_directory:string;webview_directory:string}
export async function installationInfo():Promise<InstallationInfo|null>{return native?invoke('installation_info'):null;}
const demo=new URLSearchParams(location.search).get('demo')==='1';
const empty:State={snapshot:{mode:'hosted',active_adapter:null,state:0,ssid:'',ip:null,interface_id:null,frequency:0,owned:false,dhcp_service:false,adapters:[],peers:[],error:null},config:{network_mode:'hosted',offline_action:'ask',battery_action:'off',notifications:{enabled:true,network_started:true,network_stopped:true,connected:true,disconnected:true,adapter:true,sound:false},minimize_to_tray:false,sidebar_collapsed:false,ssid:'BlackoutNet',adapter:'',nicknames:{},adapter_names:{},suggest_offline:true,suggest_battery:false,reduced_motion:false,theme:'system',pixel_palette:'phosphor'},environment:{online:null,battery:null,percent:null},busy:false,engine:false,error:null,ready:false,rate:null,total:[0,0],points:[],logs:[],suggestion:null,suggestions_paused_for:0,autostart:false,uptime:0,guard:null};
let preview:State={...structuredClone(empty),ready:true,snapshot:{...empty.snapshot,state:2,ssid:'BlackoutNet',ip:'192.168.137.1',owned:true,dhcp_service:true,adapters:[{id:'demo-intel',name:'Wi-Fi',description:'Intel AX201 · demo',connected:true,capable:false,radio_on:true,radio:'on'},{id:'demo-usb',name:'USB Wi-Fi',description:"Ralink USB · demo",connected:false,capable:true,radio_on:true,radio:"on"}],peers:[{mac:'00:11:22:33:44:55',authenticated:true,ip:'192.168.137.89'}]},config:{...empty.config,adapter:'demo-usb'},environment:{online:false,battery:false,percent:null},engine:true,rate:[84000,22000],total:[16200000,4200000],uptime:754,points:Array.from({length:61},(_,i)=>({time:i,rx:18000+Math.sin(i*.42)**2*67000,tx:3000+Math.sin(i*.42)**2*19000})),logs:[{time:'12:44:08',message:"Demo data. Actions do not control Windows."}]};
let previewPassword='ExampleOnly26';
export const previewMode=!native&&demo;
export async function state():Promise<State>{if(native)return invoke('get_state');if(demo)return structuredClone(preview);return {...empty,error:"Open BlackoutNet.exe to manage the network. The browser only provides an interface preview."};}
export async function act(input:Record<string,unknown>):Promise<Record<string,unknown>>{
 if(native)return invoke('action',{input});if(!demo)throw Error("Network controls are available in the BlackoutNet app.");
 if(input.kind==='stop'){preview.snapshot.state=1;preview.snapshot.peers=[];preview.rate=null;}
 if(input.kind==='start'){preview.uptime=0;preview.snapshot.state=2;preview.snapshot.mode=preview.config.network_mode;preview.snapshot.active_adapter=preview.config.network_mode==='wifi_direct'?preview.config.adapter:null;}
 if(input.kind==='save_network'){if(preview.snapshot.state===2)throw Error("Stop the network first.");const adapter=preview.snapshot.adapters.find(a=>a.id===input.adapter);if(!adapter)throw Error('Choose an available Wi-Fi adapter.');if(typeof input.ssid==='string')preview.config.ssid=input.ssid;preview.config.adapter=adapter.id;preview.config.adapter_selected=true;preview.config.network_mode=adapter.capable?'hosted':'wifi_direct';if(input.password)previewPassword=String(input.password);}
 if(input.kind==='preferences'){preview.config={...preview.config,...Object.fromEntries(Object.entries(input).filter(([k])=>k!=='kind'))};}
 if(input.kind==='autostart')preview.autostart=!!input.enabled;
 if(input.kind==='nickname')preview.config.nicknames[String(input.mac)]=String(input.name);
 if(input.kind==='adapter_name'){const name=String(input.name||'').trim();if(name)preview.config.adapter_names[String(input.adapter)]=name;else delete preview.config.adapter_names[String(input.adapter)];}
 if(input.kind==='dismiss_suggestion')preview.suggestion=null;
 if(input.kind==='snooze'){preview.suggestion=null;preview.suggestions_paused_for=Number(input.seconds??3600);}
 if(input.kind==='export')return {path:"Demo: no file was created"};
 if(input.kind==='diagnostics')return {report:"Demo diagnostics. The app shows the Windows report here."};
 return {ok:true};
}
export async function credentials():Promise<{ssid:string;password:string;qr:string}>{if(native)return invoke('credentials');if(!demo)throw Error("Connection details are available in the app.");return {ssid:preview.config.ssid,password:previewPassword,qr:`WIFI:T:WPA;S:${preview.config.ssid};P:${previewPassword};;`};}
export async function subscribe(cb:()=>void){if(native)return listen('refresh',cb);return ()=>{};}
export async function onConnection(cb:()=>void){if(native)return getCurrentWindow().listen('open-connection',cb);return ()=>{};}
export async function onHelp(cb:()=>void){if(native)return getCurrentWindow().listen('open-help',cb);return ()=>{};}
export async function onShortcutNavigation(cb:(action:string)=>void){if(native)return getCurrentWindow().listen<string>('shortcut-navigation',e=>cb(e.payload));return ()=>{};}
export async function navigateMain(destination:string){if(native)return invoke('navigate_main',{destination});location.href=`/?demo=1&navigate=${encodeURIComponent(destination)}`;}
export interface ShortcutStatus {active:Binding|null;error:string|null}
export async function shortcutRecording(enabled:boolean){if(native)await invoke('shortcut_recording',{enabled});}
export async function onRecordedGlobal(cb:(binding:Binding)=>void){if(native)return getCurrentWindow().listen<Binding>('record-global-shortcut',e=>cb(e.payload));return ()=>{};}
export async function shortcutStatus():Promise<ShortcutStatus>{return native?invoke('shortcut_status'):{active:null,error:null};}
export async function setShortcuts(input:ShortcutPreferences){
 if(native)return invoke('set_shortcuts',{input});if(!demo)throw Error('Keyboard settings are available in the desktop app.');
 const next=normalize(input),error=validateAll(next);if(error)throw Error(error);
 preview.config.shortcuts=structuredClone(next);
}
export async function openHelp(){if(native)await invoke('show_help');else location.href=demo?'/?demo=1&help=1':'/?help=1';}
export async function openMain(){if(native)await invoke('show_main');else location.href='/?demo=1';}
export async function hide(){if(native)await invoke('hide_window');}
export async function quick(){if(native)await invoke('show_quick');else location.href='/?demo=1&panel=quick';}
export async function onVisibility(cb:(visible:boolean)=>void){
 if(!native)return ()=>{};
 const w=getCurrentWindow();
 let receivedEvent=false;
 const stop=await w.listen<boolean>('window-visibility',event=>{receivedEvent=true;cb(event.payload)});
 try{const visible=await w.isVisible()&&!await w.isMinimized();if(!receivedEvent)cb(visible)}catch{}
 return stop;
}

export async function testNotification(){if(native)return invoke('test_notification');if(!demo)throw Error("Testing is available in the BlackoutNet app.");}

export async function settingsPassword():Promise<string>{if(native)return invoke('settings_password');if(!demo)throw Error("The password is available in the BlackoutNet app.");return previewPassword;}

export async function accessPointCapabilities():Promise<RadioCapabilities[]>{if(native)return invoke('access_point_capabilities');if(!demo)throw Error("Capabilities are available in the app.");return [{name:'USB Wi-Fi',direct_go:true,go_5ghz:true,go_6ghz:false,go_wpa3:false,driver_mobile_ap_clients:8}];}
