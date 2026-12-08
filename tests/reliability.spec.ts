import {test,expect,type Page} from '@playwright/test';
import {nativeShortcuts} from './shortcut-fixture';
async function change(page:Page,patch:Record<string,unknown>){await page.evaluate(p=>{const w=window as any;Object.assign(w.__fixtureState,p);w.__refresh()},patch)}
test('unknown state preserves data, blocks connection and network edits, then recovers',async({page})=>{
 await nativeShortcuts(page);
 await page.evaluate(()=>{const w=window as any,s=w.__fixtureState;s.snapshot.state=2;s.snapshot.owned=true;s.snapshot.ip='192.168.137.1';s.snapshot.peers=[{mac:'aa:bb',ip:'192.168.137.2',authenticated:true}];s.total=[123456,67890];s.network_status='running';w.__refresh()});
 await expect(page.getByRole('button',{name:'Connect',exact:true})).toBeEnabled();
 await change(page,{network_status:'unknown',status_detail:'Windows query failed',last_confirmed_age_seconds:8,rate:null});
 await expect(page.locator('.network-state')).toContainText('Network state unknown');
 await expect(page.locator('.network-status-detail')).toContainText('Showing the last confirmed data');
 await expect(page.locator('.device-total')).toHaveText('1');await expect(page.locator('.metrics-panel')).toContainText('123.5 KB');
 await expect(page.getByRole('button',{name:'Connect',exact:true})).toBeDisabled();
 await expect(page.getByRole('button',{name:'Stop network',exact:true})).toBeEnabled();
 await expect(page.locator('#overview-adapter')).toBeDisabled();
 await page.getByRole('button',{name:'Settings',exact:true}).click();await expect(page.getByLabel('Network name',{exact:true})).toBeDisabled();
 await change(page,{network_status:'running',status_detail:null});await page.getByRole('button',{name:'Overview',exact:true}).click();
 await expect(page.getByRole('button',{name:'Connect',exact:true})).toBeEnabled();await expect(page.locator('.network-status-detail')).toHaveCount(0);
});
test('stopped, pending, failed and unknown states stay distinct in the main window and quick panel',async({page})=>{
 await nativeShortcuts(page);
 for(const [state,label,busy] of [['stopped','Network stopped',false],['starting','Starting network',true],['stopping','Stopping network',true],['failed','Network failed',false],['unknown','Network state unknown',false]] as const){
  await change(page,{network_status:state,busy,phase:busy?`${label}…`:null,status_detail:state==='failed'?'Windows rejected startup':null});
  await expect(page.locator('.network-state')).toContainText(label);
  if(busy||state==='unknown')await expect(page.locator('[data-network-power]')).toBeDisabled();
 }
 await page.goto('/?panel=quick');await change(page,{network_status:'unknown',status_detail:'Engine is unavailable'});
 await expect(page.locator('.quick-status')).toHaveText('Network state unknown');await expect(page.locator('[data-network-power]')).toBeDisabled();
 await expect(page.locator('.network-status-detail')).toContainText('Engine is unavailable');
});
test('recovery offers available choices and requires an explicit reset confirmation',async({page})=>{
 await nativeShortcuts(page);await change(page,{network_status:'stopped',settings_recovery:{error:'Cannot decrypt the saved password.',backup_available:true,password_reset_available:true}});
 await expect(page.locator('[data-network-power]')).toBeDisabled();
 await expect(page.getByRole('button',{name:'Restore previous settings',exact:true})).toBeEnabled();
 await expect(page.getByRole('button',{name:'Keep settings, generate new password',exact:true})).toBeEnabled();
 await page.getByRole('button',{name:'Reset settings…',exact:true}).click();
 expect(await page.evaluate(()=>(window as any).__commands)).toEqual([]);
 await page.getByRole('button',{name:'Cancel',exact:true}).click();await expect(page.getByRole('button',{name:'Confirm reset',exact:true})).toHaveCount(0);
 for(const width of [1160,760,360]){await page.setViewportSize({width,height:800});expect(await page.locator('main').evaluate(el=>el.scrollWidth<=el.clientWidth+1)).toBe(true)}
 await page.setViewportSize({width:1160,height:800});await page.screenshot({path:'checks/release-0425/settings-recovery.png'});
 await page.getByRole('button',{name:'Restore previous settings',exact:true}).click();
 expect(await page.evaluate(()=>(window as any).__commands)).toEqual([{kind:'recover_settings',name:'backup'}]);
});
test('foreign startup entry is not changed until Use this copy is selected',async({page})=>{
 await nativeShortcuts(page);await change(page,{autostart_status:{enabled:false,registered:true,needs_repair:true,error:null}});
 await page.getByRole('button',{name:'Settings',exact:true}).click();await page.getByRole('tab',{name:'Window & startup',exact:true}).click();
 const toggle=page.getByRole('switch',{name:/^Launch with Windows/});await expect(toggle).not.toBeChecked();await expect(toggle).toBeDisabled();
 expect(await page.evaluate(()=>(window as any).__commands)).toEqual([]);
 await page.getByRole('button',{name:'Use this copy at sign-in',exact:true}).click();expect(await page.evaluate(()=>(window as any).__commands)).toEqual([{kind:'autostart',enabled:true}]);
});
test('a rejected state request does not leave stale network controls enabled',async({page})=>{
 await nativeShortcuts(page);await expect(page.locator('[data-network-power]')).toBeEnabled();
 await page.evaluate(()=>{const w=window as any;w.__stateFailure=true;w.__refresh()});
 await expect(page.locator('.network-state')).toContainText('Network state unknown');await expect(page.locator('[data-network-power]')).toBeDisabled();
 await expect(page.locator('#overview-adapter')).toBeDisabled();
 await page.evaluate(()=>{const w=window as any;w.__stateFailure=false;w.__refresh()});await expect(page.locator('.network-state')).toContainText('Network stopped');await expect(page.locator('[data-network-power]')).toBeEnabled();
});
