import {test,expect} from '@playwright/test';
import {nativeShortcuts} from './shortcut-fixture';

test('recording starts independently of the network and survives page navigation',async({page})=>{
 await nativeShortcuts(page);
 await page.evaluate(()=>{const w=window as any;w.__diagnosticAction=async(input:any)=>{
  if(input.kind==='stability_start'){
   w.__fixtureState.stability={id:'test',active:true,started:'2026-11-22T12:00:00Z',finished:null,report:null,warning:null};w.__refresh();
  }
  return {ok:true};
 };});
 await page.keyboard.press('Control+3');
 await page.getByRole('button',{name:'Start stability test',exact:true}).click();
 await expect(page.getByText('[REC] Recording',{exact:true})).toBeVisible();
 await page.screenshot({path:'checks/release-0423/stability-recording.png'});
 await page.setViewportSize({width:760,height:600});
 expect(await page.locator('main').evaluate(el=>el.scrollWidth<=el.clientWidth+1)).toBe(true);
 await expect(page.getByRole('button',{name:'Finish & save report',exact:true})).toBeVisible();
 await page.setViewportSize({width:1160,height:780});
 await page.keyboard.press('Control+1');
 await expect(page.getByRole('button',{name:/Start network/i})).toBeEnabled();
 await page.keyboard.press('Control+3');
 await page.getByRole('button',{name:'Phone disconnected',exact:true}).click();
 await expect(page.getByText(/Disconnect time recorded/)).toBeVisible();
 const commands=await page.evaluate(()=>(window as any).__commands.map((x:any)=>x.kind));
 expect(commands).toContain('stability_start');expect(commands).toContain('stability_mark');
 expect(commands).not.toContain('start');expect(commands).not.toContain('stop');
});

test('finishing keeps the report path visible; recording remains discoverable after restart',async({page})=>{
 await nativeShortcuts(page);
 await page.evaluate(()=>{const w=window as any;w.__fixtureState.stability={id:'saved',active:true,started:'2026-11-22T12:00:00Z',finished:null,report:null,warning:null};w.__refresh();
  w.__diagnosticAction=async(input:any)=>{if(input.kind==='stability_finish'){w.__fixtureState.stability.active=false;w.__fixtureState.stability.report='C:\\Tests\\saved\\report.json';w.__refresh();return {path:w.__fixtureState.stability.report}}return {ok:true}};
 });
 await page.keyboard.press('Control+3');
 await expect(page.getByRole('button',{name:'Phone disconnected',exact:true})).toBeVisible();
 await page.getByRole('button',{name:'Finish & save report',exact:true}).click();
 await expect(page.getByText('[SAVED] Test finished',{exact:true})).toBeVisible();
 await expect(page.getByText('C:\\Tests\\saved\\report.json',{exact:false})).toBeVisible();
 await page.getByRole('button',{name:'Open test folder',exact:true}).click();
 expect(await page.evaluate(()=>(window as any).__commands.at(-1).kind)).toBe('stability_folder');
});

test('slow collection allows state refresh and network navigation; capture warnings stay visible',async({page})=>{
 await nativeShortcuts(page);
 await page.evaluate(()=>{const w=window as any;w.__fixtureState.stability={id:'test',active:true,started:'2026-11-22T12:00:00Z',report:null,warning:'Recording reached its 32 MiB limit.'};w.__refresh();
  w.__diagnosticAction=()=>new Promise(resolve=>{w.__finishDiagnostic=()=>resolve({path:'report.json'})});
 });
 await page.keyboard.press('Control+3');
 await expect(page.getByRole('alert')).toHaveText(/32 MiB/);
 await page.getByRole('button',{name:'Save report so far',exact:true}).click();
 await expect(page.getByText(/Network monitoring continues/)).toBeVisible();
 await page.evaluate(()=>{const w=window as any;w.__fixtureState.config.ssid='Still responsive';w.__refresh();});
 await page.keyboard.press('Control+1');
 await expect(page.locator('#page-heading')).toHaveText(/Still responsive/);
 await expect(page.getByRole('button',{name:/Start network/i})).toBeEnabled();
 await page.evaluate(()=>(window as any).__finishDiagnostic());
});
