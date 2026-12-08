import {test,expect,type Page} from '@playwright/test';
import {nativeShortcuts} from './shortcut-fixture';
import fs from 'node:fs';
async function overview(page:Page){
 await nativeShortcuts(page);await expect(page.getByRole('button',{name:'Start network',exact:true})).toBeEnabled();
 await page.evaluate(()=>{const w=window as any,s=w.__fixtureState;s.config.ssid='BlackoutNet';s.snapshot.adapters.push({...s.snapshot.adapters[0],id:'intel',description:'Intel(R) Wi-Fi 6 AX201 160MHz',capable:false});s.logs=[{time:'14:00:03',message:'Network stopped. The selected Wi-Fi adapter is ready for the next startup.'},{time:'14:00:02',message:'Device disconnected from BlackoutNet.'},{time:'14:00:01',message:'Wi-Fi Direct started. The network runs until stopped or the app exits.'}];w.__refresh()});
 await expect(page.locator('.recent-events-panel')).toContainText('Device disconnected');await page.evaluate(()=>document.fonts.ready);
}
test('Overview fits the standard desktop window with two adapters, traffic and a connected phone',async({page})=>{
 await overview(page);
 for(const [width,height] of [[1160,750],[1440,850],[1920,1030]]){
  await page.setViewportSize({width,height});
  for(const running of [false,true]){
   await page.evaluate(running=>{const w=window as any,s=w.__fixtureState;s.snapshot.state=running?2:1;s.snapshot.owned=running;s.snapshot.ip=running?'192.168.137.1':null;s.snapshot.peers=running?[{mac:'AA:BB:CC:DD:EE:01',ip:'192.168.137.2',authenticated:true}]:[];s.points=running?[{time:1,rx:50,tx:30},{time:2,rx:150,tx:70}]:[];w.__refresh()},running);
   await expect(page.getByRole('button',{name:running?'Stop network':'Start network',exact:true})).toBeEnabled();
   const layout=await page.locator('main').evaluate(el=>({height:el.clientHeight,content:el.scrollHeight,width:el.clientWidth,contentWidth:el.scrollWidth,children:[...el.children].map(n=>({class:n.className,height:n.getBoundingClientRect().height}))}));
   fs.mkdirSync('checks/release-0419',{recursive:true});fs.writeFileSync(`checks/release-0419/overview-${width}-${running?'running':'stopped'}.json`,JSON.stringify(layout,null,2));
   await page.screenshot({path:`checks/release-0419/overview-${width}-${running?'running':'stopped'}.png`});
   expect(layout.content,'Overview vertical overflow').toBeLessThanOrEqual(layout.height+1);expect(layout.contentWidth).toBeLessThanOrEqual(layout.width+1);
  }
 }
});
test('small windows and long errors stay scrollable and all devices and events remain reachable',async({page})=>{
 await overview(page);await page.setViewportSize({width:760,height:570});
 await page.evaluate(()=>{const w=window as any,s=w.__fixtureState;s.error='Windows could not start the network. '.repeat(12);s.snapshot.peers=Array.from({length:8},(_,i)=>({mac:`AA:BB:CC:DD:EE:0${i}`,ip:`192.168.137.${i+2}`,authenticated:true}));w.__refresh()});
 await expect(page.getByRole('alert')).toBeVisible();const main=page.locator('main');expect(await main.evaluate(el=>el.scrollHeight>el.clientHeight)).toBe(true);expect(await main.evaluate(el=>el.scrollWidth<=el.clientWidth+1)).toBe(true);
 await page.getByRole('button',{name:'All devices',exact:true}).click();await expect(page.locator('.pixel-device-row')).toHaveCount(8);
 await page.keyboard.press('Control+1');await page.getByRole('button',{name:'View all',exact:true}).click();await expect(page.getByRole('heading',{name:'Event log',exact:true})).toBeVisible();await expect(page.locator('.pixel-log>div')).toHaveCount(3);
});
