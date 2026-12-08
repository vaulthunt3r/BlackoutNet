import {test,expect,type Page} from '@playwright/test';
import type {Adapter,State} from '../ui/api';
import {adapterStatus,hostedCandidate} from '../ui/adapterInventory';
const intel:Adapter={id:'intel',name:'Wi-Fi',description:'Intel Wi-Fi 6 AX201',connected:true,capable:false,radio_on:true,radio:'hardware on / software on'};
const ralink:Adapter={id:'ralink',name:'Wi-Fi 2',description:'Ralink USB Wi-Fi',connected:false,capable:true,radio_on:true,radio:'hardware on / software on'};
function fixture():State{return {snapshot:{mode:'wifi_direct',active_adapter:null,state:1,ssid:'Test network',ip:null,interface_id:null,frequency:0,owned:false,dhcp_service:false,adapters:[intel,ralink],peers:[],error:null},config:{network_mode:'wifi_direct',offline_action:'off',battery_action:'off',notifications:{enabled:true,network_started:true,network_stopped:true,connected:true,disconnected:true,adapter:true,sound:false},minimize_to_tray:false,sidebar_collapsed:false,ssid:'Test network',adapter:'intel',nicknames:{},adapter_names:{},suggest_offline:false,suggest_battery:false,reduced_motion:true,theme:'pixel',pixel_palette:'phosphor'},environment:{online:true,battery:false,percent:null},busy:false,engine:true,error:null,ready:true,rate:null,total:[0,0],points:[],logs:[],suggestion:null,suggestions_paused_for:0,autostart:false,uptime:0,guard:null}}
async function setup(page:Page){await page.addInitScript((state)=>{
 const w=window as any,callbacks=new Map(),listeners=new Map();let next=1;
 w.isTauri=true;w.__commands=[];w.__unavailable=[];
 w.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener:()=>{}};
 w.__TAURI_INTERNALS__={metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}},transformCallback:(cb:unknown)=>{const id=next++;callbacks.set(id,cb);return id},invoke:async(cmd:string,args:any={})=>{
  if(cmd==='get_state'){w.__stateReads=(w.__stateReads||0)+1;return structuredClone(state)}
  if(cmd==='settings_password')return 'TestPassword123';
  if(cmd==='access_point_capabilities')return [];
  if(cmd==='unavailable_wifi_adapters')return structuredClone(w.__unavailable);
  if(cmd==='plugin:event|listen'){const id=next++;listeners.set(id,args);return id}
  if(cmd==='plugin:event|unlisten'){listeners.delete(args.eventId);return}
  if(cmd==='plugin:window|is_visible')return true;
  if(cmd==='plugin:window|is_minimized')return false;
  if(cmd==='action'){const a=args.input;w.__commands.push(a);if(w.__holdNetworkAction&&(a.kind==='start'||a.kind==='stop'))return new Promise(resolve=>{w.__finishNetworkAction=()=>{w.__fixtureUpdate({state:a.kind==='start'?2:1,owned:a.kind==='start',active_adapter:a.kind==='start'?state.config.adapter:null,ip:a.kind==='start'?'192.168.137.1/24':null});resolve({ok:true})}});if(a.kind==='preferences')Object.assign(state.config,a);if(a.kind==='save_network'){if(w.__failNextSave){w.__failNextSave=false;throw Error('Could not save adapter selection.')}Object.assign(state.config,{network_mode:state.snapshot.adapters.find(d=>d.id===a.adapter)?.capable?'hosted':'wifi_direct',adapter_selected:true,adapter:a.adapter,...(a.ssid===undefined?{}:{ssid:a.ssid})})}if(a.kind==='adapter_name'){state.config.adapter_names[a.adapter]=a.name}return {ok:true}}
 }};
 w.__fixtureUpdate=(snapshot:Partial<State['snapshot']>)=>{Object.assign(state.snapshot,snapshot);for(const l of listeners.values())if(l.event==='refresh')callbacks.get(l.handler)?.({payload:null})};
 w.__fixtureVisibility=(visible:boolean)=>{for(const l of listeners.values())if(l.event==='window-visibility')callbacks.get(l.handler)?.({payload:visible})};
 w.__fixtureBusy=(busy:boolean)=>{state.busy=busy;w.__fixtureUpdate({})};
 w.__fixtureState=(patch:Partial<State>)=>{Object.assign(state,patch);w.__fixtureUpdate({})};
},fixture());await page.goto('/');await page.getByRole('button',{name:'Settings',exact:true}).click();}
test('uptime advances every second between snapshots and resets after stop without extra state polling',async({page})=>{
 await page.clock.install({time:new Date('2026-10-28T12:00:00Z')});
 await page.clock.pauseAt(new Date('2026-10-28T12:00:01Z'));
 await setup(page);await page.getByRole('button',{name:'Overview',exact:true}).click();
 await page.evaluate(()=>{(window as any).__fixtureState({uptime:58});(window as any).__fixtureUpdate({state:2,owned:true})});
 const timer=page.getByRole('timer');await expect(timer).toHaveText('00:00:58');
 const reads=await page.evaluate(()=>(window as any).__stateReads);
 await page.clock.runFor(1000);await expect(timer).toHaveText('00:00:59');
 await page.clock.runFor(1000);await expect(timer).toHaveText('00:01:00');
 expect(await page.evaluate(()=>(window as any).__stateReads)).toBe(reads);
 await page.evaluate(()=>(window as any).__fixtureState({uptime:60}));await expect(timer).toHaveText('00:01:00');
 await page.clock.runFor(1000);await expect(timer).toHaveText('00:01:01');
 await page.evaluate(()=>(window as any).__fixtureState({uptime:60}));
 await page.clock.runFor(1000);await expect(timer).toHaveText('00:01:02');
 await page.evaluate(()=>(window as any).__fixtureVisibility(false));
 await page.clock.runFor(10000);await expect(timer).toHaveText('00:01:02');
 await page.evaluate(()=>{(window as any).__fixtureState({uptime:72});(window as any).__fixtureVisibility(true)});
 await expect(timer).toHaveText('00:01:12');await page.clock.runFor(1000);await expect(timer).toHaveText('00:01:13');
 await page.evaluate(()=>{(window as any).__fixtureState({uptime:0});(window as any).__fixtureUpdate({state:1,owned:false})});
 await page.clock.runFor(3000);await expect(timer).toHaveText('—');
 await page.evaluate(()=>(window as any).__fixtureUpdate({state:2,owned:true}));await expect(timer).toHaveText('00:00:00');
 await page.clock.runFor(1000);await expect(timer).toHaveText('00:00:01');
 await page.evaluate(()=>(window as any).__fixtureState({uptime:3599}));await expect(timer).toHaveText('00:59:59');
 await page.clock.runFor(1000);await expect(timer).toHaveText('01:00:00');
});

test('hardware status never guesses a Direct adapter and legacy eligibility follows safety guards',()=>{
 const data=fixture();expect(adapterStatus(intel,data).label).toBe('Connected to Wi-Fi');
 data.snapshot={...data.snapshot,state:2,owned:true,active_adapter:'ralink'};expect(adapterStatus(ralink,data).label).toBe('Used by BlackoutNet');expect(adapterStatus(intel,data).label).not.toBe('Used by BlackoutNet');
 data.snapshot.state=1;expect(adapterStatus(ralink,data).label).toBe('Available');
 expect(adapterStatus({...ralink,radio_on:false,radio:'hardware off / software on'},data).label).toBe('Wi-Fi radio off');
 expect(adapterStatus({...ralink,radio_on:false,radio:'Query failed'},data).label).toBe('Radio status unavailable');
 expect(hostedCandidate([intel,ralink]).adapter?.id).toBe('ralink');expect(hostedCandidate([intel,{...ralink,capable:null}]).adapter).toBeUndefined();expect(hostedCandidate([ralink,{...ralink,id:'other'}]).adapter).toBeUndefined();expect(hostedCandidate([{...ralink,connected:true}]).adapter).toBeUndefined();
});

test('Overview saves only the adapter and keeps unsaved network credentials out of the action',async({page})=>{
 await setup(page);
 await page.getByRole('textbox',{name:'Network name',exact:true}).fill('Unsaved name');
 await page.getByRole('button',{name:'Change password',exact:true}).click();
 await page.getByLabel('New password',{exact:true}).fill('UnsavedPassword123');
 await page.getByRole('button',{name:'Overview',exact:true}).click();
 const choice=page.getByRole('combobox',{name:'Wi-Fi adapter',exact:true});
 await expect(choice).toHaveValue('intel');
 await expect(page.locator('.overview-adapter-warning')).toContainText('Switching adapters may briefly reconnect Wi-Fi and VPN');
 await choice.selectOption('ralink');
 await expect(choice).toHaveValue('ralink');
 await expect(page.getByRole('heading',{name:'Test network',exact:true})).toBeVisible();
 await expect(page.locator('.overview-adapter-warning')).toContainText('restores the other adapter automatically');
 expect(await page.evaluate(()=>(window as any).__commands.filter((c:any)=>c.kind==='save_network'))).toEqual([{kind:'save_network',adapter:'ralink'}]);
 await page.getByRole('button',{name:'Settings',exact:true}).click();
 await expect(page.getByRole('combobox',{name:'Wi-Fi adapter'})).toHaveValue('ralink');
 await expect(page.getByRole('textbox',{name:'Network name',exact:true})).toHaveValue('Unsaved name');
 await expect(page.getByLabel('New password',{exact:true})).toHaveValue('UnsavedPassword123');
 await page.getByRole('button',{name:'Overview',exact:true}).click();
 await page.evaluate(()=>{(window as any).__failNextSave=true});
 await choice.selectOption('intel');
 await expect(page.getByRole('alert')).toContainText('Could not save adapter selection');
 await expect(choice).toHaveValue('ralink');
});

test('Overview locks switching during operation and keeps an unplugged selection visible',async({page})=>{
 await setup(page);await page.getByRole('button',{name:'Overview',exact:true}).click();
 const choice=page.getByRole('combobox',{name:'Wi-Fi adapter',exact:true});
 await choice.selectOption('ralink');
 await page.evaluate(()=>{(window as any).__fixtureUpdate({state:2,owned:true,active_adapter:'ralink'})});
 await expect(choice).toBeDisabled();await expect(page.locator('#overview-adapter-note')).toHaveText('Stop the network to switch adapters.');
 await page.evaluate(()=>{(window as any).__fixtureUpdate({state:1,owned:false,active_adapter:null});(window as any).__fixtureBusy(true)});
 await expect(choice).toBeDisabled();
 await page.evaluate(i=>{(window as any).__fixtureBusy(false);(window as any).__fixtureUpdate({adapters:[i]})},intel);
 await expect(choice).toBeEnabled();await expect(choice).toHaveValue('ralink');
 await expect(page.locator('#overview-adapter-note')).toContainText('saved adapter is unavailable');
 await choice.selectOption('intel');await expect(choice).toHaveValue('intel');
});

test('Overview shows device names and unavailable hardware without overflowing the window',async({page})=>{
 await setup(page);
 await page.evaluate(()=>{const w=window as any;w.__unavailable=[{id:'usb-winusb',description:'Ralink MT7601U',windows_name:'USB WLAN',driver:'WinUSB',reason:'A Wi-Fi driver is required.'}]});
 await page.getByRole('button',{name:'Overview',exact:true}).click();
 const choice=page.getByRole('combobox',{name:'Wi-Fi adapter',exact:true});
 await expect(choice.locator('option[value="usb-winusb"]')).toBeDisabled();
 await page.evaluate(()=>document.fonts.ready);
 for(const width of [1160,760,360]){
  await page.setViewportSize({width,height:900});
  await expect(choice).toBeVisible();await expect(page.getByRole('button',{name:'Start network',exact:true})).toBeVisible();
  expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true);
  await page.screenshot({path:`checks/overview-adapters-048-${width}.png`,fullPage:true});
 }
});

test('Overview keeps compact adapter and stable action positions through start and stop',async({page})=>{
 await setup(page);await page.getByRole('button',{name:'Overview',exact:true}).click();await page.evaluate(()=>document.fonts.ready);
 await page.evaluate(i=>{const w=window as any;w.__holdNetworkAction=true;w.__fixtureUpdate({adapters:[{...i,description:'Intel(R) Wi-Fi 6 AX201 160MHz'}, {...i,id:'ralink',description:'802.11n USB Wireless LAN Card',capable:true}]})},intel);
 const choice=page.getByRole('combobox',{name:'Wi-Fi adapter',exact:true});
 const buttons=page.locator('.overview-control-row .actions > button');
 const boxes=()=>buttons.evaluateAll(elements=>elements.map(el=>{const r=el.getBoundingClientRect();return [r.x,r.y,r.width,r.height]}));
 for(const width of [1600,1160,900,760,360]){
  await page.setViewportSize({width,height:900});
  await expect(choice).toBeEnabled();
  expect((await choice.boundingBox())!.width).toBeLessThanOrEqual(290);
  await expect(choice).toHaveAttribute('data-tooltip','Intel(R) Wi-Fi 6 AX201 160MHz');
  const stopped=await boxes();
  await page.getByRole('button',{name:'Start network',exact:true}).click();
  await expect(page.locator('.network-state')).toContainText('Starting network');
  expect(await boxes()).toEqual(stopped);
  await page.evaluate(()=>{(window as any).__finishNetworkAction()});
  await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeEnabled();
  expect(await boxes()).toEqual(stopped);
  await page.getByRole('button',{name:'Stop network',exact:true}).click();
  await expect(page.locator('.network-state')).toContainText('Stopping network');
  expect(await boxes()).toEqual(stopped);
  await page.evaluate(()=>{(window as any).__finishNetworkAction()});
  await expect(page.getByRole('button',{name:'Start network',exact:true})).toBeEnabled();
  expect(await boxes()).toEqual(stopped);
  await page.evaluate(()=>{(window as any).__fixtureState({error:'Windows chose a different Wi-Fi adapter. Startup cancelled.'})});
  await expect(page.getByRole('alert')).toBeVisible();
  expect(await boxes()).toEqual(stopped);
  await page.evaluate(()=>{(window as any).__fixtureState({error:null})});
  await expect(page.getByRole('alert')).toHaveCount(0);
  expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true);
  await page.screenshot({path:`checks/overview-stable-048-${width}.png`,fullPage:true});
 }
});

test('Overview preserves scrolling when traffic arrives and repeated snapshots update',async({page})=>{
 await page.setViewportSize({width:1160,height:520});
 await setup(page);await page.getByRole('button',{name:'Overview',exact:true}).click();await page.evaluate(()=>document.fonts.ready);
 await page.evaluate(()=>{(window as any).__fixtureState({logs:[{time:'12:00:00',message:'Network ready.'},{time:'12:00:01',message:'Device connected.'},{time:'12:00:02',message:'Address assigned.'}]})});
 const main=page.locator('main');
 await main.evaluate(el=>{el.scrollTop=150});
 await expect.poll(()=>main.evaluate(el=>el.scrollTop)).toBe(150);
 const layout=()=>page.evaluate(()=>{const main=document.querySelector('main')!,chart=document.querySelector('.pixel-traffic')!;return {scroll:main.scrollTop,width:main.clientWidth,chartHeight:chart.getBoundingClientRect().height,buttons:[...document.querySelectorAll('.overview-control-row .actions > button')].map(el=>{const r=el.getBoundingClientRect();return [r.x,r.y,r.width,r.height]})}});
 const before=await layout();
 for(let i=0;i<4;i++){
  await page.evaluate(i=>{(window as any).__fixtureState({points:i%2?[{time:i,rx:10,tx:5},{time:i+1,rx:90,tx:40}]:[],rate:[i*100,25],total:[1000+i*50,100],uptime:i*10})},i);
  if(i%2)await expect(page.locator('.pixel-chart')).toBeVisible();else await expect(page.locator('.pixel-chart-empty')).toBeVisible();
  expect(await layout()).toEqual(before);
 }
});
test('one hardware selector replaces connection method and locks during a running network',async({page})=>{
 await setup(page);const choice=page.getByRole('combobox',{name:'Wi-Fi adapter',exact:true});await expect(choice).toHaveValue('intel');await expect(choice.locator('option')).toHaveText(['Choose an adapter','Intel Wi-Fi 6 AX201','Ralink USB Wi-Fi']);await expect(page.getByRole('combobox',{name:'Connection method'})).toHaveCount(0);
 expect(await choice.evaluate(el=>el.getBoundingClientRect().height)).toBeGreaterThan(30);
 await page.evaluate(()=>{(window as any).__fixtureUpdate({state:2,owned:true,active_adapter:'intel'})});await expect(page.locator('[data-adapter-id=intel]')).toContainText('Used by BlackoutNet');await expect(choice).toBeDisabled();
 await page.evaluate(()=>{(window as any).__fixtureUpdate({state:1,owned:false,active_adapter:null,adapters:[]})});await expect(page.locator('.adapter-hardware-row')).toHaveCount(0);await expect(page.getByText('No Wi-Fi adapters detected. Connect or enable an adapter in Windows.')).toBeVisible();
});
test('saving sends selected hardware without a manual method and preserves a removed choice',async({page})=>{
 await setup(page);const choice=page.getByRole('combobox',{name:'Wi-Fi adapter'});await choice.selectOption('ralink');await expect(page.locator('[data-adapter-id=ralink]')).toContainText('Available');
 await page.getByRole('button',{name:'Save network settings',exact:true}).click();const save=await page.evaluate(()=>(window as any).__commands.find((c:any)=>c.kind==='save_network'));expect(save.adapter).toBe('ralink');expect(save.network_mode).toBeUndefined();
 await page.evaluate(i=>{(window as any).__fixtureUpdate({adapters:[i]})},intel);await expect(choice).toHaveValue('ralink');await expect(page.getByText('The saved adapter is unavailable. Reconnect it or choose another adapter.')).toBeVisible();await expect(page.getByRole('button',{name:'Save network settings'})).toBeDisabled();
});
test('each actual adapter can be renamed without switching network hardware; list fits small screens',async({page})=>{
 await setup(page);await page.getByRole('combobox',{name:'Wi-Fi adapter'}).selectOption('ralink');await page.getByRole('button',{name:'Rename Ralink USB Wi-Fi',exact:true}).click();await page.getByLabel('Display name',{exact:true}).selectOption('custom');await page.getByRole('textbox',{name:'Custom name',exact:true}).fill('My USB');await page.getByRole('button',{name:'Save name',exact:true}).click();await expect(page.locator('[data-adapter-id=ralink] .adapter-hardware-name')).toContainText('My USB');
 expect(await page.evaluate(()=>(window as any).__commands.some((c:any)=>c.kind==='save_network'||c.kind==='start'))).toBe(false);
 await page.getByRole('button',{name:'Rename My USB',exact:true}).click();
 for(const width of [1160,760,360]){await page.setViewportSize({width,height:900});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true);await page.screenshot({path:`checks/adapters-044-${width}.png`,fullPage:true})}
});
test('WinUSB hardware remains visible with its driver reason and cannot become a network candidate',async({page})=>{
 await setup(page);
 await page.evaluate(i=>{const w=window as any;w.__unavailable=[{id:'USB-device',description:'Ralink / MediaTek MT7601U',windows_name:'802.11 n WLAN',driver:'WinUSB',reason:'WinUSB is installed. A Wi-Fi network driver is required.'}];w.__fixtureUpdate({adapters:[i]})},intel);
 await page.getByRole('button',{name:'Overview',exact:true}).click();await page.getByRole('button',{name:'Settings',exact:true}).click();
 const row=page.locator('[data-device-id="USB-device"]');await expect(row).toContainText('Ralink / MediaTek MT7601U');await expect(row).toContainText('WinUSB is installed.');await expect(page.getByRole('combobox',{name:'Wi-Fi adapter'}).locator('option[value="USB-device"]')).toBeDisabled();await expect(page.locator('.adapter-inventory-heading')).toContainText('2 detected');
 await page.getByRole('button',{name:'Save network settings',exact:true}).click();expect(await page.evaluate(()=>(window as any).__commands.find((c:any)=>c.kind==='save_network').adapter)).toBe('intel');
 for(const width of [1160,760,360]){await page.setViewportSize({width,height:900});expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true)}
 await page.evaluate(()=>{(window as any).__unavailable=[]});await expect(row).toHaveCount(0,{timeout:8000});await expect(page.locator('.adapter-inventory-heading')).toContainText('1 detected');
});

test('adapter preparation can be disabled and reports progress without moving controls',async({page})=>{
 await setup(page);
 const toggle=page.getByRole('switch',{name:'Prepare the selected adapter automatically'});
 await expect(toggle).toBeChecked();await toggle.uncheck();await expect(toggle).not.toBeChecked();
 expect(await page.evaluate(()=>(window as any).__commands.at(-1))).toEqual({kind:'preferences',prepare_adapter:false});
 await page.getByRole('button',{name:'Overview',exact:true}).click();
 await expect(page.locator('.overview-adapter-warning')).toContainText('preparation is off');
 const before=await page.locator('.overview-control-row .actions').boundingBox();
 await page.evaluate(()=>{(window as any).__fixtureState({busy:true,phase:'Preparing adapter; Wi-Fi may reconnect…'})});
 await expect(page.locator('.network-state')).toContainText('Preparing adapter');
 await expect(page.getByRole('combobox',{name:'Wi-Fi adapter',exact:true})).toBeDisabled();
 expect(await page.locator('.overview-control-row .actions').boundingBox()).toEqual(before);
 await page.getByRole('button',{name:'Settings',exact:true}).click();await expect(toggle).toBeDisabled();
});

test('startup stages remain visible through preparation, recovery and the final result',async({page})=>{
 await setup(page);await page.getByRole('button',{name:'Overview',exact:true}).click();
 const panel=page.getByRole('region',{name:'Startup progress'});
 const labels=['Check adapter','Prepare adapter','Restore Wi-Fi','Start network','Result'];
 for(const width of [1600,1160,760,360]){
  await page.setViewportSize({width,height:950});
  const positions=[];
  for(const index of [1,2,3]){
   const detail=['','Temporarily disconnecting the other Wi-Fi adapters…','Waiting for the previous Wi-Fi connection to return…','Starting the access point and verifying its adapter and credentials…',''][index];
   await page.evaluate(({index,detail,labels})=>{(window as any).__fixtureState({busy:true,startup:{steps:labels.map((label,i)=>({label,status:i<index?'done':i===index?'active':'waiting',detail:i===index?detail:i<index?'Completed.':''})),finished:false,error:null}})},{index,detail,labels});
   await expect(panel.locator('[aria-current=step]')).toContainText(labels[index]);
   await expect(panel.getByRole('status')).toContainText(detail);
   positions.push(await page.locator('.overview-control-row .actions').boundingBox());
   expect(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth+1)).toBe(true);
  }
  expect(positions[1]).toEqual(positions[0]);expect(positions[2]).toEqual(positions[0]);
  await page.screenshot({path:`checks/startup-progress-049-${width}.png`,fullPage:true});
 }
 await page.evaluate(labels=>{(window as any).__fixtureState({busy:false,startup:{steps:labels.map((label,i)=>({label,status:i===1||i===4?'failed':i===3?'skipped':'done',detail:i===1?'Windows could not prepare the adapter.':i===2?'Wi-Fi adapters and the previous connection are restored.':''})),finished:true,error:'Startup cancelled after recovery.'}})},labels);
 await expect(panel).toContainText('Startup failed');await expect(panel.locator('li').nth(1)).toHaveAttribute('data-status','failed');await expect(panel.locator('li').nth(2)).toHaveAttribute('data-status','done');
 await expect(panel.getByRole('status')).toContainText('whether Wi-Fi was restored');
});
