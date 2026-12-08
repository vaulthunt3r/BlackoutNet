import type {Page} from '@playwright/test';
import {defaults} from '../ui/shortcuts';
export async function nativeShortcuts(page:Page){
 await page.addInitScript((shortcuts)=>{
  const w=window as any,callbacks=new Map(),listeners=new Map();let next=1,recording=false;
  const emit=(name:string,payload:any)=>{for(const listener of listeners.values())if(listener.event===name)callbacks.get(listener.handler)?.({payload})};
  const state:any={snapshot:{mode:'hosted',state:1,ssid:'Keyboard test',ip:null,owned:false,adapters:[{id:'test',name:'Wi-Fi',description:'Test adapter',connected:true,capable:true,radio_on:true,radio:'on'}],peers:[]},config:{shortcuts,network_mode:'hosted',adapter:'test',adapter_selected:true,ssid:'Keyboard test',nicknames:{},adapter_names:{},theme:'hacker',pixel_palette:'phosphor',notifications:{enabled:false},offline_action:'off',battery_action:'off'},environment:{online:true,battery:false},busy:false,engine:true,ready:true,guard:null,logs:[],rate:null,total:[0,0],points:[],uptime:0};
  w.isTauri=true;w.__commands=[];w.__fixtureState=state;
  w.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener:()=>{}};
  w.__TAURI_INTERNALS__={metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}},transformCallback:(cb:any)=>{const id=next++;callbacks.set(id,cb);return id},invoke:async(cmd:string,args:any={})=>{
   if(cmd==='get_state'){if(w.__stateFailure)throw Error('State request failed');return structuredClone(state);}
   if(cmd==='shortcut_status')return {active:state.config.shortcuts.toggle_window,error:null};
   if(cmd==='shortcut_recording'){recording=args.enabled;w.__recording=recording;return;}
   if(cmd==='set_shortcuts'){if(w.__failShortcutSave){w.__failShortcutSave=false;throw Error('This global combination is already used by another app.')}state.config.shortcuts=structuredClone(args.input);emit('refresh',null);return;}
   if(cmd==='unavailable_wifi_adapters'||cmd==='access_point_capabilities')return [];
   if(cmd==='plugin:event|listen'){const id=next++;listeners.set(id,args);return id}
   if(cmd==='plugin:event|unlisten'){listeners.delete(args.eventId);return;}
   if(cmd==='plugin:window|is_visible')return true;
   if(cmd==='plugin:window|is_minimized')return false;
   if(cmd==='action'&&args.input.kind.startsWith('stability_')){w.__commands.push(args.input);return w.__diagnosticAction? w.__diagnosticAction(args.input):{ok:true};}
   if(cmd==='action'){w.__commands.push(args.input);if(['start','stop'].includes(args.input.kind))return new Promise(resolve=>{w.__finish=()=>{state.snapshot.state=args.input.kind==='start'?2:1;state.snapshot.owned=args.input.kind==='start';emit('refresh',null);resolve({ok:true})}});return {ok:true};}
  }};
  w.__refresh=()=>emit('refresh',null);
  w.__registeredKey=()=>{if(recording)emit('record-global-shortcut',state.config.shortcuts.toggle_window);else w.__commands.push({kind:'toggle_window'})};
 },{...defaults(),toggle_network:{code:'Enter',ctrl:true,alt:false,shift:false},toggle_window:{code:'KeyB',ctrl:true,alt:true,shift:false}});
 await page.goto('/');
}
